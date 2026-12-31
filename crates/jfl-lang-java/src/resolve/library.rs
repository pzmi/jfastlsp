//! What the cached JARs say of the library types above a use (PROJ-11): whether one of them has the name.
//!
//! The types are looked for from the inside out, as Java looks for the name (JLS 6.4.1, 15.12.1): those above each class
//! around the use, then what single static imports name, then static imports on demand. The first place where a library
//! type has the name ends the search. So does the first where the view has it, and then it is the view's that is meant
//! only if every place further in is known to lack it. A library type is found by the import that names it.
//!
//! It decides what is offered as likely, and never what is proved.

use std::collections::BTreeSet;

pub(crate) use jfl_application::library_names::Held;
use jfl_application::library_names::{LibraryMember, LibraryNames};
use jfl_application::queries::snapshot::Hit;
use jfl_domain::{DeclKind, FileSummary, RefShape, ReferenceSite};

use super::{MAX_DEPTH, Member, OBJECT_METHODS, Resolver, TypeBinding, implicit};

/// The binary name of the type that `dotted` names, by the custom that a package's name begins in lower case and a
/// type's does not; `None` for a type of no package. One that breaks with the custom is not found, and so not known.
fn binary(dotted: &str) -> Option<String> {
    let upper = |segment: &str| segment.chars().next().is_some_and(char::is_uppercase);
    let mut out = String::with_capacity(dotted.len());
    let mut in_type = false;
    for segment in dotted.split('.') {
        if !out.is_empty() {
            out.push(if in_type { '$' } else { '/' });
        }
        in_type |= upper(segment);
        out.push_str(segment);
    }
    (in_type && out.contains('/')).then_some(out)
}

/// The binary name of the type `written` in a supertype clause of `summary`'s file, where an import names it or it is
/// written whole.
fn named(summary: &FileSummary, written: &str) -> Option<String> {
    let (first, rest) = written.split_once('.').unwrap_or((written, ""));
    let imported = summary.imports().iter().find_map(|import| {
        let name = summary.str(import.name);
        let single = !import.is_static && !import.on_demand && !import.module;
        (single && name.rsplit('.').next() == Some(first)).then_some(name)
    });
    match (imported, rest) {
        (Some(imported), "") => binary(imported),
        (Some(imported), rest) => binary(&format!("{imported}.{rest}")),
        // Of the package, of an import on demand or of `java.lang`: which one is not known.
        (None, "") => None,
        (None, _) if first.starts_with(char::is_uppercase) => None,
        (None, _) => binary(written),
    }
}

/// The binary names of the library types that the types of `summary`'s file extend or its static imports name.
pub(crate) fn types_of(summary: &FileSummary) -> Vec<String> {
    let supertypes = summary
        .declarations()
        .filter(|(_, d)| d.kind.is_type())
        .flat_map(|(_, d)| summary.list(d.supertypes))
        .filter_map(|written| named(summary, written));
    let owners = summary
        .imports()
        .iter()
        .filter(|import| import.is_static)
        .filter_map(|import| {
            let name = summary.str(import.name);
            if import.on_demand {
                binary(name)
            } else {
                binary(name.rsplit_once('.')?.0)
            }
        });
    supertypes.chain(owners).collect()
}

/// What is looked for: a name, of methods or of fields.
#[derive(Debug, Clone, Copy)]
struct Asked<'a> {
    libraries: &'a LibraryNames,
    name: &'a str,
    member: Member,
}

impl Asked<'_> {
    /// Whether `library` or a type above it has the name. The run that made the table walked what is above: this is one look
    /// (`jfl-application`'s `tests/library_names.rs::should_say_what_is_above_a_type_when_a_type_is_asked_for`).
    fn of(&self, library: Option<String>) -> Held {
        let Some(library) = library else {
            return Held::Unknown;
        };
        let member = match self.member {
            Member::Method => LibraryMember::Method,
            Member::Field | Member::Type => LibraryMember::Field,
        };
        match self.libraries.held(&library, member, self.name) {
            // `Object` is above it too, and is in no JAR.
            Held::Lacks
                if member == LibraryMember::Method && OBJECT_METHODS.contains(&self.name) =>
            {
                Held::Unknown
            }
            held => held,
        }
    }
}

impl Resolver<'_, '_> {
    /// Whether a library type that comes before `offered`, the declarations that may be meant at `site`, has the name.
    pub(super) fn held(
        &self,
        libraries: &LibraryNames,
        (file, text): (u32, &str),
        site: &ReferenceSite,
        offered: &[Hit],
    ) -> Held {
        if libraries.is_empty() {
            return Held::Unknown;
        }
        let member = match site.shape {
            RefShape::Call | RefShape::QualifiedCall | RefShape::MethodRef => Member::Method,
            RefShape::Name | RefShape::QualifiedName => Member::Field,
            RefShape::TypeUse | RefShape::Annotation | RefShape::New => return Held::Unknown,
        };
        // A constructor behind `::new`, and a type where a field was looked for.
        let of_kind = |&hit: &Hit| self.decl(hit).is_some_and(|d| member.accepts(d.kind));
        let Some(f) = self.file(file).filter(|_| offered.iter().all(of_kind)) else {
            return Held::Unknown;
        };
        let asked = Asked {
            libraries,
            name: f.summary.str(site.name),
            member,
        };
        let at = self.at(f, file, text, site);
        if !matches!(site.shape, RefShape::Call | RefShape::Name) {
            let span = (
                usize::try_from(site.range.start().get()).unwrap_or(usize::MAX),
                usize::try_from(site.range.end().get()).unwrap_or(usize::MAX),
            );
            return match self.receiver(&at, span) {
                Some(owner) if self.meant(owner, asked, site) => Held::Lacks,
                Some(owner) => self.above(owner, asked),
                None => Held::Unknown,
            };
        }
        let mut known = !at.scope.open() && !self.may_lack(file);
        // Whether the search ends here: a library type has the name, or the view does.
        let ends = |known: &mut bool, held: Held, owner: Option<Hit>| {
            *known &= held == Held::Lacks;
            if held == Held::Has {
                return Some(Held::Has);
            }
            let found = owner.is_some_and(|owner| {
                let members = self.members(owner, asked.name, member);
                !members.hits.is_empty()
            });
            found.then_some(if *known { Held::Lacks } else { Held::Unknown })
        };
        for &decl in &at.chain {
            let owner = Hit { file, decl };
            if !self.decl(owner).is_some_and(|d| d.kind.is_type()) {
                continue;
            }
            // A class further in that is not known may have a library's method of the name, which comes first.
            if known && self.meant(owner, asked, site) {
                return Held::Lacks;
            }
            if let Some(held) = ends(&mut known, self.above(owner, asked), Some(owner)) {
                return held;
            }
        }
        for on_demand in [false, true] {
            for import in f.summary.imports() {
                if !import.is_static || import.on_demand != on_demand {
                    continue;
                }
                let imported = f.summary.str(import.name);
                let owner = match (on_demand, imported.rsplit_once('.')) {
                    (true, _) => imported,
                    (false, Some((owner, last))) if last == asked.name => owner,
                    (false, _) => continue,
                };
                let declared = self.types_qualified(owner);
                let (held, owner) = match declared.as_slice() {
                    [] => (asked.of(binary(owner)), None),
                    // The version that is compiled against may have the method.
                    [one] if self.may_be_of_another_build(file, one.file) => (Held::Unknown, None),
                    [one] => (self.above(*one, asked), Some(*one)),
                    _ => (Held::Unknown, None),
                };
                if let Some(held) = ends(&mut known, held, owner) {
                    return held;
                }
            }
        }
        if known { Held::Lacks } else { Held::Unknown }
    }

    /// [`Resolver::held`] for the member that `site` of `file` names behind a value of the view's type `owner`.
    pub(super) fn held_above(
        &self,
        libraries: &LibraryNames,
        file: u32,
        site: &ReferenceSite,
        (owner, member): (Hit, Member),
    ) -> Held {
        let Some(f) = self.file(file).filter(|_| !libraries.is_empty()) else {
            return Held::Unknown;
        };
        let asked = Asked {
            libraries,
            name: f.summary.str(site.name),
            member,
        };
        if self.meant(owner, asked, site) {
            return Held::Lacks;
        }
        self.above(owner, asked)
    }

    /// Whether the call at `site` passes no argument and the view's type `owner` has a method of the name that takes none, in
    /// itself or in a class above it. One of a library type above `owner` would have the same signature, and so is overridden or
    /// hidden (JLS 8.4.8); a method in an interface above is not enough, for a class's comes before it. It says nothing of a
    /// class inside `owner` that the call is in: that one may have the library's from its own parent.
    ///
    /// Nor does a method that is found by way of a file with a syntax error: another type may have it
    /// (`jfl-composition`'s `tests/definitions/cached.rs`).
    fn meant(&self, owner: Hit, asked: Asked<'_>, site: &ReferenceSite) -> bool {
        if !matches!(site.shape, RefShape::Call | RefShape::QualifiedCall) || site.arity.0 > 0 {
            return false;
        }
        let members = self.members(owner, asked.name, Member::Method);
        let mut hits = members.hits.iter().filter(|_| !members.broken);
        hits.any(|&hit| {
            let Some(d) = self.decl(hit) else {
                return false;
            };
            let of = d.parent.map(|decl| Hit {
                file: hit.file,
                decl,
            });
            let in_class = of.and_then(|of| self.decl(of)).is_some_and(|of| {
                matches!(of.kind, DeclKind::Class | DeclKind::Enum | DeclKind::Record)
            });
            d.kind == DeclKind::Method && d.params.len == 0 && (of == Some(owner) || in_class)
        })
    }

    /// Whether a library type above the view's type `owner` has the name. A field that a type of the view declares hides
    /// those further up (JLS 8.3); a method does not.
    fn above(&self, owner: Hit, asked: Asked<'_>) -> Held {
        let mut left = vec![(owner, 0_usize)];
        let mut seen = BTreeSet::new();
        let mut known = true;
        while let Some((at, depth)) = left.pop() {
            if !seen.insert(at) {
                continue;
            }
            let (Some(f), Some(d)) = (self.file(at.file), self.decl(at)) else {
                known = false;
                continue;
            };
            if depth > MAX_DEPTH || !self.step() {
                known = false;
                continue;
            }
            known &= !self.may_add(at, asked.member.kind(), asked.name);
            if asked.member == Member::Field
                && !self.declared(at, asked.name, Member::Field).is_empty()
            {
                continue;
            }
            let supertypes: Vec<&str> = f.summary.list(d.supertypes).collect();
            let has_implicit = matches!(
                d.kind,
                DeclKind::Enum | DeclKind::Record | DeclKind::Annotation
            );
            if supertypes.is_empty() || has_implicit {
                known &= !implicit(d.kind, asked.name, asked.member);
            }
            let scope = self.around(at);
            let deeper = depth.saturating_add(1);
            for written in supertypes {
                match self.resolve_written(at.file, &scope, written, deeper) {
                    TypeBinding::Found(up) => left.push((up, deeper)),
                    TypeBinding::Unproved(hits, _) => {
                        known = false;
                        if let [one] = hits.as_slice() {
                            left.push((*one, deeper));
                        }
                    }
                    TypeBinding::Outside => match asked.of(named(&f.summary, written)) {
                        Held::Has => return Held::Has,
                        held => known &= held == Held::Lacks,
                    },
                }
            }
        }
        if known { Held::Lacks } else { Held::Unknown }
    }
}

#[cfg(test)]
mod tests {
    use super::binary;

    #[test]
    fn should_name_a_type_as_a_class_file_does_when_its_package_is_in_lower_case() {
        // given
        let dotted = [
            "a.b.C",
            "a.b.C.D",
            "a.C.d.E",
            "C",
            "a.b.c",
            "",
            "a.b.\u{c9}t",
        ];
        // when
        let named = dotted.map(binary);
        // then
        let named = named.each_ref().map(Option::as_deref);
        assert_eq!(
            named,
            [
                Some("a/b/C"),
                Some("a/b/C$D"),
                Some("a/C$d$E"),
                None,
                None,
                None,
                Some("a/b/\u{c9}t"),
            ]
        );
    }
}
