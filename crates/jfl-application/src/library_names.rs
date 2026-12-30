//! What the cached JARs say of the library types that a view's types extend (PROJ-11, plan §5.8): a table in memory,
//! and the run that fills it.
//!
//! **What it is for:** a likely definition is withheld where a library type above has the name
//! ([`crate::resolver::NameResolver::may_fit`]), and an import is likely where a JAR has a class of the view's name too
//! ([`LibraryNames::copy_of`], PREC-26). It only takes away, so no answer is `exact` or `complete` by it:
//! the version that a module compiles with need not be in the cache (ADR 0047).
//!
//! **Every cached version together:** which one a build takes is not known here, so a type has the names of all.
//!
//! A run lists the caches, reads the central directory of each JAR that is new or was changed, and then the class files
//! of the types asked for and of what they extend, from the JARs that have their packages. Then it works out, for each
//! type asked for, the names of all that is above it, so that whoever asks the table looks once and walks nothing.
//! It is one job at a time, and all that takes longer with more JARs or more names is a job on the blocking pool.
//!
//! **A JAR is hostile input.** What a run keeps, reads and walks is counted against [`RunCaps`], for each JAR and in all.
//! A JAR over its own share is unread, and the types that it may have are not known whole. One whose packages are not known,
//! because its directory cannot be read or its packages alone are over the share, may have any type: then none is known
//! whole. What the view's types above hostile ones take of the steps of a whole run is not there for the types after them.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

use jfl_domain::{FileUri, RelPath};

use crate::blocking::{BlockingPool, Interrupted};
use crate::class_path::SETTLED;
use crate::library_files::{LibraryCaps, LibraryFile, LibraryFiles, PassedOver, ReadAt, is_aar};
use crate::library_indexer::{
    Allowance, JarCaps, LibraryError, LibraryIndexer, LibraryType, LibraryTypes, cost_of_name,
    cost_of_type,
};
use crate::library_report::{self, IMPORTS, LibraryReport, Missing, NAMED, Named, NamedFew, shown};
use crate::source_tree::{FileStat, MTime, SourceTreeError};
use crate::views::FileSeen;

/// Above every type, and in no library: a walk ends there.
const OBJECT: &str = "java/lang/Object";

/// Names in the order of their bytes.
pub type Names = BTreeSet<Box<str>>;

/// The most a run may take, over all JARs and of one. Each is a count, so a run ends whatever the caches hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RunCaps {
    /// Types asked for, those above them included.
    pub types: usize,
    /// Types that one JAR may add to those asked for, as supertypes.
    pub types_of_jar: usize,
    /// How far above a type the run follows.
    pub depth: usize,
    /// What the names kept may cost in memory ([`cost_of_name`]).
    pub names: usize,
    /// The same, of one JAR.
    pub names_of_jar: usize,
    /// Bytes read and bytes opened.
    pub bytes: u64,
    /// The same, of one JAR.
    pub bytes_of_jar: u64,
    /// Supertypes and names gone over for the table.
    pub steps: usize,
    /// The same, for one type and all above it.
    pub steps_of_type: usize,
}

impl Default for RunCaps {
    /// Large asks for 5,487 types; of its libraries' JARs one keeps the most, about 1 MB, and is read in a few megabytes. In a
    /// cache of 1,237 JARs, as many as its build has, that question reads 454 MB, most of it directories read again for each
    /// round.
    fn default() -> Self {
        Self {
            types: 50_000,
            types_of_jar: 10_000,
            depth: 32,
            names: 64 << 20,
            names_of_jar: 16 << 20,
            bytes: 2 << 30,
            bytes_of_jar: 256 << 20,
            steps: 10_000_000,
            steps_of_type: 100_000,
        }
    }
}

/// How much of the caches was read.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LibraryCounts {
    /// JARs found.
    pub jars: usize,
    /// Those that could not be read, or were over their share.
    pub unread_jars: usize,
    /// Library types known, of those asked for and those above them.
    pub types: usize,
    /// The types asked for that are known whole, with all above them: of these it can be said that a name is not there.
    pub whole_types: usize,
    /// Types of which a version could not be read.
    pub unread_types: usize,
    /// Of these, Android's archives.
    pub unread_aars: u64,
    /// Links and unreadable directories in the caches, not followed.
    pub passed_over: u64,
    /// Whether a cap of the whole run, or of a listing, left something out.
    pub cut: bool,
}

/// What kind of member a name is looked for as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibraryMember {
    /// A method.
    Method,
    /// A field.
    Field,
}

/// What is known of a library type and all above it, about a name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Held {
    /// A cached version of one of them has it.
    Has,
    /// Each is known whole, and none has it.
    Lacks,
    /// One is not known.
    Unknown,
}

/// What is known of a class of the view in the JARs ([`LibraryNames::copy_of`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Copy {
    /// One has a class of its name.
    There,
    /// Each is read, and none has.
    None,
    /// One may have it that is not read for it.
    Unknown,
    /// None is read yet: the first look at the caches has not ended.
    Awaited,
}

/// What a run is asked for, names as class files write them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Wanted {
    /// The types that the views' types extend, whose members are asked for ([`LibraryNames::held`]).
    pub types: Names,
    /// The packages of the views, whose classes are asked for ([`LibraryNames::copy_of`]).
    pub packages: Names,
    /// The JARs that the builds' models name, wherever they are: each is read, and it is said which file was
    /// ([`LibraryNames::jar`]).
    pub jars: BTreeSet<FileUri>,
}

impl From<Names> for Wanted {
    fn from(types: Names) -> Self {
        Self {
            types,
            ..Self::default()
        }
    }
}

/// The names of a type and of all above it, as places in [`LibraryNames::names`], sorted.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Above {
    methods: Box<[u32]>,
    fields: Box<[u32]>,
    whole: bool,
}

/// The library types asked for that are known, by their binary names (`a/b/C$D`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LibraryNames {
    names: BTreeMap<Box<str>, u32>,
    types: BTreeMap<Box<str>, Above>,
    copies: Copies,
    /// The JARs asked for by name of which each package was read, by the file that was.
    jars: BTreeMap<FileUri, FileStat>,
    counts: LibraryCounts,
}

/// The classes that the JARs have in the packages of the views.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Copies {
    /// Each by the type at the top of its file ([`top_of`]).
    classes: Names,
    /// The packages that were asked for.
    asked: Names,
    /// The packages that some JAR has.
    packages: Names,
    /// The packages of the JARs that could not be read for them.
    unread: Names,
    /// Whether a JAR may be there of which nothing is known.
    blind: bool,
    /// Whether that is so because no look has ended.
    awaited: bool,
}

/// `name` without what follows its first `$`: the type at the top, for a member type and for a class whose own name has the sign.
fn top_of(name: &str) -> &str {
    let simple = name.rfind('/').map_or(0, |at| at.saturating_add(1));
    let after_first = name.char_indices().filter(|(at, _)| *at > simple);
    let end = after_first.into_iter().find(|(_, c)| *c == '$');
    end.and_then(|(at, _)| name.get(..at)).unwrap_or(name)
}

impl LibraryNames {
    /// The table before the first run over caches that are there: any JAR may be in them.
    #[must_use]
    pub fn awaited() -> Self {
        Self {
            copies: Copies {
                blind: true,
                awaited: true,
                ..Copies::default()
            },
            ..Self::default()
        }
    }

    /// Whether no JAR has a class that a view may have too, whatever its name.
    #[must_use]
    pub fn has_no_class(&self) -> bool {
        !self.copies.blind && self.copies.packages.is_empty()
    }

    /// Whether a JAR has a class of the name `top`, a type at the top of a file, in `package` (`a/b`; a type in none cannot be
    /// named from another package). Where a JAR is refused,
    /// it may have any, or any in the packages that it is known to have; so may each that has a package which is new in the
    /// view since the run. A class whose name has a `$` stands for each that begins as it does.
    ///
    /// Pinned by: `tests/library_names.rs::should_tell_a_copy_from_none_and_from_not_known_when_a_class_is_asked_for`.
    #[must_use]
    pub fn copy_of(&self, package: &str, top: &str) -> Copy {
        let copies = &self.copies;
        if !copies.blind && !copies.packages.contains(package) {
            return Copy::None;
        }
        let name = format!("{package}/{top}");
        if copies.classes.contains(top_of(&name)) {
            Copy::There
        } else if copies.awaited {
            Copy::Awaited
        } else if copies.blind || copies.unread.contains(package) || !copies.asked.contains(package)
        {
            Copy::Unknown
        } else {
            Copy::None
        }
    }

    /// Whether each package `package` (`a/b`) was asked for, one of the views' own, and no JAR has a class `top` in it.
    #[must_use]
    pub fn lacks(&self, package: &str, top: &str) -> bool {
        self.copies.asked.contains(package) && self.copy_of(package, top) == Copy::None
    }

    /// The file that was read of the JAR at `path`, one of those asked for by name: what [`Self::copy_of`] says holds for it while
    /// it is that file. `None` for one that was not read for all that was asked.
    ///
    /// Pinned by: `tests/library_names.rs::should_say_which_file_was_read_when_a_jar_is_asked_for_by_name`.
    #[must_use]
    pub fn jar(&self, path: &FileUri) -> Option<FileStat> {
        self.jars.get(path).copied()
    }

    /// The same, for a run that began at `began`, without the JARs that were just written then: such a file may be written again
    /// and have the same stat. Whether a later run would know one of them.
    ///
    /// Pinned by: `tests/library_names.rs::should_not_know_a_jar_when_it_was_written_as_the_run_began`.
    #[must_use]
    pub fn settled(mut self, began: MTime) -> (Self, bool) {
        let is_new = |stat: FileStat, by| FileSeen::new(Some(stat), began, by).racy;
        let mut later = false;
        self.jars.retain(|_, stat| {
            let new = is_new(*stat, SETTLED);
            // One of a time to come stays new.
            later |= new && !is_new(*stat, Duration::ZERO);
            !new
        });
        (self, later)
    }

    /// Whether the type `of`, one of those that the run was asked for, or a type above it has a member `name`. It looks each
    /// up once, whatever is above.
    ///
    /// `Object`'s own methods are not looked for: every type has them.
    #[must_use]
    pub fn held(&self, of: &str, member: LibraryMember, name: &str) -> Held {
        let Some(above) = self.types.get(of) else {
            return Held::Unknown;
        };
        let names = match member {
            LibraryMember::Method => &above.methods,
            LibraryMember::Field => &above.fields,
        };
        let has = |at: &u32| names.binary_search(at).is_ok();
        if self.names.get(name).is_some_and(has) {
            Held::Has
        } else if above.whole {
            Held::Lacks
        } else {
            Held::Unknown
        }
    }

    /// Whether no library type is known.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.types.is_empty()
    }

    /// How much was read.
    #[must_use]
    pub const fn counts(&self) -> LibraryCounts {
        self.counts
    }
}

/// Types by their packages.
type ByPackage<'n> = BTreeMap<&'n str, Vec<&'n str>>;

/// What a JAR said so far.
#[derive(Debug, Clone, Default)]
pub(crate) struct Said {
    /// Its packages; `None` for one whose directory could not be read.
    pub(crate) packages: Option<Names>,
    /// The types it was asked for.
    pub(crate) asked: Names,
    pub(crate) read: LibraryTypes,
}

/// What is kept of a JAR for the next run.
#[derive(Debug, Default)]
pub(crate) struct Jar {
    /// Shared with the tables made of it.
    pub(crate) said: Arc<Said>,
    /// The packages of the views that it was asked for, and its classes there ([`top_of`]).
    listed: Names,
    classes: Names,
    /// What the names above cost.
    kept: usize,
    /// Bytes read of it in this run.
    bytes: u64,
    /// Types that it added to those asked for in this run.
    added: usize,
    /// It could not be read, or is over a share: it is asked no more, and the next run starts anew with it.
    pub(crate) failed: bool,
    /// What of it is not known since the last run, and why: the first that failed, which is the worst.
    missing: Option<(Missing, LibraryError)>,
}

/// The JARs of a run by what tells one from another: a JAR with the same key was read before.
pub(crate) type Jars<K> = BTreeMap<K, Jar>;

/// A JAR: the cache or the directory that it is below, its path from there, and what tells it from another file there.
type JarAt = (FileUri, RelPath, FileStat);

/// Fills the table, and keeps what it read of each JAR until the JAR changes or nothing asks for it.
#[derive(Debug)]
pub struct LibraryReader<F, I> {
    files: F,
    indexer: Arc<I>,
    roots: Vec<FileUri>,
    caps: RunCaps,
    jars: Jars<JarAt>,
    /// What the last listing of the roots passed over, and how much that was.
    passed_over: NamedFew,
}

fn cost_of(names: &Names) -> usize {
    let costs = names.iter().map(|name| cost_of_name(name));
    costs.fold(0, usize::saturating_add)
}

impl Jar {
    /// Gives it up for this run.
    fn fail(&mut self, missing: Missing, error: LibraryError) {
        self.failed = true;
        self.missing.get_or_insert((missing, error));
    }

    /// The types of `names` that this JAR may have and was not asked for.
    fn unasked<'n>(&self, names: &ByPackage<'n>) -> Vec<&'n str> {
        let packages = self.said.packages.iter().flatten();
        packages
            .filter_map(|package| names.get(&**package))
            .flatten()
            .copied()
            .filter(|name| !self.said.asked.contains(*name))
            .collect()
    }

    /// The packages of `packages` that this JAR has and was not asked for.
    fn unlisted(&self, packages: &Names) -> Names {
        let own = self.said.packages.iter().flatten();
        own.filter(|package| packages.contains(*package) && !self.listed.contains(*package))
            .cloned()
            .collect()
    }

    /// Lets go of what is not in `known` or in a package of `packages`, and counts again what is kept.
    fn retain(&mut self, known: &HashSet<&str>, packages: &Names) {
        self.listed.retain(|package| packages.contains(package));
        let listed = &self.listed;
        self.classes.retain(|name| {
            let package = name.rsplit_once('/').map_or("", |(package, _)| package);
            listed.contains(package)
        });
        let said = &self.said;
        let mut names = said.asked.iter().chain(said.read.types.keys());
        // A table may have it still, and it is copied only where something goes.
        if names.any(|name| !known.contains(&**name)) {
            let said = Arc::make_mut(&mut self.said);
            said.asked.retain(|name| known.contains(&**name));
            said.read.types.retain(|name, _| known.contains(&**name));
        }
        let types = self.said.read.types.iter();
        let types = types.fold(0_usize, |sum, (name, of)| {
            sum.saturating_add(cost_of_type(name, of))
        });
        let names = self.said.packages.as_ref().map_or(0, cost_of);
        let copies = cost_of(&self.listed).saturating_add(cost_of(&self.classes));
        self.kept = [cost_of(&self.said.asked), types, copies]
            .into_iter()
            .fold(names, usize::saturating_add);
    }
}

/// What a JAR was asked, what it said, and what was left of what it was given.
struct Answer<K, T> {
    at: K,
    asked: Arc<Names>,
    given: Allowance,
    left: Allowance,
    answer: Result<T, LibraryError>,
}

/// A run under way. Its methods that take as long as there are JARs or names are called on the pool alone.
pub(crate) struct Run<K> {
    caps: RunCaps,
    jars: Jars<K>,
    /// What all JARs may still keep and read.
    names: usize,
    bytes: u64,
    wanted: Wanted,
    /// The types asked for so far, and those of the round under way.
    known: Names,
    next: Names,
    depth: usize,
    /// Types that a JAR may have which could not be read for them.
    unread: Names,
    /// Whether a JAR may be somewhere that was not seen: then no type is known whole.
    blind: bool,
    listed: Vec<Answer<K, Names>>,
    said: Vec<Answer<K, LibraryTypes>>,
    counts: LibraryCounts,
}

impl<K: Clone + Ord> Run<K> {
    /// Takes over what is kept of the JARs that are as they were; the others are to be opened.
    pub(crate) fn begin(
        mut before: Jars<K>,
        jars: Vec<K>,
        (wanted, caps, counts): (Wanted, RunCaps, LibraryCounts),
    ) -> (Self, Vec<K>) {
        let mut run = Self {
            caps,
            jars: Jars::new(),
            names: caps.names,
            bytes: caps.bytes,
            next: wanted.types.clone(),
            wanted,
            known: Names::new(),
            depth: 0,
            unread: Names::new(),
            blind: counts.cut || counts.passed_over > 0,
            listed: Vec::new(),
            said: Vec::new(),
            counts,
        };
        let mut new = Vec::new();
        for at in jars {
            let same = before
                .remove(&at)
                .filter(|jar| !jar.failed && jar.said.packages.is_some());
            let mut jar = same.unwrap_or_else(|| {
                new.push(at.clone());
                Jar::default()
            });
            jar.bytes = 0;
            jar.added = 0;
            jar.missing = None;
            run.names = run.names.saturating_sub(jar.kept);
            run.jars.insert(at, jar);
        }
        (run, new)
    }

    /// What a call on the JAR at `at` may take.
    fn allowance(&self, at: &K) -> Allowance {
        let (kept, bytes) = self
            .jars
            .get(at)
            .map_or((0, 0), |jar| (jar.kept, jar.bytes));
        Allowance::new(
            self.names.min(self.caps.names_of_jar.saturating_sub(kept)),
            self.bytes.min(self.caps.bytes_of_jar.saturating_sub(bytes)),
        )
    }

    /// Counts what a call took of the JAR at `at`, and whether it was refused more by what is left of the whole run. The names
    /// of an answer that failed are not kept.
    fn count<T>(&mut self, said: &Answer<K, T>) {
        let took = said.given.less(said.left);
        let names = if said.answer.is_ok() { took.names() } else { 0 };
        self.names = self.names.saturating_sub(names);
        self.bytes = self.bytes.saturating_sub(took.bytes());
        if let Some(jar) = self.jars.get_mut(&said.at) {
            let of_jar = Allowance::new(
                self.caps.names_of_jar.saturating_sub(jar.kept),
                self.caps.bytes_of_jar.saturating_sub(jar.bytes),
            );
            let short = said.given != of_jar;
            self.counts.cut |= short && matches!(said.answer, Err(LibraryError::Spent));
            jar.kept = jar.kept.saturating_add(names);
            jar.bytes = jar.bytes.saturating_add(took.bytes());
        }
    }

    /// Takes in the packages of the JARs that are new, and says which packages of the views each JAR is to be asked for.
    fn classes(mut self) -> (Self, Vec<(K, Names)>) {
        for said in std::mem::take(&mut self.listed) {
            if let Some(jar) = self.jars.get_mut(&said.at) {
                if let Err(error) = &said.answer {
                    jar.fail(Missing::All, *error);
                }
                Arc::make_mut(&mut jar.said).packages = said.answer.ok();
            }
        }
        let packages = &self.wanted.packages;
        let jars = self.jars.iter().filter(|(_, jar)| !jar.failed);
        let plan = jars.map(|(at, jar)| (at.clone(), jar.unlisted(packages)));
        let plan = plan.filter(|(_, packages)| !packages.is_empty()).collect();
        (self, plan)
    }

    /// Takes in what the JARs said of their classes. A refused one may have any in these packages, and the next run asks again.
    fn take_classes(mut self, all: Vec<Answer<K, Names>>) -> Self {
        for said in all {
            let Some(jar) = self.jars.get_mut(&said.at) else {
                continue;
            };
            match said.answer {
                Ok(classes) => {
                    jar.listed.extend(said.asked.iter().cloned());
                    let tops = classes.iter().map(|name| Box::from(top_of(name)));
                    jar.classes.extend(tops);
                }
                // Its types may be read all the same.
                Err(error) => jar.missing = Some((Missing::Classes, error)),
            }
        }
        self
    }

    /// What the JARs have of the views' packages.
    fn copies(&self) -> Copies {
        let mut copies = Copies {
            asked: self.wanted.packages.clone(),
            blind: self.blind,
            ..Copies::default()
        };
        for jar in self.jars.values() {
            copies
                .packages
                .extend(jar.said.packages.iter().flatten().cloned());
            copies.classes.extend(jar.classes.iter().cloned());
            copies.unread.extend(jar.unlisted(&self.wanted.packages));
        }
        copies
    }

    /// Takes in what the last calls said, and says what each JAR is to be asked now; nothing once the run is over.
    fn step(mut self) -> (Self, Vec<(K, Names)>) {
        for said in std::mem::take(&mut self.said) {
            let Some(jar) = self.jars.get_mut(&said.at) else {
                continue;
            };
            let mut failed = None;
            let so_far = Arc::make_mut(&mut jar.said);
            match said.answer {
                Ok(mut read) => {
                    so_far.read.types.append(&mut read.types);
                    so_far.read.unread.append(&mut read.unread);
                }
                Err(error) => {
                    self.unread.extend(said.asked.iter().cloned());
                    failed = Some(error);
                }
            }
            so_far.asked.extend(said.asked.iter().cloned());
            if let Some(error) = failed {
                jar.fail(Missing::Members, error);
            }
        }
        loop {
            if self.depth > 0 {
                self.climb();
            }
            let room = self.caps.types.saturating_sub(self.known.len());
            if self.next.len() > room || self.depth > self.caps.depth {
                self.counts.cut = true;
                let room = if self.depth > self.caps.depth {
                    0
                } else {
                    room
                };
                if let Some(first) = self.next.iter().nth(room).cloned() {
                    self.next.split_off(&first);
                }
            }
            if self.next.is_empty() {
                return (self, Vec::new());
            }
            self.depth = self.depth.saturating_add(1);
            let plan = self.plan();
            if !plan.is_empty() {
                return (self, plan);
            }
        }
    }

    /// Goes from the types of the last round to those above them that are new. Those of a JAR that names too many are not
    /// followed, and so what is below them is not known whole; the places are left to the other JARs.
    fn climb(&mut self) {
        let mut above = Names::new();
        for jar in self.jars.values_mut() {
            let types = &jar.said.read.types;
            // Whichever is shorter is gone over.
            let few = self.next.len() < types.len();
            let by_name = few.then(|| self.next.iter().filter_map(|name| types.get(name)));
            let by_type = (!few).then(|| {
                let of_round = types.iter().filter(|(name, _)| self.next.contains(*name));
                of_round.map(|(_, of)| of)
            });
            let of_round = by_name.into_iter().flatten();
            let new: BTreeSet<&Box<str>> = of_round
                .chain(by_type.into_iter().flatten())
                .flat_map(|of| &of.supertypes)
                .filter(|name| !self.known.contains(*name) && !self.next.contains(*name))
                .collect();
            jar.added = jar.added.saturating_add(new.len());
            if jar.added > self.caps.types_of_jar {
                jar.fail(Missing::Members, LibraryError::Spent);
            } else {
                above.extend(new.into_iter().cloned());
            }
        }
        self.known.append(&mut self.next);
        self.next = above;
    }

    /// What each JAR is asked in this round. The question is kept as well, and so is counted.
    fn plan(&mut self) -> Vec<(K, Names)> {
        let mut by_package = ByPackage::new();
        for name in &self.next {
            if let Some((package, _)) = name.rsplit_once('/') {
                by_package.entry(package).or_default().push(name);
            }
        }
        let mut plan = Vec::new();
        for (at, jar) in &mut self.jars {
            let names = jar.unasked(&by_package);
            if names.is_empty() {
                continue;
            }
            let costs = names.iter().map(|name| cost_of_name(name));
            let cost = costs.fold(0, usize::saturating_add);
            let of_jar = self.caps.names_of_jar.saturating_sub(jar.kept);
            if jar.failed || cost > of_jar || cost > self.names {
                self.counts.cut |= !jar.failed && cost <= of_jar;
                jar.fail(Missing::Members, LibraryError::Spent);
                self.unread.extend(names.into_iter().map(Box::from));
                continue;
            }
            jar.kept = jar.kept.saturating_add(cost);
            self.names = self.names.saturating_sub(cost);
            plan.push((at.clone(), names.into_iter().map(Box::from).collect()));
        }
        plan
    }

    /// Whether the JAR at `at` was read for all that it was asked.
    fn knows(&self, at: &K) -> bool {
        self.jars.get(at).is_some_and(|jar| {
            !jar.failed
                && jar.said.packages.is_some()
                && jar.unlisted(&self.wanted.packages).is_empty()
        })
    }

    /// The table, and what is kept for the next run.
    fn end(mut self) -> (Jars<K>, LibraryNames) {
        let mut read: HashMap<&str, Vec<&LibraryType>> = HashMap::new();
        let mut unread: HashSet<&str> = self.unread.iter().map(|name| &**name).collect();
        for jar in self.jars.values() {
            self.blind |= jar.said.packages.is_none();
            let failed = jar.failed || !jar.unlisted(&self.wanted.packages).is_empty();
            let failed = usize::from(failed);
            self.counts.unread_jars = self.counts.unread_jars.saturating_add(failed);
            for (name, of) in &jar.said.read.types {
                if self.known.contains(name) {
                    read.entry(name).or_default().push(of);
                }
            }
            let left_out = jar.said.read.unread.iter().map(|name| &**name);
            unread.extend(left_out.filter(|name| self.known.contains(*name)));
        }
        let copies = self.copies();
        let mut table = Table {
            read,
            unread,
            ids: BTreeMap::new(),
            steps: self.caps.steps,
        };
        let mut types = BTreeMap::new();
        for name in &self.wanted.types {
            if !table.read.contains_key(&**name) {
                continue;
            }
            match table.above(name, self.caps.steps_of_type) {
                Some(mut above) => {
                    above.whole &= !self.blind;
                    let whole = usize::from(above.whole);
                    self.counts.whole_types = self.counts.whole_types.saturating_add(whole);
                    types.insert(name.clone(), above);
                }
                None => self.counts.cut = true,
            }
        }
        self.counts.jars = self.jars.len();
        self.counts.types = table.read.len();
        self.counts.unread_types = table.unread.len();
        let ids = table.ids.into_iter();
        let names = LibraryNames {
            names: ids.map(|(name, id)| (name.into(), id)).collect(),
            types,
            copies,
            jars: BTreeMap::new(),
            counts: self.counts,
        };
        (self.kept(), names)
    }

    /// Whether a cap of the whole run left something out.
    pub(crate) const fn cut(&self) -> bool {
        self.counts.cut
    }

    /// The JARs, without what was asked in an earlier run and not in this one.
    pub(crate) fn kept(mut self) -> Jars<K> {
        let known: HashSet<&str> = self.known.iter().map(|name| &**name).collect();
        for jar in self.jars.values_mut() {
            jar.retain(&known, &self.wanted.packages);
        }
        self.jars
    }
}

/// What a run read, and what is made of it.
struct Table<'r> {
    read: HashMap<&'r str, Vec<&'r LibraryType>>,
    unread: HashSet<&'r str>,
    ids: BTreeMap<&'r str, u32>,
    /// What all types may still take.
    steps: usize,
}

impl<'r> Table<'r> {
    /// The names of the type `of` and of all above it; `None` when they are more than `most` steps, or than are left.
    fn above(&mut self, of: &'r str, most: usize) -> Option<Above> {
        let most = most.min(self.steps);
        let mut took = 0_usize;
        let (mut methods, mut fields) = (Vec::new(), Vec::new());
        let mut whole = true;
        let mut left = vec![of];
        let mut seen = HashSet::new();
        while let Some(at) = left.pop() {
            if at == OBJECT || !seen.insert(at) {
                continue;
            }
            let Some(versions) = self.read.get(at) else {
                whole = false;
                continue;
            };
            whole &= !self.unread.contains(at);
            for version in versions {
                let size = [&version.supertypes, &version.methods, &version.fields]
                    .into_iter()
                    .fold(1_usize, |sum, names| sum.saturating_add(names.len()));
                took = took.saturating_add(size);
                if took > most {
                    self.steps = self.steps.saturating_sub(took);
                    return None;
                }
                left.extend(version.supertypes.iter().map(|name| &**name));
                for (names, to) in [
                    (&version.methods, &mut methods),
                    (&version.fields, &mut fields),
                ] {
                    for name in names {
                        let new = u32::try_from(self.ids.len()).ok()?;
                        to.push(*self.ids.entry(name).or_insert(new));
                    }
                }
            }
        }
        self.steps = self.steps.saturating_sub(took);
        let sorted = |mut ids: Vec<u32>| {
            ids.sort_unstable();
            ids.dedup();
            ids.into_boxed_slice()
        };
        Some(Above {
            methods: sorted(methods),
            fields: sorted(fields),
            whole,
        })
    }
}

impl<F: LibraryFiles, I: LibraryIndexer> LibraryReader<F, I> {
    /// A reader of the caches at `roots`; one that is not there holds nothing.
    pub fn new(files: F, indexer: I, roots: Vec<FileUri>) -> Self {
        Self {
            files,
            indexer: Arc::new(indexer),
            roots,
            caps: RunCaps::default(),
            jars: Jars::new(),
            passed_over: NamedFew::default(),
        }
    }

    /// The same with other caps.
    #[must_use]
    pub fn with_caps(mut self, caps: RunCaps) -> Self {
        self.caps = caps;
        self
    }

    /// What the caches say of the types `wanted` and of all above them, and which classes they have in the packages
    /// `wanted`, its blocking jobs on `pool`: one JAR a job, so a disk that hangs keeps one thread. Between the jobs it only
    /// counts what the last one took.
    ///
    /// [`Interrupted`] when a job broke that is not of one JAR: what was kept is then gone, and the next run reads anew.
    ///
    /// Pinned by: `tests/library_names.rs`.
    pub async fn read<P: BlockingPool>(
        &mut self,
        pool: &P,
        wanted: impl Into<Wanted>,
    ) -> Result<LibraryNames, Interrupted> {
        let wanted = wanted.into();
        let mut counts = LibraryCounts::default();
        let mut jars = Vec::new();
        // Listings that a cap ended, which are named too.
        let mut listings_cut = 0_u64;
        let mut passed = Vec::new();
        let mut named: Vec<(FileUri, JarAt)> = Vec::new();
        let mut apart = wanted.jars.clone();
        for root in &self.roots {
            let not_followed = |(below, what): &(String, PassedOver)| Named {
                path: path_of(root, below),
                because: what.text().to_owned(),
            };
            match self.files.list(root, LibraryCaps::default()).await {
                Ok(listing) => {
                    counts.passed_over = counts.passed_over.saturating_add(listing.passed_over);
                    counts.cut |= listing.cut;
                    passed.extend(listing.first_passed_over.iter().map(not_followed));
                    if listing.cut {
                        passed.push(Named {
                            path: path_of(root, ""),
                            because: "it holds more than jfl lists".to_owned(),
                        });
                        listings_cut = listings_cut.saturating_add(1);
                    }
                    for LibraryFile { path, stat } in listing.files {
                        let by_name = root.join(&path).ok().and_then(|name| apart.take(&name));
                        let at = (root.clone(), path, stat);
                        named.extend(by_name.map(|name| (name, at.clone())));
                        jars.push(at);
                    }
                }
                Err(SourceTreeError::RootNotFound) => {}
                Err(_) => {
                    counts.passed_over = counts.passed_over.saturating_add(1);
                    passed.push(not_followed(&(String::new(), PassedOver::Unreadable)));
                }
            }
        }
        for name in apart {
            if let Some(at) = self.file_of(pool, &name).await {
                named.push((name, at.clone()));
                jars.push(at);
            }
        }
        passed.truncate(NAMED);
        let first = u64::try_from(passed.len()).unwrap_or(u64::MAX);
        self.passed_over = NamedFew {
            first: passed,
            more: counts
                .passed_over
                .saturating_add(listings_cut)
                .saturating_sub(first),
        };
        let (before, caps) = (std::mem::take(&mut self.jars), self.caps);
        let begin = pool.run(move || Run::begin(before, jars, (wanted, caps, counts)));
        let (run, new) = begin.await?;
        let ports = Ports {
            files: &self.files,
            indexer: &self.indexer,
        };
        let place = |at: &JarAt| Some(at.clone());
        let run = ports.fill(pool, run, new, place).await?;
        let end = pool.run(move || {
            let named = named.into_iter().filter(|(_, at)| run.knows(at));
            let named = named.map(|(name, (_, _, stat))| (name, stat)).collect();
            let (jars, mut names) = run.end();
            names.jars = named;
            (jars, names)
        });
        let (jars, mut names) = end.await?;
        let unread = jars
            .iter()
            .filter(|((_, path, _), jar)| jar.missing.is_some() && is_aar(path.as_str()));
        names.counts.unread_aars = u64::try_from(unread.count()).unwrap_or(u64::MAX);
        self.jars = jars;
        Ok(names)
    }

    /// Those of `types` that a JAR has a class of, by the last run: names as class files write them, each of a type at the top of
    /// a file.
    #[must_use]
    pub fn copied(&self, types: impl IntoIterator<Item = String>) -> Names {
        let classes = self.jars.values().flat_map(|jar| &jar.classes);
        let classes: BTreeSet<&str> = classes.map(|name| &**name).collect();
        if classes.is_empty() {
            return Names::new();
        }
        let types = types.into_iter();
        let copied = types.filter(|name| classes.contains(top_of(name)));
        copied.map(|name| top_of(&name).into()).collect()
    }

    /// What the last run found that a user can do something about; `copied` are the views' types that JARs have too
    /// ([`Self::copied`]). It goes over all JARs: call it on the pool.
    ///
    /// Pinned by: `tests/library_report.rs`.
    #[must_use]
    pub fn report(&self, copied: &Names) -> LibraryReport {
        let path = |(root, below, _): &JarAt| path_of(root, below.as_str());
        let missing = |of: Missing| {
            let jars = self.jars.iter();
            jars.filter_map(move |(at, jar)| {
                let (missing, error) = jar.missing?;
                (missing == of).then_some((at, missing, error))
            })
        };
        let unread = missing(Missing::All)
            .chain(missing(Missing::Classes))
            .chain(missing(Missing::Members));
        let unread = unread.map(|(at, missing, error)| Named {
            path: path(at),
            because: library_report::unread(missing, error),
        });
        let copies = self.jars.iter().filter_map(|(at, jar)| {
            let mut own = jar.classes.iter().filter(|name| copied.contains(*name));
            let first = shown(&own.next()?.replace('/', "."));
            let because = match own.count() {
                0 => format!("it has a copy of a class of this repository, {first}: {LIKELY}"),
                more => {
                    format!("it has a copy of classes of this repository, {first} and {more} more: {LIKELY}")
                }
            };
            Some(Named {
                path: path(at),
                because,
            })
        });
        let copies = NamedFew::of(copies);
        let is_likely = !copies.first.is_empty()
            || !self.passed_over.first.is_empty()
            || missing(Missing::All)
                .chain(missing(Missing::Classes))
                .next()
                .is_some();
        LibraryReport {
            imports: is_likely.then_some(IMPORTS),
            unread: NamedFew::of(unread),
            copies,
            not_followed: self.passed_over.clone(),
        }
    }

    /// The JAR at `name`, which no listing of a cache has; `None` where no regular file is there.
    async fn file_of<P: BlockingPool>(&self, pool: &P, name: &FileUri) -> Option<JarAt> {
        let (dir, file) = name.path().rsplit_once('/')?;
        let dir = FileUri::from_path(if dir.is_empty() { "/" } else { dir }).ok()?;
        let path = RelPath::new(file).ok()?;
        let opened = self.files.open(&dir, &path).await.ok()?;
        let stat = pool.run(move || opened.stat()).await.ok()?.ok()?;
        Some((dir, path, stat))
    }
}

/// What a copy means, whatever builds the repository.
const LIKELY: &str = "imports of it from another source root are likely";

/// The path of what is at `below` in the cache at `root`, for `status`.
fn path_of(root: &FileUri, below: &str) -> String {
    let root = root.path();
    if below.is_empty() {
        shown(root)
    } else {
        shown(&format!("{root}/{below}"))
    }
}

/// Answers of several JARs as one.
trait Joined {
    fn join(&mut self, other: Self);
}

impl Joined for Names {
    fn join(&mut self, mut other: Self) {
        self.append(&mut other);
    }
}

impl Joined for LibraryTypes {
    /// A type that two of them have is one with the names of both, as with two versions in one JAR.
    fn join(&mut self, mut other: Self) {
        self.unread.append(&mut other.unread);
        for (name, of) in other.types {
            self.types.entry(name).or_default().join(of);
        }
        self.types.retain(|name, _| !self.unread.contains(name));
    }
}

/// What `call` says of `aar` itself, whose own class files javac reads as those of a JAR, and of all JARs inside it. One that
/// is refused refuses the archive.
fn of_each<I: LibraryIndexer, T: Joined>(
    indexer: &I,
    aar: &dyn ReadAt,
    left: &mut Allowance,
    call: &impl Fn(&I, &dyn ReadAt, &mut Allowance) -> Result<T, LibraryError>,
) -> Result<T, LibraryError> {
    // What Java does with a broken JAR was seen; what a build of an Android application does with a broken archive was not.
    let inside = |error| match error {
        LibraryError::NoArchive => LibraryError::Malformed,
        other => other,
    };
    let mut out = call(indexer, aar, left).map_err(inside)?;
    for jar in indexer
        .jars(aar, JarCaps::default(), left)
        .map_err(inside)?
    {
        out.join(call(indexer, &Unpacked(jar), left).map_err(inside)?);
    }
    Ok(out)
}

/// A JAR in memory.
struct Unpacked(Vec<u8>);

impl ReadAt for Unpacked {
    fn size(&self) -> u64 {
        u64::try_from(self.0.len()).unwrap_or(u64::MAX)
    }

    /// It is no file of its own; whoever unpacked it asks the archive.
    fn stat(&self) -> Result<FileStat, SourceTreeError> {
        Err(SourceTreeError::NotAFile)
    }

    fn read_at(&self, to: &mut [u8], at: u64) -> Result<usize, SourceTreeError> {
        let from = usize::try_from(at).unwrap_or(usize::MAX);
        let rest = self.0.get(from..).unwrap_or_default();
        let len = rest.len().min(to.len());
        if let (Some(to), Some(rest)) = (to.get_mut(..len), rest.get(..len)) {
            to.copy_from_slice(rest);
        }
        Ok(len)
    }
}

/// What a run reads the JARs with.
pub(crate) struct Ports<'r, F, I> {
    pub(crate) files: &'r F,
    pub(crate) indexer: &'r Arc<I>,
}

impl<F: LibraryFiles, I: LibraryIndexer> Ports<'_, F, I> {
    /// Asks the JARs `new` for their packages, then all for the classes they have in the packages of `run`, and then for its
    /// types, round by round. `place` says where a JAR
    /// is, and what its file must still be.
    pub(crate) async fn fill<P, K>(
        &self,
        pool: &P,
        mut run: Run<K>,
        new: Vec<K>,
        place: impl Fn(&K) -> Option<(FileUri, RelPath, FileStat)>,
    ) -> Result<Run<K>, Interrupted>
    where
        P: BlockingPool,
        K: Clone + Ord + Send + 'static,
    {
        for at in new {
            let given = run.allowance(&at);
            let packages = |indexer: &I, file: &dyn ReadAt, left: &mut Allowance| {
                indexer.packages(file, JarCaps::default(), left)
            };
            let (left, answer) = self.ask(pool, place(&at), given, packages).await;
            let said = Answer {
                at,
                asked: Arc::default(),
                given,
                left,
                answer,
            };
            run.count(&said);
            run.listed.push(said);
        }
        let plan;
        (run, plan) = pool.run(move || run.classes()).await?;
        let mut classes_said = Vec::new();
        for (at, asked) in plan {
            let given = run.allowance(&at);
            let asked = Arc::new(asked);
            let wanted = Arc::clone(&asked);
            let classes = move |indexer: &I, file: &dyn ReadAt, left: &mut Allowance| {
                indexer.type_names(file, &wanted, JarCaps::default(), left)
            };
            let (left, answer) = self.ask(pool, place(&at), given, classes).await;
            let said = Answer {
                at,
                asked,
                given,
                left,
                answer,
            };
            run.count(&said);
            classes_said.push(said);
        }
        run = pool.run(move || run.take_classes(classes_said)).await?;
        loop {
            let plan;
            (run, plan) = pool.run(move || run.step()).await?;
            if plan.is_empty() {
                return Ok(run);
            }
            for (at, asked) in plan {
                let given = run.allowance(&at);
                let asked = Arc::new(asked);
                let wanted = Arc::clone(&asked);
                let types = move |indexer: &I, file: &dyn ReadAt, left: &mut Allowance| {
                    indexer.types(file, &wanted, JarCaps::default(), left)
                };
                let (left, answer) = self.ask(pool, place(&at), given, types).await;
                let said = Answer {
                    at,
                    asked,
                    given,
                    left,
                    answer,
                };
                run.count(&said);
                run.said.push(said);
            }
        }
    }

    /// Opens the JAR at `place` and has `call` read it, or each JAR inside the Android archive that is there. A file that is not the one it is to be, before the call or after it, is
    /// gone: what was read may be of two files.
    async fn ask<P: BlockingPool, T: Joined + Send + 'static>(
        &self,
        pool: &P,
        place: Option<(FileUri, RelPath, FileStat)>,
        given: Allowance,
        call: impl Fn(&I, &dyn ReadAt, &mut Allowance) -> Result<T, LibraryError> + Send + 'static,
    ) -> (Allowance, Result<T, LibraryError>) {
        let gone = LibraryError::Unreadable(SourceTreeError::NotFound);
        let Some((root, path, stat)) = place else {
            return (given, Err(gone));
        };
        let file = match self.files.open(&root, &path).await {
            Ok(file) => file,
            Err(error) => return (given, Err(LibraryError::Unreadable(error))),
        };
        let indexer = Arc::clone(self.indexer);
        let has_jars = is_aar(path.as_str());
        let job = pool.run(move || {
            let mut left = given;
            if file.stat() != Ok(stat) {
                return (left, Err(gone));
            }
            let answer = if has_jars {
                of_each(&*indexer, &file, &mut left, &call)
            } else {
                call(&indexer, &file, &mut left)
            };
            if file.stat() == Ok(stat) {
                (left, answer)
            } else {
                (left, Err(gone))
            }
        });
        // One that broke may have taken all.
        job.await.unwrap_or((Allowance::default(), Err(gone)))
    }
}
