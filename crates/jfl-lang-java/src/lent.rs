//! Whether a type below a method's own lends it to another supertype (IDX-53).
//!
//! `class Sub extends Base implements AutoCloseable {}` declares no `close()`, and
//! `Base.close()` is what `try (Sub s = …)` and every library caller of an `AutoCloseable` call,
//! though neither `Base` nor any type above it says so. So a method whose own hierarchy is closed
//! may still be used without its name: by whoever knows the other supertype.
//!
//! **Only a proof makes a type harmless**; whatever is not proved counts ([`crate::denoted`] says
//! what a name is proved to be). Down from the method's type, by name:
//! - a type is not below it when no name of its clause may denote the type above;
//! - a type below it that declares the method again, its parameters proved the same, ends the
//!   search there: what it lends, and what the types below it lend, is its own method;
//! - each other supertype of a type below must be proved to be of the view and quiet: of the
//!   method's own hierarchy, or a type with no method of the name whose supertypes are all proved
//!   and quiet too. The one name by which the type is below is passed over only when no other name
//!   of the clause may be that one.
//!
//! A search that ran out of lookups counts, and so does every type of several supertypes that the
//! declarations leave out ([`jfl_domain::LocalType`]: a local class, an intersection): what is in
//! scope there is not known, so nothing is proved of it.
//!
//! A class's method that is not `public` is never lent: the other supertypes of a type below a class
//! are interfaces, whose methods only a public one implements (JLS 8.4.8.3, 9.4).
//!
//! Pinned by: `jfl-composition`'s `tests/definitions/lent.rs` and `tests/definitions/lent_programs.rs`
//! (random programs against javac), and `lent::tests` (a spent budget).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;

use jfl_application::queries::snapshot::{Hit, Subtype};
use jfl_domain::{DeclId, DeclKind, Declaration, Modifiers, last_segment};

use crate::denoted::Denoted;
use crate::resolve::{Member, Resolver, TypeBinding, implicit};

/// The deepest chain of supertypes followed to prove a type quiet; a deeper one is not proved.
const MAX_DEPTH: usize = 16;

/// Whether a type below `owner` may lend `method`, declared there as `d`, to a supertype that
/// something outside the index may call it through.
pub(crate) fn lent(
    resolver: &Resolver<'_, '_>,
    owner: Hit,
    method: Hit,
    d: &Declaration,
    name: &str,
) -> bool {
    let interface = resolver
        .decl(owner)
        .is_some_and(|o| matches!(o.kind, DeclKind::Interface | DeclKind::Annotation));
    if !interface && !d.modifiers.contains(Modifiers::PUBLIC) {
        return false;
    }
    let mut search = Search {
        resolver,
        method,
        name,
        own: BTreeSet::new(),
        queued: BTreeSet::new(),
        edges: BTreeSet::new(),
        quiet: BTreeMap::new(),
        denoted: HashMap::new(),
        locals: BTreeMap::new(),
        queue: Vec::new(),
    };
    search.above(owner);
    search.enqueue(Subtype::Declared(owner));
    while let Some(above) = search.queue.pop() {
        let lends = match above {
            Subtype::Declared(hit) => search.below(hit),
            Subtype::Local { file, at } => search.below_local(file, at),
        };
        if lends {
            return true;
        }
    }
    false
}

/// What is around a supertype clause: a file, and the declaration the clause's type is directly in
/// (`None`: the file itself), or nothing known.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Place {
    In(u32, Option<DeclId>),
    Unknown(u32),
}

struct Search<'a, 'l, 's> {
    resolver: &'a Resolver<'l, 's>,
    method: Hit,
    name: &'a str,
    /// The method's own hierarchy: its type, the types above it, and the types proved to be below it
    /// that do not override it.
    own: BTreeSet<Hit>,
    /// The types whose subtypes were or are to be looked at.
    queued: BTreeSet<Subtype>,
    /// The declared types looked at, each with the type above it by whose name.
    edges: BTreeSet<(Hit, Hit)>,
    /// Whether a type of the view is quiet ([`Search::quiet`]).
    quiet: BTreeMap<Hit, bool>,
    /// What each name written at a place may denote.
    denoted: HashMap<(Place, &'s str), Rc<Denoted>>,
    /// Per file, its local types by the last segment of each supertype's name.
    locals: BTreeMap<u32, HashMap<&'s str, Vec<u32>>>,
    queue: Vec<Subtype>,
}

impl<'s> Search<'_, '_, 's> {
    fn enqueue(&mut self, subtype: Subtype) {
        if self.queued.insert(subtype) {
            self.queue.push(subtype);
        }
    }

    /// Adds `owner` and the types above it to the method's own hierarchy.
    fn above(&mut self, owner: Hit) {
        let mut queue = vec![owner];
        while let Some(hit) = queue.pop() {
            if !self.own.insert(hit) {
                continue;
            }
            let Some((f, d)) = self.resolver.file(hit.file).zip(self.resolver.decl(hit)) else {
                continue;
            };
            let scope = self.resolver.around(hit);
            for written in f.summary.list(d.supertypes) {
                // Every other binding has made the method's use unknown before this search.
                if let TypeBinding::Found(up) =
                    self.resolver.resolve_written(hit.file, &scope, written, 0)
                {
                    queue.push(up);
                }
            }
        }
    }

    /// Looks at each type directly below `above`; whether one may lend the method.
    fn below(&mut self, above: Hit) -> bool {
        let snapshot = self.resolver.snapshot();
        let Some((f, d)) = snapshot.file(above.file).zip(snapshot.decl(above)) else {
            return true;
        };
        let name = f.summary.str(d.name);
        snapshot.subtypes_named(name).any(|subtype| match subtype {
            Subtype::Declared(hit) => self.lends(hit, above, name),
            Subtype::Local { file, at } => {
                let Some(f) = snapshot.file(file) else {
                    return true;
                };
                let Some(l) = usize::try_from(at)
                    .ok()
                    .and_then(|at| f.summary.local_types().get(at))
                else {
                    return true;
                };
                if !self.resolver.step() {
                    return true;
                }
                let below = f.summary.list(l.supertypes).any(|written| {
                    last_segment(written) == name
                        && self
                            .denoted(Place::Unknown(file), written)
                            .may_be(self.resolver, above)
                });
                below && self.local_lends(file, at)
            }
        })
    }

    /// Looks at each type below the local type `at` of `file`, which only its file sees; whether one
    /// may lend the method.
    fn below_local(&mut self, file: u32, at: u32) -> bool {
        let Some(f) = self.resolver.snapshot().file(file) else {
            return true;
        };
        let locals = f.summary.local_types();
        let Some(name) = usize::try_from(at)
            .ok()
            .and_then(|at| locals.get(at))
            .map(|l| f.summary.str(l.name))
        else {
            return true;
        };
        if name.is_empty() {
            return false;
        }
        let by_name = self.locals.entry(file).or_insert_with(|| {
            let mut by_name: HashMap<&'s str, Vec<u32>> = HashMap::new();
            for (at, l) in (0_u32..).zip(locals) {
                for written in f.summary.list(l.supertypes) {
                    by_name.entry(last_segment(written)).or_default().push(at);
                }
            }
            by_name
        });
        let below = by_name.remove(name).unwrap_or_default();
        below
            .into_iter()
            .any(|at| !self.resolver.step() || self.local_lends(file, at))
    }

    /// Whether the local type `at` of `file`, which may be below the method's own, may lend the
    /// method: whether it has another supertype. One that has none is queued.
    fn local_lends(&mut self, file: u32, at: u32) -> bool {
        let several = self
            .resolver
            .snapshot()
            .file(file)
            .zip(usize::try_from(at).ok())
            .and_then(|(f, at)| f.summary.local_types().get(at))
            .is_none_or(|l| l.supertypes.len > 1);
        if !several {
            self.enqueue(Subtype::Local { file, at });
        }
        several
    }

    /// Whether the declared type at `hit`, whose clause writes the name of `above`, may lend the
    /// method; one that may not and does not override it is queued.
    fn lends(&mut self, hit: Hit, above: Hit, name: &str) -> bool {
        // Each edge is looked at apart: a name that is `above`'s is passed over when the type is
        // reached by it, and is another supertype when the type is reached by another.
        if !self.edges.insert((hit, above)) {
            return false;
        }
        if !self.resolver.step() {
            return true;
        }
        let Some(clause) = self.clause(hit) else {
            return true;
        };
        let by: Vec<usize> = (0..)
            .zip(&clause)
            .filter(|(_, (written, denoted))| {
                last_segment(written) == name && denoted.may_be(self.resolver, above)
            })
            .map(|(at, _)| at)
            .collect();
        if by.is_empty() || self.overrides(hit) {
            return false;
        }
        self.enqueue(Subtype::Declared(hit));
        if clause
            .iter()
            .any(|(_, d)| d.proved && d.hits.is_subset(&self.own))
        {
            self.own.insert(hit);
        }
        (0..)
            .zip(&clause)
            .any(|(at, (_, denoted))| by != [at] && !self.all_quiet(denoted, 0))
    }

    /// The names the clause of the type at `hit` writes, and what each may denote.
    fn clause(&mut self, hit: Hit) -> Option<Vec<(&'s str, Rc<Denoted>)>> {
        let snapshot = self.resolver.snapshot();
        let (f, d) = snapshot.file(hit.file).zip(snapshot.decl(hit))?;
        Some(
            f.summary
                .list(d.supertypes)
                .map(|written| {
                    (
                        written,
                        self.denoted(Place::In(hit.file, d.parent), written),
                    )
                })
                .collect(),
        )
    }

    fn denoted(&mut self, place: Place, written: &'s str) -> Rc<Denoted> {
        if let Some(known) = self.denoted.get(&(place, written)) {
            return Rc::clone(known);
        }
        let denoted = Rc::new(match place {
            Place::In(file, parent) => {
                let scope = parent.map_or_else(Vec::new, |decl| {
                    self.resolver.enclosing_of(Hit { file, decl })
                });
                self.resolver.denoted(file, Some(&scope), written)
            }
            Place::Unknown(file) => self.resolver.denoted(file, None, written),
        });
        self.denoted.insert((place, written), Rc::clone(&denoted));
        denoted
    }

    /// Whether the type at `hit` declares the method again, its parameters proved the same.
    fn overrides(&self, hit: Hit) -> bool {
        self.resolver
            .declared(hit, self.name, Member::Method)
            .into_iter()
            .any(|own| self.resolver.same_parameters(own, self.method, 0))
    }

    /// Whether a name is proved to denote a type of the view, and a quiet one.
    fn all_quiet(&mut self, denoted: &Denoted, depth: usize) -> bool {
        denoted.proved && denoted.hits.iter().all(|&hit| self.quiet(hit, depth))
    }

    /// Whether the type at `hit` is proved to have no method of the name that something outside the
    /// index may call: it is of the method's own hierarchy, or neither it nor a type above it has a
    /// method of the name or leaves the index.
    fn quiet(&mut self, hit: Hit, depth: usize) -> bool {
        if self.own.contains(&hit) {
            return true;
        }
        if let Some(&known) = self.quiet.get(&hit) {
            return known;
        }
        if depth > MAX_DEPTH || !self.resolver.step() {
            return false;
        }
        // Until shown: a type above itself is proved nothing.
        self.quiet.insert(hit, false);
        let quiet = !self.resolver.generated(hit.file)
            && self
                .resolver
                .decl(hit)
                .is_some_and(|d| !implicit(d.kind, self.name, Member::Method))
            && self
                .resolver
                .declared(hit, self.name, Member::Method)
                .is_empty()
            && self.clause(hit).is_some_and(|clause| {
                clause
                    .iter()
                    .all(|(_, denoted)| self.all_quiet(denoted, depth.saturating_add(1)))
            });
        self.quiet.insert(hit, quiet);
        quiet
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use jfl_application::queries::snapshot::{FileEntry, Lookup, Snapshot};
    use jfl_domain::{
        ByteOffset, ByteRange, DeclarationInput, Digest, KeyHasher, Language, RelPath,
        SummaryBuilder, SyntaxInputs, SyntaxKey,
    };

    use super::*;

    struct Zero;

    impl KeyHasher for Zero {
        fn update(&mut self, _: &[u8]) {}

        fn finish(self) -> Digest {
            Digest::from_bytes([0; 32])
        }
    }

    /// One file: `class Base { public void run() {} }`, `interface Near {}`, some
    /// `class Si extends Base implements Near {}`, and `locals` local classes `Li extends Base`, each
    /// with one below it.
    fn snapshot(subtypes: u32, locals: u32) -> Snapshot {
        let mut builder = SummaryBuilder::new(Language::Java);
        let mut at = 0_u32;
        let mut range = || {
            at = at.saturating_add(1);
            ByteRange::new(ByteOffset::new(at), ByteOffset::new(at.saturating_add(1))).unwrap()
        };
        let mut declare = |kind, name: &str, parent, supertypes: &[&str]| {
            builder
                .declaration(&DeclarationInput {
                    kind,
                    modifiers: Modifiers::PUBLIC,
                    parent,
                    name,
                    name_range: range(),
                    range: range(),
                    signature: name,
                    params: &[],
                    supertypes,
                    permits: &[],
                    annotations: &[],
                    javadoc: None,
                })
                .unwrap()
        };
        let base = declare(DeclKind::Class, "Base", None, &[]);
        declare(DeclKind::Method, "run", Some(base), &[]);
        declare(DeclKind::Interface, "Near", None, &[]);
        for i in 0..subtypes {
            declare(DeclKind::Class, &format!("S{i}"), None, &["Base", "Near"]);
        }
        for i in 0..locals {
            let name = format!("L{i}");
            builder
                .local_type(range().start(), &name, &["Base"])
                .unwrap();
            builder.local_type(range().start(), "", &[&name]).unwrap();
        }
        let key = SyntaxKey::derive(
            &SyntaxInputs {
                file: Digest::from_bytes([0; 32]),
                grammar: "g",
                grammar_version: "1",
                summariser_version: 1,
            },
            Zero,
        );
        Snapshot::new(
            vec![FileEntry {
                path: RelPath::new("A.java").unwrap(),
                key,
                summary: Arc::new(builder.finish()),
            }],
            &crate::resolve::facts,
        )
    }

    /// Whether `Base.run()` is lent on `budget` lookups, and how many it took.
    fn asked(snapshot: &Snapshot, budget: u32) -> (bool, u32) {
        let hit = |decl| Hit {
            file: 0,
            decl: DeclId(decl),
        };
        let lookup = Lookup::with_budget(snapshot, None, budget);
        let resolver = Resolver(&lookup);
        let lent = lent(
            &resolver,
            hit(0),
            hit(1),
            snapshot.decl(hit(1)).unwrap(),
            "run",
        );
        (lent, budget.saturating_sub(lookup.left()))
    }

    #[test]
    fn should_say_lent_when_the_lookups_run_out_wherever_they_do() {
        for (subtypes, locals) in [(1, 0), (3, 0), (0, 3), (1, 1)] {
            // given: a method that nothing lends, and how many lookups show it
            let snapshot = snapshot(subtypes, locals);
            let (lent, needed) = asked(&snapshot, 1_000);
            assert!(!lent);
            for budget in 0..needed {
                // when
                let (lent, _) = asked(&snapshot, budget);
                // then
                assert!(lent, "{subtypes}, {locals}: {budget} of {needed} lookups");
            }
        }
    }

    #[test]
    fn should_look_up_no_name_twice_when_many_types_of_a_file_write_it() {
        // given: two views, one with ten times the subtypes
        let (few, many) = (snapshot(100, 100), snapshot(1_000, 1_000));
        // when
        let ((_, few), (_, many)) = (asked(&few, 20_000), asked(&many, 20_000));
        // then: a lookup for each type more, and for each local one's own two steps; none for the
        // names that all of them write
        assert_eq!(many.saturating_sub(few), 900 * 3);
    }
}
