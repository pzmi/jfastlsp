//! What the cached JARs say of the library types that a view's types extend (PROJ-11, plan §5.8): a table in memory,
//! and the run that fills it.
//!
//! **What it is for:** a likely definition is withheld where a library type above has the name
//! ([`crate::resolver::NameResolver::may_fit`]). Nothing else is given it, so no answer is `exact` or `complete` by it:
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

use jfl_domain::{FileUri, RelPath};

use crate::blocking::{BlockingPool, Interrupted};
use crate::library_files::{LibraryCaps, LibraryFile, LibraryFiles};
use crate::library_indexer::{
    Allowance, JarCaps, LibraryError, LibraryIndexer, LibraryType, LibraryTypes, cost_of_name,
    cost_of_type,
};
use crate::source_tree::{FileStat, SourceTreeError};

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
    counts: LibraryCounts,
}

impl LibraryNames {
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

/// What is kept of a JAR for the next run.
#[derive(Debug)]
struct Jar {
    stat: FileStat,
    /// Its packages; `None` for one whose directory could not be read.
    packages: Option<Names>,
    /// The types it was asked for.
    asked: Names,
    read: LibraryTypes,
    /// What the names above cost.
    kept: usize,
    /// Bytes read of it in this run.
    bytes: u64,
    /// Types that it added to those asked for in this run.
    added: usize,
    /// It could not be read, or is over a share: it is asked no more, and the next run starts anew with it.
    failed: bool,
}

/// Where a JAR is: the cache, by its place among the roots, and the path below it.
type JarAt = (usize, RelPath);

type Jars = BTreeMap<JarAt, Jar>;

/// Fills the table, and keeps what it read of each JAR until the JAR changes or nothing asks for it.
#[derive(Debug)]
pub struct LibraryReader<F, I> {
    files: F,
    indexer: Arc<I>,
    roots: Vec<FileUri>,
    caps: RunCaps,
    jars: Jars,
}

fn cost_of(names: &Names) -> usize {
    let costs = names.iter().map(|name| cost_of_name(name));
    costs.fold(0, usize::saturating_add)
}

impl Jar {
    fn new(stat: FileStat) -> Self {
        Self {
            stat,
            packages: None,
            asked: Names::new(),
            read: LibraryTypes::default(),
            kept: 0,
            bytes: 0,
            added: 0,
            failed: false,
        }
    }

    /// The types of `names` that this JAR may have and was not asked for.
    fn unasked<'n>(&self, names: &ByPackage<'n>) -> Vec<&'n str> {
        let packages = self.packages.iter().flatten();
        packages
            .filter_map(|package| names.get(&**package))
            .flatten()
            .copied()
            .filter(|name| !self.asked.contains(*name))
            .collect()
    }

    /// Lets go of what is not in `known`, and counts again what is kept.
    fn retain(&mut self, known: &HashSet<&str>) {
        self.asked.retain(|name| known.contains(&**name));
        self.read.types.retain(|name, _| known.contains(&**name));
        let types = self.read.types.iter();
        let types = types.fold(0_usize, |sum, (name, of)| {
            sum.saturating_add(cost_of_type(name, of))
        });
        let names = self.packages.as_ref().map_or(0, cost_of);
        self.kept = [cost_of(&self.asked), types]
            .into_iter()
            .fold(names, usize::saturating_add);
    }
}

/// What a JAR was asked, what it said, and what was left of what it was given.
struct Said<T> {
    at: JarAt,
    asked: Arc<Names>,
    given: Allowance,
    left: Allowance,
    answer: Result<T, LibraryError>,
}

/// A run under way. Its methods that take as long as there are JARs or names are called on the pool alone.
struct Run {
    caps: RunCaps,
    jars: Jars,
    /// What all JARs may still keep and read.
    names: usize,
    bytes: u64,
    wanted: Names,
    /// The types asked for so far, and those of the round under way.
    known: Names,
    next: Names,
    depth: usize,
    /// Types that a JAR may have which could not be read for them.
    unread: Names,
    /// Whether a JAR may be somewhere that was not seen: then no type is known whole.
    blind: bool,
    listed: Vec<Said<Names>>,
    said: Vec<Said<LibraryTypes>>,
    counts: LibraryCounts,
}

impl Run {
    /// Takes over what is kept of the JARs that are as they were; the others are to be opened.
    fn begin(
        mut before: Jars,
        listed: Vec<(usize, Vec<LibraryFile>)>,
        (wanted, caps, counts): (Names, RunCaps, LibraryCounts),
    ) -> (Self, Vec<JarAt>) {
        let mut run = Self {
            caps,
            jars: Jars::new(),
            names: caps.names,
            bytes: caps.bytes,
            next: wanted.clone(),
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
        for (root, files) in listed {
            for LibraryFile { path, stat } in files {
                let at = (root, path);
                let same = before
                    .remove(&at)
                    .filter(|jar| jar.stat == stat && !jar.failed && jar.packages.is_some());
                let mut jar = same.unwrap_or_else(|| {
                    new.push(at.clone());
                    Jar::new(stat)
                });
                jar.bytes = 0;
                jar.added = 0;
                run.names = run.names.saturating_sub(jar.kept);
                run.jars.insert(at, jar);
            }
        }
        (run, new)
    }

    /// What a call on the JAR at `at` may take.
    fn allowance(&self, at: &JarAt) -> Allowance {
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
    fn count<T>(&mut self, said: &Said<T>) {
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

    /// Takes in what the last calls said, and says what each JAR is to be asked now; nothing once the run is over.
    fn step(mut self) -> (Self, Vec<(JarAt, Names)>) {
        for said in std::mem::take(&mut self.listed) {
            if let Some(jar) = self.jars.get_mut(&said.at) {
                jar.failed = said.answer.is_err();
                jar.packages = said.answer.ok();
            }
        }
        for said in std::mem::take(&mut self.said) {
            let Some(jar) = self.jars.get_mut(&said.at) else {
                continue;
            };
            match said.answer {
                Ok(mut read) => {
                    jar.read.types.append(&mut read.types);
                    jar.read.unread.append(&mut read.unread);
                }
                Err(_) => {
                    jar.failed = true;
                    self.unread.extend(said.asked.iter().cloned());
                }
            }
            jar.asked.extend(said.asked.iter().cloned());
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
            let types = &jar.read.types;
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
                jar.failed = true;
            } else {
                above.extend(new.into_iter().cloned());
            }
        }
        self.known.append(&mut self.next);
        self.next = above;
    }

    /// What each JAR is asked in this round. The question is kept as well, and so is counted.
    fn plan(&mut self) -> Vec<(JarAt, Names)> {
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
                jar.failed = true;
                self.unread.extend(names.into_iter().map(Box::from));
                continue;
            }
            jar.kept = jar.kept.saturating_add(cost);
            self.names = self.names.saturating_sub(cost);
            plan.push((at.clone(), names.into_iter().map(Box::from).collect()));
        }
        plan
    }

    /// The table, and what is kept for the next run.
    fn end(mut self) -> (Jars, LibraryNames) {
        let mut read: HashMap<&str, Vec<&LibraryType>> = HashMap::new();
        let mut unread: HashSet<&str> = self.unread.iter().map(|name| &**name).collect();
        for jar in self.jars.values() {
            self.blind |= jar.packages.is_none();
            let failed = usize::from(jar.failed);
            self.counts.unread_jars = self.counts.unread_jars.saturating_add(failed);
            for (name, of) in &jar.read.types {
                if self.known.contains(name) {
                    read.entry(name).or_default().push(of);
                }
            }
            let left_out = jar.read.unread.iter().map(|name| &**name);
            unread.extend(left_out.filter(|name| self.known.contains(*name)));
        }
        let mut table = Table {
            read,
            unread,
            ids: BTreeMap::new(),
            steps: self.caps.steps,
        };
        let mut types = BTreeMap::new();
        for name in &self.wanted {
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
            counts: self.counts,
        };
        let known: HashSet<&str> = self.known.iter().map(|name| &**name).collect();
        for jar in self.jars.values_mut() {
            jar.retain(&known);
        }
        (self.jars, names)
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
        }
    }

    /// The same with other caps.
    #[must_use]
    pub fn with_caps(mut self, caps: RunCaps) -> Self {
        self.caps = caps;
        self
    }

    /// What the caches say of the types `wanted` and of all above them, its blocking jobs on `pool`: one JAR a job, so a
    /// disk that hangs keeps one thread. Between the jobs it only counts what the last one took.
    ///
    /// [`Interrupted`] when a job broke that is not of one JAR: what was kept is then gone, and the next run reads anew.
    ///
    /// Pinned by: `tests/library_names.rs`.
    pub async fn read<P: BlockingPool>(
        &mut self,
        pool: &P,
        wanted: Names,
    ) -> Result<LibraryNames, Interrupted> {
        let mut counts = LibraryCounts::default();
        let mut listed = Vec::new();
        for (at, root) in self.roots.iter().enumerate() {
            match self.files.list(root, LibraryCaps::default()).await {
                Ok(listing) => {
                    counts.passed_over = counts.passed_over.saturating_add(listing.passed_over);
                    counts.cut |= listing.cut;
                    listed.push((at, listing.files));
                }
                Err(SourceTreeError::RootNotFound) => {}
                Err(_) => counts.passed_over = counts.passed_over.saturating_add(1),
            }
        }
        let (before, caps) = (std::mem::take(&mut self.jars), self.caps);
        let begin = pool.run(move || Run::begin(before, listed, (wanted, caps, counts)));
        let (mut run, new) = begin.await?;
        for at in new {
            let given = run.allowance(&at);
            let packages = |indexer: &I, file: &F::File, left: &mut Allowance| {
                indexer.packages(file, JarCaps::default(), left)
            };
            let said = self.ask(pool, (at, Arc::default(), given), packages).await;
            run.count(&said);
            run.listed.push(said);
        }
        loop {
            let plan;
            (run, plan) = pool.run(move || run.step()).await?;
            if plan.is_empty() {
                break;
            }
            for (at, asked) in plan {
                let given = run.allowance(&at);
                let asked = Arc::new(asked);
                let wanted = Arc::clone(&asked);
                let types = move |indexer: &I, file: &F::File, left: &mut Allowance| {
                    indexer.types(file, &wanted, JarCaps::default(), left)
                };
                let said = self.ask(pool, (at, asked, given), types).await;
                run.count(&said);
                run.said.push(said);
            }
        }
        let (jars, names) = pool.run(move || run.end()).await?;
        self.jars = jars;
        Ok(names)
    }

    /// Opens the JAR at `at` and has `call` read it.
    async fn ask<P: BlockingPool, T: Send + 'static>(
        &self,
        pool: &P,
        (at, asked, given): (JarAt, Arc<Names>, Allowance),
        call: impl FnOnce(&I, &F::File, &mut Allowance) -> Result<T, LibraryError> + Send + 'static,
    ) -> Said<T> {
        let gone = LibraryError::Unreadable(SourceTreeError::NotFound);
        let file = match self.roots.get(at.0) {
            Some(root) => self.files.open(root, &at.1).await,
            None => Err(SourceTreeError::NotFound),
        };
        let (left, answer) = match file {
            Ok(file) => {
                let indexer = Arc::clone(&self.indexer);
                let job = pool.run(move || {
                    let mut left = given;
                    let answer = call(&indexer, &file, &mut left);
                    (left, answer)
                });
                // One that broke may have taken all.
                let broke = (Allowance::default(), Err(gone));
                job.await.unwrap_or(broke)
            }
            Err(error) => (given, Err(LibraryError::Unreadable(error))),
        };
        Said {
            at,
            asked,
            given,
            left,
            answer,
        }
    }
}
