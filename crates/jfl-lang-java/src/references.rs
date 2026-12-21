//! Java's rules for a references query (IDX-11; moved from `jfl-application`'s
//! `queries/references.rs` by IDX-17's second slice): which sites may use a target with no name
//! resolution, where its uses can be, and whether it may be used without its name. The query
//! (`jfl_application::queries::references`) scans the view's sites by name and asks these
//! through the `NameResolver` port; every rule only removes what Java cannot bind there, and
//! anything unsure stays.

use jfl_application::queries::snapshot::{Hit, Snapshot};
use jfl_domain::{DeclKind, Declaration, Modifiers, RefShape, ReferenceSite};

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
        DeclKind::Method if !private && !d.modifiers.contains(Modifiers::STATIC) => {
            owner.is_none_or(|owner| resolver.members(owner, name, Member::Method).outside)
        }
        DeclKind::Constructor => owner_kind == Some(DeclKind::Enum) || resolver.applicable(hit, 0),
        DeclKind::AnnotationElement => name == "value",
        _ => false,
    }
}
