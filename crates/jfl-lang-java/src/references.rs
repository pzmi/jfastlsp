//! Java's rules for a references query (IDX-11; moved from `jfl-application`'s
//! `queries/references.rs` by IDX-17's second slice): which sites may use a target with no name
//! resolution, where its uses can be, and whether it may be used without its name. The query
//! (`jfl_application::queries::references`) scans the view's sites by name and asks these
//! through the `NameResolver` port; every rule only removes what Java cannot bind there, and
//! anything unsure stays. Also how Java's imports name a type ([`imports_naming`],
//! [`imports_type`]; moved from the query by IDX-24).

use jfl_application::queries::snapshot::{Hit, Snapshot};
use jfl_application::resolver::Heirs;
use jfl_domain::{
    ByteRange, DeclKind, Declaration, FileSummary, Modifiers, RefShape, ReferenceSite,
};

use crate::lent::{heirs as lent_heirs, lent};
use crate::resolve::{Member, Resolver};

/// Whether `d` (`hit`) is accessible only from its own package (JLS 6.6.1): no access modifier,
/// and none implied: not a member of an interface or an annotation type (public), not an enum
/// constant, a record component (its accessor is public) or an annotation element. Its uses are
/// then all in files of that package.
///
/// Pinned by: `tests/queries.rs::should_keep_a_package_private_member_s_references_to_its_package_when_another_package_uses_the_name`.
pub(crate) fn package_private(snapshot: &Snapshot, hit: Hit, d: &Declaration) -> bool {
    let access = Modifiers::PUBLIC
        .with(Modifiers::PROTECTED)
        .with(Modifiers::PRIVATE);
    if d.modifiers.bits() & access.bits() != 0
        || matches!(
            d.kind,
            DeclKind::EnumConstant | DeclKind::RecordComponent | DeclKind::AnnotationElement
        )
        // A field that a generator may have made `public` or `protected` (`tests/definitions/lombok_fields.rs`).
        || !snapshot.keeps_access(hit)
        // An interface may have it.
        || snapshot.may_lack(hit.file)
    {
        return false;
    }
    match d.parent {
        None => true,
        Some(parent) => snapshot
            .decl(Hit {
                file: hit.file,
                decl: parent,
            })
            .is_some_and(|p| !matches!(p.kind, DeclKind::Interface | DeclKind::Annotation)),
    }
}

/// Whether `site` may use the declaration `d` (`hit`) as far as its shape and argument count
/// tell, with no name resolution (module documentation). Every rule only removes what Java
/// cannot bind there; anything unsure stays.
///
/// Pinned by: `jfl-composition`'s `tests/definitions/references.rs` (javac's bindings within
/// `exact ∪ possible`).
pub(crate) fn compatible(
    resolver: &Resolver<'_, '_>,
    hit: Hit,
    d: &Declaration,
    site: &ReferenceSite,
) -> bool {
    use RefShape::{Annotation, Call, MethodRef, Name, New, QualifiedCall, QualifiedName, TypeUse};
    let shape = match d.kind {
        // A type: anything but a call (`T(…)` calls a method named like it).
        kind if kind.is_type() => !matches!(site.shape, Call | QualifiedCall),
        // A method: a call, a method reference, a static import's last segment.
        DeclKind::Method => matches!(site.shape, Call | QualifiedCall | MethodRef | QualifiedName),
        // A constructor: `new T(…)`, `this(…)`, `super(…)` (all `New`), `T::new`.
        DeclKind::Constructor => matches!(site.shape, New | MethodRef),
        // A field or an enum constant: a name, a field access, a static import, and a type use
        // (a method reference's qualifier `a.b::m` may parse as a type where Java reads fields).
        DeclKind::Field | DeclKind::EnumConstant => {
            matches!(site.shape, Name | QualifiedName | TypeUse)
        }
        // A record component (its field and accessor) or an annotation element (a key, a call).
        DeclKind::RecordComponent | DeclKind::AnnotationElement => {
            !matches!(site.shape, New | Annotation)
        }
        _ => true,
    };
    // A type's creation passes its constructor's arguments, not the type's: no count applies.
    shape && (d.kind.is_type() || !site.shape.has_arity() || resolver.applicable(hit, site.arity.0))
}

/// Whether the target may be used without its name (module documentation).
///
/// **No oracle sees these uses**: javac's recording (`tools/javac-bindings`) and the completeness
/// oracle see only uses that write a name, and an implicit `super()`, a record pattern's accessor
/// call or a library's call has no tree with a position. Each rule is pinned by a component test
/// of `tests/queries.rs` instead, and a bytecode oracle (javac's `invoke*` targets against
/// `exact ∪ possible`) is on the IDX-11 card's Left:
/// - a method or record component whose type's hierarchy leaves the index, or that has one of
///   `Object`'s names: `should_say_implicit_uses_when_a_method_may_be_called_without_its_name`;
/// - a method a type below its own lends to a supertype outside the index ([`lent`]):
///   `jfl-composition`'s `should_say_implicit_uses_when_a_type_below_lends_the_method`;
/// - a constructor a zero-argument call reaches (no parameters, or variable arity), private
///   included (a nested subclass's implicit `super()`, JLS 6.6.1, 8.8.7), and an enum's:
///   `should_list_this_super_and_method_references_when_a_constructor_s_references_are_asked`
///   and `should_say_implicit_uses_when_an_implicit_super_may_call_the_constructor`;
/// - a record component, and a method declared as one's accessor (a record pattern calls them,
///   JLS 14.30.2): `should_say_implicit_uses_when_a_record_pattern_may_call_the_accessor`;
/// - an annotation's `value` element (`@A(x)`):
///   `should_say_implicit_uses_when_a_method_may_be_called_without_its_name`.
pub(crate) fn implicit(resolver: &Resolver<'_, '_>, hit: Hit, d: &Declaration) -> bool {
    let private = d.modifiers.contains(Modifiers::PRIVATE);
    let owner = d.parent.map(|decl| Hit {
        file: hit.file,
        decl,
    });
    let owner_kind = owner.and_then(|o| resolver.decl(o)).map(|o| o.kind);
    let name = resolver
        .file(hit.file)
        .map_or("", |f| f.summary.str(d.name));
    match d.kind {
        DeclKind::RecordComponent => true,
        DeclKind::Method
            if owner_kind == Some(DeclKind::Record) && d.params.len == 0 && {
                // An explicit accessor: a component of the record has its name.
                owner.is_some_and(|o| {
                    resolver
                        .members(o, name, Member::Field)
                        .hits
                        .iter()
                        .any(|&m| {
                            resolver
                                .decl(m)
                                .is_some_and(|c| c.kind == DeclKind::RecordComponent)
                        })
                })
            } =>
        {
            true
        }
        DeclKind::Method if !private && !d.modifiers.contains(Modifiers::STATIC) => owner
            .is_none_or(|owner| {
                resolver.may_lack(hit.file)
                    // A method that a later `Enum` or `Record` has too is called by its name in the view's files. Pinned by:
                    // `jfl-composition`'s
                    // `tests/definitions/copies.rs::should_keep_a_list_complete_when_a_later_enum_or_record_may_have_the_method`.
                    || resolver.members(owner, name, Member::Method).outside_today
                    || lent(resolver, owner, hit, d, name)
            }),
        DeclKind::Constructor => owner_kind == Some(DeclKind::Enum) || resolver.applicable(hit, 0),
        DeclKind::AnnotationElement => name == "value",
        _ => false,
    }
}

/// The types a file of another language has to name for a type of its own to lend the target to another
/// supertype ([`lent::heirs`]); none for what is never lent: anything but a method, a `private` one and a
/// `static` one.
pub(crate) fn heirs(resolver: &Resolver<'_, '_>, hit: Hit, d: &Declaration) -> Option<Heirs> {
    if d.kind != DeclKind::Method
        || d.modifiers.contains(Modifiers::PRIVATE)
        || d.modifiers.contains(Modifiers::STATIC)
    {
        return Some(Heirs::default());
    }
    // Whose it is, is not known.
    if resolver.may_lack(hit.file) {
        return None;
    }
    let owner = Hit {
        file: hit.file,
        decl: d.parent?,
    };
    let name = resolver.file(hit.file)?.summary.str(d.name);
    lent_heirs(resolver, owner, hit, d, name)
}

/// The range of each of `summary`'s imports, once per qualifier (a segment before its last) that is
/// `name`: a single-type, on-demand or static import, whose every qualifier javac binds
/// (`import a.Outer.Inner;` uses `Outer`), so a references scan for a type reads them. The last
/// segment is a reference site already (the extractor's), and would be counted twice here. Never a
/// module import (JEP 511): its name is a module's, which names no type.
///
/// Pinned by: `references::tests::should_name_a_type_in_an_import_once_per_qualifier_when_it_is_no_module_s`,
/// and `jfl-composition`'s `tests/definitions/references.rs` (against javac).
pub(crate) fn imports_naming(summary: &FileSummary, name: &str) -> Vec<ByteRange> {
    summary
        .imports()
        .iter()
        .filter(|import| !import.module)
        .flat_map(|import| {
            let qualifiers = summary.str(import.name).rsplit('.').skip(1);
            qualifiers
                .filter(|segment| *segment == name)
                .map(|_| import.range)
        })
        .collect()
}

/// Whether `summary`'s file imports the type whose qualified name is `declaring`'s first or a
/// type around it (the rest): an import of one of them or of something inside one (a nested
/// type, a static member), or a type-import-on-demand of their `package` (`import p.*;`, not
/// `import static p.*;`, which names a type's members). A module import is never counted: it
/// imports packages, not this type by name.
///
/// Pinned by: `references::tests::should_rank_a_file_as_importing_when_an_import_names_the_type_or_its_package_on_demand`.
pub(crate) fn imports_type(summary: &FileSummary, declaring: &[String], package: &str) -> bool {
    summary.imports().iter().any(|import| {
        let name = summary.str(import.name);
        !import.module
            && (declaring.iter().any(|qualified| {
                name == qualified
                    || name
                        .strip_prefix(qualified.as_str())
                        .is_some_and(|rest| rest.starts_with('.'))
            }) || (import.on_demand && !import.is_static && name == package))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use jfl_domain::{ByteOffset, Language, SummaryBuilder};

    fn range(at: u32) -> ByteRange {
        ByteRange::new(ByteOffset::new(at), ByteOffset::new(at.saturating_add(1))).unwrap()
    }

    /// A file with these imports, each `(name, static, on demand, module)`, the n-th at byte n.
    fn importing(imports: &[(&str, bool, bool, bool)]) -> FileSummary {
        let mut builder = SummaryBuilder::new(Language::Java);
        builder.package("q").unwrap();
        for (at, &(name, is_static, on_demand, module)) in (0_u32..).zip(imports) {
            if module {
                builder.module_import(name, range(at)).unwrap();
            } else {
                builder
                    .import(name, is_static, on_demand, range(at))
                    .unwrap();
            }
        }
        builder.finish()
    }

    #[test]
    fn should_name_a_type_in_an_import_once_per_qualifier_when_it_is_no_module_s() {
        // given
        let summary = importing(&[
            ("a.Outer.Inner", false, false, false),
            ("a.Outer", true, true, false),
            ("a.Outer.b", false, false, true),
            ("a.Outerwise.b", false, false, false),
            ("Outer.Outer.Outer", false, false, false),
        ]);
        // when
        let outer = imports_naming(&summary, "Outer");
        let inner = imports_naming(&summary, "Inner");
        let none = imports_naming(&summary, "Out");
        // then
        assert_eq!(outer, vec![range(0), range(4), range(4)]);
        assert_eq!(inner, Vec::new());
        assert_eq!(none, Vec::new());
    }

    #[test]
    fn should_rank_a_file_as_importing_when_an_import_names_the_type_or_its_package_on_demand() {
        // given
        let declaring = ["p.Outer.Inner".to_owned(), "p.Outer".to_owned()];
        let cases = [
            (("p.Outer.Inner", false, false, false), true),
            (("p.Outer", false, false, false), true),
            (("p.Outer.Inner.member", true, false, false), true),
            (("p.Outer", true, true, false), true),
            (("p", false, true, false), true),
            (("p", true, true, false), false),
            (("p.Outer", false, false, true), false),
            (("p", false, false, true), false),
            (("p.Outerwise", false, false, false), false),
            (("r.Outer", false, false, false), false),
        ];
        for (import, want) in cases {
            let summary = importing(&[import]);
            // when
            let ranked = imports_type(&summary, &declaring, "p");
            // then
            assert_eq!(ranked, want, "{import:?}");
        }
    }
}
