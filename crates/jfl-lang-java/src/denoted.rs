//! Which types of the view a name in a supertype clause may denote (IDX-53).
//!
//! [`Resolver::resolve_written`] answers what a name binds to, and says "not proved" or "outside the
//! index" where it does not know: enough where each only withholds, and no proof of anything else.
//! "Outside" is also a member type the qualifier inherits (`o.Sub.Nest`), and a type of the same
//! package may be one of a source set the file does not see. Here the question is the other way
//! round, so that a `no` is a proof: **every** type of the view that the name may denote, and whether
//! it is proved to be one of them.
//!
//! # What is a proof
//!
//! The name is **proved** to be one of the listed types when the first place that Java looks and that has
//! the name is known to be the first. Each place, by the Java Language Specification (17), with the case of
//! `OTHERS` in `jfl-composition`'s `tests/definitions/lent.rs` that shows it, and what counts as unproved:
//!
//! | Rule | A proof | Unproved |
//! |:--|:--|:--|
//! | 6.3, 6.4.1: a local class, a type inside one or inside an anonymous class | never: no summary holds what is in scope ("a member type that a local class inherits") | all |
//! | 6.3, 8.1.2: a type parameter | never: javac refuses it in a clause | a name that a parameter around it has |
//! | 8.5: a member type of an enclosing type, declared there | always: it hides an inherited one ("a quiet interface, of the enclosing type") | |
//! | 8.5, 9.5: one that the enclosing type inherits | when each supertype is `Found` by [`Resolver::resolve_written`] ("a quiet interface, inherited by the enclosing type"); one that is not inherited is none ("a private type of the name, which the enclosing type does not inherit") | the hierarchy leaves the index, or may ("inherited from a class of the package that another source set has", "a member type that a class outside the view may hand down") |
//! | 6.3, 6.4.1: the enclosing type's own name, after its members | always ("a quiet interface around the class") | |
//! | 7.6: a top-level type of the file | always ("a quiet interface, of the file") | |
//! | 7.5.1: a single-type import | when the view has the type: the import names nothing else ("interfaces of the view that say nothing of it") | the view has none, or a file that no table holds may declare a second ([`Resolver::may_be_another`]; `tests/definitions/unread.rs`) |
//! | 7.5.3: a single static import | when the class is known whole and every member type of the name is static and accessible in the file's package ([`Resolver::importable`]; "a quiet interface, by a static import") | otherwise the import may name a method or a field alone, and the type is from any place below ("a method by a static import", "a private type of its name beside it", "a static import of a class outside the view") |
//! | 6.4.1, 7.3: a type of the package | when it is **in the file's own directory** ("a class of the package that is beside the file") | in another directory: the file may not see it ("that another source set has"). In no package: a file with methods outside a type is a class (JEP 512), and its types are that class's members ("beside the file in no package") |
//! | 7.5.2, 7.5.4: an import on demand, static or not | never: the package may have a type that the view lacks ("a quiet interface, by an on-demand import") | all; what the class inherits too, if static ("by a static import of a type that inherits it") |
//! | 7.3: `java.lang.*`, which every file imports | never ("a class of `java.lang`") | all |
//! | JEP 511: a module import | never ("a module import of the view's own") | any type of the name; of `java.base` none in a view without the JDK's packages |
//! | 6.5.2, 6.5.4: a qualified name whose first segment may be a package | never: a type of that segment's name may be in scope | the types of the qualified name, and any member type, which a qualifier may inherit ("a member type by a type that inherits it") |
//! | 6.5.5.2: a qualified name whose first segment is proved a type | when each next segment is proved a member type of the one before ("a quiet interface, by the type that it is a member of") | a hierarchy that leaves the index, no such member |
//!
//! # The premises
//!
//! What the table takes for granted, and no answer says:
//! - **The view's type is the one compiled against.** A type that the view has by the qualified name an
//!   import writes is taken for it. A module that is compiled against another type of that name breaks this
//!   (a stub `interface Res {}` in the view, a library's `Res extends AutoCloseable` on the class path); so
//!   does the resolver's `Found`, which every query trusts. The project model (PROJ) knows the class path.
//! - **A directory's files are compiled together,** those of one package: none is left out by a build's
//!   configuration, and another of the name is not compiled in its place.
//! - **The code compiles.** A name that javac refuses (an import that is not canonical, a type that is not
//!   accessible, an ambiguous one) proves what it would, were it right.
//! - **A type named `java.*` that the view lacks is the JDK's,** in a view with no package of the JDK's
//!   (`JDK_ROOTS`), and extends no type of the view: the JVM loads no other. No type outside the view is
//!   named `java`. Nothing is taken from the names `javax.*` and `jdk.*`, nor from a module's name but
//!   `java.base`: the sources of an API have them ("a class of a package named as the JDK's", "a module
//!   import, its module named as the JDK's").
//!
//! Pinned by: `jfl-composition`'s `tests/definitions/lent.rs` (the cases named above) and
//! `tests/definitions/lent_programs.rs` (random programs against javac).

use std::collections::BTreeSet;

use jfl_application::queries::snapshot::{Hit, Subtype};
use jfl_domain::{DeclId, Import, last_segment};

use crate::resolve::{Member, Resolver};
use crate::scan;

/// What a name may denote.
#[derive(Debug, Clone, Default)]
pub(crate) struct Denoted {
    /// Every type of the view it may denote, those `members` and `any` speak of aside.
    pub(crate) hits: BTreeSet<Hit>,
    /// It denotes one of `hits`.
    pub(crate) proved: bool,
    /// It may denote any member type of its name.
    members: bool,
    /// It may denote any type of its name.
    any: bool,
    /// It denotes a type of the JDK, whose member types are its own or the JDK's.
    jdk: bool,
}

impl Denoted {
    /// Whether it may denote `hit`, a type of its last segment's name.
    pub(crate) fn may_be(&self, resolver: &Resolver<'_, '_>, hit: Hit) -> bool {
        self.any
            || self.hits.contains(&hit)
            // What it is in is not known.
            || resolver.may_lack(hit.file)
            || self.members && resolver.decl(hit).is_none_or(|d| d.parent.is_some())
    }

    /// It is one of `hits`, unless a place before this one may have the name (`open`).
    fn settle(mut self, open: bool) -> Self {
        self.proved = !open && !self.hits.is_empty();
        self
    }
}

/// The first segments of the packages of the JDK's own types, those that a type of `java.*` may extend.
const JDK_ROOTS: [&str; 4] = ["java", "javax", "jdk", "sun"];

impl Resolver<'_, '_> {
    /// Whether `qualified` names a type of the JDK, whose member types are the JDK's too, or its
    /// package.
    ///
    /// Only `java.*` is the JDK's by its name: the JVM loads such a class from the JDK alone. An API's
    /// sources and jars have `javax.*`. In a view that has a package of the JDK's nothing is.
    fn jdk(&self, qualified: &str) -> bool {
        qualified.split('.').next() == Some("java")
            && self.types_named("java").is_empty()
            && !JDK_ROOTS.iter().any(|root| self.declares_packages_in(root))
    }

    /// Whether `written`, a name in the clause of `below`, is proved to denote a type of the view or of the JDK.
    pub(crate) fn knows(&self, below: Subtype, written: &str) -> bool {
        let denoted = match below {
            Subtype::Declared(hit) => {
                let scope = self
                    .decl(hit)
                    .and_then(|d| d.parent)
                    .map_or_else(Vec::new, |decl| self.enclosing_of(Hit { decl, ..hit }));
                self.denoted(hit.file, Some(&scope), written)
            }
            Subtype::Local { file, .. } => self.denoted(file, None, written),
        };
        denoted.proved || denoted.jdk
    }

    /// What `written`, a name in a supertype clause of `file`, may denote. `scope`: the declarations
    /// around the clause, innermost first; `None` when it is not known what is around it, as for a
    /// type the declarations leave out.
    pub(crate) fn denoted(&self, file: u32, scope: Option<&[DeclId]>, written: &str) -> Denoted {
        // What is around the clause is not known either.
        if self.may_lack(file) {
            return Denoted {
                any: true,
                ..Denoted::default()
            };
        }
        let Some((first, rest)) = written.split_once('.') else {
            return self.denoted_simple(file, scope, written);
        };
        // The first segment is a type if one of its name is in scope, else a package (JLS 6.5.2).
        let head = self.denoted_simple(file, scope, first);
        if head.jdk || head.hits.is_empty() && self.jdk(written) {
            return Denoted {
                jdk: true,
                ..Denoted::default()
            };
        }
        let mut out = Denoted::default();
        let mut open = !head.proved;
        let mut at = head.hits;
        for segment in rest.split('.') {
            let mut next = BTreeSet::new();
            for outer in at {
                let members = self.members(outer, segment, Member::Type);
                open |= members.outside || members.hits.is_empty();
                next.extend(members.hits);
            }
            at = next;
        }
        out.hits = at;
        if open {
            // A type by its qualified name, or a member type that the qualifier inherits.
            out.hits.extend(self.types_qualified(written));
            out.members = true;
        }
        out.settle(open)
    }

    /// [`Resolver::denoted`] of a simple name: the places Java looks, in its order (JLS 6.4.1), up to
    /// the first that is known to have the name.
    fn denoted_simple(&self, file: u32, scope: Option<&[DeclId]>, name: &str) -> Denoted {
        let mut out = Denoted::default();
        let Some(f) = self.file(file).filter(|_| self.step()) else {
            out.any = true;
            return out;
        };
        // Whether a place before the one looked at may have the name.
        let mut open = scope.is_none();
        out.members = open;
        for &decl in scope.unwrap_or(&[]) {
            let around = Hit { file, decl };
            let Some(d) = f.summary.declaration(decl) else {
                open = true;
                out.members = true;
                continue;
            };
            let declared = f.summary.str(d.name);
            open |=
                scan::declares_type_parameter(f.summary.str(d.signature), declared, d.kind, name);
            if !d.kind.is_type() {
                continue;
            }
            let members = self.members(around, name, Member::Type);
            let own = members.own > 0;
            let whole = own || !members.outside;
            let found = !members.hits.is_empty();
            out.hits.extend(members.hits);
            if !whole {
                open = true;
                out.members = true;
            } else if found {
                return out.settle(open);
            }
            if declared == name {
                out.hits.insert(around);
                return out.settle(open);
            }
        }
        let top = |hit: &Hit| self.decl(*hit).is_some_and(|d| d.parent.is_none());
        if let Some(&own) = self
            .types_named(name)
            .iter()
            .find(|hit| hit.file == file && top(hit))
        {
            out.hits.insert(own);
            return out.settle(open);
        }
        let imports = f.summary.imports();
        let text = |import: &Import| f.summary.str(import.name);
        let single = |import: &&Import| {
            !import.on_demand && !import.module && last_segment(text(import)) == name
        };
        if let Some(import) = imports.iter().filter(single).find(|i| !i.is_static) {
            let hits = self.types_qualified(text(import));
            out.jdk = hits.is_empty() && !open && self.jdk(text(import));
            // A second type of the name, which no table holds, would be meant as well.
            let another = hits.iter().any(|&hit| self.may_be_another(file, hit));
            out.hits.extend(hits);
            return out.settle(open || another);
        }
        for import in imports.iter().filter(single) {
            // It may name a method or a field alone, and the type is then from elsewhere.
            let Some((owner, _)) = text(import).rsplit_once('.') else {
                continue;
            };
            if self.members_of(file, owner, name, &mut out) {
                return out.settle(open);
            }
            open = true;
        }
        let package: Vec<Hit> = self
            .types_named(name)
            .iter()
            .copied()
            .filter(|hit| self.package(hit.file) == self.package(file) && top(hit))
            .collect();
        let beside: Vec<Hit> = package
            .iter()
            .copied()
            .filter(|hit| {
                self.file(hit.file)
                    .is_some_and(|g| g.path.directory() == f.path.directory())
            })
            // With no package, a file may be a class of its own, whose members its types are.
            .filter(|_| f.summary.package().is_some())
            .collect();
        if !beside.is_empty() {
            out.hits.extend(beside);
            return out.settle(open);
        }
        out.hits.extend(package);
        for import in imports.iter().filter(|i| i.on_demand || i.module) {
            let container = text(import);
            if import.module {
                // Other modules are named `java.` too: `java.inject` is an API's.
                out.any |= container != "java.base" || !self.jdk(container);
                continue;
            }
            out.hits
                .extend(self.types_qualified(&format!("{container}.{name}")));
            // A static one, whose class may be outside the view, has what the class inherits too.
            if import.is_static {
                self.members_of(file, container, name, &mut out);
            }
        }
        // Every file imports `java.lang.*`.
        out.hits
            .extend(self.types_qualified(&format!("java.lang.{name}")));
        // The package may hold a type that the view lacks, and `java.lang` one of the name.
        out.settle(true)
    }

    /// Adds the member types `name` of the class `qualified` to `out`; whether the class is known
    /// whole and has one that a static import in `file` imports.
    fn members_of(&self, file: u32, qualified: &str, name: &str, out: &mut Denoted) -> bool {
        let owners = self.types_qualified(qualified);
        if owners.is_empty() {
            out.members |= !self.jdk(qualified);
            return false;
        }
        let mut whole = true;
        for owner in owners {
            let members = self.members(owner, name, Member::Type);
            whole &= !members.outside
                && !self.may_be_another(file, owner)
                && !members.hits.is_empty()
                && members.hits.iter().all(|&hit| self.importable(hit, file));
            out.members |= members.outside;
            out.hits.extend(members.hits);
        }
        whole
    }
}
