//! A pinned generation's name tables and the language-neutral vocabulary of name resolution
//! (IDX-10; split from the Java resolver by IDX-17's second slice): the [`Snapshot`] every query
//! of a generation shares, a declaration of it ([`Hit`]), what a name at a site binds to
//! ([`Outcome`], [`Unproved`]), the site under a cursor ([`Cursor`]) and one query's lookup budget
//! and deadline ([`Lookup`]). The rules that bind a name are a language's, behind the
//! [`crate::resolver::NameResolver`] port (`jfl-lang-java` for Java); nothing here reads a
//! language's scoping rules.
//!
//! What a language decides about a file when the tables are built ([`FileFacts`]: whether its
//! types may hold members its summary lacks, whether it uses a source generator) is asked of the
//! file's language once per file and kept per file, so an update reads only the changed files.

use core::fmt;
use core::ops::{Deref, Range};
use std::collections::{BTreeSet, HashMap};
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU32, Ordering};
use std::sync::{Arc, OnceLock, PoisonError, RwLock};

use jfl_domain::{
    ByteOffset, ByteRange, DeclId, DeclKind, Declaration, Evidence, FileSummary, FileUri,
    Modifiers, Premise, RefShape, ReferenceSite, RelPath, StrId, SyntaxKey, last_segment,
};

use super::Deadline;
use super::generators::Reached;
use crate::accessors::may_be_accessor;
use crate::gradle_api;
use crate::library_names::{Copy, LibraryNames};
use crate::lombok_config::Settings;
use crate::project_model::layout::{Borne, SourceSets};
use crate::resolver::{
    Added, AddedMembers, AddedTo, ClassChange, FileFacts, Generator, KnownGenerator, Unwritten,
};
use crate::source_tree::{Altered, OtherSources};

/// The most links followed up a declaration's parents: a chain longer than any a summary holds
/// (or a cycle) ends the walk.
pub(super) const MAX_NESTING: usize = 128;

/// The most lookups (a type's members, a type name) one query makes: hostile hierarchies (wide
/// and deep supertype clauses) cannot make it slow. Past it, every further lookup answers
/// "outside the index", which is conservative. Pinned by `jfl-lang-java`'s
/// `resolve::tests::should_stop_at_the_budget_when_a_hierarchy_is_hostile`.
pub const STEP_BUDGET: u32 = 20_000;

/// A declaration of the snapshot: its file and its id there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Hit {
    /// The file, an index into the snapshot's files.
    pub file: u32,
    /// The declaration.
    pub decl: DeclId,
}

/// One indexed file of the pinned generation.
#[derive(Debug, Clone)]
pub struct FileEntry {
    /// Its path under the view's root.
    pub path: RelPath,
    /// The key of the bytes it summarises.
    pub key: SyntaxKey,
    /// Its summary, shared with the generation.
    pub summary: Arc<FileSummary>,
}

/// A pinned generation's summaries in path order, with every declaration by simple name (a
/// constructor under its type's) and the type declarations apart: built once per generation and
/// shared by its queries ([`super::QueryCache`]), or made from the previous generation's by
/// [`Snapshot::update`], which touches only the files that changed.
#[derive(Debug)]
pub struct Snapshot {
    files: Vec<FileEntry>,
    /// Each distinct declaration name to its slot in `table`.
    names: HashMap<Box<str>, u32>,
    table: NameTable,
    /// Per file, `(parent, child)` for every declaration with a parent, by parent: a type's
    /// members are a binary search away, so a lookup's cost does not grow with its file.
    children: Vec<Vec<(DeclId, DeclId)>>,
    /// Per file, the members its types may hold that its summary lacks ([`FileFacts::adds`]).
    adds: Vec<Added>,
    /// Per file, the same by type ([`FileFacts::members`]).
    members: Vec<AddedMembers>,
    /// Per file, the source generator it uses ([`FileFacts::generator`]) and what the code put into it
    /// may call unwritten ([`FileFacts::unwritten`]).
    generators: Vec<(Generator, Unwritten)>,
    /// The types that code put into a file names unwritten, each list with its file ([`FileFacts::writes`]), in no
    /// order.
    writes: Vec<(u32, &'static [&'static str])>,
    /// The annotation types that carry a generator's annotation ([`FileFacts::composed`]), in no order.
    composed: Vec<Hit>,
    /// The types that may pass a generator's annotation on ([`FileFacts::passes_on`]), in no order.
    passes_on: Vec<Hit>,
    /// The files that may put an interface on an object ([`FileFacts::makes_proxies`]), in no order.
    makes_proxies: Vec<u32>,
    /// What files say of a tool that changes classes ([`FileFacts::changes`]), each with its file, in no order.
    changes: Vec<(u32, ClassChange)>,
    /// The files whose classes such a tool may change, as ranges in order ([`Snapshot::is_altered`]).
    altered: Vec<Range<u32>>,
    /// Whether AspectJ alone changes them ([`Snapshot::altered_by_aspectj_alone`]).
    by_aspectj_alone: bool,
    /// The files with a member that is in no type ([`has_loose_member`]), in order.
    compact: Vec<u32>,
    /// The files with a syntax error, in order, each with the names that it uses outside its members ([`names_outside`]).
    outside: Vec<(u32, Box<[StrId]>)>,
    /// How many files no resolver reads.
    unread: u32,
    /// Every type by the types its clause names, in order, made on the first answer that looks down
    /// a hierarchy and kept by an update ([`Snapshot::update_below`]).
    below: OnceLock<BelowTable>,
    /// The first segments of the files' packages; made when first asked for.
    roots: OnceLock<BTreeSet<Box<str>>>,
    /// What generated code may use, made on the first answer that asks and from this generation's
    /// tables and other files alone: an update starts without it.
    reached: OnceLock<Reached>,
    /// How many files had a syntax error when summarised ([`FileSummary::syntax_errors`]).
    broken: u32,
    /// The generation's files of other languages, which no table here holds (IDX-34).
    others: OtherSources,
    /// The generators known by name ([`crate::resolver::NameResolver::generators`]), which one of those
    /// files may use.
    known: Vec<KnownGenerator>,
    /// What the generation's `lombok.config`s may say (IDX-68, IDX-64).
    settings: Settings,
    /// What the build says of the source sets, for the answer at hand ([`Snapshot::set_source_sets`]).
    source_sets: Option<SourceSets>,
    /// What the cached JARs say, which is no part of the generation ([`Snapshot::set_libraries`]).
    libraries: RwLock<Arc<LibraryNames>>,
}

/// Every type by the names of the view its clause writes.
#[derive(Debug)]
struct BelowTable {
    /// In order.
    entries: Vec<Below>,
    /// How many slots there were when every clause was read: a name with a later slot may be written
    /// by a clause that has no entry for it.
    slots: usize,
}

/// A type whose supertype clause writes a name of the view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Below {
    /// The slot of the name's last segment.
    slot: u32,
    subtype: Subtype,
}

/// A type that names a supertype: one of the tables, or one the declarations leave out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Subtype {
    /// A declared type.
    Declared(Hit),
    /// A local type or an intersection of the file at `file`: its index in
    /// [`FileSummary::local_types`].
    Local {
        /// The file.
        file: u32,
        /// The index.
        at: u32,
    },
}

/// `(parent, child)` for every declaration of `f` with a parent, by parent.
fn parent_pairs(f: &FileEntry) -> Vec<(DeclId, DeclId)> {
    // Sized once: nearly every declaration has a parent, and a grown list keeps its room.
    let mut pairs = Vec::with_capacity(f.summary.parts().declarations.len());
    pairs.extend(
        f.summary
            .declarations()
            .filter_map(|(id, d)| Some((d.parent?, id))),
    );
    pairs.sort_unstable();
    pairs
}

/// Whether a method or a field of `summary` stands at the top of its file, in no type that is written.
fn has_loose_member(summary: &FileSummary) -> bool {
    let mut top = summary.declarations().filter(|(_, d)| d.parent.is_none());
    top.any(|(_, d)| matches!(d.kind, DeclKind::Method | DeclKind::Field))
}

/// The names that a file with a syntax error uses outside its members, by their text and each once: a header that is broken, or a member that
/// is cut, leaves its name behind as such a use. One behind a `.` is no declaration's. `None` for a file without an error.
///
/// Read once for a file and not for each lookup, which would be its uses times its members each time.
///
/// Pinned by: `queries::snapshot::tests::should_know_the_names_outside_the_members_when_a_file_is_broken`.
fn names_outside(summary: &FileSummary) -> Option<Box<[StrId]>> {
    if !summary.syntax_errors() {
        return None;
    }
    let members = summary.declarations().filter(|(_, d)| !d.kind.is_type());
    let mut members: Vec<ByteRange> = members.map(|(_, d)| d.range).collect();
    members.sort_unstable();
    // How far those reach that start up to each: a place that the last one before it does not reach is in none.
    let mut reach = ByteOffset::new(0);
    let reached: Vec<(ByteOffset, ByteOffset)> = (members.iter())
        .map(|member| {
            reach = reach.max(member.end());
            (member.start(), reach)
        })
        .collect();
    let is_in_one = |at: ByteOffset| {
        let before = reached.partition_point(|(start, _)| *start <= at);
        let last = before.checked_sub(1).and_then(|last| reached.get(last));
        last.is_some_and(|(_, reach)| at < *reach)
    };
    let behind = |shape| matches!(shape, RefShape::QualifiedCall | RefShape::QualifiedName);
    let sites = summary.references().iter();
    let outside = sites.filter(|site| !behind(site.shape) && !is_in_one(site.range.start()));
    let mut names: Vec<StrId> = outside.map(|site| site.name).collect();
    names.sort_unstable();
    names.dedup();
    names.sort_by_key(|&name| summary.str(name));
    Some(names.into())
}

/// Whether one of `names`, in the order of [`names_outside`], is the one that `is` says equal of. It is asked of few of them.
fn is_among(names: &[StrId], mut is: impl FnMut(StrId) -> core::cmp::Ordering) -> bool {
    names.binary_search_by(|&id| is(id)).is_ok()
}

/// `file` with its `change`, unless that is none.
fn changing(file: u32, change: ClassChange) -> Option<(u32, ClassChange)> {
    (change != ClassChange::None).then_some((file, change))
}

/// The new index of old file `file`, if an update kept it (`kept`: old index to new).
fn renumbered(kept: &[Option<u32>], file: u32) -> Option<u32> {
    kept.get(usize::try_from(file).ok()?).copied().flatten()
}

/// `hits` with each file renumbered by `kept`; a hit of a file not kept is dropped (there is
/// none: [`Snapshot::remove`] took them out first), never pointed at another file.
fn renumber(hits: &mut Vec<Hit>, kept: &[Option<u32>]) {
    hits.retain_mut(|hit| match renumbered(kept, hit.file) {
        Some(file) => {
            hit.file = file;
            true
        }
        None => false,
    });
}

/// `hits` and `more`, both in [`Hit`] order, merged in that order.
fn merged(hits: &[Hit], more: impl Iterator<Item = Hit>) -> Vec<Hit> {
    let mut out = Vec::with_capacity(hits.len());
    let mut old = hits.iter().copied().peekable();
    for hit in more {
        while let Some(&first) = old.peek() {
            if first > hit {
                break;
            }
            out.push(first);
            old.next();
        }
        out.push(hit);
    }
    out.extend(old);
    out
}

/// The distinct declaration names laid out in one text, each with its declarations: what a
/// workspace symbol scan reads front to back (a hash map's boxed keys cost a cache miss each:
/// 8.7 ms against 2 ms on the medium corpus, `just bench-queries`). A name's slot stays when its
/// last declaration goes (an empty slot, skipped by the scan and reused if the name comes back),
/// so an update never moves another name; past [`MAX_EMPTY_SHARE`] empty slots the snapshot is
/// built afresh.
#[derive(Debug, Default)]
struct NameTable {
    text: String,
    /// Per slot: its name's bytes in `text`.
    spans: Vec<(u32, u32)>,
    /// Per slot: its declarations.
    slots: Vec<Slot>,
    /// How many slots hold no declaration.
    empty: usize,
}

/// One name's declarations, each list in [`Hit`] order (path order, then declaration order).
#[derive(Debug, Default)]
struct Slot {
    hits: Vec<Hit>,
    /// The type declarations among `hits`.
    types: Vec<Hit>,
}

/// The share of a table's slots that may be empty before an update builds the snapshot afresh.
const MAX_EMPTY_SHARE: usize = 2;

/// The share of the files that may change (removed and added counted apart) before an update
/// builds the snapshot afresh: past it a fresh build costs no more (a branch switch, a settle's
/// first slices).
const MAX_CHANGED_SHARE: usize = 2;

/// One query's lookups over a [`Snapshot`], with their own budget: [`STEP_BUDGET`] lookups, and
/// the deadline read at the first and every [`DEADLINE_EVERY`] after. A language's resolver
/// spends one step per lookup ([`Lookup::step`]); once the deadline passes the budget is spent and
/// the query reads [`Lookup::cut`]: the resolution's outcome is then no answer.
pub struct Lookup<'s> {
    snapshot: &'s Snapshot,
    /// Lookups left ([`STEP_BUDGET`]).
    steps: AtomicU32,
    /// The budget it started with.
    budget: u32,
    /// Read every [`DEADLINE_EVERY`] lookups; once passed, the budget is spent.
    deadline: Option<&'s dyn Deadline>,
    /// Whether the deadline passed during the resolution.
    cut: AtomicBool,
    /// Whether a premise about the build is granted ([`Lookup::granted`]).
    given: bool,
    /// The premises that were asked for, a bit for each of [`ASKED`] ([`Lookup::leans_on`]).
    asked: AtomicU16,
}

impl fmt::Debug for Lookup<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Lookup")
            .field("steps", &self.steps)
            .field("cut", &self.cut)
            .finish_non_exhaustive()
    }
}

/// The premises that a lookup asks for ([`Lookup::refuses`]); the standard layout is known by the evidence of a proof.
const ASKED: [Premise; 9] = [
    Premise::WrittenClasses,
    Premise::OneBuild,
    Premise::JdkMembers,
    Premise::Resources,
    Premise::GradleApi,
    Premise::UnreadJars,
    Premise::AwaitedJars,
    Premise::NoCopy,
    Premise::BrokenFile,
];

/// The directory below which the package `package` has its files in `directory`: `src/main/java` for `src/main/java/a/b` and
/// `a.b`. `None` where the directory is not named so.
fn source_root<'d>(directory: &'d str, package: &str) -> Option<&'d str> {
    if package.is_empty() {
        return Some(directory);
    }
    let mut rest = directory;
    for segment in package.rsplit('.') {
        let (above, last) = rest.rsplit_once('/').unwrap_or(("", rest));
        if last != segment {
            return None;
        }
        rest = above;
    }
    Some(rest)
}

/// How many lookups pass between two readings of the deadline: each lookup is a few binary
/// searches, so the deadline is read every few microseconds of work.
const DEADLINE_EVERY: u32 = 64;

impl<'s> Lookup<'s> {
    /// Lookups over `snapshot` with a full budget ([`STEP_BUDGET`]) that stop when `deadline`
    /// passes.
    #[must_use]
    pub fn new(snapshot: &'s Snapshot, deadline: Option<&'s dyn Deadline>) -> Self {
        Self::with_budget(snapshot, deadline, STEP_BUDGET)
    }

    /// [`Lookup::new`] with `budget` lookups instead of [`STEP_BUDGET`]. A test seam: the queries
    /// build every lookup with [`Lookup::new`], and only tests ask for another budget (a spent
    /// one: `jfl-lang-java`'s resolver tests and the `name_resolver` contract suite's
    /// `claims_no_more_on_a_spent_budget`). It stays public because those tests are other
    /// crates'.
    #[must_use]
    pub fn with_budget(
        snapshot: &'s Snapshot,
        deadline: Option<&'s dyn Deadline>,
        budget: u32,
    ) -> Self {
        Self {
            snapshot,
            steps: AtomicU32::new(budget),
            budget,
            deadline,
            cut: AtomicBool::new(false),
            given: false,
            asked: AtomicU16::new(0),
        }
    }

    /// What `ask` finds, with a budget of its own, given each premise about the build that a lookup asks for, and the greatest
    /// that it asked for: it proves nothing before the build says so. `None` when nothing was found, when none was asked for,
    /// and when the deadline cut it short, which then cuts this lookup too.
    pub(super) fn granted<T>(&self, ask: impl FnOnce(&Self) -> Option<T>) -> Option<(T, Premise)> {
        let (found, premise) = self.granting(|given| (ask(given), given.leans_on()));
        if self.cut() {
            return None;
        }
        found.zip(premise)
    }

    /// What `ask` finds, with a budget of its own, given each premise about the build that a lookup asks for. The deadline that
    /// cuts it short cuts this lookup too.
    pub(super) fn granting<T>(&self, ask: impl FnOnce(&Self) -> T) -> T {
        let given = Self {
            given: true,
            ..Self::with_budget(self.snapshot, self.deadline, self.budget)
        };
        let found = ask(&given);
        if given.cut() {
            self.cut.store(true, Ordering::Relaxed);
        }
        found
    }

    /// The greatest premise about the build that this lookup asked for, granted or not.
    pub(super) fn leans_on(&self) -> Option<Premise> {
        let asked = self.asked.load(Ordering::Relaxed);
        let of = |(bit, premise): (u32, &Premise)| (asked >> bit & 1 == 1).then_some(*premise);
        (0..).zip(&ASKED).filter_map(of).max()
    }

    /// Notes that `premise` is asked for. Whether it is refused: it is not where the lookup is given each ([`Lookup::granting`]).
    pub fn refuses(&self, premise: Premise) -> bool {
        let bits = (0..).zip(&ASKED).filter(|(_, asked)| **asked == premise);
        let bits = bits.fold(0, |bits, (bit, _)| bits | 1_u16 << bit);
        self.asked.fetch_or(bits, Ordering::Relaxed);
        !self.given
    }

    /// [`Snapshot::may_lack`], unless classes are taken as they are written, and a file with a syntax error as its layout has it
    /// ([`Lookup::granted`]). **Not so a member in no type:** it is in none by the layout as well.
    ///
    /// Pinned by: `jfl-composition`'s
    /// `tests/definitions/broken.rs::should_know_a_member_as_likely_when_its_file_is_broken_elsewhere`.
    pub fn may_lack(&self, file: u32) -> bool {
        self.snapshot.is_loose(file)
            || (self.snapshot.is_misread(file) && self.refuses(Premise::BrokenFile))
            || (self.snapshot.is_altered(file) && self.refuses(Premise::WrittenClasses))
    }

    /// [`Snapshot::added_members`], or what the layout says of a file with a syntax error where [`Lookup::may_lack`] takes it so.
    pub fn added_members(&self, file: u32) -> &'s AddedMembers {
        if self.may_lack(file) {
            self.snapshot.added_members(file)
        } else {
            self.snapshot.stored_members(file)
        }
    }

    /// Whether what `file` names by its qualified name may be another class than the one that the file `named` declares, since
    /// the two are of two builds ([`OtherSources::are_of_one_build`]): a sample is mostly compiled against a published version
    /// of the library beside it. Unless the two are taken to be compiled together ([`Lookup::granted`]).
    ///
    /// Pinned by: `jfl-composition`'s `tests/definitions/builds.rs`.
    pub fn may_be_of_another_build(&self, file: u32, named: u32) -> bool {
        let paths = self.snapshot.file(file).zip(self.snapshot.file(named));
        let one = paths.is_some_and(|(a, b)| self.others().are_of_one_build(&a.path, &b.path));
        !one && self.refuses(Premise::OneBuild)
    }

    /// Whether what `file` names by its qualified name may be a library's class and not the one of the file `named`, whose
    /// type at the top is `top`: something in reach says so (ADR 0049). Unless the build is taken to compile against the
    /// view's ([`Lookup::granted`]).
    ///
    /// - **The file is below a `resources` directory,** and is mostly data for a test. A file beside it is compiled with it.
    /// - **A JAR in a cache has the class,** or is not read for it. A class that is being compiled wins over one on the class
    ///   path, so a file of the same source root is not asked for.
    /// - **Gradle's own API may have it** ([`gradle_api`]), which is in no cache.
    ///
    /// Pinned by: `jfl-composition`'s `tests/definitions/copies.rs`.
    pub fn may_be_a_library_s(&self, file: u32, named: u32, top: &str) -> bool {
        let Some((by, of)) = self.snapshot.file(file).zip(self.snapshot.file(named)) else {
            return true;
        };
        let (from, to) = (by.path.directory(), of.path.directory());
        if from == to {
            return false;
        }
        if to.split('/').any(|segment| segment == "resources") && self.refuses(Premise::Resources) {
            return true;
        }
        let package = self.snapshot.package(named);
        let of_gradle = gradle_api::may_have(package);
        let copy = {
            let libraries = self.snapshot.libraries();
            if libraries.has_no_class() {
                Copy::None
            } else {
                libraries.copy_of(&package.replace('.', "/"), top)
            }
        };
        if !of_gradle && copy == Copy::None {
            return false;
        }
        let root = source_root(to, package);
        if root.is_some() && source_root(from, self.snapshot.package(file)) == root {
            return false;
        }
        if of_gradle && self.refuses(Premise::GradleApi) {
            return true;
        }
        match copy {
            Copy::None => false,
            Copy::There => self.refuses(Premise::NoCopy),
            Copy::Unknown => self.refuses(Premise::UnreadJars),
            Copy::Awaited => self.refuses(Premise::AwaitedJars),
        }
    }

    /// The snapshot looked up.
    #[must_use]
    pub const fn snapshot(&self) -> &'s Snapshot {
        self.snapshot
    }

    /// Whether the deadline passed during the resolution: its outcome is then not an answer.
    #[must_use]
    pub fn cut(&self) -> bool {
        self.cut.load(Ordering::Relaxed)
    }

    /// The lookups left of its budget.
    #[must_use]
    pub fn left(&self) -> u32 {
        self.steps.load(Ordering::Relaxed)
    }

    /// One lookup of the budget; `false` once it is spent or the deadline passed.
    pub fn step(&self) -> bool {
        let Ok(left) = self
            .steps
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |left| {
                left.checked_sub(1)
            })
        else {
            return false;
        };
        // The first lookup reads the deadline too: a query that starts late stops at once.
        if self.budget.saturating_sub(left) % DEADLINE_EVERY == 0
            && self.deadline.is_some_and(|d| d.passed())
        {
            self.cut.store(true, Ordering::Relaxed);
            self.steps.store(0, Ordering::Relaxed);
            return false;
        }
        true
    }
}

impl Deref for Lookup<'_> {
    type Target = Snapshot;

    fn deref(&self) -> &Snapshot {
        self.snapshot
    }
}

/// Why a binding is not proved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unproved {
    /// A supertype outside the index (or an anonymous class's) may declare the name first.
    Supertype,
    /// Several declarations of the view fit equally (duplicates, or a type variable).
    Ambiguous,
    /// An on-demand or module import that may name a type outside the index.
    Import,
    /// The name may be a type variable, a local class or a local variable (a pattern variable,
    /// a lambda parameter), which the index does not hold.
    Local,
    /// A type of the file's package in another directory: not proved, since the package may hold types the snapshot lacks, and
    /// only the source sets of one module's main and tests are told apart, by the build's model (PROJ-02).
    SamePackage,
    /// Bound by the scope rules, which [`super::admit`] does not take as evidence.
    ScopeRules,
    /// The overloads of an owner the scope rules bound, which `admit` does not take as evidence.
    Overloads,
    /// The resolver binds it, given something about the build that no build was asked (ADR 0049).
    Unconfirmed(Premise),
}

/// What a name at a site binds to: the answer before positions are converted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// One declaration, with evidence.
    Exact(Hit),
    /// The owner type is proved, the overload is not: every overload of the name among its
    /// members (bounded ambiguity), the applicable ones first. `outside`: a supertype outside the
    /// index may hold more, so the list may miss the target.
    Overloads {
        /// Every overload, in walk order.
        all: Vec<Hit>,
        /// The overloads applicable to the site's arity.
        applicable: Vec<Hit>,
        /// More may be declared outside the index.
        outside: bool,
    },
    /// Candidates, none proved, and why each could not be.
    Unproved(Vec<Hit>, Unproved),
    /// A receiver of unknown type: every member of the name in the view, by name (and arity, for
    /// a call), and whether the list was cut at the cap.
    Receiver {
        /// The candidates.
        hits: Vec<Hit>,
        /// More matched than the cap.
        capped: bool,
        /// A method reference: matched by name only.
        method_ref: bool,
    },
    /// Declared outside the index, if the code compiles.
    Outside,
    /// Nothing at all could be said.
    Unknown,
}

/// The site under a cursor.
#[derive(Debug, Clone, Copy)]
pub enum Cursor {
    /// The name of a declaration.
    Declaration(DeclId),
    /// A reference site.
    Site(ReferenceSite),
}

/// Whether `offset` is in `range`, its end included (a cursor just past a name is on it).
fn touches(range: ByteRange, offset: u32) -> bool {
    range.start().get() <= offset && offset <= range.end().get()
}

fn len(range: ByteRange) -> u32 {
    range.end().get().saturating_sub(range.start().get())
}

/// The declaration name or reference site at `offset` of `summary`: a declaration's name first,
/// then the narrowest site.
pub fn cursor(summary: &FileSummary, offset: u32) -> Option<Cursor> {
    if let Some((id, _)) = summary
        .declarations()
        .filter(|(_, d)| touches(d.name_range, offset))
        .min_by_key(|(_, d)| len(d.name_range))
    {
        return Some(Cursor::Declaration(id));
    }
    summary
        .references()
        .iter()
        .filter(|r| touches(r.range, offset))
        .min_by_key(|r| (len(r.range), r.shape.code()))
        .map(|r| Cursor::Site(*r))
}

impl Snapshot {
    /// A snapshot of `files`, in path order; `facts` tells what each file's language decides
    /// about it ([`crate::resolver::NameResolvers::facts`]).
    pub fn new(files: Vec<FileEntry>, facts: &dyn Fn(&FileSummary) -> FileFacts) -> Self {
        let children = files.iter().map(parent_pairs).collect();
        let mut composed = Vec::new();
        let mut passes_on = Vec::new();
        let mut writes = Vec::new();
        let mut makes_proxies = Vec::new();
        let mut changes = Vec::new();
        let mut compact = Vec::new();
        let mut outside = Vec::new();
        let mut members = Vec::with_capacity(files.len());
        let (adds, generators) = (0_u32..)
            .zip(&files)
            .map(|(file, f)| {
                let facts = facts(&f.summary);
                composed.extend(facts.composed.iter().map(|&decl| Hit { file, decl }));
                passes_on.extend(facts.passes_on.iter().map(|&decl| Hit { file, decl }));
                writes.extend(facts.writes.iter().map(|&names| (file, names)));
                makes_proxies.extend(facts.makes_proxies.then_some(file));
                changes.extend(changing(file, facts.changes));
                compact.extend(has_loose_member(&f.summary).then_some(file));
                outside.extend(names_outside(&f.summary).map(|names| (file, names)));
                members.push(facts.members);
                (facts.adds, (facts.generator, facts.unwritten))
            })
            .unzip();
        let mut snapshot = Self {
            files,
            names: HashMap::new(),
            table: NameTable::default(),
            children,
            adds,
            members,
            generators,
            writes,
            composed,
            passes_on,
            makes_proxies,
            changes,
            altered: Vec::new(),
            by_aspectj_alone: false,
            compact,
            outside,
            unread: 0,
            below: OnceLock::new(),
            roots: OnceLock::new(),
            reached: OnceLock::new(),
            broken: 0,
            others: OtherSources::default(),
            known: Vec::new(),
            settings: Settings::default(),
            source_sets: None,
            libraries: RwLock::default(),
        };
        let every: Vec<u32> = (0_u32..).take(snapshot.files.len()).collect();
        snapshot.insert(&every);
        snapshot.count();
        (snapshot.altered, snapshot.by_aspectj_alone) = snapshot.find_altered();
        snapshot
    }

    /// The snapshot of `files` (in path order), made from this one, which was the snapshot of an
    /// earlier generation: only the files whose path or key differ are read; the rest keep their
    /// declarations, renumbered when files were added or removed before them. Built afresh when
    /// more than a `1 / MAX_CHANGED_SHARE` of the files changed, or when the table has too many
    /// empty slots. Either way the result answers every lookup as [`Snapshot::new`] of `files`
    /// would, a name scan's order aside (which no answer depends on). The second value says
    /// whether it was updated rather than built afresh.
    ///
    /// Pinned by: `snapshot::tests::should_answer_as_a_fresh_build_when_a_snapshot_is_updated`.
    pub fn update<'e>(
        mut self,
        entries: impl IntoIterator<Item = (&'e RelPath, &'e SyntaxKey, &'e Arc<FileSummary>)>,
        facts: &dyn Fn(&FileSummary) -> FileFacts,
    ) -> (Self, bool) {
        // Old index to new for each file kept unchanged (its entry moved, not copied); the
        // files gone or changed, with their old index; the new files read or changed.
        let old_files = core::mem::take(&mut self.files);
        let mut kept: Vec<Option<u32>> = vec![None; old_files.len()];
        let mut old = (0_u32..).zip(old_files).peekable();
        let mut gone: Vec<(u32, FileEntry)> = Vec::new();
        let mut added: Vec<u32> = Vec::new();
        let mut files: Vec<FileEntry> = Vec::with_capacity(kept.len());
        for (path, key, summary) in entries {
            while let Some(before) = old.next_if(|(_, f)| f.path < *path) {
                gone.push(before);
            }
            let Ok(at) = u32::try_from(files.len()) else {
                break;
            };
            match old.next_if(|(_, f)| f.path == *path) {
                Some((i, mut f)) if f.key == *key => {
                    if !Arc::ptr_eq(&f.summary, summary) {
                        // Equal by key; hold the generation's copy, not a second one.
                        f.summary = Arc::clone(summary);
                    }
                    if let Some(slot) = usize::try_from(i).ok().and_then(|i| kept.get_mut(i)) {
                        *slot = Some(at);
                    }
                    files.push(f);
                    continue;
                }
                Some(changed) => gone.push(changed),
                None => {}
            }
            added.push(at);
            files.push(FileEntry {
                path: path.clone(),
                key: *key,
                summary: Arc::clone(summary),
            });
        }
        gone.extend(old);
        let limit = files.len().max(kept.len()) / MAX_CHANGED_SHARE;
        if gone.len() > limit
            || added.len() > limit
            || self.table.empty.saturating_mul(MAX_EMPTY_SHARE) > self.table.slots.len()
        {
            return (Self::new(files, facts), false);
        }
        self.remove(&gone, kept.len());
        renumber(&mut self.composed, &kept);
        renumber(&mut self.passes_on, &kept);
        self.writes
            .retain_mut(|(file, _)| renumbered(&kept, *file).map(|new| *file = new).is_some());
        self.changes
            .retain_mut(|(file, _)| renumbered(&kept, *file).map(|new| *file = new).is_some());
        self.outside
            .retain_mut(|(file, _)| renumbered(&kept, *file).map(|new| *file = new).is_some());
        for files in [&mut self.makes_proxies, &mut self.compact] {
            files.retain_mut(|file| renumbered(&kept, *file).map(|new| *file = new).is_some());
        }
        // Whether a kept file moved: then every hit and per-file entry is renumbered, else only
        // the changed files' entries are made again in place (an edit's common case).
        let moved = kept.len() != files.len()
            || kept
                .iter()
                .enumerate()
                .any(|(old, new)| new.is_some_and(|n| usize::try_from(n).ok() != Some(old)));
        if moved {
            for slot in &mut self.table.slots {
                renumber(&mut slot.hits, &kept);
                renumber(&mut slot.types, &kept);
            }
            let mut children: Vec<Vec<(DeclId, DeclId)>> = vec![Vec::new(); files.len()];
            let mut adds = vec![Added::Any; files.len()];
            let mut members = vec![AddedMembers::Unknown; files.len()];
            let mut generators = vec![(Generator::Unknown, Unwritten::default()); files.len()];
            let mut old_children = core::mem::take(&mut self.children).into_iter();
            let mut old_members = core::mem::take(&mut self.members).into_iter();
            for (old, new) in kept.iter().enumerate() {
                let pairs = old_children.next().unwrap_or_default();
                let put = old_members.next().unwrap_or(AddedMembers::Unknown);
                let Some(at) = new.and_then(|n| usize::try_from(n).ok()) else {
                    continue;
                };
                if let Some(slot) = children.get_mut(at) {
                    *slot = pairs;
                }
                if let Some(slot) = members.get_mut(at) {
                    *slot = put;
                }
                if let (Some(slot), Some(&flag)) = (adds.get_mut(at), self.adds.get(old)) {
                    *slot = flag;
                }
                if let (Some(slot), Some(&uses)) =
                    (generators.get_mut(at), self.generators.get(old))
                {
                    *slot = uses;
                }
            }
            self.children = children;
            self.adds = adds;
            self.members = members;
            self.generators = generators;
        }
        for &file in &added {
            let at = usize::try_from(file).unwrap_or(usize::MAX);
            let Some(f) = files.get(at) else {
                continue;
            };
            if let Some(slot) = self.children.get_mut(at) {
                *slot = parent_pairs(f);
            }
            let facts = facts(&f.summary);
            if let Some(slot) = self.adds.get_mut(at) {
                *slot = facts.adds;
            }
            if let Some(slot) = self.members.get_mut(at) {
                *slot = facts.members;
            }
            if let Some(slot) = self.generators.get_mut(at) {
                *slot = (facts.generator, facts.unwritten);
            }
            self.writes
                .extend(facts.writes.iter().map(|&names| (file, names)));
            let composed = facts.composed.iter();
            self.composed
                .extend(composed.map(|&decl| Hit { file, decl }));
            let passes_on = facts.passes_on.iter();
            self.passes_on
                .extend(passes_on.map(|&decl| Hit { file, decl }));
            self.makes_proxies
                .extend(facts.makes_proxies.then_some(file));
            self.changes.extend(changing(file, facts.changes));
            self.compact
                .extend(has_loose_member(&f.summary).then_some(file));
            self.outside
                .extend(names_outside(&f.summary).map(|names| (file, names)));
        }
        self.compact.sort_unstable();
        self.outside.sort_unstable_by_key(|(file, _)| *file);
        // Files with a syntax error, counted from the changed ones (a summary is a cache miss).
        let lost = gone
            .iter()
            .filter(|(_, f)| f.summary.syntax_errors())
            .count();
        let found = added
            .iter()
            .filter_map(|&at| files.get(usize::try_from(at).ok()?))
            .filter(|f| f.summary.syntax_errors())
            .count();
        self.files = files;
        self.insert(&added);
        self.update_below(&kept, &added);
        self.roots = OnceLock::new();
        self.count_unread();
        self.reached = OnceLock::new();
        (self.altered, self.by_aspectj_alone) = self.find_altered();
        self.broken = self
            .broken
            .saturating_sub(u32::try_from(lost).unwrap_or(u32::MAX))
            .saturating_add(u32::try_from(found).unwrap_or(u32::MAX));
        (self, true)
    }

    /// Recounts the files no resolver reads.
    fn count_unread(&mut self) {
        let unread = self
            .generators
            .iter()
            .filter(|(uses, _)| *uses == Generator::Unknown)
            .count();
        self.unread = u32::try_from(unread).unwrap_or(u32::MAX);
    }

    /// Recounts the files no resolver reads and those with a syntax error.
    fn count(&mut self) {
        self.count_unread();
        let broken = self
            .files
            .iter()
            .filter(|f| f.summary.syntax_errors())
            .count();
        self.broken = u32::try_from(broken).unwrap_or(u32::MAX);
    }

    /// The slot of `name`, made (empty) when the table has none.
    fn slot(&mut self, name: &str) -> Option<u32> {
        if let Some(&slot) = self.names.get(name) {
            return Some(slot);
        }
        let t = &mut self.table;
        let (Ok(start), Ok(len), Ok(slot)) = (
            u32::try_from(t.text.len()),
            u32::try_from(name.len()),
            u32::try_from(t.slots.len()),
        ) else {
            return None;
        };
        t.text.push_str(name);
        t.spans.push((start, len));
        t.slots.push(Slot::default());
        t.empty = t.empty.saturating_add(1);
        self.names.insert(name.into(), slot);
        Some(slot)
    }

    /// Adds the declarations of `added` (indexes into `files`, ascending) to the table, each
    /// list kept in [`Hit`] order: appended where it comes last (every file of a fresh build),
    /// else merged in once per slot.
    fn insert(&mut self, added: &[u32]) {
        // Hits that sort before a slot's last: (slot, hit, is a type), in hit order.
        let mut late: Vec<(u32, Hit, bool)> = Vec::new();
        for &file in added {
            let Some(summary) = self
                .files
                .get(usize::try_from(file).unwrap_or(usize::MAX))
                .map(|f| Arc::clone(&f.summary))
            else {
                continue;
            };
            for (decl, d) in summary.declarations() {
                let Some(slot) = self.slot(summary.str(d.name)) else {
                    continue;
                };
                let hit = Hit { file, decl };
                let is_type = d.kind.is_type();
                let t = &mut self.table;
                let Some(s) = t.slots.get_mut(usize::try_from(slot).unwrap_or(usize::MAX)) else {
                    continue;
                };
                if s.hits.last().is_some_and(|&last| last > hit) {
                    late.push((slot, hit, is_type));
                    continue;
                }
                if s.hits.is_empty() {
                    t.empty = t.empty.saturating_sub(1);
                    // Most names have one declaration; a first push would make room for four.
                    s.hits.reserve_exact(1);
                }
                s.hits.push(hit);
                if is_type {
                    if s.types.is_empty() {
                        s.types.reserve_exact(1);
                    }
                    s.types.push(hit);
                }
            }
        }
        // Stable: each slot's late hits stay in hit order.
        late.sort_by_key(|&(slot, _, _)| slot);
        for run in late.chunk_by(|a, b| a.0 == b.0) {
            let Some(&(slot, _, _)) = run.first() else {
                continue;
            };
            let Some(s) = self
                .table
                .slots
                .get_mut(usize::try_from(slot).unwrap_or(usize::MAX))
            else {
                continue;
            };
            s.hits = merged(&s.hits, run.iter().map(|&(_, hit, _)| hit));
            s.types = merged(
                &s.types,
                run.iter().filter(|&&(_, _, t)| t).map(|&(_, hit, _)| hit),
            );
        }
    }

    /// Removes the declarations of `gone` (their indexes before an update, of `before` files)
    /// from the table; a slot left with none stays, empty.
    fn remove(&mut self, gone: &[(u32, FileEntry)], before: usize) {
        if gone.is_empty() {
            return;
        }
        let mut out = vec![false; before];
        let mut touched: Vec<u32> = Vec::new();
        for (file, f) in gone {
            if let Some(flag) = usize::try_from(*file).ok().and_then(|at| out.get_mut(at)) {
                *flag = true;
            }
            touched.extend(
                f.summary
                    .declarations()
                    .filter_map(|(_, d)| self.names.get(f.summary.str(d.name)).copied()),
            );
        }
        touched.sort_unstable();
        touched.dedup();
        let is_out = |hit: &Hit| {
            usize::try_from(hit.file)
                .ok()
                .and_then(|f| out.get(f))
                .copied()
                .unwrap_or(false)
        };
        let t = &mut self.table;
        for slot in touched {
            let Some(s) = t.slots.get_mut(usize::try_from(slot).unwrap_or(usize::MAX)) else {
                continue;
            };
            let had = !s.hits.is_empty();
            s.hits.retain(|h| !is_out(h));
            s.types.retain(|h| !is_out(h));
            if had && s.hits.is_empty() {
                t.empty = t.empty.saturating_add(1);
            }
        }
    }

    /// How many files had a syntax error when summarised: their sites may be lost, so no answer
    /// that needs every site of the view is complete while one is (the queries' completeness).
    pub const fn syntax_error_files(&self) -> u32 {
        self.broken
    }

    /// This snapshot with its generation's files of other languages, and the generators `known` by
    /// name, which one of them may use. What generated code may use is worked out again.
    #[must_use]
    pub fn with_others(self, others: OtherSources, known: Vec<KnownGenerator>) -> Self {
        let mut with = Self {
            others,
            known,
            reached: OnceLock::new(),
            ..self
        };
        (with.altered, with.by_aspectj_alone) = with.find_altered();
        with
    }

    /// The files whose classes a tool may change, by all that the view's files say of one ([`OtherSources::altered`]), and
    /// whether AspectJ alone does.
    fn find_altered(&self) -> (Vec<Range<u32>>, bool) {
        let every = || {
            let end = u32::try_from(self.files.len()).unwrap_or(u32::MAX);
            core::iter::once(0..end).collect()
        };
        let most = self.changes.iter().map(|(_, change)| *change).max();
        if most == Some(ClassChange::Plugin) {
            return (every(), false);
        }
        match self.others.altered(most == Some(ClassChange::Aspect)) {
            Altered::None => (Vec::new(), false),
            Altered::All => (every(), true),
            Altered::ByPlugin => (every(), false),
            Altered::Below(directories) => {
                let at = |test: &dyn Fn(&str) -> bool| {
                    let at = self.files.partition_point(|f| test(f.path.as_str()));
                    u32::try_from(at).unwrap_or(u32::MAX)
                };
                let below = directories.iter().map(|directory| {
                    let within = &**directory;
                    at(&|path| path < within)..at(&|path| path < within || path.starts_with(within))
                });
                (below.filter(|files| !files.is_empty()).collect(), true)
            }
        }
    }

    /// Whether a tool may change the classes of `file` while they are compiled: their members and what they extend are then
    /// more than the file shows ([`Snapshot::may_lack`]).
    ///
    /// Pinned by: `jfl-composition`'s `tests/definitions/class_tools.rs`.
    pub fn is_altered(&self, file: u32) -> bool {
        self.altered.iter().any(|files| files.contains(&file))
    }

    /// Whether AspectJ alone is the tool of [`Snapshot::is_altered`]: it gives a class members and supertypes that a declaration
    /// of the view names, and nothing else. `false` where no tool changes a class.
    pub const fn altered_by_aspectj_alone(&self) -> bool {
        self.by_aspectj_alone
    }

    /// How many such files there are.
    pub fn altered_files(&self) -> u32 {
        let count: usize = self.altered.iter().map(ExactSizeIterator::len).sum();
        u32::try_from(count).unwrap_or(u32::MAX)
    }

    /// This snapshot with what its generation's `lombok.config`s may say. What generated code may use is worked out
    /// again.
    #[must_use]
    pub fn with_settings(self, settings: Settings) -> Self {
        Self {
            settings,
            reached: OnceLock::new(),
            ..self
        }
    }

    /// Whether what `hit` declares surely has the access that its file writes, by all that is known of its generators. A field with no
    /// access written may be made `private`, so that a type below no longer has it, or `protected` and `public`, so that one of another
    /// package does (Lombok's `@Value` and `@FieldDefaults`).
    ///
    /// **It says what must hold, so what is not known says no:** an access is written, or the field is static or an interface's, which no
    /// version changes; or its file uses no generator that rewrites it; or its type is one that was surely given nothing that changes an
    /// access. A feature that is not worked out, one that is not known and a file that is not known are none of these. A processor that is
    /// no rewriter is, for it writes files of its own. What a `lombok.config` does is asked apart ([`Snapshot::may_make_private`]).
    ///
    /// Pinned by: `jfl-composition`'s `tests/definitions/lombok_fields.rs`.
    pub fn keeps_access(&self, hit: Hit) -> bool {
        let Some(d) = self.decl(hit) else {
            return false;
        };
        let fixed = [
            Modifiers::PUBLIC,
            Modifiers::PROTECTED,
            Modifiers::PRIVATE,
            Modifiers::STATIC,
        ];
        let owner = d.parent.map(|decl| Hit { decl, ..hit });
        let of_interface = owner
            .and_then(|owner| self.decl(owner))
            .is_some_and(|o| matches!(o.kind, DeclKind::Interface | DeclKind::Annotation));
        if d.kind != DeclKind::Field
            || of_interface
            || fixed.iter().any(|&modifier| d.modifiers.contains(modifier))
        {
            return true;
        }
        match self.added_members(hit.file) {
            AddedMembers::None => true,
            AddedMembers::Unknown => false,
            AddedMembers::To(types) => {
                let given = owner.and_then(|owner| {
                    let at = types.binary_search_by_key(&owner.decl, |(decl, _)| *decl);
                    types.get(at.ok()?)
                });
                given.is_none_or(|(_, added)| matches!(added, AddedTo::Kinds { access: false, .. }))
                    && !self.declares_packages_in("lombok")
            }
        }
    }

    /// What the view's `lombok.config`s may say.
    pub(super) const fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Whether a package-private instance field that `file` declares may be `private` when it is compiled
    /// ([`Settings::may_be_private`]): whether a class of the package inherits it is then not known.
    pub fn may_make_private(&self, file: u32) -> bool {
        self.file(file)
            .is_none_or(|f| self.settings.may_be_private(&f.path))
    }

    /// Whether the view's `lombok.config`s may say anything at all ([`Settings::may_write_any`]).
    pub const fn settings_unknown(&self) -> bool {
        self.settings.may_write_any()
    }

    /// Whether a `lombok.config` may have Lombok name a logger `name` ([`Settings::may_name_a_logger`]).
    pub fn may_name_a_logger(&self, name: &str) -> bool {
        self.settings.may_name_a_logger(name)
    }

    /// Whether a `lombok.config` may give accessors a style of their own ([`Settings::may_style_accessors`]).
    pub const fn may_style_accessors(&self) -> bool {
        self.settings.may_style_accessors()
    }

    /// Whether a `lombok.config` may name an accessor otherwise, or leave a setter out ([`Settings::may_change_accessors`]).
    pub const fn may_change_accessors(&self) -> bool {
        self.settings.may_change_accessors()
    }

    /// Whether a `lombok.config` may name the class of a builder ([`Settings::may_name_builders`]).
    pub const fn may_name_builders(&self) -> bool {
        self.settings.may_name_builders()
    }

    /// The generators known by name.
    pub(super) fn known(&self) -> &[KnownGenerator] {
        &self.known
    }

    /// The files of other languages of the view.
    pub const fn others(&self) -> &OtherSources {
        &self.others
    }

    /// The files, in path order.
    pub fn files(&self) -> &[FileEntry] {
        &self.files
    }

    /// How many files use a known source generator, those of other languages with them.
    pub fn processor_files(&self) -> u32 {
        self.reached().files()
    }

    /// Whether a file may put an interface on an object, whose calls reach the object's methods ([`FileFacts::makes_proxies`]).
    pub const fn makes_proxies(&self) -> bool {
        !self.makes_proxies.is_empty()
    }

    /// How many files no resolver reads ([`Generator::Unknown`]).
    pub const fn unread_files(&self) -> u32 {
        self.unread
    }

    /// The source generator `file` itself says it uses, and what the code put into it may call
    /// unwritten; [`Generator::Unknown`] for no file of the view.
    pub(super) fn generator(&self, file: u32) -> (Generator, Unwritten) {
        usize::try_from(file)
            .ok()
            .and_then(|f| self.generators.get(f))
            .copied()
            .unwrap_or((Generator::Unknown, Unwritten::default()))
    }

    /// The qualified names of the types that code put into some file names unwritten ([`FileFacts::writes`]), once each.
    pub(super) fn writes(&self) -> BTreeSet<&'static str> {
        let names = self.writes.iter().flat_map(|(_, names)| names.iter());
        names.copied().collect()
    }

    /// The annotation types that carry a generator's annotation.
    pub(super) fn composed(&self) -> &[Hit] {
        &self.composed
    }

    /// The types of the view that may pass a generator's annotation on to one below ([`FileFacts::passes_on`]).
    pub(super) fn passes_on(&self) -> &[Hit] {
        &self.passes_on
    }

    /// What generated code may use, made on the first call.
    pub(super) fn reached(&self) -> &Reached {
        self.reached.get_or_init(|| Reached::of(self))
    }

    /// The slot of the name `name`, if a type of the view has it.
    pub(super) fn type_slot(&self, name: &str) -> Option<u32> {
        let slot = *self.names.get(name)?;
        (!self.types_at(slot).is_empty()).then_some(slot)
    }

    /// The type declarations whose name is at `slot`.
    pub(super) fn types_at(&self, slot: u32) -> &[Hit] {
        usize::try_from(slot)
            .ok()
            .and_then(|at| self.table.slots.get(at))
            .map_or(&[], |s| s.types.as_slice())
    }

    /// Whether the top-level type around `hit` has a qualified name another type declaration of
    /// the view has too (a second source set, a copy): which one a file sees is not known.
    ///
    /// Pinned by: `snapshot::tests::should_say_declared_twice_when_two_files_declare_one_qualified_name`.
    pub fn declared_twice(&self, hit: Hit) -> bool {
        let Some(f) = self.file(hit.file) else {
            return true;
        };
        let mut top = hit.decl;
        for _ in 0..=MAX_NESTING {
            match f.summary.declaration(top).and_then(|d| d.parent) {
                Some(parent) => top = parent,
                None => break,
            }
        }
        let Some(d) = f.summary.declaration(top) else {
            return true;
        };
        let top = Hit {
            file: hit.file,
            decl: top,
        };
        let qualified = self.qualified(top);
        self.types_named(f.summary.str(d.name))
            .iter()
            .any(|&other| other != top && self.qualified(other) == qualified)
    }

    /// Every declaration of the view by simple name, each name once.
    pub fn names(&self) -> impl Iterator<Item = (&str, &[Hit])> {
        let t = &self.table;
        t.spans
            .iter()
            .zip(&t.slots)
            .filter(|(_, slot)| !slot.hits.is_empty())
            .filter_map(move |(&(start, len), slot)| {
                let at = |n: u32| usize::try_from(n).ok();
                let name = t.text.get(at(start)?..at(start.checked_add(len)?)?)?;
                Some((name, slot.hits.as_slice()))
            })
    }

    /// The slot of `name`, if the view declares it.
    fn named(&self, name: &str) -> Option<&Slot> {
        let slot = *self.names.get(name)?;
        self.table.slots.get(usize::try_from(slot).ok()?)
    }

    /// Every declaration of the view named `name`, in [`Hit`] order.
    pub fn declarations_named(&self, name: &str) -> &[Hit] {
        self.named(name).map_or(&[], |s| s.hits.as_slice())
    }

    /// The file of `hit`.
    pub fn file(&self, file: u32) -> Option<&FileEntry> {
        self.files.get(usize::try_from(file).ok()?)
    }

    /// The index of the file at `path`.
    pub fn file_at(&self, path: &RelPath) -> Option<u32> {
        let at = self.files.binary_search_by(|f| f.path.cmp(path)).ok()?;
        u32::try_from(at).ok()
    }

    /// The declaration `hit` names.
    pub fn decl(&self, hit: Hit) -> Option<&Declaration> {
        self.file(hit.file)?.summary.declaration(hit.decl)
    }

    /// The fully qualified name of a type declaration: package, enclosing types, name, dotted.
    pub fn qualified(&self, hit: Hit) -> String {
        let Some(f) = self.file(hit.file) else {
            return String::new();
        };
        let mut names = Vec::new();
        let mut next = Some(hit.decl);
        while let Some(id) = next {
            let Some(d) = f.summary.declaration(id) else {
                break;
            };
            names.push(f.summary.str(d.name));
            next = d.parent;
            if names.len() > MAX_NESTING {
                break;
            }
        }
        if let Some(package) = f.summary.package() {
            names.push(package);
        }
        names.reverse();
        names.join(".")
    }

    /// The declarations of `file` whose range holds `offset`, innermost first.
    pub fn enclosing(&self, file: u32, offset: u32) -> Vec<DeclId> {
        let Some(f) = self.file(file) else {
            return Vec::new();
        };
        let mut chain: Vec<DeclId> = f
            .summary
            .declarations()
            .filter(|(_, d)| d.range.start().get() <= offset && offset < d.range.end().get())
            .map(|(id, _)| id)
            .collect();
        // Parents precede children, so the containing ones come outermost first.
        chain.reverse();
        chain
    }

    /// The declarations directly inside `owner`.
    pub fn children(&self, owner: Hit) -> impl Iterator<Item = Hit> + '_ {
        let pairs = usize::try_from(owner.file)
            .ok()
            .and_then(|f| self.children.get(f))
            .map_or(&[][..], Vec::as_slice);
        let from = pairs.partition_point(|&(p, _)| p < owner.decl);
        let to = pairs.partition_point(|&(p, _)| p <= owner.decl);
        pairs
            .get(from..to)
            .unwrap_or(&[])
            .iter()
            .map(move |&(_, decl)| Hit {
                file: owner.file,
                decl,
            })
    }

    /// Whether `file`'s types may have more than its summary holds, or other than it: what the file declares was not all read
    /// ([`Snapshot::is_misread`]), or a tool may change it ([`Snapshot::is_altered`]).
    ///
    /// **Whoever would take a member's or a type's place for an answer asks here first,** and what a type does not have:
    /// a method that hides another or is overridden, a member that is public for its interface's sake, what a type hands
    /// down, what a qualified name denotes.
    pub fn may_lack(&self, file: u32) -> bool {
        self.is_misread(file) || self.is_altered(file)
    }

    /// Whether `file`'s summary may lack what the file declares, or hold it in another place than it is written in: its
    /// syntax error may have cost a declaration, a clause or a brace ([`FileSummary::syntax_errors`]). So nothing
    /// follows from what is not there, and little from what is.
    ///
    /// A compact source file (JEP 512) is held to the same, though it is no error and takes `complete` from nobody:
    /// its members are in a class that the summary does not have, and a brace in the wrong place makes one of a file
    /// without a package.
    ///
    /// Pinned by: `queries::snapshot::tests::should_take_a_file_for_open_when_a_member_is_in_no_type` and
    /// `jfl-composition`'s `tests/definitions/broken.rs`.
    ///
    /// **Of such a file one thing is still known: which methods it declares, by name and parameter count.** Which type has
    /// one, and which type is in which, is not. Pinned by: `jfl-composition`'s `tests/definitions/compact.rs`.
    pub fn is_misread(&self, file: u32) -> bool {
        self.is_loose(file) || self.file(file).is_some_and(|f| f.summary.syntax_errors())
    }

    /// Whether `file` has a member in no type, or is not one of the view.
    fn is_loose(&self, file: u32) -> bool {
        self.file(file).is_none() || self.compact.binary_search(&file).is_ok()
    }

    /// What `evidence` is worth here: `None`, a proof; else the premise that the build has still to confirm, and what
    /// rests on it is likely (ADR 0049). **Everything that takes a [`Proof`](crate::resolver::Proof) for `exact` asks
    /// this and nothing else**: a definition ([`super::admit`]), each use of a list
    /// ([`super::references::why_possible`]) and each edge of a hierarchy ([`super::implementations::header_proof`]).
    ///
    /// Pinned by: `queries::tests::should_take_a_premise_for_a_proof_everywhere_when_the_build_confirms_it`.
    pub fn unconfirmed(&self, evidence: Evidence) -> Option<Premise> {
        match evidence {
            Evidence::Language | Evidence::Model(_) => None,
            Evidence::Build(premise) => Some(premise),
        }
    }

    /// What the cached JARs say from now on. They change with no generation, so it is said anew to each query.
    pub fn set_libraries(&self, libraries: Arc<LibraryNames>) {
        let held = self
            .libraries
            .read()
            .unwrap_or_else(PoisonError::into_inner);
        let is_same = Arc::ptr_eq(&held, &libraries);
        drop(held);
        if !is_same {
            *self
                .libraries
                .write()
                .unwrap_or_else(PoisonError::into_inner) = libraries;
        }
    }

    /// What they say.
    fn libraries(&self) -> Arc<LibraryNames> {
        let held = self.libraries.read();
        Arc::clone(&held.unwrap_or_else(PoisonError::into_inner))
    }

    /// Whether a library may have a class of the name `top` in `package` (`a.b`): a JAR of the caches or of a build's class path, or
    /// Gradle's own API. One that is not read may.
    pub fn library_may_have(&self, package: &str, top: &str) -> bool {
        let copy = || self.libraries().copy_of(&package.replace('.', "/"), top);
        gradle_api::may_have(package) || copy() != Copy::None
    }

    /// The same where `package` need not be one of the views' own: then nobody asked for its classes, and it may.
    pub fn any_library_may_have(&self, package: &str, top: &str) -> bool {
        gradle_api::may_have(package) || !self.libraries().lacks(&package.replace('.', "/"), top)
    }

    /// Takes what the build says of the source sets for the next answer from these tables.
    pub(super) fn set_source_sets(&mut self, sets: Option<SourceSets>) {
        self.source_sets = sets;
    }

    /// Whether they are given.
    pub(super) const fn has_source_sets(&self) -> bool {
        self.source_sets.is_some()
    }

    /// Whether the build compiles the file `test` against the file `main` ([`SourceSets::compiled_against`]), for a type called
    /// `name`: whatever source directory the test has beside that of `within`, which the caller has asked about, is asked here.
    pub fn compiled_against(
        &self,
        test: u32,
        main: u32,
        name: &str,
        within: &str,
        cut: impl Fn() -> bool,
    ) -> Borne {
        let (Some(sets), Some(test), Some(main)) =
            (&self.source_sets, self.file(test), self.file(main))
        else {
            return Borne::Unknown;
        };
        let sees = |dir: &str| {
            let below = match dir {
                "" => String::new(),
                dir => format!("{dir}/"),
            };
            let from = self
                .files
                .partition_point(|f| f.path.as_str() < below.as_str());
            let first = self.files.get(from);
            first.is_some_and(|f| f.path.as_str().starts_with(&below))
                && (below.starts_with(within) || !self.others.may_declare_in(&below, name, &cut))
        };
        let class = match main.summary.package() {
            Some(package) => format!("{}/{name}", package.replace('.', "/")),
            None => name.to_owned(),
        };
        let libraries = self.libraries();
        let read = |jar: &FileUri| libraries.jar(jar);
        let has = |path: &RelPath| self.file_at(path).is_some_and(|at| !self.is_misread(at));
        sets.compiled_against(&test.path, &main.path, &class, sees, has, read)
    }

    /// The files with a member in no type, which are no error ([`Snapshot::is_misread`]), in order.
    pub fn compact_files(&self) -> &[u32] {
        &self.compact
    }

    /// Whether `file`, which has a syntax error, uses `name` outside its members: something of the name may have been declared there.
    /// `false` for a file without an error.
    pub fn names_outside_members(&self, file: u32, name: &str) -> bool {
        let at = self.outside.binary_search_by_key(&file, |(file, _)| *file);
        let names = at.ok().and_then(|at| self.outside.get(at));
        names
            .zip(self.file(file))
            .is_some_and(|((_, names), f)| is_among(names, |id| f.summary.str(id).cmp(name)))
    }

    /// The members `file`'s types may hold that its summary lacks, by type ([`FileFacts::members`]). A file with a syntax error may
    /// have lost the annotation that asks for them, so of one that has any, none is known.
    pub fn added_members(&self, file: u32) -> &AddedMembers {
        match self.stored_members(file) {
            AddedMembers::To(_) if self.is_misread(file) => &AddedMembers::Unknown,
            members => members,
        }
    }

    /// What `file`'s summary says of them.
    fn stored_members(&self, file: u32) -> &AddedMembers {
        usize::try_from(file)
            .ok()
            .and_then(|f| self.members.get(f))
            .unwrap_or(&AddedMembers::Unknown)
    }

    /// Whether an accessor of a field of `class` may be named `name` ([`may_be_accessor`], with its `styled`), where a generator writes accessors there.
    /// The fields are those that are written, a record's components, and the logger that Lombok may write there, for such a field may
    /// have one too (`lombok.log.fieldIsStatic = false`). A setting that is not known may give the logger any name, and
    /// so its accessor.
    ///
    /// Pinned by: `jfl-composition`'s
    /// `generated::should_withhold_complete_when_a_logger_s_accessor_in_a_class_above_may_implement_the_method`.
    pub fn may_have_accessor(&self, class: Hit, name: &str, styled: bool) -> bool {
        let logger = match self.added_members(class.file) {
            AddedMembers::None => false,
            AddedMembers::Unknown => true,
            AddedMembers::To(types) => types.iter().any(|&(decl, added)| {
                let logger = matches!(added, AddedTo::Any | AddedTo::Kinds { logger: true, .. });
                logger && decl == class.decl
            }),
        };
        let of = |field: &str| may_be_accessor(name, field, styled);
        let of_a_logger = || self.settings_unknown() || self.settings.loggers().any(of);
        (logger && of_a_logger())
            || self.children(class).any(|member| {
                self.decl(member).is_some_and(|d| {
                    matches!(d.kind, DeclKind::Field | DeclKind::RecordComponent)
                        && self
                            .file(member.file)
                            .is_some_and(|f| of(f.summary.str(d.name)))
                })
            })
    }

    /// The members `file`'s types may hold that its summary lacks ([`FileFacts::adds`]).
    pub(super) fn adds(&self, file: u32) -> Added {
        usize::try_from(file)
            .ok()
            .and_then(|f| self.adds.get(f))
            .copied()
            .unwrap_or(Added::Any)
    }

    /// The package of `file` (`""` for the default package).
    pub fn package(&self, file: u32) -> &str {
        self.file(file)
            .and_then(|f| f.summary.package())
            .unwrap_or("")
    }

    /// Whether a file of the view is in a package whose first segment is `root`.
    ///
    /// The first call after a file changed reads every file's package.
    ///
    /// Pinned by: `snapshot::tests::should_answer_as_a_fresh_build_when_a_snapshot_is_updated`.
    pub fn declares_packages_in(&self, root: &str) -> bool {
        self.roots
            .get_or_init(|| {
                let mut roots: BTreeSet<Box<str>> = BTreeSet::new();
                for package in self.files.iter().filter_map(|f| f.summary.package()) {
                    let first = package.split('.').next().unwrap_or(package);
                    if !roots.contains(first) {
                        roots.insert(first.into());
                    }
                }
                roots
            })
            .contains(root)
    }

    /// The parameter types of a callable (none for a record component: its accessor).
    pub fn params(&self, hit: Hit) -> Vec<&str> {
        match (self.file(hit.file), self.decl(hit)) {
            (Some(f), Some(d)) => f.summary.list(d.params).collect(),
            _ => Vec::new(),
        }
    }

    /// Every type declaration of the view named `name`.
    pub fn types_named(&self, name: &str) -> &[Hit] {
        self.named(name).map_or(&[], |s| s.types.as_slice())
    }

    /// Every type of the view whose supertype clause writes a name with the last segment `name`,
    /// each once per time it does: the types below one of that name are among them, whatever their
    /// clauses bind to. None for a name the view does not declare.
    ///
    /// The first call reads every type's clause; after an update only a changed file's are read, or
    /// all again when it declares a type of a new name.
    ///
    /// Pinned by: `snapshot::tests::should_list_the_types_below_a_name_when_their_clause_writes_it`
    /// and `snapshot::tests::should_answer_as_a_fresh_build_when_a_snapshot_is_updated`.
    pub fn subtypes_named(&self, name: &str) -> impl Iterator<Item = Subtype> + '_ {
        let slot = self
            .names
            .get(name)
            .copied()
            .filter(|_| !self.types_named(name).is_empty());
        let below = self.below.get_or_init(|| self.every_below());
        let from = below.entries.partition_point(|b| Some(b.slot) < slot);
        below
            .entries
            .get(from..)
            .unwrap_or(&[])
            .iter()
            .take_while(move |b| Some(b.slot) == slot)
            .map(|b| b.subtype)
    }

    fn every_below(&self) -> BelowTable {
        let mut entries = Vec::new();
        for file in (0_u32..).take(self.files.len()) {
            self.below_in(file, &mut entries);
        }
        entries.sort_unstable();
        BelowTable {
            entries,
            slots: self.table.slots.len(),
        }
    }

    /// Adds the types of `file` that write a name of the view in their clause.
    fn below_in(&self, file: u32, out: &mut Vec<Below>) {
        let Some(f) = self.file(file) else {
            return;
        };
        let s = &f.summary;
        let mut add = |subtype, supertypes| {
            for written in s.list(supertypes) {
                // A name the view does not declare has nothing of the view above it.
                if let Some(&slot) = self.names.get(last_segment(written)) {
                    out.push(Below { slot, subtype });
                }
            }
        };
        for (decl, d) in s.declarations() {
            if d.kind.is_type() {
                add(Subtype::Declared(Hit { file, decl }), d.supertypes);
            }
        }
        for (at, l) in (0_u32..).zip(s.local_types()) {
            add(Subtype::Local { file, at }, l.supertypes);
        }
    }

    /// Brings `below` from an earlier generation to this one: `kept` is each old file's new index,
    /// `added` the files to read. A slot never moves, so the kept files' entries stay; but a clause
    /// may have none for a name that got its slot since, so once that is a type's the table is made
    /// afresh when it is next asked for.
    ///
    /// Pinned by: `snapshot::tests::should_list_the_types_below_a_name_when_its_type_is_declared_later`.
    fn update_below(&mut self, kept: &[Option<u32>], added: &[u32]) {
        let slots = &self.table.slots;
        let current = |below: &BelowTable| {
            slots
                .get(below.slots..)
                .is_some_and(|new| new.iter().all(|s| s.types.is_empty()))
        };
        let Some(mut below) = self.below.take().filter(current) else {
            return;
        };
        below.entries.retain_mut(|b| {
            let (Subtype::Declared(Hit { file, .. }) | Subtype::Local { file, .. }) =
                &mut b.subtype;
            renumbered(kept, *file).map(|new| *file = new).is_some()
        });
        for &file in added {
            self.below_in(file, &mut below.entries);
        }
        // Stable for its speed on what is in order but for the end.
        below.entries.sort();
        self.below = OnceLock::from(below);
    }

    /// The type declarations of a named package whose qualified name is `qualified` (a type of
    /// the default package is never visible by a qualified name, JLS 7.4.2).
    pub fn types_qualified(&self, qualified: &str) -> Vec<Hit> {
        let simple = qualified.rsplit('.').next().unwrap_or(qualified);
        self.types_named(simple)
            .iter()
            .copied()
            .filter(|&h| !self.package(h.file).is_empty() && self.qualified(h) == qualified)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resolver::AddedTo;
    use jfl_domain::{DeclarationInput, Digest, Language, SummaryBuilder, SyntaxInputs};
    use std::collections::BTreeMap;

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

    /// Facts as a language decides them, for the tables' bookkeeping only: a file that imports a
    /// `lombok` name may hold members it lacks and calls unwritten, and one that imports from `lombok`
    /// or `org.mapstruct` uses a generator, which its first declaration carries.
    fn facts(summary: &FileSummary) -> FileFacts {
        let imports = |prefix: &str| {
            summary
                .imports()
                .iter()
                .any(|i| summary.str(i.name).starts_with(prefix))
        };
        FileFacts {
            adds: if imports("lombok") {
                Added::Any
            } else {
                Added::None
            },
            members: if imports("lombok") {
                AddedMembers::To(vec![(DeclId(0), AddedTo::Any)])
            } else {
                AddedMembers::None
            },
            generator: match (imports("lombok"), imports("org.mapstruct")) {
                (_, true) => Generator::Beans,
                (true, false) => Generator::Named,
                (false, false) => Generator::None,
            },
            unwritten: Unwritten {
                no_arguments: imports("lombok"),
                ..Unwritten::default()
            },
            writes: if imports("lombok") {
                vec![&["p.A"]]
            } else {
                Vec::new()
            },
            composed: if imports("org.mapstruct") {
                vec![DeclId(0)]
            } else {
                Vec::new()
            },
            passes_on: if imports("org.mapstruct") {
                vec![DeclId(0)]
            } else {
                Vec::new()
            },
            makes_proxies: imports("org.mapstruct"),
            changes: if imports("org.mapstruct") {
                ClassChange::Aspect
            } else {
                ClassChange::None
            },
        }
    }

    fn file(path: &str, package: Option<&str>, imports: &[&str], classes: &[&str]) -> FileEntry {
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

    #[test]
    fn should_say_declared_twice_when_two_files_declare_one_qualified_name() {
        // given: `p.A` in two files (two source sets), `p.B` once, with a member type
        let snapshot = Snapshot::new(
            vec![
                file("main/p/A.java", Some("p"), &[], &["A"]),
                file("main/p/B.java", Some("p"), &[], &["B", "B$In"]),
                file("test/p/A.java", Some("p"), &[], &["A"]),
            ],
            &facts,
        );
        let hit = |file, decl| Hit {
            file,
            decl: DeclId(decl),
        };
        // when
        let twice = [
            snapshot.declared_twice(hit(0, 0)),
            snapshot.declared_twice(hit(1, 0)),
            snapshot.declared_twice(hit(1, 1)),
            snapshot.declared_twice(hit(2, 0)),
        ];
        // then
        assert_eq!(twice, [true, false, false, true]);
    }

    /// FNV-1a, for keys that differ when their inputs do (the queries' snapshot tells files
    /// apart by key).
    struct Fnv(u64);

    impl jfl_domain::KeyHasher for Fnv {
        fn update(&mut self, bytes: &[u8]) {
            for &b in bytes {
                self.0 = (self.0 ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
            }
        }

        fn finish(self) -> Digest {
            let mut out = [0_u8; 32];
            for (i, chunk) in out.chunks_mut(8).enumerate() {
                chunk.copy_from_slice(
                    &self
                        .0
                        .rotate_left(u32::try_from(i).unwrap().wrapping_mul(8))
                        .to_le_bytes(),
                );
            }
            Digest::from_bytes(out)
        }
    }

    const POOL: [&str; 6] = ["A", "B", "Entry", "Map", "get", "run"];

    /// The file at `slot` of a world (its path) in content `variant`: a package, maybe a
    /// processor or Lombok import, a top-level type, maybe a member type and methods whose names
    /// overlap the types', maybe a syntax error. Equal `(slot, variant)`, equal content and key.
    fn world_file(slot: u8, variant: u8) -> FileEntry {
        let name = |k: usize| POOL[k.checked_rem(POOL.len()).unwrap_or(0)];
        let (s, v) = (usize::from(slot), usize::from(variant));
        let mut builder = SummaryBuilder::new(Language::Java);
        // One variant in a package of its own, which an update may add or take away.
        let package = if v == 7 { "java.p" } else { ["p", "q"][v % 2] };
        builder.package(package).unwrap();
        match v % 4 {
            1 => {
                builder
                    .import("lombok.Data", false, false, range(0, 1))
                    .unwrap();
            }
            2 => {
                builder
                    .import("org.mapstruct.Mapper", false, false, range(0, 1))
                    .unwrap();
            }
            _ => {}
        }
        let above = [
            name(s.wrapping_mul(5).wrapping_add(v)),
            "java.util.Map.Entry",
        ];
        let decl = |builder: &mut SummaryBuilder, kind, parent, name, at: u32| {
            builder
                .declaration(&DeclarationInput {
                    kind,
                    modifiers: Modifiers::PUBLIC,
                    parent,
                    name,
                    name_range: range(at, at.saturating_add(1)),
                    range: range(at, at.saturating_add(9)),
                    signature: name,
                    params: &[],
                    supertypes: if kind == DeclKind::Class { &above } else { &[] },
                    permits: &[],
                    annotations: &[],
                    javadoc: None,
                })
                .unwrap()
        };
        let top = decl(
            &mut builder,
            DeclKind::Class,
            None,
            name(s.wrapping_add(v)),
            100,
        );
        if v % 3 != 0 {
            let inner = decl(
                &mut builder,
                DeclKind::Class,
                Some(top),
                name(s.wrapping_mul(3).wrapping_add(v)),
                110,
            );
            decl(&mut builder, DeclKind::Method, Some(inner), name(v), 120);
        }
        decl(
            &mut builder,
            DeclKind::Method,
            Some(top),
            name(s.wrapping_add(v.wrapping_mul(2))),
            130,
        );
        if v % 5 == 3 {
            decl(&mut builder, DeclKind::Method, None, name(v), 140);
        }
        if v % 2 == 1 {
            builder
                .local_type(ByteOffset::new(131), "L", &above)
                .unwrap();
        }
        // In the first method and behind every member.
        for (name, at) in [(name(s), 121), (name(s.wrapping_add(1)), 160)] {
            let (shape, arity) = (RefShape::Name, jfl_domain::Arity(0));
            builder
                .reference(name, range(at, at.saturating_add(1)), shape, arity)
                .unwrap();
        }
        let mut digest = [0_u8; 32];
        digest[0] = slot;
        digest[1] = variant;
        let key = SyntaxKey::derive(
            &SyntaxInputs {
                file: Digest::from_bytes(digest),
                grammar: "g",
                grammar_version: "1",
                summariser_version: jfl_domain::RaisedBy::card("T-1"),
            },
            Fnv(0xcbf2_9ce4_8422_2325),
        );
        FileEntry {
            path: RelPath::new(&format!("src/F{slot:02}.java")).unwrap(),
            key,
            summary: Arc::new(builder.finish().with_syntax_errors(v == 7)),
        }
    }

    /// The files of a world: each slot present with its variant, in path order.
    fn world(slots: &[Option<u8>]) -> Vec<FileEntry> {
        (0_u8..)
            .zip(slots)
            .filter_map(|(slot, variant)| variant.map(|v| world_file(slot, v)))
            .collect()
    }

    /// Everything a lookup can read of a snapshot, the name scan's order aside.
    #[derive(Debug, PartialEq)]
    struct Observed {
        files: Vec<(String, SyntaxKey)>,
        names: BTreeMap<String, (Vec<Hit>, Vec<Hit>)>,
        children: Vec<Vec<(DeclId, DeclId)>>,
        adds: Vec<Added>,
        members: Vec<AddedMembers>,
        generators: Vec<(Generator, Unwritten)>,
        writes: Vec<(u32, &'static [&'static str])>,
        composed: Vec<Hit>,
        passes_on: Vec<Hit>,
        makes_proxies: Vec<u32>,
        changes: Vec<(u32, ClassChange)>,
        open: Vec<bool>,
        outside: Vec<Vec<&'static str>>,
        reached: Vec<&'static str>,
        counts: (u32, u32),
        below: Vec<Vec<Subtype>>,
        roots: [bool; 3],
    }

    fn observed(snapshot: &Snapshot) -> Observed {
        let files = snapshot
            .files()
            .iter()
            .map(|f| (f.path.as_str().to_owned(), f.key))
            .collect();
        let mut names = BTreeMap::new();
        for (name, hits) in snapshot.names() {
            let before = names.insert(
                name.to_owned(),
                (hits.to_vec(), snapshot.types_named(name).to_vec()),
            );
            assert!(before.is_none(), "{name} scanned twice");
        }
        for name in POOL {
            assert_eq!(
                snapshot.named(name).map_or(&[][..], |s| s.hits.as_slice()),
                names.get(name).map_or(&[][..], |(hits, _)| hits.as_slice()),
            );
        }
        let every = || (0_u32..).take(snapshot.files().len());
        let adds = every().map(|file| snapshot.adds(file)).collect();
        let members = every()
            .map(|file| snapshot.added_members(file).clone())
            .collect();
        let mut writes = snapshot.writes.clone();
        writes.sort_unstable();
        let mut composed = snapshot.composed.clone();
        composed.sort_unstable();
        let mut passes_on = snapshot.passes_on.clone();
        passes_on.sort_unstable();
        let mut makes_proxies = snapshot.makes_proxies.clone();
        makes_proxies.sort_unstable();
        let mut changes = snapshot.changes.clone();
        changes.sort_unstable();
        Observed {
            files,
            names,
            children: snapshot.children.clone(),
            adds,
            members,
            generators: snapshot.generators.clone(),
            writes,
            composed,
            passes_on,
            makes_proxies,
            changes,
            open: every().map(|file| snapshot.may_lack(file)).collect(),
            outside: every()
                .map(|file| {
                    let mut names = POOL.to_vec();
                    names.retain(|name| snapshot.names_outside_members(file, name));
                    names
                })
                .collect(),
            reached: POOL
                .into_iter()
                .filter(|name| {
                    let slot = snapshot.type_slot(name);
                    slot.is_some_and(|slot| snapshot.reached().holds(slot))
                })
                .collect(),
            counts: (snapshot.processor_files(), snapshot.syntax_error_files()),
            below: POOL
                .map(|name| snapshot.subtypes_named(name).collect())
                .to_vec(),
            roots: ["p", "java", "jav"].map(|root| snapshot.declares_packages_in(root)),
        }
    }

    proptest::proptest! {
        #![proptest_config(proptest::prelude::ProptestConfig {
            cases: 256,
            failure_persistence: None,
            ..proptest::prelude::ProptestConfig::default()
        })]

        #[test]
        fn should_answer_as_a_fresh_build_when_a_snapshot_is_updated(
            start in proptest::collection::vec(proptest::option::of(0_u8..8), 24),
            steps in proptest::collection::vec(
                proptest::collection::vec((0_usize..24, proptest::option::of(0_u8..8)), 1..4),
                1..6,
            ),
        ) {
            // given: a world of up to 24 files and its snapshot
            let mut slots = start;
            let mut snapshot = Snapshot::new(world(&slots), &facts);
            for changes in steps {
                // when: a few files are edited, created or deleted, and the snapshot updated
                for (at, variant) in changes {
                    slots[at] = variant;
                }
                let files = world(&slots);
                let (updated, _) = snapshot.update(files.iter().map(|f| (&f.path, &f.key, &f.summary)), &facts);
                // then: it answers as a fresh build of the new world does
                let fresh = Snapshot::new(world(&slots), &facts);
                proptest::prop_assert_eq!(observed(&updated), observed(&fresh));
                snapshot = updated;
            }
        }
    }

    #[test]
    fn should_take_a_file_for_open_when_a_member_is_in_no_type() {
        // given: a file like any other, one with a method beside its type, one with a syntax error
        let snapshot = Snapshot::new(
            vec![world_file(0, 0), world_file(1, 3), world_file(2, 7)],
            &facts,
        );
        // when
        let open = [0, 1, 2, 3].map(|file| snapshot.may_lack(file));
        // then: a file that is not there is open too, and the error alone counts as one
        assert_eq!(open, [false, true, true, true]);
        assert_eq!(snapshot.syntax_error_files(), 1);
    }

    #[test]
    fn should_know_the_names_outside_the_members_when_a_file_is_broken() {
        // given: a thousand methods from 100 on, ten places each, the second one inside the first; and in this order a use of `Map`
        // in each, one of `A` in front of all, two of `B` behind the last and one between two, and one of `run` behind a dot
        let mut builder = SummaryBuilder::new(Language::Java);
        let mut uses = vec![("A", 50, RefShape::Name), ("B", 119, RefShape::TypeUse)];
        for at in 0..1_000_u32 {
            let start = at.saturating_mul(10).saturating_add(100);
            let end = start.saturating_add(if at == 0 { 19 } else { 5 });
            let method = DeclarationInput {
                kind: DeclKind::Method,
                modifiers: Modifiers::PUBLIC,
                parent: None,
                name: "get",
                name_range: range(start, start.saturating_add(1)),
                range: range(start, end),
                signature: "get",
                params: &[],
                supertypes: &[],
                permits: &[],
                annotations: &[],
                javadoc: None,
            };
            builder.declaration(&method).unwrap();
            uses.push(("Map", end.saturating_sub(1), RefShape::Name));
        }
        uses.push(("B", 20_000, RefShape::Call));
        uses.push(("run", 20_010, RefShape::QualifiedCall));
        for (name, at, shape) in uses {
            let place = range(at, at.saturating_add(1));
            let arity = jfl_domain::Arity(0);
            builder.reference(name, place, shape, arity).unwrap();
        }
        let summary = builder.finish();
        let of = |broken| FileEntry {
            summary: Arc::new(summary.clone().with_syntax_errors(broken)),
            ..world_file(0, 0)
        };
        // when
        let snapshot = Snapshot::new(vec![of(true), of(false)], &facts);
        // then: a lookup searches among two names, however many uses and members there are
        let named = |file| POOL.map(|name| snapshot.names_outside_members(file, name));
        assert_eq!(named(0), [true, true, false, false, false, false]);
        assert_eq!(named(1), [false; 6]);
        let kept: Vec<usize> = snapshot
            .outside
            .iter()
            .map(|(_, names)| names.len())
            .collect();
        assert_eq!(kept, [2]);
    }

    #[test]
    fn should_look_at_few_names_when_a_broken_file_has_many_uses_and_fields() {
        // given: `n` fields and the uses of `n` names behind them, none in a member
        let looked_at = |n: u32| {
            let mut builder = SummaryBuilder::new(Language::Java);
            for at in 0..n {
                let (name, place) = (format!("f{at}"), range(at, at.saturating_add(1)));
                let field = DeclarationInput {
                    kind: DeclKind::Field,
                    modifiers: Modifiers::PUBLIC,
                    parent: None,
                    name: &name,
                    name_range: place,
                    range: place,
                    signature: "",
                    params: &[],
                    supertypes: &[],
                    permits: &[],
                    annotations: &[],
                    javadoc: None,
                };
                builder.declaration(&field).unwrap();
            }
            for at in n..n.saturating_mul(2) {
                let (name, place) = (format!("u{at}"), range(at, at.saturating_add(1)));
                let (shape, arity) = (RefShape::Name, jfl_domain::Arity(0));
                builder.reference(&name, place, shape, arity).unwrap();
            }
            let summary = builder.finish().with_syntax_errors(true);
            let names = names_outside(&summary).unwrap();
            assert_eq!(names.len(), usize::try_from(n).unwrap());
            let mut looks = 0_u32;
            let found = is_among(&names, |id| {
                looks = looks.saturating_add(1);
                summary.str(id).cmp("inherited")
            });
            assert!(!found);
            looks
        };
        // when
        let looks = [1_000, 8_000].map(looked_at);
        // then: eight times the file is three looks more, and not eight times as many
        assert!(looks[0] <= 11 && looks[1] <= 14, "{looks:?}");
    }

    #[test]
    fn should_list_the_types_below_a_name_when_their_clause_writes_it() {
        // given: a file whose two classes and local type write `get` (the pool's fifth name, 3 * 5 + 1),
        // and one that declares types of that name and of another
        let files = vec![
            named_file("a/A.java", &["get".to_owned(), "run".to_owned()], 1),
            world_file(3, 1),
        ];
        let snapshot = Snapshot::new(files, &facts);
        // when
        let below: Vec<Subtype> = snapshot.subtypes_named("get").collect();
        // then
        assert_eq!(
            below,
            vec![
                Subtype::Declared(Hit {
                    file: 1,
                    decl: DeclId(0)
                }),
                Subtype::Declared(Hit {
                    file: 1,
                    decl: DeclId(1)
                }),
                Subtype::Local { file: 1, at: 0 },
            ]
        );
        assert_eq!(snapshot.subtypes_named("run").count(), 0);
        assert_eq!(snapshot.subtypes_named("absent").count(), 0);
    }

    #[test]
    fn should_list_the_types_below_a_name_when_its_type_is_declared_later() {
        // given: a file whose two classes write `get`, which nothing declares; then a file with a method of
        // that name, then with a type of it
        let plain = |names: &[&str], key| {
            let names: Vec<String> = names.iter().map(|n| (*n).to_owned()).collect();
            named_file("z/Z.java", &names, key)
        };
        let of = |s: &Snapshot| s.subtypes_named("get").count();
        // `world_file(4, 3)` declares a method `get`: the pool's fifth name (4 + 2 * 3)
        let mut method = world_file(4, 3);
        method.path = RelPath::new("z/Z.java").unwrap();
        let rounds = [
            plain(&["Z"], 1),
            method,
            plain(&["get"], 2),
            plain(&["Z"], 3),
        ];
        let mut snapshot: Option<Snapshot> = None;
        let mut counts = Vec::new();
        // when
        for round in rounds {
            let files = [
                world_file(4, 2),
                // A type of the name `world_file(4, 3)` declares, which is then not new.
                named_file("y/B.java", &["B".to_owned()], 9),
                named_file("y/Y2.java", &["Y2".to_owned()], 10),
                round,
            ];
            let next = match snapshot.take() {
                None => Snapshot::new(files.to_vec(), &facts),
                Some(before) => {
                    let (after, updated) =
                        before.update(files.iter().map(|f| (&f.path, &f.key, &f.summary)), &facts);
                    assert!(updated);
                    after
                }
            };
            counts.push(of(&next));
            snapshot = Some(next);
        }
        // then
        assert_eq!(counts, [0, 0, 2, 0]);
    }

    #[test]
    fn should_update_in_place_when_one_file_of_many_changes() {
        // given: twelve files, then the fifth edited, a file created first and the last deleted
        let mut slots: Vec<Option<u8>> = (0..12).map(|i| Some(i % 5)).collect();
        slots.push(None);
        let before = Snapshot::new(world(&slots), &facts);
        slots[4] = Some(6);
        slots[12] = Some(1);
        slots[11] = None;
        // when
        let files = world(&slots);
        let (after, updated) =
            before.update(files.iter().map(|f| (&f.path, &f.key, &f.summary)), &facts);
        // then
        assert!(updated);
        assert_eq!(
            observed(&after),
            observed(&Snapshot::new(world(&slots), &facts))
        );
    }

    #[test]
    fn should_move_a_file_s_declarations_when_it_is_renamed_with_the_same_key() {
        // given: ten files, then the fourth renamed (`git mv`: the same bytes, so the same key)
        let slots: Vec<Option<u8>> = (0..10).map(|i| Some(i % 5)).collect();
        let before = world(&slots);
        let mut after: Vec<FileEntry> = before.clone();
        let mut moved = after.remove(3);
        moved.path = RelPath::new("src/G03.java").unwrap();
        after.push(moved);
        let snapshot = Snapshot::new(before, &facts);
        // when
        let (updated, kept) =
            snapshot.update(after.iter().map(|f| (&f.path, &f.key, &f.summary)), &facts);
        // then
        assert!(kept);
        assert_eq!(observed(&updated), observed(&Snapshot::new(after, &facts)));
    }

    #[test]
    fn should_update_at_half_and_build_afresh_when_one_more_file_changes() {
        // given: ten files; half of them edited, then one more
        let slots: Vec<Option<u8>> = (0..10).map(|_| Some(0)).collect();
        let edited = |n: usize| -> Vec<Option<u8>> {
            (0..10).map(|i| Some(if i < n { 3 } else { 0 })).collect()
        };
        for (n, expected) in [(5, true), (6, false)] {
            let files = world(&edited(n));
            // when
            let (after, updated) = Snapshot::new(world(&slots), &facts)
                .update(files.iter().map(|f| (&f.path, &f.key, &f.summary)), &facts);
            // then
            assert_eq!(updated, expected, "{n} of 10 edited");
            assert_eq!(
                observed(&after),
                observed(&Snapshot::new(files.clone(), &facts))
            );
        }
    }

    /// A file at `path` declaring a class for each of `names`, its key from `key`.
    fn named_file(path: &str, names: &[String], key: u8) -> FileEntry {
        let mut builder = SummaryBuilder::new(Language::Java);
        builder.package("p").unwrap();
        for (i, name) in (0_u32..).zip(names) {
            let at = i.saturating_mul(10).saturating_add(100);
            builder
                .declaration(&DeclarationInput {
                    kind: DeclKind::Class,
                    modifiers: Modifiers::PUBLIC,
                    parent: None,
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
        }
        let mut digest = [0_u8; 32];
        digest[0] = key;
        FileEntry {
            path: RelPath::new(path).unwrap(),
            key: SyntaxKey::derive(
                &SyntaxInputs {
                    file: Digest::from_bytes(digest),
                    grammar: "g",
                    grammar_version: "1",
                    summariser_version: jfl_domain::RaisedBy::card("T-1"),
                },
                Fnv(0xcbf2_9ce4_8422_2325),
            ),
            summary: Arc::new(builder.finish()),
        }
    }

    #[test]
    fn should_build_afresh_when_half_the_name_slots_are_empty() {
        // given: four files, one of which declares ten names of its own on every edit
        let names =
            |round: u8| -> Vec<String> { (0..10).map(|i| format!("N{round}x{i}")).collect() };
        let files = |round: u8| -> Vec<FileEntry> {
            vec![
                named_file("a/A.java", &names(round), round),
                named_file("b/B.java", &["B".to_owned()], 200),
                named_file("c/C.java", &["C".to_owned()], 201),
                named_file("d/D.java", &["D".to_owned()], 202),
            ]
        };
        let mut snapshot = Snapshot::new(files(0), &facts);
        let mut rounds = Vec::new();
        // when: each edit leaves its old ten names' slots empty
        for round in 1..6 {
            let next = files(round);
            let (after, updated) =
                snapshot.update(next.iter().map(|f| (&f.path, &f.key, &f.summary)), &facts);
            assert_eq!(observed(&after), observed(&Snapshot::new(next, &facts)));
            rounds.push((updated, after.table.empty, after.table.slots.len()));
            snapshot = after;
        }
        // then: updated while at most half the slots were empty, afresh once more were
        assert_eq!(
            rounds,
            [
                (true, 10, 23),
                (true, 20, 33),
                (false, 0, 13),
                (true, 10, 23),
                (true, 20, 33)
            ]
        );
    }

    #[test]
    fn should_build_afresh_when_most_files_change() {
        // given: eight files, then six of them edited
        let mut slots: Vec<Option<u8>> = (0..8).map(|_| Some(0)).collect();
        let before = Snapshot::new(world(&slots), &facts);
        for slot in slots.iter_mut().take(6) {
            *slot = Some(3);
        }
        // when
        let files = world(&slots);
        let (after, updated) =
            before.update(files.iter().map(|f| (&f.path, &f.key, &f.summary)), &facts);
        // then
        assert!(!updated);
        assert_eq!(
            observed(&after),
            observed(&Snapshot::new(world(&slots), &facts))
        );
    }
}
