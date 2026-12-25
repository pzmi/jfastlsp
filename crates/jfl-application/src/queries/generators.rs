//! What the code a build generates may use (IDX-52, ADR 0043): when a references or implementations
//! answer withholds `complete` for it, and when it only says so beside the answer.
//!
//! `complete` covers the view's files. Code that annotation processors write is not among them, so
//! an answer names it ([`NotCovered::GeneratedCode`]) when a file of the view uses a processor
//! the language knows whose code goes beyond that file. That alone withholds nothing. **The guard** is
//! for the target that generated code may use while no file of the view shows it, which an agent
//! would take for unused. Whatever is not shown to be harmless counts:
//! - a file that uses a processor ([`Snapshot::generator`]), or an annotation of the project's own that
//!   carries a processor's ([`Snapshot::composed`]): the target, a type around it or anything
//!   beside it may be annotated. So does a file with a type below one whose annotation it may inherit
//!   ([`Pass::inherit`]);
//! - [`Reached`]: a member of a type that such a file names, since generated code calls the
//!   constructors, getters and setters of the types an annotated declaration mentions;
//! - a method that such code may call through another type: one that overrides one of either, or that a
//!   type below its own lends to one;
//! - a type of the view whose qualified name such code writes though no file does ([`Snapshot::writes`]: a logging
//!   library's own `LoggerFactory`), and its members as for the names above;
//! - [`Unwritten`]: a declaration that code put into a file uses with neither its name nor its type
//!   written there, which only its shape tells;
//! - a type such code may extend, for an implementations answer ([`may_extend`]), and a method that code put into
//!   a class above a found type may write for it ([`may_write`]);
//! - for an implementations answer, a found type below one that no file of the view declares and nothing proves to be
//!   the JDK's: generated code may declare that type, and implement the method.
//!
//! **A file of another language** counts as one of these by its words alone: it uses a processor when
//! it writes every segment of that one's name. A type it declares is in no table, so a name that
//! generated code comes to is followed into each such file that may declare a type of it: to every name
//! in a type's header there, and for [`Generator::Beans`] to every name. A name in a Kotlin file's comments is
//! none. One that could not be read says nothing here: it withholds `complete` from every target it can see by
//! itself.
//!
//! What none of it sees is a premise, and can give a wrong `complete`: a name in an annotation's string, a
//! generator the language does not know, a type that only a processor's own configuration names, but for a
//! `lombok.config`'s (IDX-64), or that a release newer than the listed one writes (IDX-58), and a library's
//! annotation type that carries a processor's, for which no statement appears when no other file uses a
//! processor.
//!
//! Pinned by: `jfl-composition`'s `tests/definitions/generated.rs`.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap};

use jfl_domain::{
    ByteOffset, Completeness, DeclId, DeclKind, Declaration, IncompleteReason, ListRef, Modifiers,
    NotCovered, RefShape, StrId, last_segment,
};

use super::snapshot::{FileEntry, Hit, Snapshot, Subtype};
use crate::other_names::{OtherNames, is_name_byte};
use crate::resolver::{Added, Generator, KnownGenerator, Unwritten};
use crate::source_tree::own_name;

/// What generated code may use of a snapshot: by its name slots, the types whose members it may use,
/// which are every type a file with [`Generator::Named`] or [`Generator::Beans`] mentions, each of its
/// supertypes and the types nested in either (a superclass's builder, which only a convention names);
/// for the second, also every type that the files of those mention, to a fixpoint. By
/// simple name, so wide.
///
/// Made once per snapshot, on the first answer ([`Snapshot::reached`]), in one pass over those
/// files' sites and at most two visits of each type reached; one more over every site of the
/// view when it declares an annotation that carries a processor's.
#[derive(Debug, Default)]
pub(super) struct Reached {
    types: Vec<Reach>,
    /// The files that use an annotation of the project's own that carries a processor's, with what
    /// that one's code may use.
    composed: BTreeMap<u32, Generator>,
    /// The files with a type below one that may pass a processor's annotation on (`@Inherited`: JMH's `@State`, one of the
    /// project's own that is a `@Singleton`), by name and however far, with what that processor's code may use.
    inherited: BTreeMap<u32, Generator>,
    /// The types that code put into some file names while no file need, with those nested in them.
    written: BTreeSet<Hit>,
    /// What the code put into any of the files may call unwritten.
    unwritten: Unwritten,
    /// How many files use a processor, and how many of them one whose code goes beyond the file.
    files: u32,
    beyond: u32,
}

/// How far generated code goes from a type name.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
enum Reach {
    /// It does not come to it.
    #[default]
    None,
    /// It may use the type's members.
    Members,
    /// And those of the types its file mentions.
    Beans,
}

/// The pass that makes a [`Reached`].
struct Pass<'s> {
    snapshot: &'s Snapshot,
    reached: Reached,
    /// The name slots whose types are still to be looked at.
    queue: Vec<u32>,
    /// The files every name of which is reached as far as [`Reach::Beans`].
    read: BTreeSet<u32>,
    /// The files of other languages, how far each is followed, and those still to be.
    others: Vec<(&'s OtherNames, Reach)>,
    others_queue: Vec<usize>,
    /// Which of them may declare a type of each name.
    declared: HashMap<Cow<'s, str>, Vec<usize>>,
    /// The names of the view's types that none of those files' names can equal ([`plain`]).
    odd: Vec<&'s str>,
    /// Which of them may hold any name ([`OtherNames::hides`]).
    hiding: Vec<usize>,
}

impl Reached {
    /// What `snapshot`'s files reach.
    pub(super) fn of(snapshot: &Snapshot) -> Self {
        let carriers = Carriers::of(snapshot);
        let mut pass = Pass {
            snapshot,
            reached: Self {
                composed: carriers.composed(snapshot),
                ..Self::default()
            },
            queue: Vec::new(),
            read: BTreeSet::new(),
            others: Vec::new(),
            others_queue: Vec::new(),
            declared: HashMap::new(),
            odd: Vec::new(),
            hiding: Vec::new(),
        };
        for (at, other) in snapshot.others().compiled().enumerate() {
            let declared = other.names.declared().map(Cow::Borrowed);
            let odd = other.names.odd().map(Cow::Borrowed);
            for name in declared.chain(odd).chain([other.own_name]) {
                pass.declared.entry(name).or_default().push(at);
            }
            if other.names.hides() {
                pass.hiding.push(at);
            }
            pass.others.push((other.names, Reach::None));
        }
        if !pass.others.is_empty() {
            let types = snapshot.names().map(|(name, _)| name);
            pass.odd = types
                .filter(|name| !plain(name) && snapshot.type_slot(name).is_some())
                .collect();
        }
        let uses_of_others: Vec<Generator> = snapshot
            .others()
            .compiled()
            .map(|other| carriers.written_in(snapshot, other.names, false))
            .collect();
        let others_below = pass.inherit(&carriers, &uses_of_others);
        for file in (0_u32..).take(snapshot.files().len()) {
            let uses = pass.reached.generator(snapshot, file);
            if uses == Generator::Unknown {
                continue;
            }
            let (_, unwritten) = snapshot.generator(file);
            pass.reached.unwritten = Unwritten {
                no_arguments: pass.reached.unwritten.no_arguments || unwritten.no_arguments,
                statics: pass.reached.unwritten.statics || unwritten.statics,
                anything: pass.reached.unwritten.anything || unwritten.anything,
            };
            pass.reached.count(pass.reached.direct(snapshot, file));
            match uses {
                Generator::Own => pass.names(file, Pass::enumeration),
                Generator::Named => pass.names(file, |pass, name| pass.add(name, Reach::Members)),
                Generator::Beans => pass.beans(file),
                Generator::None | Generator::Unknown => {}
            }
        }
        let writes = snapshot.writes();
        if !writes.is_empty() {
            pass.configured();
        }
        for name in writes {
            pass.written(name);
        }
        let others = snapshot.others().compiled();
        for (at, (other, direct)) in others.zip(uses_of_others).enumerate() {
            pass.reached.count(direct);
            let uses = direct.max(others_below.get(at).copied().unwrap_or_default());
            match uses {
                Generator::Own => {
                    for word in pass.words(other.names, other.names.words()) {
                        pass.enumeration(word);
                    }
                }
                Generator::Named => {
                    for word in pass.words(other.names, other.names.words()) {
                        pass.add(word, Reach::Members);
                    }
                }
                Generator::Beans => pass.other(at, Reach::Beans),
                Generator::None | Generator::Unknown => {}
            }
        }
        pass.follow();
        pass.reached
    }

    /// Counts a file that uses `uses`.
    fn count(&mut self, uses: Generator) {
        if uses != Generator::None {
            self.files = self.files.saturating_add(1);
        }
        if uses > Generator::Own {
            self.beyond = self.beyond.saturating_add(1);
        }
    }

    /// How many files use a processor.
    pub(super) const fn files(&self) -> u32 {
        self.files
    }

    /// The source generator `file` uses, by itself or through an annotation of the project's own.
    fn direct(&self, snapshot: &Snapshot, file: u32) -> Generator {
        let composed = self.composed.get(&file).copied().unwrap_or_default();
        snapshot.generator(file).0.max(composed)
    }

    /// The same, or the one that a type above one of the file's types uses.
    fn generator(&self, snapshot: &Snapshot, file: u32) -> Generator {
        let inherited = self.inherited.get(&file).copied().unwrap_or_default();
        self.direct(snapshot, file).max(inherited)
    }

    /// Whether the types named as the one at `slot` are reached.
    pub(super) fn holds(&self, slot: u32) -> bool {
        self.at(slot) != Reach::None
    }

    fn at(&self, slot: u32) -> Reach {
        usize::try_from(slot)
            .ok()
            .and_then(|at| self.types.get(at))
            .copied()
            .unwrap_or_default()
    }

    /// Whether code put into some file may use `d` with neither its name nor its type written there.
    fn calls_unwritten(&self, d: &Declaration) -> bool {
        let Unwritten {
            no_arguments,
            statics,
            anything,
        } = self.unwritten;
        // A record's component stands for its accessor too.
        let method = matches!(d.kind, DeclKind::Method | DeclKind::RecordComponent);
        let empty =
            d.params.len == 0 || (d.params.len == 1 && d.modifiers.contains(Modifiers::VARARGS));
        anything
            || (no_arguments && method && empty)
            || (statics
                && (d.kind.is_type() || (method && d.modifiers.contains(Modifiers::STATIC))))
    }
}

impl<'s> Pass<'s> {
    /// Finds the files with a type below one that may pass a processor's annotation on ([`Reached::inherited`]). In a file
    /// of another language that uses such a processor each type may. `uses`: what each of those files
    /// uses by itself. Gives back what those below use, which a type may be below in turn.
    ///
    /// Pinned by: `jfl-composition`'s
    /// `tests/definitions/generated.rs::should_withhold_complete_when_a_type_above_uses_a_processor`.
    fn inherit(&mut self, carriers: &Carriers<'s>, uses: &[Generator]) -> Vec<Generator> {
        let snapshot = self.snapshot;
        let mut below = vec![Generator::None; self.others.len()];
        let mut seen: HashMap<&'s str, Generator> = HashMap::new();
        let mut queue: Vec<(&'s str, Generator)> = Vec::new();
        let mut passing: HashMap<u32, Vec<DeclId>> = HashMap::new();
        for hit in snapshot.passes_on() {
            passing.entry(hit.file).or_default().push(hit.decl);
        }
        for (file, f) in (0_u32..).zip(snapshot.files()) {
            let uses = self.reached.direct(snapshot, file);
            if matches!(uses, Generator::None | Generator::Unknown) {
                continue;
            }
            let mut types = passing.remove(&file).unwrap_or_default();
            types.extend(carriers.passing(f));
            if types.is_empty() {
                continue;
            }
            let types = types.into_iter().filter_map(|id| f.summary.declaration(id));
            // No declaration says which annotations are inside a local type.
            let locals = f.summary.local_types().iter().map(|l| l.name);
            let names = types.map(|d| d.name).chain(locals);
            queue.extend(names.map(|name| (f.summary.str(name), uses)));
        }
        let mut unnamed = Generator::None;
        let using = uses.iter().zip(&self.others);
        for (_, &(names, _)) in using.filter(|(uses, _)| **uses != Generator::None) {
            let uses = carriers.written_in(snapshot, names, true);
            if uses != Generator::None {
                let declared = names.declared().chain(names.odd());
                queue.extend(declared.map(|name| (name, uses)));
                if names.hides() {
                    unnamed = unnamed.max(uses);
                }
            }
        }
        // The files of other languages that may have a type below each name.
        let mut heading: HashMap<&'s str, Vec<usize>> = HashMap::new();
        if !queue.is_empty() {
            for (at, (names, _)) in self.others.iter().enumerate() {
                for word in names.in_headers() {
                    // A run that starts with a digit may end with a name.
                    let ends = if word.starts_with(|c: char| c.is_ascii_digit()) {
                        word.len()
                    } else {
                        1
                    };
                    for end in (0..ends).filter_map(|from| word.get(from..)) {
                        heading.entry(end).or_default().push(at);
                    }
                }
            }
        }
        // The Java types below a name that only another language's file declares, which no table has.
        let mut outside: Option<HashMap<&'s str, Vec<Subtype>>> = None;
        while let Some((name, uses)) = queue.pop() {
            let known = seen.entry(name).or_default();
            if *known >= uses {
                continue;
            }
            *known = uses;
            let mut types: Vec<Subtype> = snapshot.subtypes_named(name).collect();
            if !self.others.is_empty() && snapshot.type_slot(name).is_none() {
                let outside = outside.get_or_insert_with(|| below_outside(snapshot));
                types.extend(outside.get(name).into_iter().flatten());
            }
            for subtype in types {
                let file = match subtype {
                    Subtype::Declared(hit) => hit.file,
                    Subtype::Local { file, .. } => file,
                };
                let of = self.reached.inherited.entry(file).or_default();
                *of = uses.max(*of);
                if let Some(name) = subtype_name(snapshot, subtype) {
                    queue.push((name, uses));
                }
            }
            let files = if plain(name) {
                heading.get(name).cloned().unwrap_or_default()
            } else {
                self.holding(name)
            };
            for at in files {
                let Some((&(names, _), of)) = self.others.get(at).zip(below.get_mut(at)) else {
                    continue;
                };
                if *of < uses {
                    *of = uses;
                    let declared = names.declared().chain(names.odd());
                    queue.extend(declared.map(|name| (name, uses)));
                    if names.hides() {
                        unnamed = unnamed.max(uses);
                    }
                }
            }
        }
        if unnamed != Generator::None {
            // A type of such a name may be above any type whose clause writes one.
            for ((names, _), of) in self.others.iter().zip(&mut below) {
                if names.hides() || names.odd().next().is_some() {
                    *of = unnamed.max(*of);
                }
            }
            let outside = outside.get_or_insert_with(|| below_outside(snapshot));
            let types = outside.iter().filter(|(name, _)| !plain(name));
            for &subtype in types.flat_map(|(_, types)| types) {
                let file = match subtype {
                    Subtype::Declared(hit) => hit.file,
                    Subtype::Local { file, .. } => file,
                };
                let of = self.reached.inherited.entry(file).or_default();
                *of = unnamed.max(*of);
            }
        }
        below
    }

    /// `words` of the file of another language holding `names`, with the types it may name that are in it in parts.
    fn words(&self, names: &'s OtherNames, words: impl Iterator<Item = &'s str>) -> Vec<&'s str> {
        let odd = self.odd.iter().copied();
        words
            .chain(odd.filter(|name| names.may_hold(name)))
            .chain(names.odd())
            .collect()
    }

    /// Has the file of another language at `at` followed as far as `reach`.
    fn other(&mut self, at: usize, reach: Reach) {
        if let Some((_, seen)) = self.others.get_mut(at)
            && *seen < reach
        {
            *seen = reach;
            self.others_queue.push(at);
        }
    }

    /// The files of other languages that may hold `name`, which is not [`plain`].
    fn holding(&self, name: &str) -> Vec<usize> {
        let whole = [name, &*own_name(name)].map(|name| self.declared.get(name));
        let mut holding: Vec<usize> = whole.into_iter().flatten().flatten().copied().collect();
        if self.snapshot.type_slot(name).is_some() {
            let others = self.others.iter().enumerate();
            let parts = others.filter(|(_, (names, _))| names.may_hold(name));
            holding.extend(parts.map(|(at, _)| at));
        } else {
            holding.extend(&self.hiding);
        }
        holding
    }

    /// Marks the type name `name`, if the view declares one, and queues it when that is further
    /// than before (at most twice). So with each file of another language that may declare one: any that
    /// may hold the name, when that is there in parts.
    fn add(&mut self, name: &str, reach: Reach) {
        let outside = if plain(name) {
            self.declared.get(name).cloned().unwrap_or_default()
        } else {
            self.holding(name)
        };
        for at in outside {
            self.other(at, reach);
        }
        let Some(slot) = self.snapshot.type_slot(name) else {
            return;
        };
        let Ok(at) = usize::try_from(slot) else {
            return;
        };
        let types = &mut self.reached.types;
        if types.len() <= at {
            types.resize(at.saturating_add(1), Reach::None);
        }
        if let Some(seen) = types.get_mut(at)
            && *seen < reach
        {
            *seen = reach;
            self.queue.push(slot);
        }
    }

    /// Marks the types with the qualified name `name`, which code put into some file writes: themselves, since no
    /// file shows it, and their members as for any other name. A file of another language that may declare one is
    /// followed when it writes every segment of the name.
    ///
    /// Pinned by: `jfl-composition`'s
    /// `tests/definitions/generated.rs::should_withhold_complete_when_the_view_declares_a_type_that_lombok_s_code_names`.
    fn written(&mut self, name: &str) {
        let simple = last_segment(name);
        let declaring = self.declared.get(simple).cloned().unwrap_or_default();
        for at in declaring {
            let names = self.others.get(at).map(|(names, _)| *names);
            if names.is_some_and(|names| name.split('.').all(|segment| names.may_hold(segment))) {
                self.other(at, Reach::Members);
            }
        }
        self.written_types(self.snapshot.types_qualified(name));
    }

    /// Marks what a `lombok.config` has Lombok write into the code it makes: the annotations that one names, and
    /// every one of the view when one may name any.
    ///
    /// Pinned by: `jfl-composition`'s
    /// `tests/definitions/lombok_config.rs::should_withhold_complete_when_a_config_names_the_annotation`.
    fn configured(&mut self) {
        let snapshot = self.snapshot;
        for name in snapshot.settings().writes() {
            self.written(name);
        }
        if !snapshot.settings().may_write_any() {
            return;
        }
        for (file, f) in (0_u32..).zip(snapshot.files()) {
            let declared = f.summary.declarations();
            let annotations = declared.filter(|(_, d)| d.kind == DeclKind::Annotation);
            self.written_types(annotations.map(|(decl, _)| Hit { file, decl }).collect());
        }
    }

    /// Marks `types` as code put into some file writes them: themselves, those nested in them, and their members.
    fn written_types(&mut self, mut types: Vec<Hit>) {
        let snapshot = self.snapshot;
        for name in types.iter().filter_map(|&hit| name_of(snapshot, hit)) {
            self.add(name, Reach::Members);
        }
        while let Some(hit) = types.pop() {
            if self.reached.written.insert(hit) {
                let nested = self.snapshot.children(hit);
                types.extend(
                    nested.filter(|&hit| self.snapshot.decl(hit).is_some_and(|d| d.kind.is_type())),
                );
            }
        }
    }

    /// Marks the type name `name` if it is an enum's: a harness runs each of its constants.
    fn enumeration(&mut self, name: &str) {
        let is_enum = self.snapshot.types_named(name).iter().any(|&hit| {
            self.snapshot
                .decl(hit)
                .is_some_and(|d| d.kind == DeclKind::Enum)
        });
        if is_enum {
            self.add(name, Reach::Members);
        }
    }

    /// Gives `each` every name `file` writes, once: its sites' and its imports' last segments.
    fn names(&mut self, file: u32, each: impl Fn(&mut Self, &str)) {
        let Some(f) = self.snapshot.file(file) else {
            return;
        };
        // A name is interned once per file, so its sites are looked up once.
        let mut names: Vec<StrId> = f.summary.references().iter().map(|r| r.name).collect();
        names.sort_unstable();
        names.dedup();
        for name in names {
            each(self, f.summary.str(name));
        }
        // An import adds a site for its last segment alone, and none when it is on demand
        // (`import static a.Car.*`, `import static a.Car.of`).
        for import in f.summary.imports() {
            for segment in f.summary.str(import.name).split('.') {
                each(self, segment);
            }
        }
    }

    /// Marks every type `file` names, as far as a mapper goes: the types of its members, the type
    /// arguments of its supertypes, the bounds of its type parameters.
    fn beans(&mut self, file: u32) {
        if self.read.insert(file) {
            self.names(file, |pass, name| pass.add(name, Reach::Beans));
        }
    }

    /// Follows what is queued, and what that adds, to the end.
    fn follow(&mut self) {
        let snapshot = self.snapshot;
        loop {
            if let Some(at) = self.others_queue.pop() {
                if let Some(&(names, reach)) = self.others.get(at) {
                    let words = if reach == Reach::Beans {
                        self.words(names, names.words())
                    } else {
                        self.words(names, names.in_headers())
                    };
                    for word in words {
                        self.add(word, reach);
                    }
                }
                continue;
            }
            let Some(slot) = self.queue.pop() else {
                return;
            };
            let reach = self.reached.at(slot);
            for &hit in snapshot.types_at(slot) {
                let (Some(f), Some(d)) = (snapshot.file(hit.file), snapshot.decl(hit)) else {
                    continue;
                };
                for written in f.summary.list(d.supertypes) {
                    self.add(last_segment(written), reach);
                }
                for nested in snapshot.children(hit) {
                    let is_type = snapshot.decl(nested).is_some_and(|d| d.kind.is_type());
                    if let Some(name) = name_of(snapshot, nested).filter(|_| is_type) {
                        self.add(name, reach);
                    }
                }
                if reach == Reach::Beans {
                    self.beans(hit.file);
                }
            }
        }
    }
}

/// The types of the view below each name that none of its types has.
fn below_outside(snapshot: &Snapshot) -> HashMap<&str, Vec<Subtype>> {
    let mut below: HashMap<&str, Vec<Subtype>> = HashMap::new();
    for (file, f) in (0_u32..).zip(snapshot.files()) {
        let declared = f.summary.declarations().filter(|(_, d)| d.kind.is_type());
        let declared =
            declared.map(|(decl, d)| (Subtype::Declared(Hit { file, decl }), d.supertypes));
        let locals = (0_u32..).zip(f.summary.local_types());
        let locals = locals.map(|(at, l)| (Subtype::Local { file, at }, l.supertypes));
        for (subtype, supertypes) in declared.chain(locals) {
            for written in f.summary.list(supertypes) {
                let name = last_segment(written);
                if snapshot.type_slot(name).is_none() {
                    below.entry(name).or_default().push(subtype);
                }
            }
        }
    }
    below
}

/// The name of `subtype`; none for an intersection.
fn subtype_name(snapshot: &Snapshot, subtype: Subtype) -> Option<&str> {
    let name = match subtype {
        Subtype::Declared(hit) => name_of(snapshot, hit)?,
        Subtype::Local { file, at } => {
            let f = snapshot.file(file)?;
            let local = f.summary.local_types().get(usize::try_from(at).ok()?)?;
            f.summary.str(local.name)
        }
    };
    (!name.is_empty()).then_some(name)
}

/// Whether a name of a file of another language can equal `name`: any other is there in parts, or with
/// other characters (`Höhe`, `A$B`).
fn plain(name: &str) -> bool {
    name.bytes().all(is_name_byte)
}

/// The names of the project's own annotations that stand for a processor's, with what that processor's code may
/// use: an annotation type that carries one, or one of these, in any language, and another name for either
/// (Kotlin's `typealias One = jakarta.inject.Singleton`).
///
/// Pinned by: `jfl-composition`'s
/// `tests/definitions/generated.rs::should_count_a_kotlin_file_when_it_names_a_processor_by_an_alias` and
/// `tests/definitions/generated.rs::should_count_an_annotation_when_a_file_of_another_language_declares_it`.
#[derive(Debug, Default)]
struct Carriers<'s> {
    names: HashMap<&'s str, Generator>,
    /// The same for every name with a character that is no name's in another language's file, when one that
    /// may spell such a name otherwise ([`OtherNames::hides`]) declares it.
    unnamed: Generator,
    /// Those that a type below one so annotated may have too: `@Inherited`, or carrying one that may be passed on.
    passed: BTreeSet<&'s str>,
    /// Whether a file that hides names declares one of these.
    unnamed_passed: bool,
}

impl<'s> Carriers<'s> {
    /// To a fixpoint over the languages: a Java annotation type may carry a Kotlin one, and the other way.
    fn of(snapshot: &'s Snapshot) -> Self {
        let mut found = Self::default();
        for &hit in snapshot.composed() {
            if let Some(name) = name_of(snapshot, hit) {
                found.raise(name, snapshot.generator(hit.file).0);
            }
        }
        // Every type that a file with one of the words declares is taken for an annotation type.
        let others: Vec<&OtherNames> = snapshot
            .others()
            .compiled()
            .map(|other| other.names)
            .filter(|names| names.may_declare_an_annotation())
            .collect();
        // Each annotation's name to the annotation types that carry it, read when there is one to look for.
        let mut carried: Option<HashMap<&str, Vec<&'s str>>> = None;
        // Each round but the last raises a name, at most three times.
        loop {
            let mut raised = false;
            for names in &others {
                let uses = found.written_in(snapshot, names, false);
                if uses == Generator::None {
                    continue;
                }
                for name in names.declared().chain(names.odd()) {
                    raised |= found.raise(name, uses);
                }
                if names.hides() && found.unnamed < uses {
                    found.unnamed = uses;
                    raised = true;
                }
            }
            if !found.names.is_empty() || found.unnamed != Generator::None {
                let carried = carried.get_or_insert_with(|| carried_by(snapshot));
                for (annotation, by) in carried {
                    let uses = found.uses(annotation);
                    if uses != Generator::None {
                        for name in by {
                            raised |= found.raise(name, uses);
                        }
                    }
                }
            }
            if !raised {
                if !found.names.is_empty() || found.unnamed != Generator::None {
                    found.pass_on(snapshot, &others, carried.unwrap_or_default());
                }
                return found;
            }
        }
    }

    /// Finds which of the names are [`Self::passed`]. `others`: the files of other languages that may declare an
    /// annotation type, whose every one counts when the file names `Inherited`, by another name too, or a passed one.
    fn pass_on(
        &mut self,
        snapshot: &'s Snapshot,
        others: &[&'s OtherNames],
        mut carried: HashMap<&str, Vec<&'s str>>,
    ) {
        let inherited = with_aliases(INHERITED, others);
        let mut queue = carried.remove(INHERITED).unwrap_or_default();
        let types = snapshot.passes_on().iter();
        queue.extend(types.filter_map(|&hit| name_of(snapshot, hit)));
        let mut left: Vec<&OtherNames> = others.to_vec();
        loop {
            while let Some(name) = queue.pop() {
                if self.names.contains_key(name) && self.passed.insert(name) {
                    queue.extend(carried.remove(name).unwrap_or_default());
                }
            }
            left.retain(|names| {
                let passes = names.hides()
                    || holds_any(names, &inherited)
                    || holds_any(names, &self.passed)
                    || snapshot
                        .known()
                        .iter()
                        .any(|known| known.passes_on && writes(names, known));
                if passes {
                    queue.extend(names.declared().chain(names.odd()));
                    self.unnamed_passed |= names.hides();
                }
                !passes
            });
            if queue.is_empty() {
                return;
            }
        }
    }

    /// The types of `file` that may pass one of these on to a type below.
    fn passing(&self, f: &FileEntry) -> Vec<DeclId> {
        let sites = f.summary.references().iter();
        let places: Vec<ByteOffset> = sites
            .filter(|site| site.shape == RefShape::Annotation)
            .filter(|site| {
                let name = f.summary.str(site.name);
                self.passed.contains(name) || (self.unnamed_passed && !plain(name))
            })
            .map(|site| site.range.start())
            .collect();
        if places.is_empty() {
            return Vec::new();
        }
        f.summary.types_holding(&places)
    }

    /// Takes `name` for an annotation that uses `uses`; whether it was not known to go as far.
    fn raise(&mut self, name: &'s str, uses: Generator) -> bool {
        let seen = self.names.entry(name).or_default();
        let raised = *seen < uses;
        *seen = uses.max(*seen);
        raised
    }

    /// What the code for the annotation that Java writes as `name` may use.
    fn uses(&self, name: &str) -> Generator {
        let own = self.names.get(name).copied().unwrap_or_default();
        if plain(name) {
            own
        } else {
            own.max(self.unnamed)
        }
    }

    /// What the processors may use whose names the file of another language holding `names` writes; of all that a type
    /// may pass on to one below, if `passed`.
    fn written_in(&self, snapshot: &Snapshot, names: &OtherNames, passed: bool) -> Generator {
        let known = snapshot
            .known()
            .iter()
            .filter(|known| !passed || known.passes_on)
            .filter(|known| writes(names, known))
            .map(|known| known.uses);
        let own = self
            .names
            .iter()
            .filter(|(name, _)| !passed || self.passed.contains(*name))
            .filter(|(name, _)| names.may_hold(name))
            .map(|(_, &uses)| uses);
        let odd = names.hides() || names.odd().next().is_some();
        let unnamed = (odd && (!passed || self.unnamed_passed)).then_some(self.unnamed);
        known.chain(own).chain(unnamed).max().unwrap_or_default()
    }

    /// The files that annotate something with one of these, by simple name.
    fn composed(&self, snapshot: &Snapshot) -> BTreeMap<u32, Generator> {
        let mut composed = BTreeMap::new();
        if self.names.is_empty() && self.unnamed == Generator::None {
            return composed;
        }
        for (file, f) in (0_u32..).zip(snapshot.files()) {
            let annotations = f.summary.references().iter();
            let uses = annotations
                .filter(|site| site.shape == RefShape::Annotation)
                .map(|site| self.uses(f.summary.str(site.name)))
                .max()
                .unwrap_or_default();
            if uses != Generator::None {
                composed.insert(file, uses);
            }
        }
        composed
    }
}

/// `name` with the others that Kotlin's `typealias` gives it: each name that a file with the word declares, when it
/// names the type or one of these.
///
/// Pinned by: `jfl-composition`'s
/// `tests/definitions/generated.rs::should_withhold_complete_when_a_kotlin_alias_of_inherited_passes_an_annotation_on`.
fn with_aliases<'s>(name: &'s str, others: &[&'s OtherNames]) -> BTreeSet<&'s str> {
    let mut found = BTreeSet::from([name]);
    let mut left: Vec<&OtherNames> = others.to_vec();
    left.retain(|names| names.has("typealias"));
    loop {
        let before = left.len();
        left.retain(|names| {
            let names_one = holds_any(names, &found);
            if names_one {
                found.extend(names.declared().chain(names.odd()));
            }
            !names_one
        });
        if left.len() == before {
            return found;
        }
    }
}

/// Whether the file of another language holding `names` may write one of `wanted`.
fn holds_any(names: &OtherNames, wanted: &BTreeSet<&str>) -> bool {
    wanted.iter().any(|name| names.may_hold(name))
}

/// Whether the file of another language holding `names` writes every segment of `known`'s name.
fn writes(names: &OtherNames, known: &KnownGenerator) -> bool {
    known.name.rsplit('.').all(|segment| names.has(segment))
}

/// The JDK's annotation for an annotation type that the types below an annotated one have too.
const INHERITED: &str = "Inherited";

/// Each annotation's simple name to the names of the Java annotation types that carry it.
fn carried_by(snapshot: &Snapshot) -> HashMap<&str, Vec<&str>> {
    let mut carried: HashMap<&str, Vec<&str>> = HashMap::new();
    for f in snapshot.files() {
        for (_, d) in f.summary.declarations() {
            if d.kind == DeclKind::Annotation {
                for annotation in f.summary.list(d.annotations) {
                    let by = carried.entry(last_segment(annotation)).or_default();
                    by.push(f.summary.str(d.name));
                }
            }
        }
    }
    carried
}

/// Whether `written`, in the supertype clause of a type of the view, is not proved to name a type of the view or of
/// the JDK ([`crate::resolver::NameResolver::names_a_known_type`]): it may be a class that generated code declares.
pub(super) type Unsettled<'a> = &'a dyn Fn(Subtype, &str) -> bool;

/// Whether generated code may use `target` though no file of the view shows it (module
/// documentation). `own_file_only`: only its own file can use it (a private member), so only code
/// generated into that file's types counts.
pub(super) fn may_use(snapshot: &Snapshot, target: Hit, own_file_only: bool) -> bool {
    let reached = snapshot.reached();
    if own_file_only {
        return reached.direct(snapshot, target.file) != Generator::None;
    }
    if reached.generator(snapshot, target.file) != Generator::None {
        return true;
    }
    let Some(d) = snapshot.decl(target) else {
        return false;
    };
    if reached.calls_unwritten(d) {
        return true;
    }
    if reached.written.contains(&target) {
        return true;
    }
    // Any other type that is reached is named by a file of the view, which the answer lists.
    let Some(owner) = d
        .parent
        .filter(|_| !d.kind.is_type())
        .map(|decl| Hit { decl, ..target })
    else {
        return false;
    };
    let own = name_of(snapshot, owner).and_then(|name| snapshot.type_slot(name));
    own.is_some_and(|slot| reached.holds(slot)) || called_through(snapshot, d, target, owner)
}

/// Whether generated code may call the method `target`, declared as `d` in `owner`, through another
/// type's method of its name: one a supertype of `owner` declares, however far up, or a supertype of a
/// type below `owner`, which inherits `target` and so lends it. A method that generated code puts into such a type
/// counts (Lombok's `equals` calls the `getX` that a class below overrides). All by name; a type below that declares
/// the method again is not told apart.
///
/// A type above that generated code may declare is not asked for: no table has it, so the answer has
/// [`IncompleteReason::ImplicitUses`] already. Pinned by: `jfl-composition`'s
/// `tests/definitions/generated.rs::should_not_be_complete_when_only_a_generated_class_above_calls_the_method`.
fn called_through(snapshot: &Snapshot, d: &Declaration, target: Hit, owner: Hit) -> bool {
    if !matches!(d.kind, DeclKind::Method | DeclKind::RecordComponent)
        || d.modifiers.contains(Modifiers::STATIC)
    {
        return false;
    }
    let Some(name) = name_of(snapshot, target) else {
        return false;
    };
    let declares = |hit: Hit| {
        snapshot
            .decl(hit)
            .is_some_and(|d| d.kind == DeclKind::Method)
            && name_of(snapshot, hit) == Some(name)
    };
    let reached = snapshot.reached();
    let mut seen: BTreeSet<u32> = BTreeSet::new();
    let mut clauses = clauses_from(snapshot, owner);
    while let Some((file, supertypes)) = clauses.pop() {
        let Some(f) = snapshot.file(file) else {
            continue;
        };
        for written in f.summary.list(supertypes) {
            let Some(slot) = snapshot.type_slot(last_segment(written)) else {
                continue;
            };
            if !seen.insert(slot) {
                continue;
            }
            for &above in snapshot.types_at(slot) {
                let used = reached.holds(slot)
                    || reached.generator(snapshot, above.file) != Generator::None;
                if used
                    && (snapshot.children(above).any(declares)
                        || may_write(snapshot, above, name, d.params.len))
                {
                    return true;
                }
                if let Some(d) = snapshot.decl(above) {
                    clauses.push((above.file, d.supertypes));
                }
            }
        }
    }
    false
}

/// The supertype clauses, each with its file, of `owner` and of every type below it, by name.
fn clauses_from(snapshot: &Snapshot, owner: Hit) -> Vec<(u32, ListRef)> {
    let mut clauses = Vec::new();
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    let mut queue: Vec<&str> = Vec::new();
    if let (Some(d), Some(name)) = (snapshot.decl(owner), name_of(snapshot, owner)) {
        clauses.push((owner.file, d.supertypes));
        seen.insert(name);
        queue.push(name);
    }
    while let Some(name) = queue.pop() {
        for subtype in snapshot.subtypes_named(name) {
            let below = match subtype {
                Subtype::Declared(hit) => snapshot
                    .decl(hit)
                    .map(|d| (hit.file, d.supertypes, name_of(snapshot, hit))),
                Subtype::Local { file, at } => snapshot.file(file).and_then(|f| {
                    let local = f.summary.local_types().get(usize::try_from(at).ok()?)?;
                    Some((file, local.supertypes, Some(f.summary.str(local.name))))
                }),
            };
            let Some((file, supertypes, name)) = below else {
                continue;
            };
            clauses.push((file, supertypes));
            // An intersection has no name, and nothing is below it.
            if let Some(name) = name.filter(|name| !name.is_empty())
                && seen.insert(name)
            {
                queue.push(name);
            }
        }
    }
    clauses
}

/// Whether generated code may write a type below one of `types`, an implementations answer's own and
/// those found below them: it may extend what it knows (a mapper's interface, a factory's
/// `implementing = Shapes.class`). A question [`Open::File`] is only about code put into their files.
pub(super) fn may_extend(
    snapshot: &Snapshot,
    open: Open,
    mut types: impl Iterator<Item = Hit>,
) -> bool {
    let reached = snapshot.reached();
    let own = |hit: Hit| reached.generator(snapshot, hit.file) != Generator::None;
    let named = |hit: Hit| {
        let slot = name_of(snapshot, hit).and_then(|name| snapshot.type_slot(name));
        slot.is_none_or(|slot| reached.holds(slot))
    };
    match open {
        Open::Never => false,
        Open::File => types.any(own),
        Open::View => types.any(|hit| own(hit) || named(hit)),
    }
}

/// Whether code put into the type at `class` may give it a method `name` of `arguments` parameters that a
/// type below it has as its own: `class Q extends P implements Shape {}` has `Shape.getArea()` from the `@Getter`
/// on `P`'s field `area`. An accessor's name is the field's, less a prefix that a setting names (`mArea`),
/// after `get`, `set`, `is`, `with` or nothing, and may end in `By`; the case of the first letter is a setting too.
///
/// Pinned by: `jfl-composition`'s
/// `tests/definitions/generated.rs::should_withhold_complete_when_generated_code_in_a_class_above_may_implement_the_method`.
pub(super) fn may_write(snapshot: &Snapshot, class: Hit, name: &str, arguments: u32) -> bool {
    match snapshot.adds(class.file) {
        Added::None | Added::Others => false,
        Added::Any => true,
        Added::Accessors if arguments > 1 => false,
        Added::Accessors => {
            if ["canEqual", "equals", "hashCode", "toString"].contains(&name) {
                return true;
            }
            let ends = |field: &str, stem: &str| {
                field
                    .len()
                    .checked_sub(stem.len())
                    .and_then(|at| field.get(at..))
                    .is_some_and(|end| end.eq_ignore_ascii_case(stem))
            };
            let bare = ["get", "set", "is", "with", ""].map(|prefix| name.strip_prefix(prefix));
            let of = |field: &str| {
                bare.iter().flatten().any(|stem| {
                    let short = stem.strip_suffix("By");
                    [Some(*stem), short]
                        .into_iter()
                        .flatten()
                        .any(|stem| !stem.is_empty() && ends(field, stem))
                })
            };
            // The other case of a letter beyond ASCII is not looked up: such a field may give any name.
            let of = |field: &str| !field.is_ascii() || of(field);
            snapshot.children(class).any(|member| {
                snapshot
                    .decl(member)
                    .is_some_and(|d| matches!(d.kind, DeclKind::Field | DeclKind::RecordComponent))
                    && name_of(snapshot, member).is_some_and(of)
            })
        }
    }
}

/// How far a type or a method is open to being extended or overridden by generated code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Open {
    /// By nothing: a `final` type, an enum, a record; a `final`, `static` or `private` method.
    Never,
    /// By code put into its own file: a private type inside another.
    File,
    /// By any code.
    View,
}

/// How far the declaration `hit` is [`Open`].
pub(super) fn open(snapshot: &Snapshot, hit: Hit) -> Open {
    let Some(d) = snapshot.decl(hit) else {
        return Open::View;
    };
    let has = |modifier| d.modifiers.contains(modifier);
    let fixed = has(Modifiers::FINAL)
        || matches!(d.kind, DeclKind::Enum | DeclKind::Record)
        || (d.kind == DeclKind::Method && (has(Modifiers::STATIC) || has(Modifiers::PRIVATE)));
    if fixed {
        Open::Never
    } else if has(Modifiers::PRIVATE) {
        Open::File
    } else {
        Open::View
    }
}

/// The name `hit` declares.
fn name_of(snapshot: &Snapshot, hit: Hit) -> Option<&str> {
    let f = snapshot.file(hit.file)?;
    Some(f.summary.str(snapshot.decl(hit)?.name))
}

/// `completeness` with generated code accounted for, and what is to be said beside the answer:
/// withheld when `may_use`, else named beside it when a file uses a processor whose code goes beyond
/// that file: a harness's cannot use a target of another. A file whose language no resolver reads withholds
/// it from every answer, since what that file uses is not known.
pub(super) fn account(
    snapshot: &Snapshot,
    completeness: Completeness,
    may_use: bool,
) -> (Completeness, Option<NotCovered>) {
    let reached = snapshot.reached();
    let unread = snapshot.unread_files();
    if may_use || unread > 0 {
        let files = reached.files.saturating_add(unread);
        let reason = IncompleteReason::GeneratedSourcesUnknown { files };
        return (completeness.and(reason), None);
    }
    let files = reached.beyond;
    let said = (files > 0).then_some(NotCovered::GeneratedCode { files });
    (completeness, said)
}
