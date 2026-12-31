//! The syntax-tree resolver (IDX-10's second slice): the bindings `super::super::admit` may
//! answer `exact`, proved from the syntax tree around the site ([`JavaSiteSyntax`], the indexer's
//! parse of the request's file) and the summaries of the pinned generation.
//!
//! **The allowlist, in one place** ([`Construct`]). A site is proved only when its form and the
//! nodes around it match one construct below exactly, every type around it is a top-level or
//! member type the summary holds, and, unless the name is behind a dot, no local, parameter, pattern or type parameter
//! of it is declared in the callables and types around it ([`JavaSiteSyntax::shadowed`]). The indexer
//! classifies every node kind of its grammar (`jfl-adapter-java`'s `scopes.rs`); a kind it does
//! not place, or a node in a position it does not know, makes the site [`Around::Denied`].
//!
//! **The JLS rules implemented**, each conservative: anything the rule cannot see is "not
//! proved", never a guess.
//! - A bare name (JLS 6.5.6.1) and an unqualified call (15.12.1) in a method's or constructor's
//!   body: the innermost type around the site with a member of that name and kind is the owner
//!   (walked through its closed hierarchy, [`Resolver::members`]: private members, an
//!   interface's static methods and package-private members across packages not inherited);
//!   a type further in whose hierarchy leaves the index (or to which Lombok may have added such a
//!   member, [`Resolver::may_add`]) ends the proof. A field is the one the owner declares, or the one it inherits from a closed
//!   hierarchy; a method is the one overload applicable by arity in a closed hierarchy.
//!   With no such member in any type around the site, a name that exactly one single static import
//!   has is the static member it imports (7.5.3), which shadows any that is imported on demand
//!   (6.4.1); on-demand imports are not followed (not proved).
//! - The `Type` of `Type.name` itself (6.5.2): a field of the name, as above, else the type that the
//!   rules below prove it to be. A name before `.this` or `.super` is never asked so: there only a type can be meant (6.5.1).
//! - `this.name` and `this.name(…)`: the same lookup in the innermost type alone (15.11.1,
//!   15.12.1), whatever a variable around is called. A lambda's `this` is that of around it (15.27.2).
//! - All of these in a lambda's body too: a name means there what it means around it (15.27.2), and a parameter of the name,
//!   its type written or not, counts among the callable's variables. In an anonymous or a local class nothing is proved.
//! - And in a `switch`: its selector, and the rules and groups, whose variables count as the callable's (6.3). Nothing in a
//!   `case` label, where an enum's constant is one of the selector's type, whatever is in scope (14.11.1),
//!   and nothing in a rule whose label the grammar read past its arrow (`case A + B -> y -> y`, IDX-75).
//! - And in the initializer of a field or a type (8.3.2, 8.6, 8.7), as in a body: a field that is used before its declaration
//!   where Java forbids it (8.3.3) is still the one meant. The arguments of an enum's constant are not among them.
//! - `Type.name` and `Type.name(…)` (6.5.2, 15.11, 15.12.1): the simple name before the dot is a type's
//!   when no variable of the name is in scope (6.4.2), then proved as below; the member is then
//!   looked up through that type's closed hierarchy. "In scope" counts any binder of the callable, a
//!   field a type around the site has or may inherit from outside the index, and one a static
//!   import may name (any single one of the name; one on demand of a type not known whole).
//! - `x.name` and `x.name(…)`: when the name before the dot is a local variable or a parameter (it is meant before a
//!   field and a type, 6.4.1, 6.4.2), the member is looked up through the closed hierarchy of the type written for it,
//!   proved as a simple name is, and each further name of `Outer.Inner` a member type of a closed hierarchy. Refused: a type variable and a
//!   local type, an array, one of several types, `var` and Lombok's `val`, a type behind a package's name.
//!   `exact` is the declaration that javac binds, not the override that may run (15.12.3).
//! - `x.name` and `x.name(…)` where the callable declares no `x`, and `this.x.name`: when the name before the dot is a
//!   field, as a bare name or one behind `this` is proved to be, the member is looked up as behind a local variable. The
//!   field's type is read off its declaration's signature and is what its names mean there, in its file and type
//!   ([`Resolver::type_of_field`]). Refused besides: an enum constant, whose type is not written, and a field that Lombok may make lazily.
//! - A simple type name or annotation name (6.5.5.1): in the body or a member's header, each
//!   type around the site from the innermost: its member types (declared ones hide inherited
//!   ones; an inherited one shadows the type's own name, 6.4.1; a hierarchy that leaves the index
//!   ends the proof), then the type's own name; then the file's own top-level types; then its
//!   single-type imports; then, with no single import of the name, the type of the file's package beside it, in
//!   its own directory ([`Resolver::beside`]). In a type's header (its annotations, type parameters, `extends`,
//!   `implements`, `permits`) the same from the type around it, since a member's scope is the
//!   body (6.3, 8.1.6). The package's types in other directories and on-demand imports are never proved
//!   before the project model (PROJ).
//! - `new T(…)` without a class body: `T` proved as above, a class (not a record or enum) to
//!   which Lombok adds no constructor, then its one constructor applicable by arity (or the implicit one
//!   when it declares none).
//! - The last name of a single-type import (7.5.1): the one type of the view by the qualified name;
//!   none when the view has two, or a file that the tables do not hold may declare a second
//!   ([`Resolver::imported`]). That the view's is the one compiled against is a premise ([`crate::denoted`]).
//!
//! Pinned by: `jfl-composition`'s `tests/definitions/main.rs` (each construct, and every site of the
//! fixture projects and the generated corpus against javac's recorded bindings) and
//! `prove::tests` (each frame shape refused).

use jfl_domain::{
    ByteOffset, ByteRange, DeclId, DeclKind, Declaration, Evidence, Import, RefShape,
    ReferenceSite, last_segment,
};

use jfl_application::queries::snapshot::{Hit, Outcome};
use jfl_application::resolver::Proof;
use jfl_application::scope_facts::java::{Around, JavaSiteSyntax, SiteForm, WrittenType};

use super::{Member, Members, Resolver, field_outcome};
use crate::scan;

/// A construct the resolver proves: the allowlist of `exact` beyond a declaration's own name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Construct {
    /// A bare name (a field) in a method's or constructor's body.
    NameInBody,
    /// The first name before a dot in a method's or constructor's body: a field, or else a type.
    BeforeDotInBody,
    /// An unqualified call in a method's or constructor's body.
    CallInBody,
    /// `this.name` in a method's or constructor's body.
    ThisNameInBody,
    /// `this.name(…)` in a method's or constructor's body.
    ThisCallInBody,
    /// A simple type or annotation name in a method's or constructor's body or header, or a
    /// field's header.
    TypeInMember,
    /// A simple type or annotation name in a type's header, resolved from the type around it.
    TypeInHeader,
    /// `new T(…)` without a class body, in a method's or constructor's body.
    NewInBody,
    /// `Type.name` or `variable.name` in a method's or constructor's body.
    MemberNameInBody,
    /// `Type.name(…)` or `variable.name(…)` in a method's or constructor's body.
    MemberCallInBody,
    /// A call behind another, in a method's or constructor's body: placed, for what it may lead to, and never proved.
    ChainedCallInBody,
    /// The last name of a single-type import.
    ImportedType,
}

/// What a site's form and its innermost frame make of it, with the summary's shape it must have:
/// the allowlist. Anything not listed is not proved, nor is a [`Construct::ChainedCallInBody`].
const ALLOWLIST: [(SiteForm, Frame, RefShape, Construct); 17] = [
    (
        SiteForm::BeforeDot,
        Frame::Body,
        RefShape::Name,
        Construct::BeforeDotInBody,
    ),
    (
        SiteForm::Name,
        Frame::Body,
        RefShape::Name,
        Construct::NameInBody,
    ),
    (
        SiteForm::Call,
        Frame::Body,
        RefShape::Call,
        Construct::CallInBody,
    ),
    (
        SiteForm::ThisName,
        Frame::Body,
        RefShape::QualifiedName,
        Construct::ThisNameInBody,
    ),
    (
        SiteForm::ThisCall,
        Frame::Body,
        RefShape::QualifiedCall,
        Construct::ThisCallInBody,
    ),
    (
        SiteForm::Type,
        Frame::Body,
        RefShape::TypeUse,
        Construct::TypeInMember,
    ),
    (
        SiteForm::Type,
        Frame::CallableHeader,
        RefShape::TypeUse,
        Construct::TypeInMember,
    ),
    (
        SiteForm::Type,
        Frame::FieldHeader,
        RefShape::TypeUse,
        Construct::TypeInMember,
    ),
    (
        SiteForm::Annotation,
        Frame::CallableHeader,
        RefShape::Annotation,
        Construct::TypeInMember,
    ),
    (
        SiteForm::Annotation,
        Frame::FieldHeader,
        RefShape::Annotation,
        Construct::TypeInMember,
    ),
    (
        SiteForm::Type,
        Frame::TypeHeader,
        RefShape::TypeUse,
        Construct::TypeInHeader,
    ),
    (
        SiteForm::Annotation,
        Frame::TypeHeader,
        RefShape::Annotation,
        Construct::TypeInHeader,
    ),
    (
        SiteForm::New,
        Frame::Body,
        RefShape::New,
        Construct::NewInBody,
    ),
    (
        SiteForm::MemberName,
        Frame::Body,
        RefShape::QualifiedName,
        Construct::MemberNameInBody,
    ),
    (
        SiteForm::MemberCall,
        Frame::Body,
        RefShape::QualifiedCall,
        Construct::MemberCallInBody,
    ),
    (
        SiteForm::ChainedCall,
        Frame::Body,
        RefShape::QualifiedCall,
        Construct::ChainedCallInBody,
    ),
    (
        SiteForm::Import,
        Frame::Unit,
        RefShape::QualifiedName,
        Construct::ImportedType,
    ),
];

/// What is written for a variable whose type is that of its value: Java's, and Lombok's two.
pub(crate) const INFERRED: [&str; 2] = ["val", "var"];

/// The innermost frame around a site that is not code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Frame {
    /// A method's or constructor's body, or an initializer.
    Body,
    /// A method's or constructor's header.
    CallableHeader,
    /// A field's modifiers or type.
    FieldHeader,
    /// A type's header.
    TypeHeader,
    /// None: the site is an import.
    Unit,
}

/// A proved site's construct and the types whose scopes it is resolved in, innermost first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Placed {
    pub(super) construct: Construct,
    pub(super) types: Vec<DeclId>,
}

/// The one declaration an outcome names, if it is exact.
fn exact(outcome: Outcome) -> Option<Hit> {
    match outcome {
        Outcome::Exact(hit) => Some(hit),
        _ => None,
    }
}

/// What a type above that is not in the view does to a name that it may hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Above {
    /// It leaves the name without a meaning: every proof.
    Read,
    /// The same, but the nested type that Lombok may add to a type of the view (`@Builder`) is passed over: only for what is no more
    /// than likely, as the next.
    Added,
    /// It is passed over too.
    PassedOver,
    /// And so is a static import on demand from a type that is not in the view, which may name a field.
    Imported,
}

/// What the sites of a file are asked for, before it is parsed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Wanted {
    /// Any declaration that one is proved to be, or leads to ([`Resolver::accessed`]).
    Any,
    /// The uses of this one. What a call only leads to is none.
    UsesOf(Hit),
    /// The calls that lead to this one.
    CallsTo(Hit),
}

impl Wanted {
    /// Whether a proof is.
    pub(crate) const fn proves(self) -> bool {
        !matches!(self, Self::CallsTo(_))
    }

    /// Whether what a call leads to is.
    pub(crate) const fn leads(self) -> bool {
        !matches!(self, Self::UsesOf(_))
    }

    /// Whether the members of a type that one of them may be are ([`Resolver::of_value`]).
    pub(super) const fn offers(self) -> bool {
        matches!(self, Self::Any)
    }

    /// Whether a proof that a site is `hit` is.
    pub(super) fn is_proved(self, hit: Hit) -> bool {
        match self {
            Self::Any => true,
            Self::UsesOf(target) => target == hit,
            Self::CallsTo(_) => false,
        }
    }

    /// Whether a call that leads to `field` is.
    pub(super) fn is_led_to(self, field: Hit) -> bool {
        match self {
            Self::Any => true,
            Self::UsesOf(_) => false,
            Self::CallsTo(target) => target == field,
        }
    }
}

impl Resolver<'_, '_> {
    /// The declaration the reference `site` of `file` binds to, when `syntax` places it on the
    /// allowlist and the JLS rules of the module documentation prove it; `None` otherwise.
    ///
    /// A site of a file with a syntax error may stand in another type than it seems to, and what is declared in such a file
    /// too ([`Resolver::is_placed`]): both ends of a proof are held to it here, whatever rule leads from one to the other.
    pub(crate) fn prove(
        &self,
        file: u32,
        site: &ReferenceSite,
        syntax: &JavaSiteSyntax,
    ) -> Option<Proof> {
        if self.may_lack(file) {
            return None;
        }
        // A name behind a type's or behind `this` is a member, whatever a variable is called.
        let behind = matches!(
            syntax.form,
            SiteForm::MemberName | SiteForm::MemberCall | SiteForm::ThisName | SiteForm::ThisCall
        );
        if syntax.shadowed && !behind {
            return None;
        }
        let placed = self.place(file, site, syntax)?;
        let summary = &self.file(file)?.summary;
        let name = summary.str(site.name);
        let arity = site.shape.has_arity().then_some(site.arity.0);
        let innermost = || placed.types.first().map(|&decl| Hit { file, decl });
        let mut evidence = Evidence::Language;
        let hit = match placed.construct {
            Construct::NameInBody => {
                self.proved_member(file, &placed.types, name, Member::Field, None)
            }
            Construct::BeforeDotInBody => {
                let field = self.proved_member(file, &placed.types, name, Member::Field, None);
                if field.is_some() {
                    field
                } else {
                    let proof = self.type_before_dot(file, &placed.types, name, Above::Read)?;
                    evidence = proof.evidence;
                    Some(proof.hit)
                }
            }
            Construct::CallInBody => {
                self.proved_member(file, &placed.types, name, Member::Method, arity)
            }
            Construct::ThisNameInBody => exact(field_outcome(self.members(
                innermost()?,
                name,
                Member::Field,
            ))),
            Construct::ThisCallInBody => {
                exact(self.overloads(self.members(innermost()?, name, Member::Method), arity))
            }
            Construct::TypeInMember | Construct::TypeInHeader => {
                let proof = self.proved_type(file, &placed.types, name)?;
                evidence = proof.evidence;
                Some(proof.hit)
            }
            Construct::NewInBody => {
                let proof = self.proved_type(file, &placed.types, name)?;
                evidence = proof.evidence;
                let owner = proof.hit;
                if self.decl(owner)?.kind != DeclKind::Class {
                    return None;
                }
                exact(self.constructors(owner, arity))
            }
            Construct::MemberNameInBody | Construct::MemberCallInBody => {
                let member = match placed.construct {
                    Construct::MemberCallInBody => Member::Method,
                    _ => Member::Field,
                };
                let proof = self.type_before(file, &placed, syntax, Above::Read)?;
                evidence = proof.evidence;
                let owner = proof.hit;
                exact(self.decide(self.members(owner, name, member), member, arity))
            }
            Construct::ChainedCallInBody => return None,
            Construct::ImportedType => {
                let import = summary.imports().iter().find(|i| {
                    i.range.start() <= site.range.start() && site.range.end() <= i.range.end()
                })?;
                self.imported_type(file, import, name)
            }
        };
        // A lookup cut by the deadline or the budget answered "outside" somewhere: no proof.
        hit.filter(|&hit| self.is_placed(hit) && !self.cut())
            .map(|hit| Proof { hit, evidence })
    }

    /// The type of the value before the site's dot, or the type that is named there.
    pub(super) fn type_before(
        &self,
        file: u32,
        placed: &Placed,
        syntax: &JavaSiteSyntax,
        above: Above,
    ) -> Option<Proof> {
        let qualifier = syntax.qualifier.as_ref()?;
        match &qualifier.written {
            Some(written) => self.type_written(file, &placed.types, written, above),
            None if qualifier.shadowed => None,
            None => {
                let (types, name) = (&placed.types, &qualifier.name);
                match self.type_of_value(file, types, name, qualifier.this, above) {
                    Some(proof) => Some(proof),
                    None if qualifier.this => None,
                    None => self.type_before_dot(file, types, name, above),
                }
            }
        }
    }

    /// The site's construct on the allowlist and the types around it, checked against the
    /// summary: each frame's declaration is there, and each encloses the one inside it.
    pub(super) fn place(
        &self,
        file: u32,
        site: &ReferenceSite,
        syntax: &JavaSiteSyntax,
    ) -> Option<Placed> {
        let mut frames = syntax.around.iter().copied().peekable();
        while frames.next_if_eq(&Around::Code).is_some() {}
        let (frame, member, header) = match frames.next()? {
            Around::CallableBody(name) => (Frame::Body, Some(name), None),
            Around::CallableHeader(name) => (Frame::CallableHeader, Some(name), None),
            Around::FieldHeader => (Frame::FieldHeader, None, None),
            Around::Initializer => (Frame::Body, None, None),
            Around::TypeHeader(name) => (Frame::TypeHeader, None, Some(name)),
            Around::Unit => (Frame::Unit, None, None),
            _ => return None,
        };
        let construct = ALLOWLIST
            .iter()
            .find(|(form, f, shape, _)| *form == syntax.form && *f == frame && *shape == site.shape)
            .map(|&(_, _, _, construct)| construct)?;
        let mut types = Vec::new();
        let mut unit = frame == Frame::Unit;
        for around in frames {
            match around {
                Around::TypeBody(name) if !unit => types.push(self.declared_at(file, name, true)?),
                Around::Unit if !unit => unit = true,
                _ => return None,
            }
        }
        if !unit {
            return None;
        }
        let summary = &self.file(file)?.summary;
        let parent = |id: DeclId| summary.declaration(id).and_then(|d| d.parent);
        // Each type is a member of the next, the outermost a top-level type.
        for (i, &id) in types.iter().enumerate() {
            if parent(id) != types.get(i.saturating_add(1)).copied() {
                return None;
            }
        }
        if let Some(name) = member {
            let callable = self.declared_at(file, name, false)?;
            if parent(callable) != types.first().copied() {
                return None;
            }
        }
        if let Some(name) = header {
            let owner = self.declared_at(file, name, true)?;
            if parent(owner) != types.first().copied() {
                return None;
            }
        } else if types.is_empty() && frame != Frame::Unit {
            return None;
        }
        Some(Placed { construct, types })
    }

    /// The declaration of `file` whose name is at `name`: a type when `is_type`, else a method
    /// or constructor.
    fn declared_at(&self, file: u32, name: ByteRange, is_type: bool) -> Option<DeclId> {
        let summary = &self.file(file)?.summary;
        summary
            .declarations()
            .find(|(_, d)| {
                d.name_range == name
                    && if is_type {
                        d.kind.is_type()
                    } else {
                        matches!(d.kind, DeclKind::Method | DeclKind::Constructor)
                    }
            })
            .map(|(id, _)| id)
    }

    /// For a site in an import of `file`, whether its name is one that an import is proved to name; `None`
    /// anywhere else. Asked before the file is parsed.
    pub(crate) fn in_import(&self, file: u32, site: &ReferenceSite) -> Option<bool> {
        let summary = &self.file(file)?.summary;
        let import = summary
            .imports()
            .iter()
            .find(|i| i.range.start() <= site.range.start() && site.range.end() <= i.range.end())?;
        let name = summary.str(site.name);
        Some(self.imported_type(file, import, name).is_some())
    }

    /// Whether [`Resolver::proved_type`] may prove the simple name `name` a type's somewhere in `file`: a type
    /// of the file or a member type of any has the name, an import names the one type of it, or the package has it
    /// beside the file or in the main sources a test sees. Asked before the file is parsed, which it spares for a
    /// variable's member and for a type outside the view.
    ///
    /// In the body of a type (`within`, and each around it) that may inherit a member type of the name from outside the
    /// view, none but a type of the file or a member type is proved. Tests whose framework is a library are most often so.
    ///
    /// Pinned by: `jfl-composition`'s `tests/definitions/proofs.rs` (each proof there passes it) and
    /// `resolve::tests::should_not_ask_for_a_parse_when_the_type_around_may_inherit_the_name`.
    pub(crate) fn may_be_type(&self, file: u32, name: &str, within: Option<DeclId>) -> bool {
        let near =
            |hit: &Hit| hit.file == file || self.decl(*hit).is_some_and(|d| d.parent.is_some());
        if self.types_named(name).iter().any(near) {
            return true;
        }
        let may_inherit = |decl| self.members(Hit { file, decl }, name, Member::Type).outside;
        if self.types_around(file, within).into_iter().any(may_inherit) {
            return false;
        }
        self.file(file).is_some_and(|f| {
            let mut imports = f.summary.imports().iter();
            imports.any(|import| self.imported_type(file, import, name).is_some())
        }) || self.beside(file, name).is_some()
            || self.laid_out(file, name).is_some()
    }

    /// Whether `name`, the first before a dot, may be proved to be a type somewhere in the body of `within`: what
    /// [`Resolver::type_before_dot`] refuses for a field is refused here already, before the parse.
    ///
    /// Pinned by: `jfl-composition`'s `tests/definitions/proofs.rs` (each proof there passes it) and
    /// `resolve::tests::should_not_ask_for_a_parse_when_a_name_before_a_dot_may_be_a_field_s`.
    pub(crate) fn may_be_type_before_dot(
        &self,
        file: u32,
        name: &str,
        within: Option<DeclId>,
    ) -> bool {
        let types = self.types_around(file, within);
        self.no_field_named(file, &types, name, Above::Read) && self.may_be_type(file, name, within)
    }

    /// The type `within` of `file` and the types around it, the innermost first.
    pub(crate) fn types_around(&self, file: u32, within: Option<DeclId>) -> Vec<DeclId> {
        let hit = |decl| Hit { file, decl };
        let mut around = within.map_or_else(Vec::new, |decl| self.enclosing_of(hit(decl)));
        around.retain(|&decl| self.decl(hit(decl)).is_some_and(|d| d.kind.is_type()));
        around
    }

    /// Where the body of each type of `file` starts, in their order: at the first brace after its name. A brace in an
    /// annotation of its header is misread, and a site after it is at most left unproved.
    pub(crate) fn bodies(&self, file: u32, text: &str) -> Vec<(ByteOffset, DeclId)> {
        let body = |d: &Declaration| {
            let from = usize::try_from(d.name_range.end().get()).ok()?;
            let to = usize::try_from(d.range.end().get()).ok()?;
            let brace = u32::try_from(text.get(from..to)?.find('{')?).ok()?;
            let start = d.name_range.end().get().checked_add(brace)?;
            Some(ByteOffset::new(start))
        };
        self.file(file).map_or_else(Vec::new, |f| {
            let types = f.summary.declarations().filter(|(_, d)| d.kind.is_type());
            let mut bodies: Vec<_> = types
                .filter_map(|(decl, d)| body(d).map(|start| (start, decl)))
                .collect();
            bodies.sort_unstable();
            bodies
        })
    }

    /// Whether a bare name or call `name` (`this`: one behind `this`) may be proved somewhere in `file`: a type of the
    /// file has or inherits a member of the name, or the file's one single static import of it is proved. Asked
    /// before the file is parsed, which it spares where the name is of a variable or from outside the view.
    ///
    /// Pinned by: `jfl-composition`'s `tests/definitions/proofs.rs` (each proof there passes it).
    pub(crate) fn may_be_member(
        &self,
        file: u32,
        name: &str,
        member: Member,
        arity: Option<u8>,
        this: bool,
    ) -> bool {
        let has = |decl| {
            let members = self.members(Hit { file, decl }, name, member);
            !members.hits.is_empty()
        };
        self.file(file).is_some_and(|f| {
            let mut declared = f.summary.declarations();
            declared.any(|(decl, d)| d.kind.is_type() && has(decl))
        }) || (!this
            && self
                .statically_imported(file, name, member, arity)
                .is_some())
    }

    /// Whether a type of the last name `written` may have `name` behind a value of it proved to be what is `wanted`, or lead to
    /// it: a type of the view by that name has the one member. Asked before the file is parsed.
    ///
    /// Pinned by: `jfl-composition`'s `tests/definitions/proofs.rs` (each proof there passes it), and
    /// `tests/definitions/references.rs::should_parse_only_where_a_value_may_have_the_target_when_its_uses_are_asked`.
    pub(crate) fn may_have(
        &self,
        written: &str,
        name: &str,
        member: Member,
        arity: Option<u8>,
        wanted: Wanted,
    ) -> bool {
        self.types_named(written).iter().any(|&owner| {
            (wanted.proves() && self.may_be_of(owner, name, member, arity, wanted))
                || self.may_lead_to_a_field(owner, name, member, arity, wanted)
        })
    }

    /// Whether the member `name` behind the field `value` (`this`: behind `this.value`) may be proved to be what is
    /// `wanted`, or lead to it, in the body of `within`. Asked before the file is parsed.
    ///
    /// Pinned by: `jfl-composition`'s `tests/definitions/proofs.rs` (each proof there passes it), and
    /// `should_prove_a_use_in_both_directions_when_the_field_before_it_is_inherited` there.
    pub(crate) fn may_have_behind_field(
        &self,
        file: u32,
        within: Option<DeclId>,
        (value, this): (&str, bool),
        (name, member, arity): (&str, Member, Option<u8>),
        wanted: Wanted,
    ) -> bool {
        let types = self.types_around(file, within);
        let owner = self.type_of_value(file, &types, value, this, Above::Read);
        if wanted.leads() && self.may_lead_by_name(name) {
            let owner =
                owner.or_else(|| self.type_of_value(file, &types, value, this, Above::PassedOver));
            if owner.is_some_and(|owner| {
                self.may_lead_to_a_field(owner.hit, name, member, arity, wanted)
            }) {
                return true;
            }
        }
        if !wanted.proves() {
            return false;
        }
        owner.is_some_and(|owner| self.may_be_of(owner.hit, name, member, arity, wanted))
    }

    /// Whether the member `name` of the type `owner` is proved to be what is `wanted`, or is one of those that are offered.
    fn may_be_of(
        &self,
        owner: Hit,
        name: &str,
        member: Member,
        arity: Option<u8>,
        wanted: Wanted,
    ) -> bool {
        let members = self.members(owner, name, member);
        let takes = |&hit: &Hit| arity.is_none_or(|arity| self.applicable(hit, arity));
        if wanted.offers() {
            return members.hits.iter().any(takes);
        }
        exact(self.decide(members, member, arity)).is_some_and(|hit| wanted.is_proved(hit))
    }

    /// The type of the field `name`, seen from inside `types` as a bare name or, with `this`, behind `this`.
    fn type_of_value(
        &self,
        file: u32,
        types: &[DeclId],
        name: &str,
        this: bool,
        above: Above,
    ) -> Option<Proof> {
        let field = if this {
            let decl = *types.first()?;
            exact(field_outcome(self.members(
                Hit { file, decl },
                name,
                Member::Field,
            )))
        } else {
            self.proved_member(file, types, name, Member::Field, None)
        };
        self.type_of_field(field?, above)
    }

    /// The type that is written for `field`, proved where it is declared (JLS 6.4.1, 8.3).
    fn type_of_field(&self, field: Hit, above: Above) -> Option<Proof> {
        let summary = &self.file(field.file)?.summary;
        let declared = self.decl(field)?;
        if !matches!(declared.kind, DeclKind::Field | DeclKind::RecordComponent) {
            return None;
        }
        let signature = summary.str(declared.signature);
        if scan::may_be_lazy(signature) {
            return None;
        }
        let (names, arguments) = scan::type_of_field(signature, summary.str(declared.name))?;
        let first = *names.first()?;
        let types = self.types_around(field.file, declared.parent);
        let shadowed = types.iter().any(|&decl| {
            summary.declaration(decl).is_none_or(|d| {
                let signature = summary.str(d.signature);
                scan::declares_type_parameter(signature, summary.str(d.name), d.kind, first)
            })
        });
        let written = WrittenType {
            names: names.into_iter().map(Into::into).collect(),
            arguments,
            shadowed,
        };
        self.type_written(field.file, &types, &written, above)
    }

    /// The type that `name`, the first before a dot and no name that the callable around declares, is proved to be:
    /// no other variable of that name is in scope, which would be meant before a type (JLS 6.4.2), a field that a
    /// type around the site may inherit or a static import may name among them, and the name is a type's. A package
    /// of the name is meant after both.
    fn type_before_dot(
        &self,
        file: u32,
        types: &[DeclId],
        name: &str,
        above: Above,
    ) -> Option<Proof> {
        if !self.no_field_named(file, types, name, above) {
            return None;
        }
        self.type_named(file, types, name, above)
    }

    /// Whether what `members`, of `owner`, may lack is passed over.
    fn passes(&self, owner: Hit, members: &Members, above: Above) -> bool {
        match above {
            Above::Read => !members.outside,
            Above::Added => !members.outside || self.reads_all_above(owner),
            Above::PassedOver | Above::Imported => true,
        }
    }

    /// Whether no field of `name` can be in scope in the body of `types`: none that one of them has or may inherit,
    /// and none that a static import may name; what is not known of either only as far as `above` says.
    fn no_field_named(&self, file: u32, types: &[DeclId], name: &str, above: Above) -> bool {
        let Some(f) = self.file(file) else {
            return false;
        };
        let no_field = |owner: Hit| {
            let fields = self.members(owner, name, Member::Field);
            fields.hits.is_empty() && self.passes(owner, &fields, above)
        };
        if !types.iter().all(|&decl| no_field(Hit { file, decl })) {
            return false;
        }
        let mut imports = f.summary.imports().iter().filter(|i| i.is_static);
        imports.all(|import| {
            let written = f.summary.str(import.name);
            if import.on_demand {
                self.imported(file, written)
                    .map_or(above == Above::Imported, no_field)
            } else {
                last_segment(written) != name
            }
        })
    }

    /// The type that `written` before a variable is proved to be, seen from inside `types`.
    fn type_written(
        &self,
        file: u32,
        types: &[DeclId],
        written: &WrittenType,
        above: Above,
    ) -> Option<Proof> {
        let (first, inner) = written.names.split_first()?;
        // `var` and Lombok's `val` say no type, though the view may have one of the name.
        let last = inner.last().unwrap_or(first);
        if written.shadowed || INFERRED.contains(&&**last) {
            return None;
        }
        let mut proof = self.type_named(file, types, first, above)?;
        // Where a type was passed over the name may be another's, and other type arguments than the found one takes say that it is:
        // `Entry<K, V>` below a map. `<>` says that it takes some.
        if above != Above::Read
            && let Some(count) = written.arguments
        {
            let (summary, d) = (&self.file(proof.hit.file)?.summary, self.decl(proof.hit)?);
            let takes =
                scan::count_of_type_parameters(summary.str(d.signature), summary.str(d.name));
            if takes.is_none_or(|takes| takes == 0 || (count > 0 && takes != count)) {
                return None;
            }
        }
        for name in inner {
            let members = self.members(proof.hit, name, Member::Type);
            // A declared member type hides every inherited one.
            proof.hit = match (members.own, members.outside, members.hits.as_slice()) {
                (1, _, [one, ..]) | (0, false, [one]) => *one,
                _ => return None,
            };
        }
        Some(proof)
    }

    /// A bare field name or unqualified call: the innermost of `types` with a member of `name`
    /// owns it; a type further in whose hierarchy may hold one outside the index ends the proof. With no
    /// such member in any of them, what the file imports by a single static import.
    fn proved_member(
        &self,
        file: u32,
        types: &[DeclId],
        name: &str,
        member: Member,
        arity: Option<u8>,
    ) -> Option<Hit> {
        for &decl in types {
            let members = self.members(Hit { file, decl }, name, member);
            if !members.hits.is_empty() {
                return exact(self.decide(members, member, arity));
            }
            if members.outside {
                return None;
            }
        }
        self.statically_imported(file, name, member, arity)
    }

    /// The member `name` that the one single static import of that name in `file` imports: a static
    /// and accessible one ([`Resolver::importable`]) of the one type it names, declared there or
    /// inherited (JLS 7.5.3). It shadows what the static imports on demand have (6.4.1).
    fn statically_imported(
        &self,
        file: u32,
        name: &str,
        member: Member,
        arity: Option<u8>,
    ) -> Option<Hit> {
        let summary = &self.file(file)?.summary;
        let mut owners = summary
            .imports()
            .iter()
            .filter(|i| i.is_static && !i.on_demand)
            .filter_map(|i| summary.str(i.name).rsplit_once('.'))
            .filter(|(_, last)| *last == name);
        let ((owner, _), None) = (owners.next()?, owners.next()) else {
            return None;
        };
        let owner = self.imported(file, owner)?;
        exact(self.decide(self.members(owner, name, member), member, arity))
            .filter(|&hit| self.importable(hit, file))
    }

    fn decide(&self, members: Members, member: Member, arity: Option<u8>) -> Outcome {
        match member {
            Member::Method => self.overloads(members, arity),
            _ => field_outcome(members),
        }
    }

    /// A simple type name seen from inside `types` (innermost first): each one's member types,
    /// then its own name; the file's top-level types; its single-type imports; the type of its package beside it; and,
    /// for a test, the one in its module's main sources ([`Resolver::laid_out`]), which is likely and no proof.
    fn proved_type(&self, file: u32, types: &[DeclId], name: &str) -> Option<Proof> {
        self.type_named(file, types, name, Above::Read)
    }

    /// [`Resolver::proved_type`], or with another [`Above`] what is no proof: the one that the name means by what the view has.
    fn type_named(&self, file: u32, types: &[DeclId], name: &str, above: Above) -> Option<Proof> {
        let known = |hit| Proof {
            hit,
            evidence: Evidence::Language,
        };
        let summary = &self.file(file)?.summary;
        for &decl in types {
            let hit = Hit { file, decl };
            let members = self.members(hit, name, Member::Type);
            if members.own > 0 {
                // A declared member type hides every inherited one.
                return match members.hits.first() {
                    Some(&own) if members.own == 1 => Some(known(own)),
                    _ => None,
                };
            }
            if !self.passes(hit, &members, above) {
                return None;
            }
            match members.hits.as_slice() {
                [] => {}
                [one] => return Some(known(*one)),
                _ => return None,
            }
            if summary.declaration(decl).map(|d| summary.str(d.name)) == Some(name) {
                return Some(known(hit));
            }
        }
        let own: Vec<Hit> = self
            .types_named(name)
            .iter()
            .copied()
            .filter(|h| h.file == file && self.decl(*h).is_some_and(|d| d.parent.is_none()))
            .collect();
        if let [one] = own.as_slice() {
            return Some(known(*one));
        }
        if !own.is_empty() {
            return None;
        }
        let mut single = summary
            .imports()
            .iter()
            .filter(|i| !i.on_demand && !i.module && last_segment(summary.str(i.name)) == name);
        // An import of the name shadows the package's type (6.4.1), and a static one may import a type.
        if single.clone().next().is_some() {
            let imported = single.find_map(|import| self.imported_type(file, import, name));
            return imported.map(known);
        }
        self.beside(file, name)
            .map(known)
            .or_else(|| self.laid_out(file, name))
    }

    /// The type `name` that `import` of `file` imports, if it is a single-type import of it
    /// ([`Resolver::imported`]).
    fn imported_type(&self, file: u32, import: &Import, name: &str) -> Option<Hit> {
        let written = self.file(file)?.summary.str(import.name);
        if import.is_static || import.on_demand || import.module || last_segment(written) != name {
            return None;
        }
        self.imported(file, written)
    }
}

#[cfg(test)]
mod tests {
    use jfl_domain::Language;
    use std::sync::Arc;

    use jfl_domain::{
        Arity, ByteOffset, DeclarationInput, Digest, Modifiers, RelPath, SummaryBuilder,
        SyntaxInputs, SyntaxKey,
    };

    use super::*;
    use jfl_application::queries::snapshot::{FileEntry, Lookup, Snapshot};

    struct Zero;

    impl jfl_domain::KeyHasher for Zero {
        fn update(&mut self, _: &[u8]) {}

        fn finish(self) -> Digest {
            Digest::from_bytes([0; 32])
        }
    }

    fn range(start: u32, end: u32) -> ByteRange {
        ByteRange::new(ByteOffset::new(start), ByteOffset::new(end)).unwrap()
    }

    const A: (u32, u32) = (6, 7);
    const B: (u32, u32) = (27, 28);
    const F: (u32, u32) = (40, 41);

    /// `class A { int count; class Inner {} class B { class Inner {} void f() { count; Inner } } }`
    /// as a summary: `count` at 55, `Inner` at 62, both reference sites.
    fn snapshot() -> Snapshot {
        let mut b = SummaryBuilder::new(Language::Java);
        b.package("p").unwrap();
        let declare = |b: &mut SummaryBuilder,
                       kind: DeclKind,
                       parent: Option<DeclId>,
                       name: &str,
                       at: (u32, u32),
                       whole: (u32, u32)| {
            b.declaration(&DeclarationInput {
                kind,
                modifiers: Modifiers::empty(),
                parent,
                name,
                name_range: range(at.0, at.1),
                range: range(whole.0, whole.1),
                signature: name,
                params: &[],
                supertypes: &[],
                permits: &[],
                annotations: &[],
                javadoc: None,
            })
            .unwrap()
        };
        let a = declare(&mut b, DeclKind::Class, None, "A", A, (0, 100));
        declare(
            &mut b,
            DeclKind::Field,
            Some(a),
            "count",
            (14, 19),
            (10, 20),
        );
        declare(
            &mut b,
            DeclKind::Class,
            Some(a),
            "Inner",
            (22, 23),
            (20, 24),
        );
        let class_b = declare(&mut b, DeclKind::Class, Some(a), "B", B, (25, 90));
        declare(
            &mut b,
            DeclKind::Class,
            Some(class_b),
            "Inner",
            (30, 31),
            (29, 33),
        );
        declare(&mut b, DeclKind::Method, Some(class_b), "f", F, (35, 80));
        b.reference("count", range(55, 60), RefShape::Name, Arity(0))
            .unwrap();
        b.reference("Inner", range(62, 67), RefShape::TypeUse, Arity(0))
            .unwrap();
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
                summary: Arc::new(b.finish()),
            }],
            &crate::processors::facts,
        )
    }

    fn site(snapshot: &Snapshot, at: usize) -> ReferenceSite {
        *snapshot
            .file(0)
            .unwrap()
            .summary
            .references()
            .get(at)
            .unwrap()
    }

    fn in_body() -> Vec<Around> {
        vec![
            Around::Code,
            Around::CallableBody(range(F.0, F.1)),
            Around::TypeBody(range(B.0, B.1)),
            Around::TypeBody(range(A.0, A.1)),
            Around::Unit,
        ]
    }

    fn proved(
        snapshot: &Snapshot,
        at: usize,
        form: SiteForm,
        around: Vec<Around>,
    ) -> Option<String> {
        let lookup = Lookup::new(snapshot, None);
        let resolver = Resolver(&lookup);
        let syntax = JavaSiteSyntax {
            form,
            around,
            shadowed: false,
            qualifier: None,
            chain: None,
        };
        let hit = resolver.prove(0, &site(snapshot, at), &syntax)?.hit;
        Some(snapshot.qualified(hit))
    }

    #[test]
    fn should_prove_the_outer_field_and_the_inner_type_when_the_frames_are_allowed() {
        // given
        let snapshot = snapshot();
        // when
        let field = proved(&snapshot, 0, SiteForm::Name, in_body());
        let ty = proved(&snapshot, 1, SiteForm::Type, in_body());
        // then: `count` from B's enclosing A; `Inner` B's own member type
        assert_eq!(field.as_deref(), Some("p.A.count"));
        assert_eq!(ty.as_deref(), Some("p.A.B.Inner"));
    }

    #[test]
    fn should_resolve_from_the_enclosing_type_when_the_site_is_in_a_header() {
        // given: `Inner` in B's header, whose scope is A's body (JLS 6.3, the review's N3)
        let snapshot = snapshot();
        let header = vec![
            Around::Code,
            Around::TypeHeader(range(B.0, B.1)),
            Around::TypeBody(range(A.0, A.1)),
            Around::Unit,
        ];
        // when
        let ty = proved(&snapshot, 1, SiteForm::Type, header);
        // then
        assert_eq!(ty.as_deref(), Some("p.A.Inner"));
    }

    #[test]
    fn should_prove_nothing_when_any_frame_or_fact_is_off_the_allowlist() {
        // given
        let snapshot = snapshot();
        let lookup = Lookup::new(&snapshot, None);
        let resolver = Resolver(&lookup);
        let count = site(&snapshot, 0);
        let with = |around: Vec<Around>, form: SiteForm, shadowed: bool| JavaSiteSyntax {
            form,
            around,
            shadowed,
            qualifier: None,
            chain: None,
        };
        let mut denied = in_body();
        denied.insert(1, Around::Denied("lambda_expression"));
        let mut no_unit = in_body();
        no_unit.pop();
        let mut swapped = in_body();
        swapped.swap(2, 3);
        let initializer = vec![
            Around::Code,
            Around::TypeBody(range(B.0, B.1)),
            Around::TypeBody(range(A.0, A.1)),
            Around::Unit,
        ];
        let mut other_callable = in_body();
        if let Some(frame) = other_callable.get_mut(1) {
            *frame = Around::CallableBody(range(14, 19));
        }
        let mut header_of_field = in_body();
        if let Some(frame) = header_of_field.get_mut(1) {
            *frame = Around::FieldHeader;
        }
        // when
        let refused = [
            with(in_body(), SiteForm::Name, true),
            with(denied, SiteForm::Name, false),
            with(no_unit, SiteForm::Name, false),
            with(swapped, SiteForm::Name, false),
            with(initializer, SiteForm::Name, false),
            with(other_callable, SiteForm::Name, false),
            with(in_body(), SiteForm::Call, false),
            with(in_body(), SiteForm::Other, false),
            with(header_of_field, SiteForm::Name, false),
        ]
        .map(|syntax| resolver.prove(0, &count, &syntax));
        // then: shadowed, a denied node, no unit, types out of order, an initializer, a frame
        // naming no callable, a form the summary's shape contradicts, another form, a bare
        // name in a field's header
        assert_eq!(refused, [None; 9]);
    }
}
