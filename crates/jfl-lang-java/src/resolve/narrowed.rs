//! Where a method takes the place of one that it overrides (PREC-15).
//!
//! A method overrides one of the same parameter types, and one whose erasure its own are (JLS 8.4.2): `f(Object)`
//! overrides the `f(T)` of a `B<T>`. The summary has the types erased, so both look the same there. But javac takes both
//! for a call as the receiver's type has them, and leaves the one above out only where they are the same there too: on an
//! `S<Integer>` the `f` above takes an `Integer` and is the more specific (15.12.2.5). A raw type on the way erases the
//! methods of some types and not of others, so even `f(List<String>)` twice may be two there.
//!
//! What a receiver's type is made of is not known here. So the one above is left out only where the two are the same on
//! every receiver, which is certain in two cases:
//!
//! - both write plain types alone, the same ones: nothing that a type argument or an erasure changes;
//! - no type around either has type parameters, and both write the same. javac puts type arguments into a member's type,
//!   or erases it, only by the parameters of the type that has it (`Types.memberType`), so a raw type changes neither.
//!
//! Otherwise both stay, and neither is proved. It says what is certain, not what is dangerous: a list of the dangerous
//! forms was tried, and each look at it found one more.

use jfl_application::queries::snapshot::Hit;
use jfl_domain::{DeclKind, Modifiers};

use super::{PRIMITIVES, Resolver, TypeBinding};
use crate::scan::{self, WrittenParameters};

impl Resolver<'_, '_> {
    /// Whether `above` and `below`, whose erased parameter types are the same ones ([`Resolver::same_parameters`]), have
    /// the same parameters on every receiver.
    ///
    /// Pinned by: `jfl-composition`'s `tests/definitions/proofs.rs` (`Erased.java`) and the programs of
    /// `tests/definitions/erased_generator.rs`.
    pub(super) fn same_on_every_receiver(&self, above: Hit, below: Hit, depth: usize) -> bool {
        // What follows says so too; this reads no signature for it.
        if self.decl(above).is_some_and(|d| d.params.len == 0) {
            return true;
        }
        let (Some(up), Some(down)) = (self.written(above), self.written(below)) else {
            return false;
        };
        let same = |text: &str, own: &str| {
            names(text).is_some_and(|names| {
                names.into_iter().all(|name| {
                    declares(own, name) || self.is_one_plain_type(above, below, name, depth)
                })
            })
        };
        if self.writes_plain_types(above, &up) && self.writes_plain_types(below, &down) {
            // The erased types have the names, a type variable's too, and they are the same.
            return self
                .params(below)
                .into_iter()
                .all(|erased| same(erased, ""));
        }
        up == down
            && !self.has_variables_around(above)
            && !self.has_variables_around(below)
            && same(&up.own, &up.own)
            && up.types.iter().all(|written| same(written, &up.own))
    }

    /// The parameters of the method `hit` as its signature writes them.
    fn written(&self, hit: Hit) -> Option<WrittenParameters> {
        let summary = &self.file(hit.file)?.summary;
        let d = self.decl(hit)?;
        scan::written_parameters(summary.str(d.signature), summary.str(d.name))
    }

    /// Whether no parameter of the method `hit`, as `written`, has type arguments or is a type variable, whose erasure
    /// has another name. Where one is called `Object`, the name is a variable's to `same_parameters` too, which then
    /// finds no two the same.
    fn writes_plain_types(&self, hit: Hit, written: &WrittenParameters) -> bool {
        let erased = self.params(hit);
        written.types.len() == erased.len()
            && written.types.iter().zip(erased).all(|(written, erased)| {
                match written.strip_suffix("...") {
                    Some(written) => erased.strip_suffix("[]") == Some(written),
                    None => written == erased,
                }
            })
    }

    /// Whether `name` is the same type in the methods `above` and `below`, and stands for no more than it writes: an
    /// inner class of an `A<Q>` is an `A<String>.In` to a class below an `A<String>`, by its simple name. A name of the
    /// types outside is not lent by one of them, which would leave it unproved; one with a dot may be.
    fn is_one_plain_type(&self, above: Hit, below: Hit, name: &str, depth: usize) -> bool {
        // Looked up, it is a name from outside, or unproved below a parent from outside, whose child proves nothing.
        if PRIMITIVES.contains(&name) {
            return true;
        }
        let bound = |hit: Hit| {
            let scope = self.enclosing_of(hit);
            self.resolve_written(hit.file, &scope, name, depth.saturating_add(1))
        };
        match (bound(above), bound(below)) {
            (TypeBinding::Found(one), TypeBinding::Found(other)) => {
                one == other && !self.is_inner(one)
            }
            (TypeBinding::Outside, TypeBinding::Outside) => {
                let files = (self.file(above.file), self.file(below.file));
                !name.contains('.')
                    && matches!(files, (Some(a), Some(b)) if self.same_outside(a, b, name))
            }
            _ => false,
        }
    }

    /// Whether the type at `hit` may be an inner class; one in an interface is taken for one.
    fn is_inner(&self, hit: Hit) -> bool {
        self.decl(hit).is_none_or(|d| {
            d.kind == DeclKind::Class
                && d.parent.is_some()
                && !d.modifiers.contains(Modifiers::STATIC)
        })
    }

    /// Whether a declaration around the method `hit` has type parameters.
    fn has_variables_around(&self, hit: Hit) -> bool {
        self.around(hit).into_iter().any(|decl| {
            let (Some(f), Some(d)) = (self.file(hit.file), self.decl(Hit { decl, ..hit })) else {
                return true;
            };
            let (signature, declared) = (f.summary.str(d.signature), f.summary.str(d.name));
            scan::has_type_parameters(signature, declared, d.kind)
        })
    }
}

/// Whether `own`, a method's type parameters, has one called `name`.
fn declares(own: &str, name: &str) -> bool {
    scan::items(own).any(|item| item.split(' ').next() == Some(name))
}

/// The names of types in `text`, as [`WrittenParameters`] has them; `None` where one stands behind type arguments, as in
/// `Outer<T>.Inner`.
fn names(text: &str) -> Option<Vec<&str>> {
    let text = text.strip_suffix("...").unwrap_or(text);
    let names = text.split(['<', '>', '?', ',', '[', ']', '&', ' ']);
    let names = names.filter(|name| !matches!(*name, "" | "extends" | "super"));
    names
        .map(|name| (!name.starts_with('.') && !name.ends_with('.')).then_some(name))
        .collect()
}
