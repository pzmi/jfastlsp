//! Name resolution from syntax alone (IDX-10's definitions, `doc/tasks.md`): which declaration of
//! the pinned generation a name at a site binds to, following the Java scoping rules a summary
//! lets this crate follow, and nothing more.
//!
//! **What this proves: only what `prove` proves.** The scope rules below rank candidates;
//! `super::admit` answers every binding they find as `possible`, because two adversarial reviews
//! (javac as the oracle) found them wrong where Java's structure is re-derived from text: an
//! anonymous class behind a nested `new`, a `[` or a lambda block in its arguments; a comment
//! before an element key or a `case` label; a class header or `super(...)` resolved in the
//! body's scope; a type's own name taken before an inherited member type of that name; an
//! annotation before a type parameter clause. The syntax-tree resolver (`prove`, over the
//! indexer's parse of the request's file) proves a site from the tree's facts and this module's
//! member walks; both read a type name in the JLS order (inherited member types before the type's
//! own name, the second review's N4). Where the rules call a binding "exact" below, read "the one
//! candidate they offer".
//!
//! **The principle: this does not model Java.** When syntax cannot prove a binding, the answer
//! is `possible` with a reason, or nothing with the reason the target is unresolved. The rules
//! assume the code compiles.
//!
//! **What counts as evidence.** A binding is `exact` only when every place Java could take the
//! name from is in view and exactly one declares it:
//! - the enclosing types and their members, through supertypes that each resolve the same way
//!   (a *closed* hierarchy), with what Java does not inherit left out: private members, an
//!   interface's static methods, a package-private member unless every type down the walk is in
//!   its package; a supertype's method counts as overridden only when its parameter types are
//!   proved the same, else both are overloads (JLS 8.2, 8.4.8);
//! - the file's own types and its single-type imports (`TargetNotIndexed` when the import's
//!   type is not in view);
//! - a type of the file's package in the file's own directory, when nothing else of the view may be the type
//!   of that name ([`Resolver::beside`]);
//! - a qualified type name by its first segment through the same scope; only a first segment
//!   that is no type may be a package, and then a view type of that name is only a candidate.
//!   A default-package type is never visible from a named package.
//!
//! Never `exact`, until what is named here is known:
//! - the file's package in another directory and its on-demand imports (`possible`): the package may hold
//!   types the snapshot lacks (a pending file, a gap, generated sources) and source sets are not told
//!   apart, so a test type may be offered to main code; of a module's main and tests the build's model tells (PROJ-02);
//! - a site inside an anonymous class, a local class or an enum constant's body (their members
//!   are not in the summary), found by scanning the member's text;
//! - a bare name that is an annotation's element key or a `case` label (`Unknown`), or that a
//!   local of the member may declare: a pattern variable, a lambda or catch parameter, a for or
//!   resource variable (`possible`);
//! - a receiver whose type syntax does not give (`possible`, by name and arity); `this`,
//!   `Outer.this` and a bare type name no variable can be are the receivers that are given.
//!
//! **Bounded ambiguity** (plan §2.2): once the owner type of a method is proved, the answer is
//! the overloads of that name among the owner's members, never a same-name member of another
//! type. One applicable overload by arity, in a closed hierarchy, is `exact`.
//!
//! **Bounded work.** Each lookup is a few binary searches (a type's members are indexed by
//! parent), a query makes at most [`STEP_BUDGET`](jfl_application::queries::snapshot::STEP_BUDGET) of them, and the deadline is read at the first
//! and every 64 lookups after ([`Lookup::step`]): once it passes, the resolution is cut and the
//! answer says `deadline`.
//!
//! Pinned by `tests/queries.rs` (each rule over the fixture project, and the review's probes with
//! javac's binding as the oracle) and `resolve::tests`.

use core::ops::Deref;
use std::collections::BTreeSet;

use jfl_application::project_model::layout::Borne;
use jfl_application::queries::snapshot::{FileEntry, Hit, Lookup, Outcome, Unproved};
use jfl_application::resolver::{Accessors, AddedMembers, AddedTo, Proof};
use jfl_domain::{
    DeclId, DeclKind, Evidence, Import, MAX_LIKELY, Modifiers, Premise, RefShape, ReferenceSite,
    last_segment,
};

use crate::jdk::JdkNames;
use crate::processors::METHODS_OF_OBJECT;
use crate::scan::{self, Before, Scope};

mod accessed;
pub(crate) mod builders;
mod fit;
pub(crate) mod library;
mod narrowed;
mod of_value;
pub(crate) mod prove;

/// The deepest supertype chain followed; a deeper one (or a cycle) is treated as leaving the
/// index, which is conservative.
const MAX_DEPTH: usize = 16;

/// Object's methods: every class and interface has members of these names outside the index.
pub(crate) const OBJECT_METHODS: [&str; 9] = [
    "equals",
    "hashCode",
    "toString",
    "getClass",
    "notify",
    "notifyAll",
    "wait",
    "clone",
    "finalize",
];

/// `java.lang.Enum`'s methods and the ones every enum is given.
pub(crate) const ENUM_METHODS: [&str; 7] = [
    "name",
    "ordinal",
    "compareTo",
    "getDeclaringClass",
    "describeConstable",
    "values",
    "valueOf",
];

/// `java.lang.Enum`'s member types.
pub(crate) const ENUM_TYPES: [&str; 1] = ["EnumDesc"];

/// Java's primitive types and `void`.
const PRIMITIVES: [&str; 9] = [
    "boolean", "byte", "char", "short", "int", "long", "float", "double", "void",
];

/// Where a member walk is.
#[derive(Debug, Clone)]
struct Walk {
    /// How deep in the supertypes.
    depth: usize,
    /// Whether the type walked is a supertype of the lookup's owner (its members are inherited).
    inherited: bool,
    /// The package every type from the owner down to here is in; `None` once two differ.
    package: Option<String>,
    /// The types walked from the lookup's owner down to here, this one left out: each is a proper
    /// subtype of this one along the walk's own edges.
    below: Vec<Hit>,
}

/// One query's Java resolution over a [`Lookup`]: its lookups spend the lookup's budget, so a
/// definition's scope rules and its proof share one budget and one deadline.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Resolver<'l, 's>(pub(crate) &'l Lookup<'s>);

impl<'s> Deref for Resolver<'_, 's> {
    type Target = Lookup<'s>;

    fn deref(&self) -> &Lookup<'s> {
        self.0
    }
}

/// The kind of member a lookup wants.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Member {
    /// Methods (a record's components count as accessors).
    Method,
    /// Fields, enum constants and record components.
    Field,
    /// Member types.
    Type,
}

impl Member {
    /// A kind that stands for its members where one is asked for ([`Resolver::may_add`]).
    const fn kind(self) -> DeclKind {
        match self {
            Self::Method => DeclKind::Method,
            Self::Field => DeclKind::Field,
            Self::Type => DeclKind::Class,
        }
    }

    /// What a member of `kind` is asked for as; `None` for a constructor.
    fn of(kind: DeclKind) -> Option<Self> {
        let mut all = [Self::Method, Self::Field, Self::Type].into_iter();
        all.find(|member| member.accepts(kind))
    }

    fn accepts(self, kind: DeclKind) -> bool {
        match self {
            Self::Method => matches!(
                kind,
                DeclKind::Method | DeclKind::AnnotationElement | DeclKind::RecordComponent
            ),
            Self::Field => matches!(
                kind,
                DeclKind::Field | DeclKind::EnumConstant | DeclKind::RecordComponent
            ),
            Self::Type => kind.is_type(),
        }
    }
}

/// A type's members of one name and kind.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Members {
    /// The members, the type's own first, then each supertype's in walk order; a method that one
    /// lower in the hierarchy overrides (same parameter types) is left out.
    pub(crate) hits: Vec<Hit>,
    /// How many of `hits` the type itself declares.
    pub(crate) own: usize,
    /// A type outside the index (a library supertype, an implicit one such as `Object`) may hold
    /// more members of this name.
    pub(crate) outside: bool,
    /// `outside`, but for what a later JDK may add to `Enum` and `Record` ([`Premise::JdkMembers`]).
    pub(crate) outside_today: bool,
    /// A later JDK may add one.
    later: bool,
    /// A type that was looked into is of a file with a syntax error, so a member may be another type's
    /// ([`jfl_application::queries::snapshot::Snapshot::may_lack`]). `outside` says no less then.
    pub(crate) broken: bool,
}

/// What a type name binds to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TypeBinding {
    /// One declaration, with evidence.
    Found(Hit),
    /// Candidates of the view that it may bind to, none proved, and why.
    Unproved(Vec<Hit>, Unproved),
    /// Every place in the view was searched and none declares it: it is outside the index.
    Outside,
}

impl Resolver<'_, '_> {
    /// The declarations directly inside `owner` named `name` that `member` accepts.
    pub(crate) fn declared(&self, owner: Hit, name: &str, member: Member) -> Vec<Hit> {
        let Some(f) = self.file(owner.file) else {
            return Vec::new();
        };
        // A type may have many members, and a file many of one name: the fewer are read.
        let of_name = self.declared_in(owner.file, name);
        let here = of_name.len();
        let wanted = |h: &Hit| {
            f.summary.declaration(h.decl).is_some_and(|d| {
                d.parent == Some(owner.decl)
                    && member.accepts(d.kind)
                    && f.summary.str(d.name) == name
            })
        };
        if self.children(owner).take(here).count() < here {
            self.children(owner).filter(wanted).collect()
        } else {
            of_name.filter(wanted).collect()
        }
    }
}

impl Resolver<'_, '_> {
    /// The members of `owner` named `name` that `member` accepts, through its closed hierarchy.
    pub(crate) fn members(&self, owner: Hit, name: &str, member: Member) -> Members {
        self.members_at(owner, name, member, 0)
    }

    /// [`Resolver::members`] from `depth` of a lookup already under way.
    fn members_at(&self, owner: Hit, name: &str, member: Member, depth: usize) -> Members {
        let mut out = Members::default();
        let mut seen = BTreeSet::new();
        let walk = Walk {
            depth,
            inherited: false,
            package: Some(self.package(owner.file).to_owned()),
            below: Vec::new(),
        };
        self.walk_members(owner, name, member, &walk, &mut seen, &mut out);
        out.own = out
            .hits
            .iter()
            .take_while(|h| {
                h.file == owner.file && self.decl(**h).and_then(|d| d.parent) == Some(owner.decl)
            })
            .count();
        out.outside_today = out.outside;
        out.outside |= out.later;
        out
    }

    /// Collects `owner`'s members named `name` into `out`, then its supertypes'. A supertype's
    /// member is collected only if Java inherits it (JLS 8.2, 8.4.8, 9.4.1): never a private one,
    /// never an interface's static method, and a package-private one only when every type from
    /// the lookup's owner down to it is in its package. A supertype's method is left out as
    /// overridden only when its parameter types are proved the same as a method already
    /// collected from a proper subtype on the same branch of the walk
    /// ([`Resolver::same_parameters`]) and take the arguments of all its calls
    /// ([`Resolver::takes_more`], [`Resolver::same_on_every_receiver`]); otherwise both are kept. A type that
    /// declares a field or member type of that name ends its branch, the member inherited or not.
    ///
    /// An interface reached by a second path gives nothing more: a member inherited by several paths is
    /// one (8.3, 8.5, 9.3), and a method that a type on one of the paths overrides is not inherited by the others either
    /// (8.4.8, 9.4.1). One met first where nothing overrides it stays beside the override, and the two are not told apart.
    fn walk_members(
        &self,
        owner: Hit,
        name: &str,
        member: Member,
        walk: &Walk,
        seen: &mut BTreeSet<Hit>,
        out: &mut Members,
    ) {
        if seen.contains(&owner) && self.is_whole(owner, walk) {
            return;
        }
        if walk.depth > MAX_DEPTH || !seen.insert(owner) || !self.step() {
            out.outside = true;
            return;
        }
        let (Some(f), Some(d)) = (self.file(owner.file), self.decl(owner)) else {
            out.outside = true;
            return;
        };
        if self.may_add(owner, member.kind(), name) {
            out.outside = true;
            out.broken |= self.may_lack(owner.file);
        }
        let interface = matches!(d.kind, DeclKind::Interface | DeclKind::Annotation);
        let mut declared = self.declared(owner, name, member);
        // A field or member type declared here hides every one of that name further up this
        // branch, inherited or not (JLS 8.3, 8.5): javac's lookup stops at the first class that
        // declares the name and answers an access error when the member is not inherited, which
        // sends the search to the enclosing class (the slice-2 review's H1). Methods are not
        // hidden so: a non-inherited method of the same signature is a compile error.
        let hides = member != Member::Method && !declared.is_empty();
        if walk.inherited {
            // Whether the field is inherited is then not known, so it is neither proved nor passed over (PROJ-10). Asked before those
            // that are not inherited are left out: one of another package may have been made `protected`.
            out.outside |= !declared.iter().all(|&h| self.keeps_access(h));
            declared.retain(|&h| {
                self.decl(h).is_some_and(|m| {
                    let private = m.modifiers.contains(Modifiers::PRIVATE);
                    let static_of_interface = interface
                        && m.kind == DeclKind::Method
                        && m.modifiers.contains(Modifiers::STATIC);
                    let package_private = !interface
                        && !m.modifiers.contains(Modifiers::PUBLIC)
                        && !m.modifiers.contains(Modifiers::PROTECTED)
                        && m.kind != DeclKind::EnumConstant;
                    !private && !static_of_interface && (!package_private || walk.package.is_some())
                })
            });
            // A `lombok.config` may make the field private: it is then not inherited, and its name binds further
            // out. The two cannot be told apart here, so it is neither proved nor passed over (IDX-68).
            out.outside |= declared.iter().any(|&h| self.may_become_private(h));
        }
        if member == Member::Method
            && declared.iter().any(|&h| {
                self.decl(h)
                    .is_some_and(|m| m.kind == DeclKind::Method && m.params.len == 0)
            })
        {
            // An explicit accessor stands for its record component.
            declared.retain(|&h| {
                self.decl(h)
                    .is_some_and(|m| m.kind != DeclKind::RecordComponent)
            });
        }
        for hit in declared {
            // Overridden only by a method of a proper subtype on this branch of the walk (JLS
            // 8.4.8.1): a same-signature method from another branch (a superclass's against an
            // interface's, or two interfaces') does not override it, and javac chooses between
            // the two by JLS 15.12.2.5, which the summary cannot prove, so both stay (the
            // slice-2 review's third pass).
            let overridden = walk.inherited
                && member == Member::Method
                && out.hits.iter().any(|&h| {
                    let owner = self
                        .decl(h)
                        .and_then(|d| d.parent)
                        .map(|decl| Hit { file: h.file, decl });
                    owner.is_some_and(|o| walk.below.contains(&o))
                        && !self.takes_more(hit, h)
                        && self.same_parameters(h, hit, walk.depth)
                        && self.same_on_every_receiver(hit, h, walk.depth)
                });
            if !overridden {
                out.hits.push(hit);
            }
        }
        if hides {
            return;
        }
        let supertypes: Vec<&str> = f.summary.list(d.supertypes).collect();
        // A type with no supertype clause still has implicit ones (Object, Enum, Record,
        // Annotation), and an enum, record or annotation has its implicit one beside any clause.
        if supertypes.is_empty()
            || matches!(
                d.kind,
                DeclKind::Enum | DeclKind::Record | DeclKind::Annotation
            )
        {
            let listed = implicit(d.kind, name, member);
            // A later JDK may add a member to these two (`describeConstable` came with 12). A field or a member type that the
            // type declares itself hides it, and returned above.
            let may_grow = matches!(d.kind, DeclKind::Enum | DeclKind::Record);
            out.outside |= listed;
            out.later |= !listed && may_grow && self.refuses(Premise::JdkMembers);
        }
        let scope = self.around(owner);
        let deeper = walk.depth.saturating_add(1);
        for written in supertypes {
            let up = match self.resolve_written(owner.file, &scope, written, deeper) {
                TypeBinding::Found(up) => up,
                TypeBinding::Unproved(hits, _) => {
                    // Not proved: its members are candidates, and more may come from elsewhere.
                    out.outside = true;
                    match hits.as_slice() {
                        [one] => *one,
                        _ => continue,
                    }
                }
                TypeBinding::Outside => {
                    out.outside = true;
                    continue;
                }
            };
            let package = self.package(up.file);
            let mut below = walk.below.clone();
            below.push(owner);
            let next = Walk {
                depth: deeper,
                inherited: true,
                package: walk.package.clone().filter(|p| p == package),
                below,
            };
            self.walk_members(up, name, member, &next, seen, out);
        }
    }

    /// Whether a proof may end at `hit`: it is surely declared where the summary has it. What a file with a syntax error
    /// declares may be written in another type than it seems to be, or be no declaration at all. Its own type alone is
    /// known: the one at the top of the file, named as the file and in its package's directory, which is where a
    /// compiler looks for the type of that name. What the type holds is asked of [`Resolver::may_add`].
    ///
    /// Every proof is held to this in one place, at the end of [`Resolver::prove`].
    ///
    /// Pinned by: `jfl-composition`'s `tests/definitions/broken.rs`.
    pub(crate) fn is_placed(&self, hit: Hit) -> bool {
        if !self.may_lack(hit.file) {
            return true;
        }
        let Some((f, d)) = self.file(hit.file).zip(self.decl(hit)) else {
            return false;
        };
        d.parent.is_none()
            && d.kind.is_type()
            && f.path.file_name().strip_suffix(".java") == Some(f.summary.str(d.name))
            && f.summary
                .package()
                .is_some_and(|package| is_directory_of(f.path.directory(), package))
    }

    /// Whether calls may be of `overridden` that `by`, which overrides it, does not take: an `int...` that an `int[]`
    /// overrides (JLS 8.4.2) is still what `m(1)` calls (15.12.2.4), at least where both are of interfaces or static.
    ///
    /// Pinned by: `jfl-composition`'s `tests/definitions/proofs.rs` (`Varargs.java`).
    fn takes_more(&self, overridden: Hit, by: Hit) -> bool {
        let varargs = |hit| {
            self.decl(hit)
                .is_some_and(|d| d.modifiers.contains(Modifiers::VARARGS))
        };
        varargs(overridden) && !varargs(by)
    }

    /// Whether a walk that has already been at `owner` has all that it gives: an interface's members are inherited
    /// whichever way it is reached, and only an interface is reached in two ways. One below itself is no Java.
    ///
    /// Pinned by: `jfl-composition`'s `tests/definitions/proofs.rs` (`Diamonds.java` and the views of an interface
    /// reached twice), and `tests::should_end_and_call_the_members_outside_when_supertypes_form_a_cycle`.
    fn is_whole(&self, owner: Hit, walk: &Walk) -> bool {
        let kind = self.decl(owner).map(|d| d.kind);
        let interface = matches!(kind, Some(DeclKind::Interface | DeclKind::Annotation));
        interface && !walk.below.contains(&owner)
    }

    /// Whether the type at `owner` may have a member of `kind` named `name`, whatever a constructor is called, that its
    /// summary lacks. **Every lookup asks here before it takes a member for not there**, those that walk
    /// ([`Resolver::members`], the accessors' and [`crate::lent`]'s) and the one of the constructors: this is where a new reason goes.
    ///
    /// **A file with a syntax error** may have lost any of them ([`jfl_application::queries::snapshot::Snapshot::may_lack`]), so its types are as open as one
    /// that the view does not have.
    ///
    /// **Lombok** may have put it there ([`crate::processors`] says which feature adds what). It is the most that may be
    /// there, never what Lombok leaves out, so it holds whether Lombok runs or not. A type nested in `owner` sees what
    /// `owner` was given: a lookup that goes out asks for each type on its way.
    ///
    /// A setting that is not known may name a member, and a view with a package `lombok` of its own may mean another
    /// annotation by a name of Lombok's: a file that uses Lombok then says no more than that it does.
    ///
    /// Pinned by: `resolve::tests::should_count_members_outside_when_lombok_may_have_added_one_of_the_name` and
    /// `jfl-composition`'s `tests/definitions/lombok_members.rs` and `tests/definitions/broken.rs`.
    pub(crate) fn may_add(&self, owner: Hit, kind: DeclKind, name: &str) -> bool {
        if self.may_lack(owner.file) || self.may_have_lost(owner, kind, name) {
            return true;
        }
        let to = match self.added_members(owner.file) {
            AddedMembers::None => return false,
            AddedMembers::Unknown => return true,
            AddedMembers::To(types) => types,
        };
        if self.settings_unknown() || self.declares_packages_in("lombok") {
            return true;
        }
        let at = to.binary_search_by_key(&owner.decl, |(decl, _)| *decl);
        let Some((_, added)) = at.ok().and_then(|at| to.get(at)) else {
            return false;
        };
        match *added {
            AddedTo::Any => true,
            AddedTo::Kinds {
                logger,
                constructors,
                methods,
                accessors,
                object,
                access: _,
            } => match kind {
                DeclKind::Field | DeclKind::EnumConstant | DeclKind::RecordComponent => {
                    (logger && self.may_name_a_logger(name)) || (object && name.starts_with('$'))
                }
                DeclKind::Constructor => constructors,
                DeclKind::Method | DeclKind::AnnotationElement => {
                    methods
                        || (object && self.may_add_of_object(owner, name))
                        || self.may_add_accessor(owner, name, accessors)
                }
                DeclKind::Class
                | DeclKind::Interface
                | DeclKind::Enum
                | DeclKind::Record
                | DeclKind::Annotation => false,
            },
        }
    }

    /// Whether the text of `owner`'s file, which has a syntax error, may declare a `name` in it that the summary lacks: outside its members it
    /// has the word where a declaration has its name, or it declares one in no type, and `owner` has none of the `kind` so called. What a type of such a file surely lacks is what the file
    /// never names: a header that is broken, or a member that is cut, leaves its name behind as a use.
    ///
    /// Pinned by: `jfl-composition`'s
    /// `tests/definitions/broken.rs::should_not_look_above_when_a_broken_file_names_what_its_type_seems_to_lack`.
    fn may_have_lost(&self, owner: Hit, kind: DeclKind, name: &str) -> bool {
        let Some(f) = self.file(owner.file) else {
            return true;
        };
        if !f.summary.syntax_errors() {
            return false;
        }
        let member = Member::of(kind);
        let (mut declares, mut strays) = (false, false);
        for hit in self.declared_in(owner.file, name) {
            let Some(d) = f.summary.declaration(hit.decl) else {
                continue;
            };
            let own = d.parent == Some(owner.decl);
            let is_one = member.is_some_and(|member| member.accepts(d.kind));
            declares |= own && is_one;
            // `void m` without what is behind it reads as a field.
            strays |=
                own && !is_one && !d.kind.is_type() || d.parent.is_none() && !d.kind.is_type();
        }
        if declares || strays {
            return !declares;
        }
        // A name in a member that is there is a use, whoever has what it names.
        self.names_outside_members(owner.file, name)
    }

    /// Whether Lombok may have put one of the methods of every object into `owner`, or `canEqual`: it writes none that is there.
    fn may_add_of_object(&self, owner: Hit, name: &str) -> bool {
        let mut listed = METHODS_OF_OBJECT.iter();
        listed.any(|&(method, count)| method == name && !self.writes_one(owner, name, count))
    }

    /// Whether Lombok may have put an accessor named `name` into `owner`: for one of the fields that are written there, or for a
    /// logger's that is not static. It writes none beside a method of the name that takes as many arguments, in any version: before
    /// 0.11 it wrote none beside any of the name. **A method of a type above stops none.**
    ///
    /// Pinned by: `jfl-composition`'s
    /// `lombok_members::should_refuse_a_call_when_lombok_may_write_its_method_nearer_than_the_written_one` and
    /// `should_prove_a_written_accessor_when_it_takes_what_the_generated_one_would`.
    fn may_add_accessor(&self, owner: Hit, name: &str, by: Accessors) -> bool {
        let styled = by == Accessors::Styled || self.may_style_accessors();
        let custom = ["get", "is", "set", "has"];
        if by == Accessors::None || !(styled || custom.iter().any(|verb| name.starts_with(verb))) {
            return false;
        }
        if !self.may_have_accessor(owner, name, styled) {
            return false;
        }
        // By its field's name alone, the same name may read it and set it.
        let (reads, sets) = (
            styled || !name.starts_with("set"),
            styled || name.starts_with("set"),
        );
        (reads && !self.writes_one(owner, name, 0)) || (sets && !self.writes_one(owner, name, 1))
    }

    /// Whether `owner` itself writes a method `name` with `count` parameters.
    fn writes_one(&self, owner: Hit, name: &str, count: u32) -> bool {
        let written = self.declared(owner, name, Member::Method);
        written.iter().any(|&hit| {
            self.decl(hit)
                .is_some_and(|d| d.kind == DeclKind::Method && d.params.len == count)
        })
    }

    /// Whether `hit` is a field that Lombok makes `private` where a `lombok.config` asks for it, though its file
    /// may not name Lombok: one of a class or an enum, with no access written, and not static.
    ///
    /// Pinned by: `jfl-composition`'s
    /// `tests/definitions/lombok_config.rs::should_neither_prove_nor_pass_over_a_field_when_a_config_may_make_it_private`.
    fn may_become_private(&self, hit: Hit) -> bool {
        let kept = [
            Modifiers::PUBLIC,
            Modifiers::PROTECTED,
            Modifiers::PRIVATE,
            Modifiers::STATIC,
        ];
        self.decl(hit).is_some_and(|d| {
            d.kind == DeclKind::Field
                && !kept.iter().any(|&modifier| d.modifiers.contains(modifier))
                && !d.parent.is_some_and(|decl| {
                    let owner = self.decl(Hit { decl, ..hit });
                    owner.is_some_and(|o| {
                        matches!(o.kind, DeclKind::Interface | DeclKind::Annotation)
                    })
                })
        }) && self.may_make_private(hit.file)
    }

    /// Whether methods `a` and `b` are proved to take the same parameter types, so that one
    /// overrides the other: the types as written are equal, and each one is a primitive, or binds
    /// to the same view declaration from both files, or is the same type outside the index
    /// ([`Resolver::same_outside`]). Anything less leaves both as overloads (`java.util.Date` against
    /// `java.sql.Date`).
    ///
    /// Pinned by: `tests/queries.rs::should_match_javac_or_stay_possible_when_the_review_s_probes_are_asked`
    /// (`def.probe.textual-override`).
    pub(crate) fn same_parameters(&self, a: Hit, b: Hit, depth: usize) -> bool {
        let (pa, pb) = (self.params(a), self.params(b));
        if pa != pb {
            return false;
        }
        pa.iter()
            .all(|written| self.same_type(a, b, written, depth))
    }

    /// Whether the type `written`, a parameter's or a field's, is proved to be the same one at the members `a` and `b`.
    pub(crate) fn same_type(&self, a: Hit, b: Hit, written: &str, depth: usize) -> bool {
        let (Some(fa), Some(fb)) = (self.file(a.file), self.file(b.file)) else {
            return false;
        };
        let base = written.trim_end_matches("[]").trim_end_matches("...");
        let base = base.trim_end_matches("[]");
        if PRIMITIVES.contains(&base) {
            return true;
        }
        let (scope_a, scope_b) = (self.enclosing_of(a), self.enclosing_of(b));
        let ra = self.resolve_written(a.file, &scope_a, base, depth.saturating_add(1));
        let rb = self.resolve_written(b.file, &scope_b, base, depth.saturating_add(1));
        match (ra, rb) {
            (TypeBinding::Found(x), TypeBinding::Found(y)) => x == y,
            (TypeBinding::Outside, TypeBinding::Outside) => self.same_outside(fa, fb, base),
            _ => false,
        }
    }

    /// Whether `written`, bound outside the index in both files, is proved to be the same type there: its
    /// first segment is the same single-type import, or no such import and `java` or `javax`, or read the
    /// same way by both files, which are then of one package and have the same other imports.
    ///
    /// Two such files read it the same way only while neither meets a type that the tables do not hold: a `Date` of the
    /// package beats `import java.util.*` (JLS 6.4.1), and the tests that see one override nothing of `main`'s, which does
    /// not. So none may be in a file of another language or in a Java file without a summary ([`Resolver::unheld`]), but
    /// for two files of the package's one directory, which are compiled together by the premise of [`Resolver::beside`].
    ///
    /// Pinned by: `jfl-composition`'s `tests/definitions/lent.rs` and
    /// `tests/definitions/unread.rs::should_not_take_two_methods_for_one_when_a_type_of_the_package_may_shadow_their_parameter_s`.
    fn same_outside(&self, a: &FileEntry, b: &FileEntry, written: &str) -> bool {
        let first = written.split('.').next().unwrap_or(written);
        let imports = |f: &FileEntry, wanted: fn(&Import) -> bool, of_name: bool| {
            f.summary
                .imports()
                .iter()
                .filter(|i| wanted(i))
                .map(|i| (i.is_static, i.module, f.summary.str(i.name).to_owned()))
                .filter(|(_, _, name)| !of_name || last_segment(name) == first)
                .collect::<BTreeSet<_>>()
        };
        let single = |f| imports(f, |i| !i.on_demand && !i.module && !i.is_static, true);
        let (one, other) = (single(a), single(b));
        if !one.is_empty() || !other.is_empty() {
            return one == other;
        }
        // A single static import may name a method alone, and the type is then from elsewhere.
        let statics = |f| imports(f, |i| !i.on_demand && !i.module && i.is_static, true);
        let on_demand = |f| imports(f, |i| i.on_demand || i.module, false);
        if first != written && matches!(first, "java" | "javax") {
            return true;
        }
        let offered = on_demand(a);
        let package = a.summary.package();
        if package != b.summary.package() || statics(a) != statics(b) || offered != on_demand(b) {
            return false;
        }
        let together = a.path.directory() == b.path.directory()
            && package.is_some_and(|package| is_directory_of(a.path.directory(), package));
        together || !self.unheld([a, b], package.unwrap_or(""), &offered, first)
    }

    /// Whether a file of the view that the tables do not hold may declare the type that `name` means in one of `files`, of
    /// `package` and with these `offered` imports on demand (static, of a module, name): one of the package, or one of a
    /// package so imported, as in [`Resolver::may_be_another`]. A type of the package need not be public, so any Java
    /// file without a summary may declare it. javac refuses a name that two such imports have, so one of theirs is
    /// another type only where the two files are compiled with other libraries.
    fn unheld(
        &self,
        files: [&FileEntry; 2],
        package: &str,
        offered: &BTreeSet<(bool, bool, String)>,
        name: &str,
    ) -> bool {
        let others = self.others();
        let declared = |of: &str| {
            let seen = |f: &FileEntry| others.seen_to_declare(&f.path, of, name, || !self.step());
            files.into_iter().any(seen)
        };
        others.has_unread()
            || (others.total() > 0
                && (declared(package) || offered.iter().any(|(_, _, of)| declared(of))))
    }

    /// The declarations enclosing `hit`'s own, innermost first, `hit` included.
    pub(crate) fn enclosing_of(&self, hit: Hit) -> Vec<DeclId> {
        let mut chain = Vec::new();
        let mut next = Some(hit.decl);
        while let Some(id) = next {
            chain.push(id);
            next = self
                .decl(Hit {
                    file: hit.file,
                    decl: id,
                })
                .and_then(|d| d.parent);
            if chain.len() > MAX_DEPTH.saturating_mul(8) {
                break;
            }
        }
        chain
    }

    /// The declarations around the type `owner`, innermost first: what its own supertype clause sees.
    pub(crate) fn around(&self, owner: Hit) -> Vec<DeclId> {
        self.enclosing_of(owner)
            .into_iter()
            .filter(|&id| id != owner.decl)
            .collect()
    }

    /// A type name as written in a supertype clause or a qualifier (`Base`, `java.io.Closeable`,
    /// `Map.Entry`), resolved from `scope` of `file`. Where a type before the last may have a member type from outside
    /// the view, the rest is followed as a candidate, and what is given is a type of the last name or none.
    ///
    /// Pinned by: `jfl-composition`'s
    /// `tests/definitions/unread.rs::should_offer_only_the_type_asked_for_when_one_before_it_in_a_name_may_hold_others`.
    pub(crate) fn resolve_written(
        &self,
        file: u32,
        scope: &[DeclId],
        written: &str,
        depth: usize,
    ) -> TypeBinding {
        if depth > MAX_DEPTH {
            return TypeBinding::Unproved(Vec::new(), Unproved::Supertype);
        }
        let Some((first, rest)) = written.split_once('.') else {
            return self.resolve_type(file, scope, &Scope::default(), written, depth);
        };
        // The first segment through the scope first (JLS 6.5.2): a type in scope there makes the
        // rest its member types; only a first segment that is no type can be a package.
        match self.resolve_type(file, scope, &Scope::default(), first, depth) {
            TypeBinding::Found(mut at) => {
                let mut unsure = false;
                let mut segments = rest.split('.').peekable();
                while let Some(segment) = segments.next() {
                    let members = self.members_at(at, segment, Member::Type, depth);
                    unsure |= members.outside;
                    match members.hits.as_slice() {
                        [one] => at = *one,
                        _ => {
                            // Two before the last are ambiguous, which javac refuses: no test has them.
                            let last = segments.peek().is_none();
                            let hits = if last { members.hits } else { Vec::new() };
                            return TypeBinding::Unproved(hits, Unproved::Supertype);
                        }
                    }
                }
                if unsure {
                    return TypeBinding::Unproved(vec![at], Unproved::Supertype);
                }
                TypeBinding::Found(at)
            }
            TypeBinding::Unproved(_, why) => TypeBinding::Unproved(Vec::new(), why),
            TypeBinding::Outside => {
                let imported = self.file(file).is_some_and(|f| {
                    f.summary.imports().iter().any(|i| {
                        !i.is_static
                            && !i.on_demand
                            && !i.module
                            && f.summary.str(i.name).rsplit('.').next() == Some(first)
                    })
                });
                if imported {
                    // `Map.Entry` with `import java.util.Map`: a member of a type outside.
                    return TypeBinding::Outside;
                }
                // A package, or a type outside the index that an on-demand import or java.lang
                // offers: a view type of that qualified name is only a candidate.
                match self.types_qualified(written).as_slice() {
                    [] => TypeBinding::Outside,
                    many => TypeBinding::Unproved(many.to_vec(), Unproved::Import),
                }
            }
        }
    }

    /// The type a simple name binds to at a site of `file` inside `chain` (its enclosing
    /// declarations, innermost first), the scanner's `scope` around it, in Java's order: type
    /// variables and local classes, the enclosing types and their members, the file's types, its
    /// single-type imports, its package, its on-demand imports.
    pub(crate) fn resolve_type(
        &self,
        file: u32,
        chain: &[DeclId],
        scope: &Scope,
        name: &str,
        depth: usize,
    ) -> TypeBinding {
        let Some(f) = self.file(file) else {
            return TypeBinding::Unproved(Vec::new(), Unproved::Local);
        };
        if depth > MAX_DEPTH || !self.step() {
            return TypeBinding::Unproved(Vec::new(), Unproved::Supertype);
        }
        if scope.unknown || scope.local_types.iter().any(|t| t == name) {
            return TypeBinding::Unproved(Vec::new(), Unproved::Local);
        }
        if scope.anonymous {
            // An anonymous class around the site may inherit a member type of this name from a
            // supertype outside the index: whatever is found without it is only a candidate.
            let inner = Scope::default();
            let hits = match self.resolve_type(file, chain, &inner, name, depth) {
                TypeBinding::Found(h) => vec![h],
                TypeBinding::Unproved(h, _) => h,
                TypeBinding::Outside => Vec::new(),
            };
            return TypeBinding::Unproved(hits, Unproved::Supertype);
        }
        for (i, &id) in chain.iter().enumerate() {
            let hit = Hit { file, decl: id };
            let Some(d) = f.summary.declaration(id) else {
                continue;
            };
            let declared = f.summary.str(d.name);
            if scan::declares_type_parameter(f.summary.str(d.signature), declared, d.kind, name) {
                return TypeBinding::Unproved(Vec::new(), Unproved::Local);
            }
            if !d.kind.is_type() {
                continue;
            }
            let members = self.members_at(hit, name, Member::Type, depth);
            if members.own > 0 {
                // A declared member type hides every inherited one.
                return match members.hits.first() {
                    Some(own) if members.own == 1 => TypeBinding::Found(*own),
                    _ => TypeBinding::Unproved(members.hits, Unproved::Ambiguous),
                };
            }
            if members.outside {
                // A member type outside the index may shadow everything further out: what is
                // found further out is only a candidate.
                let rest = chain.get(i.saturating_add(1)..).unwrap_or(&[]);
                let mut all = members.hits;
                match self.resolve_type(file, rest, &Scope::default(), name, depth) {
                    TypeBinding::Found(h) => all.push(h),
                    TypeBinding::Unproved(h, _) => all.extend(h),
                    TypeBinding::Outside => {}
                }
                return TypeBinding::Unproved(all, Unproved::Supertype);
            }
            match members.hits.as_slice() {
                [] => {}
                [one] => return TypeBinding::Found(*one),
                many => return TypeBinding::Unproved(many.to_vec(), Unproved::Ambiguous),
            }
            if declared == name {
                return TypeBinding::Found(hit);
            }
        }
        // The file's own top-level types.
        if let Some(own) = self
            .types_named(name)
            .iter()
            .find(|h| h.file == file && self.decl(**h).is_some_and(|d| d.parent.is_none()))
        {
            return TypeBinding::Found(*own);
        }
        // Single-type imports, and a member type a single static import names.
        for import in f.summary.imports() {
            if import.on_demand || import.module {
                continue;
            }
            let imported = f.summary.str(import.name);
            if imported.rsplit('.').next() != Some(name) {
                continue;
            }
            if import.is_static {
                let Some((owner, _)) = imported.rsplit_once('.') else {
                    continue;
                };
                return match self.types_qualified(owner).as_slice() {
                    [one] if self.may_be_another(file, *one) => {
                        let members = self.members_at(*one, name, Member::Type, depth);
                        TypeBinding::Unproved(members.hits, Unproved::ScopeRules)
                    }
                    [one] => {
                        let members = self.members_at(*one, name, Member::Type, depth);
                        match (members.hits.as_slice(), members.outside) {
                            // The import may name a method or a field instead of a type that it
                            // cannot name.
                            ([hit], false) if self.importable(*hit, file) => {
                                TypeBinding::Found(*hit)
                            }
                            _ => TypeBinding::Unproved(members.hits, Unproved::Supertype),
                        }
                    }
                    [] => TypeBinding::Outside,
                    many => TypeBinding::Unproved(many.to_vec(), Unproved::Ambiguous),
                };
            }
            return match self.types_qualified(imported).as_slice() {
                [one] if self.may_be_another(file, *one) => {
                    TypeBinding::Unproved(vec![*one], Unproved::ScopeRules)
                }
                [one] => TypeBinding::Found(*one),
                [] => TypeBinding::Outside,
                many => TypeBinding::Unproved(many.to_vec(), Unproved::Ambiguous),
            };
        }
        // The package's top-level types.
        if let Some(beside) = self.beside(file, name) {
            return TypeBinding::Found(beside);
        }
        let package = f.summary.package();
        let same: Vec<Hit> = self
            .types_named(name)
            .iter()
            .copied()
            .filter(|&h| {
                self.file(h.file)
                    .is_some_and(|g| g.summary.package() == package)
                    && self.decl(h).is_some_and(|d| d.parent.is_none())
            })
            .collect();
        // Else never exact, where the build's model did not say so above: the package may hold types the snapshot
        // lacks (a pending file, a gap, generated sources) that would be the ones meant, and a
        // view type found may be in a source set the file cannot see (a test type from main).
        if !same.is_empty() {
            return TypeBinding::Unproved(same, Unproved::SamePackage);
        }
        // On-demand imports, `java.lang.*` among them, which only a view of the JDK's sources has: if
        // the code compiles, at most one offers the name.
        let mut offered = self.types_qualified(&format!("java.lang.{name}"));
        let mut modules = false;
        for import in f.summary.imports() {
            if import.module {
                modules = true;
                continue;
            }
            if !import.on_demand {
                continue;
            }
            let container = f.summary.str(import.name);
            offered.extend(self.types_qualified(&format!("{container}.{name}")));
        }
        offered.sort_unstable();
        offered.dedup();
        // Never exact either: a type of the file's own package beats an on-demand import, and
        // the package may hold one the snapshot lacks.
        match (offered.as_slice(), modules) {
            ([], false) => TypeBinding::Outside,
            (many, _) => TypeBinding::Unproved(many.to_vec(), Unproved::Import),
        }
    }

    /// The top-level type `name` of `file`'s package that is declared in the file's own directory, when nothing
    /// else of the view may be the type of that name (JLS 6.3, 7.3). It is what the name means where no type
    /// further in and no single import has it: neither an import on demand nor `java.lang` shadows it (6.4.1).
    ///
    /// That the files of one directory are compiled together is a premise ([`crate::denoted`]). It is
    /// taken only where the layout bears it out:
    /// - the directory is the package's (`a/b` of `a.b`), so neither file is one that a build moves or a tool
    ///   reads alone; a file of no package says nothing by its place, and may be a class of its own (JEP 512);
    /// - no other type of the view has the qualified name: with two, a build may leave this one out;
    /// - no file of another language in the directory may declare it
    ///   ([`jfl_application::source_tree::OtherSources::may_declare_beside`]).
    ///
    /// A Java file without a summary refuses nothing here: in the directory it cannot declare the name again, or
    /// what is compiled together would not compile, and one elsewhere is not compiled in this one's place, by the premise. Pinned by:
    /// `tests/definitions/layout.rs::should_prove_the_type_beside_when_another_of_its_name_cannot_be_read`.
    ///
    /// Pinned by: `jfl-composition`'s `tests/definitions/proofs.rs` (each, and the project's lines against javac).
    pub(crate) fn beside(&self, file: u32, name: &str) -> Option<Hit> {
        let f = self.file(file)?;
        let package = f.summary.package()?;
        let directory = f.path.directory();
        let near = |hit: &Hit| {
            self.file(hit.file)
                .is_some_and(|g| g.path.directory() == directory)
                && self.decl(*hit).is_some_and(|d| d.parent.is_none())
        };
        // Most names have none, and no text is made for them.
        if !self.types_named(name).iter().any(near) || !is_directory_of(directory, package) {
            return None;
        }
        let &[hit] = self
            .types_qualified(&format!("{package}.{name}"))
            .as_slice()
        else {
            return None;
        };
        let others = self.others();
        (near(&hit) && !others.may_declare_beside(&f.path, name, || !self.step())).then_some(hit)
    }

    /// The top-level type `name` of `file`'s package in the main sources of its module, for a file in the
    /// module's tests: `X/src/main/java` and `X/src/test/java`, by those names alone, are taken to be compiled
    /// one against the other. That is a build's convention and no rule of the language, so what is found so is likely
    /// ([`Premise::StandardLayout`](jfl_domain::Premise)) until the build's model confirms it, and only a name's own
    /// binding asks for it (`prove`): no hierarchy is closed by it.
    ///
    /// Taken only where:
    /// - both directories are the package's, right below the two roots of one `X`;
    /// - no other type of the view has the qualified name, wherever it is: a copy for another release of
    ///   Java, in the test fixtures or in a sample project may be the one compiled against;
    /// - no file of another language is seen to declare a type of the name anywhere, and each below `X/src`, Java or
    ///   not, has been read: the test's own type of the name may be in one that has not, and would be meant ([`jfl_application::source_tree::OtherSources::may_declare_in`]).
    ///
    /// Where a current model of the build says that the two source sets are so compiled, it is a proof that rests on the model, and
    /// where it says that they are not, nothing is found so ([`jfl_application::project_model::layout`]). The proof asks for one
    /// thing more: that the name means nothing else where the test is not given main after all, no class of a library's of the same
    /// full name ([`jfl_application::queries::snapshot::Snapshot::library_may_have`]) and none that is imported ([`Self::may_import`]).
    ///
    /// Pinned by: `jfl-composition`'s `tests/definitions/layout.rs` and `tests/definitions/source_sets.rs`.
    pub(crate) fn laid_out(&self, file: u32, name: &str) -> Option<Proof> {
        let f = self.file(file)?;
        let package = f.summary.package()?;
        let module = module_of(f.path.directory(), TEST_SOURCES, package)?;
        let main = |hit: &Hit| {
            self.file(hit.file).is_some_and(|g| {
                module_of(g.path.directory(), MAIN_SOURCES, package) == Some(module)
            }) && self.decl(*hit).is_some_and(|d| d.parent.is_none())
        };
        // Most names have none, and no text is made for them.
        if !self.types_named(name).iter().any(main) {
            return None;
        }
        let &[hit] = self
            .types_qualified(&format!("{package}.{name}"))
            .as_slice()
        else {
            return None;
        };
        let within = format!("{module}src/");
        let others = self.others();
        if !main(&hit) || others.may_declare_in(&within, name, || !self.step()) {
            return None;
        }
        let premise = Premise::StandardLayout;
        let evidence = match self.compiled_against(file, hit.file, name, &within, || !self.step()) {
            Borne::Yes(jdk)
                if !self.library_may_have(package, name) && !self.may_import(file, name, jdk) =>
            {
                Evidence::Model(premise)
            }
            Borne::No => return None,
            Borne::Yes(_) | Borne::Unknown => Evidence::Build(premise),
        };
        Some(Proof { hit, evidence })
    }

    /// Whether an import on demand of `file`, or `java.lang`, which every file imports so, may offer a type `name` to a file that is
    /// compiled with a JDK of the release `jdk`. The package's own type shadows it (JLS 6.4.1): so this matters only to a file that
    /// is not given the package's type after all, and then the name still means something, and the wrong answer is not seen.
    ///
    /// What cannot be known counts: a module's packages, a package of the JDK that has no line in the table, one that the view has no
    /// file of, a JAR that is not read, a file of another language or without a whole summary, and a JDK that is newer than the table.
    ///
    /// Pinned by: `jfl-composition`'s
    /// `tests/definitions/source_sets.rs::should_leave_a_test_s_name_likely_when_an_import_on_demand_may_offer_it`.
    fn may_import(&self, file: u32, name: &str, jdk: u32) -> bool {
        let names = JdkNames::shipped();
        let (first, last) = names.releases();
        let Some(f) = self.file(file) else {
            return true;
        };
        if !(u32::from(first)..=u32::from(last)).contains(&jdk)
            || names.declares("java/lang", name) != Some(false)
        {
            return true;
        }
        f.summary.imports().iter().any(|import| {
            if import.module {
                return true;
            }
            if !import.on_demand {
                return false;
            }
            let of = f.summary.str(import.name);
            // The member types of a type, which a static import offers too (7.5.4).
            match self.types_qualified(of).as_slice() {
                [] if import.is_static => true,
                [] => {
                    let package = of.replace('.', "/");
                    let of_library = match names.declares(&package, name) {
                        Some(true) => true,
                        Some(false) => self.library_may_have(of, name),
                        None => {
                            JdkNames::may_be_of_the_jdk(&package)
                                || self.any_library_may_have(of, name)
                        }
                    };
                    of_library
                        || !self.types_qualified(&format!("{of}.{name}")).is_empty()
                        || self.others().may_declare_in("", name, || !self.step())
                }
                [one] => {
                    let members = self.members(*one, name, Member::Type);
                    members.outside || !members.hits.is_empty()
                }
                _ => true,
            }
        })
    }

    /// The type that an import of `file` names by `written`: the one of the view by the qualified name (JLS 7.5.1),
    /// when no file outside the tables may declare it too ([`Resolver::may_be_another`]). Two may be of source sets
    /// that never meet.
    pub(crate) fn imported(&self, file: u32, written: &str) -> Option<Hit> {
        let &[one] = self.types_qualified(written).as_slice() else {
            return None;
        };
        (!self.may_be_another(file, one)).then_some(one)
    }

    /// Whether the type that `file` names by its qualified name, in an import or in full, may be another than `hit`, the one
    /// of the view. **Every lookup by a qualified name asks here** before it proves anything.
    ///
    /// It may where the two files are of two builds ([`Lookup::may_be_of_another_build`]), where a library's class is meant for
    /// all that is known here ([`Lookup::may_be_a_library_s`]), and where a file of the view that
    /// the tables do not hold may declare the type too, a second one, which a build may compile `file` against:
    ///
    /// - **A Java file without a whole summary**, unreadable, still to be read or with a syntax error, by its name alone. What a file of another
    ///   package imports is a public top-level type or inside one, and javac refuses a public type `T` in a file of
    ///   any name but `T.java`, though JLS 7.6 leaves that to the compiler. So only a file of that name counts, in
    ///   whatever directory, and a view that is still being read keeps its other proofs. From the package itself an
    ///   import may name a type that is not public, in a file of any name: there each such file counts.
    /// - **A file of another language** that `file` can see and that is seen to declare the type.
    ///
    /// What is left as a premise: a compiler that takes a public type from a file of any name (a tool's own file
    /// objects), a package with the qualified name of a type, a file of another language that is unread, whose
    /// name says nothing of its types, and a file of the projects that `buildSrc` compiles too (`srcDir("../shared")`),
    /// where a type may be the one that `buildSrc` declares.
    ///
    /// Pinned by: `jfl-composition`'s `tests/definitions/unread.rs`, `tests/definitions/builds.rs` and
    /// `tests/definitions/copies.rs`.
    pub(crate) fn may_be_another(&self, file: u32, hit: Hit) -> bool {
        if self.may_be_of_another_build(file, hit.file) {
            return true;
        }
        let mut top = self.decl(hit);
        while let Some(decl) = top.and_then(|d| d.parent) {
            if !self.step() {
                return true;
            }
            top = self.decl(Hit { decl, ..hit });
        }
        let Some(((f, top), by)) = self.file(hit.file).zip(top).zip(self.file(file)) else {
            return true;
        };
        let name = f.summary.str(top.name);
        if self.may_be_a_library_s(file, hit.file, name) {
            return true;
        }
        let others = self.others();
        if !others.has_unread() && others.total() == 0 {
            return false;
        }
        if others.has_unread() && self.package(hit.file) == self.package(file) {
            return true;
        }
        others.has_unread_named(&format!("{name}.java"), &f.path)
            || others.seen_to_declare(&by.path, self.package(hit.file), name, || !self.step())
    }

    /// Whether a static import in `file` that names the member at `hit` imports it: a static one that is
    /// accessible in the file's package (JLS 7.5.3). An import that names a type it cannot import
    /// names a method or a field alone, and the type of its name is then from elsewhere.
    ///
    /// Pinned by: `jfl-composition`'s `tests/definitions/lent.rs` (each modifier of a type) and
    /// `tests/definitions/proofs.rs` (a method's and a field's).
    pub(crate) fn importable(&self, hit: Hit, file: u32) -> bool {
        let Some(d) = self.decl(hit) else {
            return false;
        };
        let of_interface = d
            .parent
            .and_then(|decl| self.decl(Hit { decl, ..hit }))
            .is_some_and(|p| matches!(p.kind, DeclKind::Interface | DeclKind::Annotation));
        // What is static unwritten: a constant, a type that is not a class (JLS 8.9.1, 8.5.1, 9.3, 9.5).
        let implied = match d.kind {
            DeclKind::Class | DeclKind::Field => of_interface,
            DeclKind::EnumConstant => true,
            kind => kind.is_type(),
        };
        let public = of_interface
            || d.kind == DeclKind::EnumConstant
            || d.modifiers.contains(Modifiers::PUBLIC);
        (implied || d.modifiers.contains(Modifiers::STATIC))
            && !d.modifiers.contains(Modifiers::PRIVATE)
            && (public || self.package(hit.file) == self.package(file))
    }

    /// Whether a generator may make the member at `hit` static, which its modifiers then do not say: Lombok's
    /// `@UtilityClass` does so with each of its class's. Asked of the whole file: what is kept for it is only a candidate.
    ///
    /// Pinned by: `jfl-composition`'s
    /// `tests/definitions/imported.rs::should_name_what_the_import_takes_when_some_of_the_name_are_no_static_ones`.
    fn made_static(&self, hit: Hit) -> bool {
        self.file(hit.file).is_some_and(|f| {
            f.summary
                .references()
                .iter()
                .any(|r| r.shape == RefShape::Annotation && f.summary.str(r.name) == "UtilityClass")
        })
    }

    /// Every member of the view named `name` that `member` accepts and, for a call's `arity`,
    /// that is applicable; at most `cap`, and whether more matched.
    pub(crate) fn every_member(
        &self,
        name: &str,
        member: Member,
        arity: Option<u8>,
        cap: usize,
    ) -> (Vec<Hit>, bool) {
        let mut hits = Vec::new();
        for &hit in &*self.declarations_named(name) {
            let Some(d) = self.decl(hit) else {
                continue;
            };
            if d.parent.is_none() || !member.accepts(d.kind) {
                continue;
            }
            if arity.is_some_and(|a| !self.applicable(hit, a)) {
                continue;
            }
            if hits.len() == cap {
                return (hits, true);
            }
            hits.push(hit);
        }
        (hits, false)
    }

    /// Whether a call passing `arity` arguments may call `hit`: as many parameters, or at least
    /// all but the last of a variable-arity method's.
    pub(crate) fn applicable(&self, hit: Hit, arity: u8) -> bool {
        let Some(d) = self.decl(hit) else {
            return false;
        };
        let params = if d.kind == DeclKind::RecordComponent {
            0
        } else {
            d.params.len
        };
        let arity = u32::from(arity);
        if d.modifiers.contains(Modifiers::VARARGS) {
            arity >= params.saturating_sub(1)
        } else {
            arity == params
        }
    }

    /// The overloads among `members` for a site passing `arity` arguments (`None`: a method
    /// reference, any arity): one applicable in a closed hierarchy is exact.
    fn overloads(&self, members: Members, arity: Option<u8>) -> Outcome {
        let applicable: Vec<Hit> = members
            .hits
            .iter()
            .copied()
            .filter(|&h| arity.is_none_or(|a| self.applicable(h, a)))
            .collect();
        match (applicable.as_slice(), members.outside) {
            ([one], false) => Outcome::Exact(*one),
            _ if members.hits.is_empty() => Outcome::Unknown,
            _ => Outcome::Overloads {
                all: members.hits,
                applicable,
                outside: members.outside,
            },
        }
    }

    /// The constructors of `owner` for a site passing `arity` arguments; a type that declares
    /// none is its own (implicit) constructor. Constructors are not inherited, so no supertype
    /// can add one.
    fn constructors(&self, owner: Hit, arity: Option<u8>) -> Outcome {
        let Some(f) = self.file(owner.file) else {
            return Outcome::Unknown;
        };
        let all: Vec<Hit> = self
            .children(owner)
            .filter(|h| {
                f.summary
                    .declaration(h.decl)
                    .is_some_and(|d| d.kind == DeclKind::Constructor)
            })
            .collect();
        let generated = self.may_add(owner, DeclKind::Constructor, "");
        if all.is_empty() {
            return if generated {
                Outcome::Unproved(vec![owner], Unproved::Supertype)
            } else {
                Outcome::Exact(owner)
            };
        }
        self.overloads(
            Members {
                hits: all,
                own: 0,
                outside: generated,
                broken: self.may_lack(owner.file),
                ..Members::default()
            },
            arity,
        )
    }

    /// What an instance creation of `binding` calls. Of a type that is only a candidate, its one
    /// constructor for `arity`, or the type itself where the arguments' count leaves more than one: the
    /// overloads of a type that may not be the one meant say less than the type does.
    ///
    /// **A constructor that no file writes** may be the one called: a record's own, or one that Lombok adds. It has no
    /// place but its type's, so the type is offered beside the written ones that the count leaves, and by itself where
    /// they are too many for a likely definition. `prove` does not ask here.
    ///
    /// Pinned by: `jfl-composition`'s
    /// `tests/definitions/lombok_members.rs::should_offer_the_class_beside_its_constructor_when_another_may_have_been_added`,
    /// `tests/queries.rs::should_offer_only_the_constructors_the_arity_leaves_when_a_bound_type_is_created`, and of a
    /// candidate `jfl-cli`'s `tests/lsp_transcripts.rs` (`definition-likely`).
    fn created(&self, binding: TypeBinding, arity: Option<u8>) -> Outcome {
        match binding {
            TypeBinding::Found(owner) => match self.beside_added(owner, arity) {
                Some(hits) => Outcome::Unproved(hits, Unproved::Overloads),
                None => self.constructors(owner, arity),
            },
            TypeBinding::Unproved(types, why) => Outcome::Unproved(
                types
                    .into_iter()
                    .flat_map(|owner| {
                        self.beside_added(owner, arity).unwrap_or_else(|| {
                            vec![match self.constructors(owner, arity) {
                                Outcome::Exact(constructor) => constructor,
                                _ => owner,
                            }]
                        })
                    })
                    .collect(),
                why,
            ),
            TypeBinding::Outside => Outcome::Outside,
        }
    }

    /// The type `owner` and its written constructors for `arity`, where a creation may call one that no file writes;
    /// `None` where it calls none, or where nothing is written beside it ([`Resolver::created`]).
    fn beside_added(&self, owner: Hit, arity: Option<u8>) -> Option<Vec<Hit>> {
        let written = match self.constructors(owner, arity) {
            Outcome::Exact(one) if one != owner => vec![one],
            Outcome::Overloads { applicable, .. } => applicable,
            _ => return None,
        };
        if !self.may_add(owner, DeclKind::Constructor, "") && !self.adds_canonical(owner, arity) {
            return None;
        }
        let mut hits = vec![owner];
        if written.len() < MAX_LIKELY {
            hits.extend(written);
        }
        Some(hits)
    }

    /// Whether `owner` is a record with a canonical constructor for `arity` that it does not write. A written one has
    /// the text of the components as its parameters, or is compact and has none; one that writes them otherwise (an
    /// annotation left out) is not seen here, and the type is then offered beside it.
    fn adds_canonical(&self, owner: Hit, arity: Option<u8>) -> bool {
        let Some(summary) = self.file(owner.file).map(|f| &f.summary) else {
            return false;
        };
        if self.decl(owner).is_none_or(|d| d.kind != DeclKind::Record) {
            return false;
        }
        let of = |kind: DeclKind| {
            let children = self.children(owner).filter_map(|h| self.decl(h));
            children.filter(move |d| d.kind == kind)
        };
        let components: Vec<&str> = of(DeclKind::RecordComponent)
            .map(|d| summary.str(d.signature))
            .collect();
        let varargs = components.last().is_some_and(|last| last.contains("..."));
        let takes = arity.is_none_or(|arity| {
            let arity = usize::from(arity);
            arity == components.len() || varargs && arity.saturating_add(1) >= components.len()
        });
        let parameters = format!("({})", components.join(", "));
        takes
            && !of(DeclKind::Constructor).any(|d| {
                let written = summary.str(d.signature);
                written.ends_with(&parameters) || written.ends_with(summary.str(d.name))
            })
    }

    /// The place of `site` in `file`, whose tables are `f`, and what the scanner finds around it.
    fn at<'t>(&self, f: &FileEntry, file: u32, text: &'t str, site: &ReferenceSite) -> At<'t> {
        let start = usize::try_from(site.range.start().get()).unwrap_or(usize::MAX);
        let chain = self.enclosing(file, site.range.start().get());
        // The scanner reads the innermost member around the site (or its type, when no member
        // is around it).
        let region = chain
            .iter()
            .find(|&&id| f.summary.declaration(id).is_some_and(|d| !d.kind.is_type()))
            .or_else(|| chain.first())
            .and_then(|&id| f.summary.declaration(id))
            .map_or((0, text.len()), |d| {
                (
                    usize::try_from(d.range.start().get()).unwrap_or(0),
                    usize::try_from(d.range.end().get()).unwrap_or(usize::MAX),
                )
            });
        let mut scope = scan::scope(text, region.0, start);
        if chain.iter().any(|&id| {
            f.summary
                .declaration(id)
                .is_some_and(|d| d.kind == DeclKind::EnumConstant)
        }) {
            // An enum constant's body is an anonymous class (JLS 8.9.1): its members, which the
            // summary does not hold, come before every enclosing type's.
            scope.anonymous = true;
        }
        At {
            file,
            scope,
            chain,
            text,
            region,
        }
    }

    /// The type whose member the name at `span` is, where syntax gives it: `this`, `Outer.this` or a type's name before
    /// the dot.
    fn receiver(&self, at: &At<'_>, span: (usize, usize)) -> Option<Hit> {
        let f = self.file(at.file)?;
        match scan::before(at.text, span.0) {
            Before::This if !at.scope.open() => at
                .chain
                .iter()
                .find(|&&id| f.summary.declaration(id).is_some_and(|d| d.kind.is_type()))
                .map(|&decl| Hit {
                    file: at.file,
                    decl,
                }),
            Before::QualifiedThis { start, end } => {
                // `Outer.this`: the enclosing type the qualifier names (JLS 15.8.4).
                let qualifier = at.text.get(start..end).unwrap_or("");
                if at.scope.local_types.iter().any(|t| t == qualifier) {
                    None
                } else {
                    at.chain
                        .iter()
                        .find(|&&id| {
                            f.summary.declaration(id).is_some_and(|d| {
                                d.kind.is_type() && f.summary.str(d.name) == qualifier
                            })
                        })
                        .map(|&decl| Hit {
                            file: at.file,
                            decl,
                        })
                }
            }
            Before::Ident { start, end } => self.type_receiver(at, (start, end)),
            _ => None,
        }
    }

    /// What the name at `site` of `file` binds to; `text` is the file's text. At most `cap`
    /// candidates of an unknown receiver are listed.
    pub(crate) fn resolve_site(
        &self,
        file: u32,
        text: &str,
        site: &ReferenceSite,
        cap: usize,
    ) -> Outcome {
        let Some(f) = self.file(file) else {
            return Outcome::Unknown;
        };
        let name = f.summary.str(site.name);
        let span = (
            usize::try_from(site.range.start().get()).unwrap_or(usize::MAX),
            usize::try_from(site.range.end().get()).unwrap_or(usize::MAX),
        );
        if let Some(import) = f.summary.imports().iter().find(|i| {
            i.range.start().get() <= site.range.start().get()
                && site.range.end().get() <= i.range.end().get()
        }) {
            return self.resolve_import(file, import, text, span);
        }
        let at = self.at(f, file, text, site);
        let arity = site.shape.has_arity().then_some(site.arity.0);
        match site.shape {
            RefShape::TypeUse | RefShape::Annotation => {
                binding_outcome(self.type_at(&at, span, name))
            }
            RefShape::New => self.created(self.type_at(&at, span, name), arity),
            RefShape::MethodRef if scan::followed_by_method_ref(text, span.1) => {
                // `Type::new`: the site is the type; its constructors, any arity.
                self.created(self.type_at(&at, span, name), None)
            }
            RefShape::Call => self.unqualified(&at, name, Member::Method, arity, cap),
            RefShape::Name => {
                if scan::is_element_key(text, span.0, span.1) || scan::is_case_label(text, span.0) {
                    // An annotation's element, or a constant of a switch selector's type: no
                    // field in scope, and syntax does not give the type.
                    return Outcome::Unknown;
                }
                let outcome = self.unqualified(&at, name, Member::Field, None, cap);
                if at.binds_locally(name) {
                    // A pattern variable (or another local the extractor kept) may be the one
                    // meant: what a field lookup finds is only a candidate.
                    return Outcome::Unproved(outcome_hits(outcome), Unproved::Local);
                }
                match outcome {
                    // No field of that name anywhere it could be: a type (or a package).
                    Outcome::Outside => binding_outcome(self.type_at(&at, span, name)),
                    other => other,
                }
            }
            RefShape::QualifiedCall | RefShape::QualifiedName | RefShape::MethodRef => {
                let member = if site.shape == RefShape::QualifiedName {
                    Member::Field
                } else {
                    Member::Method
                };
                let owner = self.receiver(&at, span);
                let Some(owner) = owner else {
                    // With no lookup left the receiver was not looked for: nothing is known of it.
                    if self.left() == 0 {
                        return Outcome::Unknown;
                    }
                    let (hits, capped) = self.every_member(name, member, arity, cap);
                    return Outcome::Receiver {
                        hits,
                        capped,
                        method_ref: site.shape == RefShape::MethodRef,
                    };
                };
                let members = self.members(owner, name, member);
                match member {
                    Member::Method => self.overloads(members, arity),
                    _ => field_outcome(members),
                }
            }
        }
    }

    /// A type name at `span`: simple, or qualified as written (`com.acme.Money`, `Map.Entry`).
    fn type_at(&self, at: &At<'_>, span: (usize, usize), name: &str) -> TypeBinding {
        if scan::before(at.text, span.0) == Before::Nothing {
            return self.resolve_type(at.file, &at.chain, &at.scope, name, 0);
        }
        match scan::dotted_ending_at(at.text, span.0, span.1) {
            Some(written) if written.contains('.') && !at.scope.open() => {
                self.resolve_written(at.file, &at.chain, &written, 0)
            }
            _ => TypeBinding::Unproved(Vec::new(), Unproved::Local),
        }
    }

    /// The type a receiver identifier at `span` names, when it can only be a type: the extractor
    /// kept it as a bare name (so it is no local or parameter), no field of that name can be in
    /// scope (Java takes a variable before a type), and the name binds to one type.
    fn type_receiver(&self, at: &At<'_>, span: (usize, usize)) -> Option<Hit> {
        let f = self.file(at.file)?;
        let start = u32::try_from(span.0).ok()?;
        let end = u32::try_from(span.1).ok()?;
        let site = f.summary.references().iter().find(|r| {
            r.range.start().get() == start
                && r.range.end().get() == end
                && r.shape == RefShape::Name
        })?;
        let name = f.summary.str(site.name);
        if at.binds_locally(name)
            || self.unqualified(at, name, Member::Field, None, 0) != Outcome::Outside
        {
            return None;
        }
        match self.resolve_type(at.file, &at.chain, &at.scope, name, 0) {
            TypeBinding::Found(hit) => Some(hit),
            _ => None,
        }
    }

    /// An unqualified method or field name: the innermost enclosing type with a member of that
    /// name is the owner, unless a type further in may hold one outside the index (or the site
    /// is in an anonymous class); then single static imports; then static on-demand imports.
    fn unqualified(
        &self,
        at: &At<'_>,
        name: &str,
        member: Member,
        arity: Option<u8>,
        cap: usize,
    ) -> Outcome {
        let Some(f) = self.file(at.file) else {
            return Outcome::Unknown;
        };
        let decide = |members: Members| match member {
            Member::Method => self.overloads(members, arity),
            _ => field_outcome(members),
        };
        let mut unsure = at.scope.open();
        let mut candidates = Vec::new();
        for &id in &at.chain {
            if !f.summary.declaration(id).is_some_and(|d| d.kind.is_type()) {
                continue;
            }
            let members = self.members(
                Hit {
                    file: at.file,
                    decl: id,
                },
                name,
                member,
            );
            if !members.hits.is_empty() && !unsure {
                return decide(members);
            }
            unsure |= members.outside;
            candidates.extend(members.hits);
        }
        for import in f.summary.imports() {
            if !import.is_static || import.on_demand {
                continue;
            }
            let imported = f.summary.str(import.name);
            let Some((owner, last)) = imported.rsplit_once('.') else {
                continue;
            };
            if last != name {
                continue;
            }
            let [one] = self.types_qualified(owner)[..] else {
                unsure = true;
                continue;
            };
            let members = self.members(one, name, member);
            if !members.hits.is_empty() && !unsure {
                return decide(members);
            }
            unsure |= members.outside;
            candidates.extend(members.hits);
        }
        // An import on demand proves nothing here, but a type that is read has no other member of the name.
        let mut unread = unsure;
        for import in f.summary.imports() {
            if import.is_static && import.on_demand {
                unsure = true;
                let owners = self.types_qualified(f.summary.str(import.name));
                unread |= owners.is_empty();
                for owner in owners {
                    let members = self.members(owner, name, member);
                    unread |= members.outside;
                    candidates.extend(members.hits);
                }
            }
        }
        candidates.sort_unstable();
        candidates.dedup();
        candidates.truncate(cap.max(1));
        match (candidates.is_empty(), unsure) {
            (true, false) => Outcome::Outside,
            (true, true) => Outcome::Unknown,
            (false, _) if unread => Outcome::Unproved(candidates, Unproved::Supertype),
            (false, _) => Outcome::Unproved(candidates, Unproved::ScopeRules),
        }
    }

    /// A name inside an import: the type or member the import names up to that segment.
    fn resolve_import(
        &self,
        file: u32,
        import: &Import,
        text: &str,
        span: (usize, usize),
    ) -> Outcome {
        let imported = self.file(file).map_or("", |f| f.summary.str(import.name));
        let is_static = import.is_static;
        let Some(written) = scan::dotted_ending_at(text, span.0, span.1) else {
            return Outcome::Unknown;
        };
        let types = self.types_qualified(&written);
        match types.as_slice() {
            [one] => return Outcome::Exact(*one),
            [] => {}
            many => return Outcome::Unproved(many.to_vec(), Unproved::Ambiguous),
        }
        if is_static
            && written == imported
            && let Some((owner, name)) = written.rsplit_once('.')
            && let [one] = self.types_qualified(owner).as_slice()
        {
            let methods = self.members(*one, name, Member::Method);
            let fields = self.members(*one, name, Member::Field);
            let mut all = methods.hits.clone();
            all.extend(fields.hits.iter().copied());
            return match (all.as_slice(), methods.outside || fields.outside) {
                ([hit], false) => Outcome::Exact(*hit),
                ([], false) => Outcome::Outside,
                ([], true) => Outcome::Unknown,
                _ => Outcome::Overloads {
                    applicable: all
                        .iter()
                        .copied()
                        .filter(|&hit| self.importable(hit, file) || self.made_static(hit))
                        .collect(),
                    all,
                    outside: methods.outside || fields.outside,
                },
            };
        }
        if !is_static && written == imported {
            // The whole name of a type import no view type declares.
            return Outcome::Outside;
        }
        // A package: no declaration names it.
        Outcome::Unknown
    }
}

/// A site's file, the declarations around it (innermost first), what the scanner found around
/// it, and the file's text.
#[derive(Debug)]
struct At<'t> {
    file: u32,
    chain: Vec<DeclId>,
    scope: Scope,
    text: &'t str,
    /// The innermost member around the site (its bytes), or its type when no member is.
    region: (usize, usize),
}

impl At<'_> {
    /// Whether `name` may be a local declared in the site's member (`scan::may_bind_locally`).
    fn binds_locally(&self, name: &str) -> bool {
        scan::may_bind_locally(self.text, self.region.0, self.region.1, name)
    }
}

/// The declarations an outcome names, whatever it says of them.
pub(crate) fn outcome_hits(outcome: Outcome) -> Vec<Hit> {
    match outcome {
        Outcome::Exact(hit) => vec![hit],
        Outcome::Overloads { all, .. } => all,
        Outcome::Unproved(hits, _) | Outcome::Receiver { hits, .. } => hits,
        Outcome::Outside | Outcome::Unknown => Vec::new(),
    }
}

/// A field (or member type) lookup's outcome: the first declared hides the rest.
fn field_outcome(members: Members) -> Outcome {
    match (members.hits.as_slice(), members.own, members.outside) {
        ([one, ..], 1, _) | ([one], _, false) => Outcome::Exact(*one),
        ([], _, false) => Outcome::Outside,
        ([], _, true) => Outcome::Unknown,
        _ => Outcome::Unproved(members.hits, Unproved::Supertype),
    }
}

fn binding_outcome(binding: TypeBinding) -> Outcome {
    match binding {
        TypeBinding::Found(hit) => Outcome::Exact(hit),
        TypeBinding::Unproved(hits, why) => Outcome::Unproved(hits, why),
        TypeBinding::Outside => Outcome::Outside,
    }
}

/// Where a module's main and test sources are, below its own directory.
const MAIN_SOURCES: &str = "src/main/java";
const TEST_SOURCES: &str = "src/test/java";

/// The directory `X/` (empty at the root) of the module whose `sources` hold `package` in `directory`: exactly
/// `X/<sources>/a/b` for `a.b`.
///
/// Pinned by: `resolve::tests::should_know_a_module_only_by_the_whole_layout_when_a_directory_is_read`.
fn module_of<'p>(directory: &'p str, sources: &str, package: &str) -> Option<&'p str> {
    let mut rest = directory;
    for segment in package.rsplit('.') {
        rest = rest.strip_suffix(segment)?.strip_suffix('/')?;
    }
    let module = rest.strip_suffix(sources)?;
    (module.is_empty() || module.ends_with('/')).then_some(module)
}

/// Whether the files of `package` are to be in `directory`: its last components are the package's segments.
///
/// Pinned by: `resolve::tests::should_take_a_directory_for_a_package_s_only_when_it_ends_in_all_its_segments`.
fn is_directory_of(directory: &str, package: &str) -> bool {
    let mut components = directory.rsplit('/');
    package
        .rsplit('.')
        .all(|segment| components.next() == Some(segment))
}

/// Whether a type of `kind` with no supertype clause has members named `name` outside the index:
/// `Object`'s methods, `Enum`'s, a record's `Record` methods, an annotation's `annotationType`.
pub(crate) fn implicit(kind: DeclKind, name: &str, member: Member) -> bool {
    match member {
        Member::Method => {
            OBJECT_METHODS.contains(&name)
                || (kind == DeclKind::Enum && ENUM_METHODS.contains(&name))
                || (kind == DeclKind::Annotation && name == "annotationType")
        }
        Member::Type => kind == DeclKind::Enum && ENUM_TYPES.contains(&name),
        Member::Field => false,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::prove::Wanted;
    use super::*;
    use crate::processors::facts;
    use jfl_application::lombok_config::{LombokConfig, Settings};
    use jfl_application::queries::Deadline;
    use jfl_application::queries::snapshot::{STEP_BUDGET, Snapshot};
    use jfl_domain::{
        Arity, ByteOffset, ByteRange, DeclarationInput, Digest, Language, RelPath, StrId,
        SummaryBuilder, SyntaxInputs, SyntaxKey,
    };
    use std::sync::Arc;
    use std::sync::atomic::Ordering;

    struct Zero;

    impl jfl_domain::KeyHasher for Zero {
        fn update(&mut self, _: &[u8]) {}

        fn finish(self) -> Digest {
            Digest::from_bytes([0; 32])
        }
    }

    pub(crate) fn range(start: u32, end: u32) -> ByteRange {
        ByteRange::new(ByteOffset::new(start), ByteOffset::new(end)).unwrap()
    }

    #[test]
    fn should_know_a_module_only_by_the_whole_layout_when_a_directory_is_read() {
        // given
        let directories = [
            ("src/test/java/a/b", Some("")),
            ("m/n/src/test/java/a/b", Some("m/n/")),
            (
                "m/src/test/java/src/test/java/a/b",
                Some("m/src/test/java/"),
            ),
            ("msrc/test/java/a/b", None),
            ("m/src/test/java/xa/b", None),
            ("m/src/test/java/c/a/b", None),
            ("m/src/test/java/a", None),
            ("m/src/test/java21/a/b", None),
            ("m/src/testFixtures/java/a/b", None),
            ("a/b", None),
        ];
        for (directory, want) in directories {
            // when
            let module = module_of(directory, TEST_SOURCES, "a.b");
            // then
            assert_eq!(module, want, "{directory}");
        }
    }

    #[test]
    fn should_take_a_directory_for_a_package_s_only_when_it_ends_in_all_its_segments() {
        // given
        let asked = [
            ("src/main/java/a/b", "a.b"),
            ("a/b", "a.b"),
            ("b", "a.b"),
            ("x/b", "a.b"),
            ("xa/b", "a.b"),
            ("a/b/c", "a.b"),
            ("", "a"),
        ];
        // when
        let taken = asked.map(|(directory, package)| is_directory_of(directory, package));
        // then
        assert_eq!(taken, [true, true, false, false, false, false, false]);
    }

    /// One file of package `p` declaring each `(name, supertypes)` as a top-level class.
    fn snapshot(classes: &[(&str, &[&str])]) -> Snapshot {
        let mut builder = SummaryBuilder::new(Language::Java);
        builder.package("p").unwrap();
        for (i, (name, supertypes)) in (0_u32..).zip(classes) {
            builder
                .declaration(&DeclarationInput {
                    kind: DeclKind::Class,
                    modifiers: Modifiers::empty(),
                    parent: None,
                    name,
                    name_range: range(i.saturating_mul(10), i.saturating_mul(10).saturating_add(1)),
                    range: range(i.saturating_mul(10), i.saturating_mul(10).saturating_add(9)),
                    signature: name,
                    params: &[],
                    supertypes,
                    permits: &[],
                    annotations: &[],
                    javadoc: None,
                })
                .unwrap();
        }
        let key = SyntaxKey::derive(
            &SyntaxInputs {
                file: Digest::from_bytes([0; 32]),
                grammar: "g",
                grammar_version: "1",
                summariser_version: jfl_domain::RaisedBy::card("T-1"),
            },
            Zero,
        );
        Snapshot::new(
            vec![FileEntry {
                path: RelPath::new("p/A.java").unwrap(),
                key,
                summary: Arc::new(builder.finish()),
            }],
            &facts,
        )
    }

    #[test]
    fn should_end_and_call_the_members_outside_when_supertypes_form_a_cycle() {
        // given: A extends B, B extends A (refused by javac, possible in a file being edited)
        let snapshot = snapshot(&[("A", &["B"]), ("B", &["A"])]);
        let lookup = Lookup::new(&snapshot, None);
        let resolver = Resolver(&lookup);
        let a = Hit {
            file: 0,
            decl: DeclId(0),
        };
        // when
        let members = resolver.members(a, "m", Member::Method);
        // then
        assert!(members.hits.is_empty());
        assert!(members.outside);
    }

    #[test]
    fn should_stop_at_the_budget_when_a_hierarchy_is_hostile() {
        // given: a resolution whose budget is spent
        let snapshot = snapshot(&[("A", &[]), ("B", &["A"])]);
        let spent = Lookup::with_budget(&snapshot, None, 0);
        let resolver = Resolver(&spent);
        let b = Hit {
            file: 0,
            decl: DeclId(1),
        };
        // when
        let members = resolver.members(b, "x", Member::Field);
        let binding = resolver.resolve_type(0, &[], &Scope::default(), "A", 0);
        // then: every further lookup answers "outside the index", never a binding
        assert!(members.outside);
        assert_eq!(
            binding,
            TypeBinding::Unproved(Vec::new(), Unproved::Supertype)
        );
        // and with a budget the same lookups resolve
        let full = Lookup::new(&snapshot, None);
        let fresh = Resolver(&full);
        assert!(!fresh.members(b, "x", Member::Field).outside);
        assert_eq!(
            fresh.resolve_type(0, &[], &Scope::default(), "A", 0),
            TypeBinding::Found(Hit {
                file: 0,
                decl: DeclId(0)
            })
        );
    }

    /// A deadline that passes at its `after`-th reading, counting them.
    struct Readings {
        after: usize,
        read: std::sync::atomic::AtomicUsize,
    }

    impl Deadline for Readings {
        fn passed(&self) -> bool {
            self.read.fetch_add(1, Ordering::Relaxed).saturating_add(1) >= self.after
        }
    }

    #[test]
    fn should_stop_at_the_deadline_when_a_file_holds_a_hostile_hierarchy() {
        // given: 3,000 classes in one file, each extending the next four (a lookup could walk them
        // all), and a deadline that passes at its first reading
        let names: Vec<String> = (0..3_000).map(|i| format!("C{i}")).collect();
        let supers: Vec<Vec<&str>> = (0..3_000_usize)
            .map(|i| {
                (1..=4)
                    .filter_map(|k| names.get(i.saturating_add(k)).map(String::as_str))
                    .collect()
            })
            .collect();
        let classes: Vec<(&str, &[&str])> = names
            .iter()
            .zip(&supers)
            .map(|(n, s)| (n.as_str(), s.as_slice()))
            .collect();
        let snapshot = snapshot(&classes);
        let deadline = Readings {
            after: 1,
            read: std::sync::atomic::AtomicUsize::new(0),
        };
        let lookup = Lookup::new(&snapshot, Some(&deadline));
        let resolver = Resolver(&lookup);
        let first = Hit {
            file: 0,
            decl: DeclId(0),
        };
        // when
        let members = resolver.members(first, "m", Member::Method);
        // then: it stopped at that reading, the first lookup in, and says so
        assert!(resolver.cut());
        assert!(members.outside);
        assert_eq!(deadline.read.load(Ordering::Relaxed), 1);
        assert_eq!(STEP_BUDGET.saturating_sub(resolver.left()), STEP_BUDGET);
    }

    #[test]
    fn should_stop_reading_the_text_when_many_values_have_a_member_of_one_name() {
        // given: a use of `C0` behind each of 2,000 values, in a text of 1 MiB: read for each, it would be 2 GiB
        let snapshot = snapshot(&[("C0", &[])]);
        let name = snapshot
            .file(0)
            .unwrap()
            .summary
            .declaration(DeclId(0))
            .unwrap()
            .name;
        let mut text = String::new();
        let mut sites = Vec::new();
        for value in 0..2_000 {
            text += &format!("v{value}.");
            let start = u32::try_from(text.len()).unwrap();
            text += "C0(); ";
            sites.push(ReferenceSite {
                name,
                range: range(start, start.saturating_add(2)),
                shape: RefShape::QualifiedCall,
                arity: Arity(0),
            });
        }
        text += &" ".repeat(1 << 20);
        let lookup = Lookup::new(&snapshot, None);
        // when
        let provable = crate::provable(&Resolver(&lookup), 0, &sites, &text, Wanted::Any);
        // then: the budget was spent, on more than a lookup a site, and what it left out is said to be provable
        assert_eq!(lookup.left(), 0);
        assert_eq!(provable.first(), Some(&false));
        assert_eq!(provable.last(), Some(&true));
    }

    #[test]
    fn should_ask_once_for_all_sites_when_they_ask_the_same_of_a_file() {
        // given: 300 classes in chains of ten, none with a method `C0`, and calls of that name
        let names: Vec<String> = (0..300).map(|i| format!("C{i}")).collect();
        let above: Vec<Vec<&str>> = (1..=300_usize)
            .map(|i| match names.get(i) {
                Some(above) if i % 10 != 0 => vec![above.as_str()],
                _ => Vec::new(),
            })
            .collect();
        let classes: Vec<(&str, &[&str])> = names
            .iter()
            .zip(&above)
            .map(|(n, s)| (n.as_str(), s.as_slice()))
            .collect();
        let snapshot = snapshot(&classes);
        let summary = &snapshot.file(0).unwrap().summary;
        let site = ReferenceSite {
            name: summary.declaration(DeclId(0)).unwrap().name,
            range: range(0, 2),
            shape: RefShape::Call,
            arity: Arity(0),
        };
        let asked = |sites: usize, deadline| {
            let lookup = Lookup::new(&snapshot, deadline);
            let sites = vec![site; sites];
            let provable = crate::provable(&Resolver(&lookup), 0, &sites, "C0()", Wanted::Any);
            (
                provable,
                STEP_BUDGET.saturating_sub(lookup.left()),
                lookup.cut(),
            )
        };

        // when
        let (one, for_one, _) = asked(1, None);
        let (all, for_all, _) = asked(5_000, None);
        let (spent, for_spent, _) = asked(30_000, None);

        // then: the classes are walked for the first alone, and each site more is one lookup
        assert_eq!((one, all), (vec![false], vec![false; 5_000]));
        assert!(for_one > 300, "{for_one}");
        assert_eq!(for_all, for_one.saturating_add(4_999));
        // no file takes more than one budget, and what is left when it is spent is said provable
        assert_eq!(for_spent, STEP_BUDGET);
        assert_eq!(spent.len(), 30_000);
        assert_eq!((spent.first(), spent.last()), (Some(&false), Some(&true)));

        // when: the deadline passes inside the walk for the first site
        let deadline = Readings {
            after: 3,
            read: std::sync::atomic::AtomicUsize::new(0),
        };
        let (left, _, cut) = asked(5_000, Some(&deadline));

        // then: it ends there, and every site is left to the proof, which says why
        assert!(cut);
        assert_eq!(left, vec![true; 5_000]);
        assert_eq!(deadline.read.load(Ordering::Relaxed), 3);
    }

    /// A file at `path` of `package` (`None`: the default package) with these single-type
    /// imports, declaring each class; `Outer$Inner` declares `Inner` inside `Outer`.
    pub(crate) fn file(
        path: &str,
        package: Option<&str>,
        imports: &[&str],
        classes: &[&str],
    ) -> FileEntry {
        let mut builder = SummaryBuilder::new(Language::Java);
        if let Some(package) = package {
            builder.package(package).unwrap();
        }
        for import in imports {
            builder.import(import, false, false, range(0, 1)).unwrap();
        }
        let mut ids: Vec<(&str, DeclId)> = Vec::new();
        for (i, class) in (0_u32..).zip(classes) {
            let (parent, name) = match class.split_once('$') {
                Some((outer, inner)) => (
                    ids.iter().find(|(n, _)| *n == outer).map(|(_, id)| *id),
                    inner,
                ),
                None => (None, *class),
            };
            let at = i.saturating_mul(10).saturating_add(100);
            let id = builder
                .declaration(&DeclarationInput {
                    kind: DeclKind::Class,
                    modifiers: Modifiers::PUBLIC.with(Modifiers::STATIC),
                    parent,
                    name,
                    name_range: range(at, at.saturating_add(1)),
                    range: range(at, at.saturating_add(9)),
                    signature: name,
                    params: &[],
                    supertypes: &[],
                    permits: &[],
                    annotations: &[],
                    javadoc: None,
                })
                .unwrap();
            ids.push((name, id));
        }
        let key = SyntaxKey::derive(
            &SyntaxInputs {
                file: Digest::from_bytes([0; 32]),
                grammar: "g",
                grammar_version: "1",
                summariser_version: jfl_domain::RaisedBy::card("T-1"),
            },
            Zero,
        );
        FileEntry {
            path: RelPath::new(path).unwrap(),
            key,
            summary: Arc::new(builder.finish()),
        }
    }

    /// A file of package `p` that imports `import` and has it as an annotation on its first class, whose header is `signature`.
    fn annotated(path: &str, import: &str, classes: &[&str], signature: &str) -> FileEntry {
        let mut entry = file(path, Some("p"), &[import], classes);
        let mut builder = SummaryBuilder::new(Language::Java);
        builder.package("p").unwrap();
        builder.import(import, false, false, range(0, 1)).unwrap();
        let own = [last_segment(import)];
        for (id, d) in entry.summary.declarations() {
            let top = id == DeclId(0);
            let name = entry.summary.str(d.name);
            let input = DeclarationInput {
                kind: d.kind,
                modifiers: d.modifiers,
                parent: d.parent,
                name,
                name_range: d.name_range,
                range: d.range,
                signature: if top { signature } else { name },
                params: &[],
                supertypes: &[],
                permits: &[],
                annotations: &own[..usize::from(top)],
                javadoc: None,
            };
            builder.declaration(&input).unwrap();
        }
        entry.summary = Arc::new(builder.finish());
        entry
    }

    #[test]
    fn should_not_ask_for_a_parse_when_the_type_around_may_inherit_the_name() {
        // given: `T` beside two classes, to one of which Lombok may add a type
        let snapshot = Snapshot::new(
            vec![
                file("p/T.java", Some("p"), &[], &["T"]),
                file("p/U.java", Some("p"), &[], &["U"]),
                annotated("p/V.java", "lombok.Builder", &["V"], "class V"),
            ],
            &facts,
        );
        let lookup = Lookup::new(&snapshot, None);
        let resolver = Resolver(&lookup);
        let site = |at| ReferenceSite {
            name: StrId(0),
            range: range(at, at + 1),
            shape: RefShape::QualifiedName,
            arity: Arity(0),
        };
        // when: `T.f` is asked before the class and in its body
        let text = format!("{}T.f       U{{ T.f  }}", " ".repeat(90));
        let asked = |file: u32| {
            crate::provable(&resolver, file, &[site(92), site(105)], &text, Wanted::Any)
        };
        // then: the body of the second needs none
        assert_eq!(asked(1), [true, true]);
        assert_eq!(asked(2), [true, false]);
    }

    #[test]
    fn should_not_ask_for_a_parse_when_a_name_before_a_dot_may_be_a_field_s() {
        // given: `T`, and files beside it with a type in another that implements one from outside the view, one of them
        // with a static import
        let with = |import: Option<(&str, bool)>| {
            let mut builder = SummaryBuilder::new(Language::Java);
            builder.package("p").unwrap();
            if let Some((name, on_demand)) = import {
                builder.import(name, true, on_demand, range(0, 1)).unwrap();
            }
            let mut declared = |parent, name: &str, at, to, supertypes: &[&str]| {
                let input = DeclarationInput {
                    kind: DeclKind::Class,
                    modifiers: Modifiers::STATIC,
                    parent,
                    name,
                    name_range: range(at, at + 1),
                    range: range(at, to),
                    signature: name,
                    params: &[],
                    supertypes,
                    permits: &[],
                    annotations: &[],
                    javadoc: None,
                };
                builder.declaration(&input).unwrap()
            };
            let outer = declared(None, "O", 0, 40, &[]);
            declared(Some(outer), "I", 10, 20, &["Elsewhere"]);
            let mut entry = file("p/O.java", Some("p"), &[], &[]);
            entry.summary = Arc::new(builder.finish());
            entry
        };
        let text = "O{ T.f    I{ T.f  }  T.f               }";
        // when: `f` behind `T` is asked before the inner body, in it and after it
        let asked = |import| {
            let files = vec![with(import), file("p/T.java", Some("p"), &[], &["T"])];
            let snapshot = Snapshot::new(files, &facts);
            let lookup = Lookup::new(&snapshot, None);
            let site = |at| ReferenceSite {
                name: StrId(0),
                range: range(at, at + 1),
                shape: RefShape::QualifiedName,
                arity: Arity(0),
            };
            let resolver = Resolver(&lookup);
            // a type's name that no dot follows is asked of every type around too, whatever is imported
            let types = [0, 1].map(|within| resolver.may_be_type(0, "T", Some(DeclId(within))));
            assert_eq!(types, [true, false]);
            crate::provable(&resolver, 0, &[5, 15, 23].map(site), text, Wanted::Any)
        };
        // then: the inner type alone may have a field `T` that no table holds
        assert_eq!(asked(None), [true, false, true]);
        assert_eq!(asked(Some(("p.T.other", false))), [true, false, true]);
        // and a static import may name one in the whole file
        assert_eq!(asked(Some(("a.Elsewhere.T", false))), [false; 3]);
        assert_eq!(asked(Some(("a.Elsewhere", true))), [false; 3]);
    }

    #[test]
    fn should_never_offer_a_default_package_type_when_a_name_is_qualified() {
        // given: a default-package Map with Entry, and a file of package q importing nothing
        let snapshot = Snapshot::new(
            vec![
                file("Map.java", None, &[], &["Map", "Map$Entry"]),
                file("q/User.java", Some("q"), &[], &["User"]),
            ],
            &facts,
        );
        let lookup = Lookup::new(&snapshot, None);
        let resolver = Resolver(&lookup);
        // when
        let binding = resolver.resolve_written(1, &[], "Map.Entry", 0);
        // then
        assert_eq!(binding, TypeBinding::Outside);
    }

    #[test]
    fn should_bind_outside_when_the_first_segment_is_an_imported_type() {
        // given: a view type `Map.Entry` (package Map), and a file that imports java.util.Map
        let snapshot = Snapshot::new(
            vec![
                file("Map/Entry.java", Some("Map"), &[], &["Entry"]),
                file("q/User.java", Some("q"), &["java.util.Map"], &["User"]),
            ],
            &facts,
        );
        let lookup = Lookup::new(&snapshot, None);
        let resolver = Resolver(&lookup);
        // when
        let binding = resolver.resolve_written(1, &[], "Map.Entry", 0);
        // then: java.util.Map.Entry, outside the index, never the view's type
        assert_eq!(binding, TypeBinding::Outside);
    }

    #[test]
    fn should_count_members_outside_when_lombok_may_have_added_one_of_the_name() {
        // given: `Plain`; `Logged` with `@Slf4j` and a type `In` in it; `Made` with a constructor annotation, and `Named`
        // with one that names a method
        let constructor = "lombok.NoArgsConstructor";
        let files = || {
            vec![
                file("p/Plain.java", Some("p"), &[], &["Plain"]),
                annotated(
                    "p/Logged.java",
                    "lombok.extern.slf4j.Slf4j",
                    &["Logged", "Logged$In"],
                    "class Logged",
                ),
                annotated("p/Made.java", constructor, &["Made"], "class Made"),
                annotated(
                    "p/Named.java",
                    constructor,
                    &["Named"],
                    "@NoArgsConstructor(staticName = \"of\") class Named",
                ),
            ]
        };
        let hit = |file, decl| Hit {
            file,
            decl: DeclId(decl),
        };
        let types = [hit(0, 0), hit(1, 0), hit(1, 1), hit(2, 0), hit(3, 0)];
        let asked = |snapshot: &Snapshot| {
            let lookup = Lookup::new(snapshot, None);
            let resolver = Resolver(&lookup);
            types.map(|owner| {
                let outside = |name, member| resolver.members(owner, name, member).outside;
                [
                    outside("log", Member::Field),
                    outside("LOG", Member::Field),
                    outside("of", Member::Method),
                    outside("In", Member::Type),
                    resolver.constructors(owner, Some(0)) != Outcome::Exact(owner),
                ]
            })
        };
        let settings = |text: &[u8]| {
            let path = RelPath::new("lombok.config").unwrap();
            let config = LombokConfig::read(text);
            Settings::new([(&path, Some(&config))], &[], false)
        };
        // when
        let plain = Snapshot::new(files(), &facts);
        let named =
            Snapshot::new(files(), &facts).with_settings(settings(b"lombok.log.fieldName = LOG"));
        let unknown = Snapshot::new(files(), &facts).with_settings(settings(b"import x.config"));
        let mut own = files();
        own.push(file("q/Slf4j.java", Some("lombok.extern"), &[], &["Slf4j"]));
        let own = Snapshot::new(own, &facts);
        // then
        let (yes, no) = (true, false);
        let none = [no; 5];
        let made = [no, no, no, no, yes];
        let of = [no, no, yes, no, yes];
        let logged = [yes, no, no, no, no];
        assert_eq!(asked(&plain), [none, logged, none, made, of]);
        let logged = [yes, yes, no, no, no];
        assert_eq!(asked(&named), [none, logged, none, made, of]);
        // a setting that is not known, and a view with a `lombok` of its own: anything, in the files that use Lombok
        for snapshot in [&unknown, &own] {
            assert_eq!(
                asked(snapshot),
                [none, [yes; 5], [yes; 5], [yes; 5], [yes; 5]]
            );
        }
    }
}
