//! The field that a call of an accessor of Lombok's reads or sets (PROJ-06): where `order.getTotal()` leads, though no
//! source writes the method.
//!
//! **It proves nothing.** The call binds to the method, not to the field, and where Lombok does not run there is no method. So
//! what is found here is only ever `possible`, as likely, and says that Lombok writes it.
//!
//! **Two questions about Lombok's accessors are kept apart, for they fail in opposite ways.**
//!
//! - *Which may be there?* [`Resolver::may_add`] has the widest answer: every name of any version, whatever keeps Lombok from
//!   writing it. A proof stands only where that says no.
//! - *Which surely is, where Lombok runs, and is what the call means?* This module has the narrowest: the exact names of Lombok
//!   1.18.38, with each condition below met by all that the view can tell. Where one is not, nothing is led to.
//!
//! From the type that is asked up through its superclasses, a class with the field leads to it where:
//!
//! - that type is the one around a bare call or behind `this`, or the one of the value or type before the dot, found as for a
//!   written member;
//! - no class before it writes a method of the name that takes the call's arguments, or may have been given one of the name;
//! - the class writes none that keeps Lombok from writing it ([`stops_accessor`]), and no other field whose accessor may be the
//!   same;
//! - each annotation that decides is Lombok's: no type of the view has its name there, and the file imports it;
//! - the level that it asks for reaches the call;
//! - for a setter, no other method of the name above takes as many arguments, for the call may mean that one. A getter needs none: it
//!   overrides the written one, and a method that takes no arguments goes before one that may;
//! - a field is neither written `final` nor made so, by `@FieldDefaults` or `@Value` on the class, for a setter; for `@With` it is not written
//!   so, and where it is made so it has no value, for Lombok leaves such a one out;
//! - no `lombok.config` changes accessors or is unknown, the file's use of Lombok is worked out, and no style but `fluent` is asked for.
//!
//! **A type above that is not in the view** may hold a nested type by the name of the annotation or of the value's type, or a setter
//! that takes another type. The first two are passed over, and so is the setter of an interface, which seldom has one; the answer then
//! says that a type above was not read. Below a class that is not read, no setter is led to. Nor is a type passed over where the type
//! arguments before the value are not as many as the found class takes: `Entry<K, V>` below a map, or `<>` where it takes none. A nested type that Lombok may add
//! (`@Builder`) is passed over too, and the answer says that instead. So is a field that a type above or a static import that is not read may
//! have by the name of the type before the dot (`Order` of `Order.builder()`).
//!
//! Pinned by: `jfl-composition`'s `tests/definitions/accessors.rs`, each case held against javac with Lombok.

use std::collections::BTreeSet;

use jfl_application::accessors::{
    Naming, accessor_of, fields_of_accessor, is_accessor_of, may_be_accessor, share_a_name,
    stops_accessor,
};
use jfl_application::queries::snapshot::{Hit, Subtype};
use jfl_application::resolver::{
    Accessed, Accessor, AccessorNames, AddedMembers, OVERRIDE_NOT_PROVED, Reach,
};
use jfl_application::scope_facts::java::{JavaSiteSyntax, SiteForm};
use jfl_domain::{
    DeclId, DeclKind, Declaration, Evidence, Import, Modifiers, ReferenceSite, last_segment,
};

use super::builders::is_start;
use super::prove::{Above, Construct, Placed, Wanted};
use super::{MAX_DEPTH, Member, PRIMITIVES, Resolver, TypeBinding, Unproved};
use crate::scan;

/// Where a call of a name leads from one type up.
enum Led {
    /// To the accessor of this field.
    To(Found),
    /// To a method that is written, or no further for want of budget.
    Stopped,
    /// To nothing that is known here.
    Nowhere,
}

/// The field that a call leads to, or what else a builder's leads to ([`super::builders`]).
pub(super) struct Found {
    pub(super) field: Hit,
    /// The method and the annotation that asks for it.
    pub(super) how: String,
    pub(super) passed: Passed,
    pub(super) level: Level,
    /// What the type of the value before the call rests on.
    pub(super) evidence: Evidence,
}

/// What was passed over that may give the call another meaning, the worst last.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Passed {
    Nothing,
    /// A nested type that Lombok may add to one of the view, by the name of the value's type.
    Added,
    /// A type above that is not in the view.
    Unread,
    /// A static import from a type that is not in the view.
    Imported,
}

impl Resolver<'_, '_> {
    /// The field whose accessor the call at `site` of `file` is of, where `syntax` places it on the allowlist of
    /// [`Resolver::prove`]. Asked where nothing is proved.
    pub(crate) fn accessed(
        &self,
        file: u32,
        site: &ReferenceSite,
        syntax: &JavaSiteSyntax,
    ) -> Option<Accessed> {
        let behind = matches!(
            syntax.form,
            SiteForm::MemberCall | SiteForm::ThisCall | SiteForm::ChainedCall
        );
        if syntax.shadowed && !behind {
            return None;
        }
        let arity = site.shape.has_arity().then_some(site.arity.0)?;
        let name = self.file(file)?.summary.str(site.name);
        if syntax.chain.is_none() && !self.may_lead_by_name(name) {
            return None;
        }
        let placed = self.place(file, site, syntax)?;
        let found = match placed.construct {
            Construct::ChainedCallInBody => {
                self.accessed_in_chain(file, &placed, syntax, name, arity)
            }
            Construct::CallInBody => self
                .accessed_start_around(file, &placed, name, arity)
                .or_else(|| self.accessed_around(file, &placed, name, arity)),
            Construct::ThisCallInBody | Construct::MemberCallInBody => {
                let from = Site {
                    file,
                    types: &placed.types,
                };
                let (owner, passed, evidence) = if placed.construct == Construct::ThisCallInBody {
                    let decl = *placed.types.first()?;
                    (Hit { file, decl }, Passed::Nothing, Evidence::Language)
                } else {
                    self.owner_before(file, &placed, syntax)?
                };
                let found = self
                    .accessed_start(owner, name, arity)
                    .or_else(|| self.accessed_of(owner, name, arity, from));
                found.map(|found| Found {
                    passed: found.passed.max(passed),
                    evidence,
                    ..found
                })
            }
            _ => None,
        };
        let found = found.filter(|_| !self.cut())?;
        let passed = match found.passed {
            Passed::Nothing => "",
            Passed::Added => ", a type that Lombok may add not ruled out",
            Passed::Unread => ", a type above not read",
            Passed::Imported => ", a static import not read",
        };
        Some(Accessed {
            field: found.field,
            how: found.how + passed,
            evidence: found.evidence,
        })
    }

    /// The type of what is before the site's dot, or before a chain's first call, what was passed over in finding it,
    /// and what it rests on.
    pub(super) fn owner_before(
        &self,
        file: u32,
        placed: &Placed,
        syntax: &JavaSiteSyntax,
    ) -> Option<(Hit, Passed, Evidence)> {
        let each = [
            (Above::Read, Passed::Nothing),
            (Above::Added, Passed::Added),
            (Above::PassedOver, Passed::Unread),
            (Above::Imported, Passed::Imported),
        ];
        each.into_iter().find_map(|(above, passed)| {
            let owner = self.type_before(file, placed, syntax, above)?;
            Some((owner.hit, passed, owner.evidence))
        })
    }

    /// How the calls are written that lead to `field`: what [`Resolver::accessed`] may find it from, on a value of its class or of one
    /// below. What stops an accessor in the class stops it below too, and nothing starts one there.
    pub(crate) fn accessors(&self, field: Hit) -> AccessorNames {
        let mut none = AccessorNames::default();
        let is_field =
            |d: &&Declaration| matches!(d.kind, DeclKind::Field | DeclKind::RecordComponent);
        let Some(d) = self.decl(field).filter(is_field) else {
            return none;
        };
        let added = self.added_members(field.file);
        none.possible = !matches!(added, AddedMembers::None)
            && self.asks_for_accessors(field.file, [Some(field.decl), d.parent]);
        let worked_out = matches!(added, AddedMembers::To(_));
        let (Some(f), Some(parent)) = (self.file(field.file).filter(|_| worked_out), d.parent)
        else {
            return none;
        };
        let (named, class) = (
            f.summary.str(d.name),
            Hit {
                file: field.file,
                decl: parent,
            },
        );
        let mut members: Vec<Accessor> = Vec::new();
        for naming in [
            Naming::Custom,
            Naming::OfBoolean,
            Naming::Fluent,
            Naming::With,
            Naming::WithOfBoolean,
        ] {
            for (sets, arity) in [(false, 0), (true, 1)] {
                if !sets && matches!(naming, Naming::With | Naming::WithOfBoolean) {
                    continue;
                }
                let name = accessor_of(named, naming, sets);
                if members.iter().any(|m| m.name == name && m.arity == arity) {
                    continue;
                }
                let found = self.accessor_in(class, class, &name, arity, None);
                if let Some(found) = found.filter(|found| found.field == field) {
                    let reach = match found.level {
                        Level::Public | Level::Protected => Reach::View,
                        Level::Package => Reach::Package,
                        Level::Private => Reach::File,
                    };
                    members.push(Accessor { name, arity, reach });
                }
            }
        }
        if self.is_set_by_a_builder(field) {
            // A setter that `fluent` calls alike.
            members.retain(|m| !(m.name == named && m.arity == 1));
            members.push(Accessor {
                name: named.to_owned(),
                arity: 1,
                reach: Reach::View,
            });
        }
        let owners = (!members.is_empty()).then(|| self.named_below(class));
        AccessorNames {
            possible: none.possible,
            members,
            owners: owners.flatten(),
        }
    }

    /// Whether one of `written`, a field and its class, has an annotation that is called as one of Lombok's that write accessors. By
    /// the text of its file alone: what else is read, or not yet, changes nothing.
    fn asks_for_accessors(&self, file: u32, written: [Option<DeclId>; 2]) -> bool {
        let Some(f) = self.file(file) else {
            return true;
        };
        // Another library's `@Value` stands on fields, and Lombok's on a class alone.
        let on_a_field = &["Getter", "Setter", "With"][..];
        let on_a_class = &["Getter", "Setter", "With", "Data", "Value", "Builder"][..];
        let asks = |(id, features): (Option<DeclId>, &[&str])| {
            let declared = id.and_then(|id| f.summary.declaration(id));
            let header = declared.map_or("", |d| f.summary.str(d.signature));
            scan::annotations(header).is_none_or(|all| {
                all.into_iter()
                    .any(|(name, _)| features.contains(&last_segment(name)))
            })
        };
        let [field, class] = written;
        asks((field, on_a_field)) || asks((class, on_a_class))
    }

    /// The simple name of `class` and of each type whose supertypes write one of these; `None` where the budget ends first.
    fn named_below(&self, class: Hit) -> Option<BTreeSet<String>> {
        let name = |hit: Hit| Some(self.file(hit.file)?.summary.str(self.decl(hit)?.name));
        let (mut names, mut next) = (BTreeSet::new(), vec![name(class)?]);
        while let Some(at) = next.pop() {
            if !names.insert(at.to_owned()) {
                continue;
            }
            for below in self.subtypes_named(at) {
                if !self.step() {
                    return None;
                }
                // A local one is named in its own file alone, which names what it extends.
                if let Subtype::Declared(hit) = below {
                    next.extend(name(hit));
                }
            }
        }
        Some(names)
    }

    /// Whether a call `name` on a value of the type `owner` leads to a field that is `wanted`. Asked before the file is parsed.
    pub(crate) fn may_lead_to_a_field(
        &self,
        owner: Hit,
        name: &str,
        member: Member,
        arity: Option<u8>,
        wanted: Wanted,
    ) -> bool {
        wanted.leads()
            && member == Member::Method
            && arity.is_some_and(|arity| {
                let of_a_field = || {
                    self.may_be_of_a_field(name)
                        && matches!(self.led(owner, name, arity, None), Led::To(found) if wanted.is_led_to(found.field))
                };
                let start = self.accessed_start(owner, name, arity);
                start.is_some_and(|found| wanted.is_led_to(found.field)) || of_a_field()
            })
    }

    /// Whether a call `name` in one of the types of `file` leads to a field that is `wanted`. Asked before the file is parsed.
    pub(crate) fn may_lead_around(
        &self,
        file: u32,
        name: &str,
        member: Member,
        arity: Option<u8>,
        wanted: Wanted,
    ) -> bool {
        wanted.leads()
            && self.may_lead_by_name(name)
            && self.file(file).is_some_and(|f| {
                f.summary.declarations().any(|(decl, d)| {
                    d.kind.is_type()
                        && self.may_lead_to_a_field(Hit { file, decl }, name, member, arity, wanted)
                })
            })
    }

    /// Whether a call `name` may lead anywhere, whatever it is on.
    pub(super) fn may_lead_by_name(&self, name: &str) -> bool {
        is_start(name) || self.may_be_of_a_field(name)
    }

    /// Whether a file that uses Lombok writes a field that a method `name` may be the accessor of. Most calls have none, and nothing is walked for them.
    pub(super) fn may_be_of_a_field(&self, name: &str) -> bool {
        fields_of_accessor(name).any(|field| {
            self.declarations_named(&field).iter().any(|&hit| {
                matches!(self.added_members(hit.file), AddedMembers::To(_))
                    && self.decl(hit).is_some_and(|d| d.kind == DeclKind::Field)
            })
        })
    }

    /// The field that a bare call leads to: the innermost type around it with a method of the name has it (JLS 15.12.1).
    fn accessed_around(&self, file: u32, placed: &Placed, name: &str, arity: u8) -> Option<Found> {
        for &decl in &placed.types {
            let around = Hit { file, decl };
            match self.led(
                around,
                name,
                arity,
                Some(Site {
                    file,
                    types: &placed.types,
                }),
            ) {
                Led::To(found) => return Some(found),
                Led::Stopped => return None,
                Led::Nowhere => {}
            }
            let members = self.members(around, name, Member::Method);
            if members.outside || !members.hits.is_empty() {
                return None;
            }
        }
        None
    }

    pub(super) fn accessed_of(
        &self,
        owner: Hit,
        name: &str,
        arity: u8,
        from: Site<'_>,
    ) -> Option<Found> {
        match self.led(owner, name, arity, Some(from)) {
            Led::To(found) => Some(found),
            Led::Stopped | Led::Nowhere => None,
        }
    }

    fn led(&self, owner: Hit, name: &str, arity: u8, from: Option<Site<'_>>) -> Led {
        let mut at = owner;
        for _ in 0..=MAX_DEPTH {
            if !self.step() {
                return Led::Stopped;
            }
            let written = self.declared(at, name, Member::Method);
            if written.iter().any(|&hit| self.applicable(hit, arity)) {
                return Led::Stopped;
            }
            if let Some(found) = self.accessor_in(owner, at, name, arity, from) {
                return Led::To(found);
            }
            if self.may_add(at, DeclKind::Method, name) {
                return Led::Stopped;
            }
            match self.superclass(at) {
                Some(up) => at = up,
                None => return Led::Nowhere,
            }
        }
        Led::Stopped
    }

    /// The class of the view that `class` extends, if it is bound. One that is not in the view ends the way up.
    pub(super) fn superclass(&self, class: Hit) -> Option<Hit> {
        let summary = &self.file(class.file)?.summary;
        let scope = self.around(class);
        let written = summary.list(self.decl(class)?.supertypes);
        written
            .filter_map(
                |name| match self.resolve_written(class.file, &scope, name, 1) {
                    TypeBinding::Found(up) => Some(up),
                    TypeBinding::Unproved(..) | TypeBinding::Outside => None,
                },
            )
            .find(|&up| self.decl(up).is_some_and(|d| d.kind == DeclKind::Class))
    }

    /// The one field that `class` itself writes whose accessor, where Lombok runs, is surely named `name` and takes `arity` arguments, for a call
    /// on a value of `owner` that stands at `from`.
    fn accessor_in(
        &self,
        owner: Hit,
        class: Hit,
        name: &str,
        arity: u8,
        from: Option<Site<'_>>,
    ) -> Option<Found> {
        let sets = match arity {
            0 => false,
            1 => true,
            _ => return None,
        };
        let (field, written) = self.accessor_written_in(class, name, sets)?;
        if from.is_some_and(|from| !self.reaches(written.level, owner, class, from)) {
            return None;
        }
        let above = if sets {
            self.another_above(owner, class, name, arity)?
        } else {
            false
        };
        Some(Found {
            field,
            how: self.how(field, &written, sets)?,
            passed: if written.unread || above {
                Passed::Unread
            } else {
                Passed::Nothing
            },
            level: written.level,
            evidence: Evidence::Language,
        })
    }

    /// The one field that `class` itself writes whose getter, or setter where it `sets`, is surely named `name` where Lombok runs.
    fn accessor_written_in(&self, class: Hit, name: &str, sets: bool) -> Option<(Hit, WrittenFor)> {
        if !self.names_accessors_by_custom(class.file) {
            return None;
        }
        let summary = &self.file(class.file)?.summary;
        let features: &[Asks] = if sets {
            &[Asks::Setter, Asks::With]
        } else {
            &[Asks::Getter]
        };
        let mut found = self.children(class).flat_map(|field| {
            let each = features.iter();
            each.filter_map(move |&asks| Some((field, self.written_for(class, field, name, asks)?)))
        });
        let ((field, written), None) = (found.next()?, found.next()) else {
            return None;
        };
        let named = summary.str(self.decl(field)?.name);
        let beside = self.children(class).any(|hit| {
            self.decl(hit).is_some_and(|d| {
                let other = summary.str(d.name);
                match d.kind {
                    DeclKind::Method => {
                        stops_accessor(other, named, written.naming, sets)
                            && self.applicable(hit, u8::from(sets))
                    }
                    DeclKind::Field => hit != field && share_a_name(other, named),
                    _ => false,
                }
            })
        });
        (!beside).then_some((field, written))
    }

    /// Whether what Lombok adds to the types of `file` is worked out, and no setting changes how it names what it writes for a field.
    pub(super) fn names_accessors_by_custom(&self, file: u32) -> bool {
        matches!(self.added_members(file), AddedMembers::To(_))
            && !self.may_change_accessors()
            && !self.declares_packages_in("lombok")
    }

    /// The accessor of `field` in words.
    fn how(&self, field: Hit, written: &WrittenFor, sets: bool) -> Option<String> {
        let named = self.file(field.file)?.summary.str(self.decl(field)?.name);
        let what = match written.naming {
            Naming::With | Naming::WithOfBoolean => "`with` method",
            _ if sets => "setter",
            _ => "getter",
        };
        Some(format!(
            "Lombok's {what} of `{named}`, from `@{}`",
            written.by
        ))
    }

    /// The field whose accessor implements or overrides `method` in the class `class`, which may inherit it from a class that has nothing
    /// to do with the method's type. The nearest class that has the method decides, as for a call. No other method of the name above matters,
    /// as it does for a call: what is asked is which method takes the place of this one, and a setter of another type takes none. So a
    /// setter may be found below a class that is not in the view, and says so: that of a primitive, or where the method takes a variable of its
    /// type's. Any other type may be a nested one of that class, so the two are not known to be the same and nothing is found.
    ///
    /// Pinned by: `jfl-composition`'s `tests/definitions/accessor_implementations.rs`.
    pub(crate) fn implemented_by(&self, class: Hit, method: Hit) -> Option<Accessed> {
        let (d, summary) = (self.decl(method)?, &self.file(method.file)?.summary);
        let sets = match d.params.len {
            0 => false,
            1 => true,
            _ => return None,
        };
        let name = summary.str(d.name);
        let fixed = [Modifiers::STATIC, Modifiers::PRIVATE, Modifiers::FINAL];
        if fixed.into_iter().any(|m| d.modifiers.contains(m)) || !self.may_be_of_a_field(name) {
            return None;
        }
        let mut at = class;
        for _ in 0..=MAX_DEPTH {
            if !self.step() {
                return None;
            }
            // The method itself is one too, where its class is reached.
            let written = self.declared(at, name, Member::Method);
            if written
                .iter()
                .any(|&hit| self.applicable(hit, u8::from(sets)))
            {
                return None;
            }
            if let Some((field, written)) = self.accessor_written_in(at, name, sets) {
                let same_type = !sets || self.takes_the_type_of(method, field)?;
                let takes_its_place = !self.decl(field)?.modifiers.contains(Modifiers::STATIC)
                    && self.may_override(written.level, at, method);
                if !takes_its_place || self.cut() {
                    return None;
                }
                let mut how = self.how(field, &written, sets)?;
                if written.unread {
                    how.push_str(", a type above not read");
                }
                if !same_type {
                    how.push_str(OVERRIDE_NOT_PROVED);
                }
                return Some(Accessed {
                    field,
                    how,
                    evidence: Evidence::Language,
                });
            }
            if self.may_add(at, DeclKind::Method, name) {
                return None;
            }
            at = self.superclass(at)?;
        }
        None
    }

    /// Whether a method of `class` with `level` may take the place of `method` (JLS 8.4.8.1, 8.4.8.3).
    fn may_override(&self, level: Level, class: Hit, method: Hit) -> bool {
        let Some(d) = self.decl(method) else {
            return false;
        };
        let of = d.parent.and_then(|decl| {
            self.decl(Hit {
                file: method.file,
                decl,
            })
        });
        let of_interface =
            of.is_some_and(|of| matches!(of.kind, DeclKind::Interface | DeclKind::Annotation));
        if of_interface || d.modifiers.contains(Modifiers::PUBLIC) {
            level == Level::Public
        } else if d.modifiers.contains(Modifiers::PROTECTED) {
            matches!(level, Level::Public | Level::Protected)
        } else {
            level != Level::Private && self.package(class.file) == self.package(method.file)
        }
    }

    /// Whether the one parameter of `method` surely has the type of `field`: not where it is a type variable of the method's own type, for
    /// which type that is below is not read. `None` where it has another, or may have.
    fn takes_the_type_of(&self, method: Hit, field: Hit) -> Option<bool> {
        let written = |hit: Hit| Some((&self.file(hit.file)?.summary, self.decl(hit)?));
        let ((of_field, f), (of_method, m)) = (written(field)?, written(method)?);
        let named = of_field.str(f.name);
        let (names, _) = scan::type_of_field(of_field.str(f.signature), named)?;
        let (params, names) = (self.params(method), names.join("."));
        let ([param], Some(owner)) = (params.as_slice(), m.parent) else {
            return None;
        };
        // The tables have a type variable as what bounds it.
        let signature = of_method.str(m.signature);
        let written = scan::written_parameters(signature, of_method.str(m.name))?;
        let generic = of_method.declaration(owner).is_some_and(|d| {
            let (signature, name) = (of_method.str(d.signature), of_method.str(d.name));
            let is_variable =
                |of: &String| scan::declares_type_parameter(signature, name, d.kind, of);
            written.types.first().is_some_and(is_variable)
        });
        if generic {
            let may_be = written.own.is_empty() && !PRIMITIVES.contains(&names.as_str());
            return may_be.then_some(false);
        }
        (*param == names && self.same_type(method, field, param, 0)).then_some(true)
    }

    /// `None` where a value of `owner` may have a method `name` that takes `arity` arguments beside the one that Lombok writes into
    /// `class`: written anywhere, written by Lombok above, or of a class that is not in the view. Else whether an interface is
    /// not.
    fn another_above(&self, owner: Hit, class: Hit, name: &str, arity: u8) -> Option<bool> {
        let written = self.members(owner, name, Member::Method).hits;
        if written.iter().any(|&hit| self.applicable(hit, arity)) {
            return None;
        }
        let mut at = class;
        for _ in 0..=MAX_DEPTH {
            let Some(up) = self.superclass(at) else {
                return self.passes_over_interfaces(owner);
            };
            if !self.step() || self.may_add(up, DeclKind::Method, name) {
                return None;
            }
            at = up;
        }
        None
    }

    /// Whether every type above `class` is in the view.
    pub(super) fn reads_all_above(&self, class: Hit) -> bool {
        self.passes_over_interfaces(class) == Some(false)
    }

    /// Whether an interface above `owner` is not in the view; `None` where a class is not.
    fn passes_over_interfaces(&self, owner: Hit) -> Option<bool> {
        let (mut next, mut seen, mut unread) = (vec![owner], BTreeSet::new(), false);
        while let Some(at) = next.pop() {
            if !seen.insert(at) {
                continue;
            }
            if !self.step() {
                return None;
            }
            let (summary, d) = (&self.file(at.file)?.summary, self.decl(at)?);
            let scope = self.around(at);
            let extends = d.kind == DeclKind::Class
                && scan::extends(summary.str(d.signature), summary.str(d.name)).unwrap_or(true);
            for (i, written) in summary.list(d.supertypes).enumerate() {
                match self.resolve_written(at.file, &scope, written, 1) {
                    TypeBinding::Found(up) => next.push(up),
                    // The class that is extended is written first.
                    _ if extends && i == 0 => return None,
                    TypeBinding::Unproved(up, _) => {
                        unread = true;
                        next.extend(up);
                    }
                    TypeBinding::Outside => unread = true,
                }
            }
        }
        Some(unread)
    }

    /// Whether `level` lets the call at `from` reach the method of `class` on a value of `owner` (JLS 6.6).
    fn reaches(&self, level: Level, owner: Hit, class: Hit, from: Site<'_>) -> bool {
        let same_package = || {
            let package = self.package(class.file);
            self.package(from.file) == package
        };
        match level {
            Level::Public => true,
            // Any class that inherits it reaches it on itself.
            Level::Protected => {
                same_package() || from.types.contains(&owner.decl) && from.file == owner.file
            }
            Level::Package => {
                let mut at = owner;
                let package = self.package(class.file);
                for _ in 0..=MAX_DEPTH {
                    if self.package(at.file) != package {
                        return false;
                    }
                    if at == class {
                        return same_package();
                    }
                    match self.superclass(at) {
                        Some(up) => at = up,
                        None => return false,
                    }
                }
                false
            }
            Level::Private => {
                owner == class
                    && from.file == class.file
                    && self.enclosing_of(class).last() == from.types.last()
            }
        }
    }

    /// How Lombok writes the method `name` of the field at `field` of `class` that the feature `asks` for, if it does.
    fn written_for(&self, class: Hit, field: Hit, name: &str, asks: Asks) -> Option<WrittenFor> {
        let (sets, withs) = (asks != Asks::Getter, asks == Asks::With);
        let summary = &self.file(class.file)?.summary;
        let (owner, declared) = (self.decl(class)?, self.decl(field)?);
        let named = summary.str(declared.name);
        if declared.kind != DeclKind::Field
            || !(name == named
                || may_be_accessor(name, named, false)
                || withs && name.starts_with("with"))
        {
            return None;
        }
        if !matches!(owner.kind, DeclKind::Class | DeclKind::Enum)
            || (sets && declared.modifiers.contains(Modifiers::FINAL))
        {
            return None;
        }
        // More than `;` after the name: a value, or what is read as one here, the next name of the same declaration.
        let name_ends = declared.name_range.end().get();
        let has_value = declared.range.end().get() > name_ends.saturating_add(1);
        let around = self.enclosing_of(class);
        let mut unread = false;
        // The annotations of Lombok's of the field, its class and each type around that.
        let mut headers = Vec::new();
        for (i, id) in core::iter::once(field.decl)
            .chain(around.iter().copied())
            .enumerate()
        {
            // Lombok looks for the annotation of a type among the type's own members too.
            let scope = around.get(i.saturating_sub(1)..).unwrap_or(&[]);
            let header = summary.str(summary.declaration(id)?.signature);
            let mut of = Vec::new();
            for (written, arguments) in scan::annotations(header)? {
                let last = last_segment(written);
                // They make fields `final`, whoever's they are. `@With` makes a new object, which only one with a value stops.
                if (asks == Asks::Setter || withs && has_value)
                    && i == 1
                    && matches!(last, "FieldDefaults" | "Value")
                {
                    return None;
                }
                // Another library's `@Value` stands on fields.
                let value = (i == 1).then_some("Value");
                let mut features = [asks.name(), "Data", "Accessors"].into_iter().chain(value);
                let feature = features.find(|f| *f == last);
                if let Some(feature) = feature {
                    unread |= self.is_lomboks(class.file, scope, written, feature)?;
                    of.push((feature, arguments));
                }
            }
            headers.push(of);
        }
        let mut styles = headers
            .iter()
            .flatten()
            .filter(|(feature, _)| *feature == "Accessors");
        let fluent = match (styles.next(), styles.next()) {
            (None, _) => false,
            (Some((_, arguments)), None) => is_fluent(arguments)?,
            _ => return None,
        };
        let written = scan::type_of_field(summary.str(declared.signature), named);
        let boolean = written.is_some_and(|(names, _)| names == ["boolean"]);
        let naming = match (withs, fluent, boolean) {
            (true, _, true) => Naming::WithOfBoolean,
            (true, _, false) => Naming::With,
            (false, true, _) => Naming::Fluent,
            (false, false, true) => Naming::OfBoolean,
            (false, false, false) => Naming::Custom,
        };
        if !is_accessor_of(name, named, naming, sets) {
            return None;
        }
        let of = |i: usize, feature: &str| {
            let mut all = headers.get(i)?.iter();
            all.find(|(f, _)| *f == feature)
                .map(|(_, arguments)| *arguments)
        };
        let by_class = !declared.modifiers.contains(Modifiers::STATIC) && !named.starts_with('$');
        if withs && !by_class {
            return None;
        }
        let (by, level) = if let Some(arguments) = of(0, asks.name()) {
            (asks.name(), Level::of(arguments)?)
        } else if !by_class {
            return None;
        } else if let Some(arguments) = of(1, asks.name()) {
            (asks.name(), Level::of(arguments)?)
        } else {
            let mut others = match asks {
                Asks::Getter => &["Data", "Value"][..],
                Asks::Setter => &["Data"],
                Asks::With => &[],
            }
            .iter();
            (
                *others.find(|feature| of(1, feature).is_some())?,
                Level::Public,
            )
        };
        Some(WrittenFor {
            by,
            level,
            naming,
            unread,
        })
    }

    /// Whether a type above any of `scope` in `file` was passed over in finding that the annotation `written` there is Lombok's
    /// `feature`; `None` where it may be another: a type of the view has the name there, or the file does not import Lombok's.
    pub(super) fn is_lomboks(
        &self,
        file: u32,
        scope: &[DeclId],
        written: &str,
        feature: &str,
    ) -> Option<bool> {
        let package = match feature {
            "Accessors" => "lombok.experimental",
            _ => "lombok",
        };
        let of_lombok = |name: &str| name.rsplit_once('.') == Some((package, feature));
        let whole = of_lombok(written) && self.types_named("lombok").is_empty();
        if !(whole || written == feature) {
            return None;
        }
        let unread = match self.resolve_written(file, scope, written, 0) {
            TypeBinding::Outside => false,
            // Lombok adds no annotation: only a type that is not read may hold one.
            TypeBinding::Unproved(hits, Unproved::Supertype) if hits.is_empty() => {
                let mut types = scope.iter();
                types.any(|&decl| !self.reads_all_above(Hit { file, decl }))
            }
            _ => return None,
        };
        let summary = &self.file(file)?.summary;
        let name = |import: &Import| summary.str(import.name);
        let mut imports = summary.imports().iter().filter(|import| !import.is_static);
        let single = |import: &&Import| {
            !import.on_demand && !import.module && last_segment(name(import)) == feature
        };
        let imported = match imports.clone().find(single) {
            Some(import) => of_lombok(name(import)),
            None => imports.any(|import| import.on_demand && name(import) == package),
        };
        (whole || imported).then_some(unread)
    }
}

/// Where a call stands: its file and the types around it, innermost first.
#[derive(Clone, Copy)]
pub(super) struct Site<'a> {
    pub(super) file: u32,
    pub(super) types: &'a [DeclId],
}

/// The features that ask for one accessor of a field each.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Asks {
    Getter,
    Setter,
    With,
}

impl Asks {
    const fn name(self) -> &'static str {
        match self {
            Self::Getter => "Getter",
            Self::Setter => "Setter",
            Self::With => "With",
        }
    }
}

/// How Lombok writes an accessor.
struct WrittenFor {
    /// The annotation that asks for it.
    by: &'static str,
    level: Level,
    naming: Naming,
    /// Whether a type above that is not in the view may hold another annotation of the name.
    unread: bool,
}

/// Who may call a method that Lombok writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Level {
    Public,
    Protected,
    Package,
    Private,
}

impl Level {
    /// What the `arguments` of `@Getter` or `@Setter` ask for; `None` where no method is, or it is not known.
    fn of(arguments: &str) -> Option<Self> {
        let words = arguments.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '$'));
        let mut levels = words.filter_map(|word| match word {
            "PUBLIC" => Some(Some(Self::Public)),
            "PROTECTED" => Some(Some(Self::Protected)),
            "PACKAGE" | "MODULE" => Some(Some(Self::Package)),
            "PRIVATE" => Some(Some(Self::Private)),
            "NONE" => Some(None),
            _ => None,
        });
        match (levels.next(), levels.next()) {
            (Some(level), None) => level,
            (None, _) => {
                let arguments = arguments.trim_start();
                let others = ["onMethod", "onParam", "lazy"];
                let public =
                    arguments.is_empty() || others.iter().any(|o| arguments.starts_with(o));
                public.then_some(Self::Public)
            }
            _ => None,
        }
    }
}

/// Whether the `arguments` of an `@Accessors` ask for names that are the field's alone; `None` for another style.
pub(super) fn is_fluent(arguments: &str) -> Option<bool> {
    let mut fluent = false;
    for argument in arguments
        .split(',')
        .map(str::trim)
        .filter(|a| !a.is_empty())
    {
        let (key, value) = argument.split_once('=')?;
        match (key.trim(), value.trim()) {
            ("fluent", "true") => fluent = true,
            ("fluent", "false") | ("chain" | "makeFinal", _) => {}
            _ => return None,
        }
    }
    Some(fluent)
}
