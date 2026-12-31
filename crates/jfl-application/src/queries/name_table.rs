//! What a view's files declare, by name, in flat arrays (IDX-37): a [`Base`] that the worktrees of one repository
//! share, and beside it a layer of the view's own files, those that the base has otherwise or not at all.
//!
//! ```text
//! Base (shared, never changed)       Table (one view, one generation)
//!   files: path and key, in order      moved:  base file → the view's file, or HIDDEN
//!   layer: names → declarations        source: the view's file → base file, or its own
//!                                      own:    a layer of the files not taken from the base
//! ```
//!
//! **What must hold: nothing is answered from the base of a file that the view lacks or has otherwise, and nothing
//! that a view declares is missing.** Either would make a wrong answer that says it is complete. So one comparison decides it
//! ([`Table::over`]): a base's file is the view's where path and key are the same, and a key names one content (plan
//! §5.4). Every other file of the base is `HIDDEN`, every other file of the view is in its own layer, and each read goes
//! through [`Table::seen`], which drops the hidden and adds the own. Both layers are made by the same code and never changed:
//! a table is made anew for each generation, so there is no update in place that could go wrong.
//!
//! **No model of its own** (ADR 0007): a table is a function of one published generation, and which base it was made over
//! changes nothing that it says (the property test below). Views, generations and pins stay as they are; a request holds the
//! table it reads, and that holds its base.
//!
//! **A base lives as long as a table over it**: [`Bases`] finds it by a weak reference.
//!
//! **What it costs:** a table over a base takes one walk over both listings and a layer of the files that differ. Past
//! [`most_own`] of them the view gets a base of its own: an edit makes the view's own layer again, so its size is what an
//! edit pays.
//!
//! **Reuse considered:** `hashbrown`'s table, the one inside std's map, finds a name: std's map would hold each name a
//! second time. The store's postings (IDX-08) are a sorted arena; sorting the names took two fifths more instructions
//! for a table's first use than hashing them (`doc/bench/README.md`, "Worktrees and name tables"). `fst` was weighed there. A map that shares its nodes ([`crate::shared_index`]) would share
//! between generations, not between worktrees, whose files have other numbers.

use std::borrow::Cow;
use std::hash::{BuildHasher, RandomState};
use std::sync::{Arc, Mutex, PoisonError, Weak};

use hashbrown::HashTable;
use hashbrown::hash_table::Entry;
use jfl_domain::{DeclId, FileSummary, RelPath, StrId, SyntaxKey, last_segment};

use super::snapshot::{FileEntry, Hit, Subtype, has_loose_member, names_outside, parent_pairs};
use crate::resolver::{Added, AddedMembers, ClassChange, FileFacts, Generator, Unwritten};

/// In [`Table::moved`]: the view does not have this file of the base.
const HIDDEN: u32 = u32::MAX;
/// In [`Table::source`]: the file is in the view's own layer, at the rest of the bits.
const OWN: u32 = 1 << 31;

/// How many files of its own a view of `files` may have over a base, and how many of the base's it may lack.
fn most_own(files: usize) -> usize {
    (files / 16).max(64)
}

fn at(index: u32) -> usize {
    usize::try_from(index).unwrap_or(usize::MAX)
}

/// More than 32 bits can count. A listing with 2^31 files, or 4 GiB of names, is not answered from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct TooLarge;

fn count(len: usize) -> Result<u32, TooLarge> {
    u32::try_from(len).map_err(|_| TooLarge)
}

/// Distinct names in one text, in the order met, each found by its hash. The hasher is std's keyed one, since names come from
/// untrusted sources.
#[derive(Debug, Default)]
struct Names {
    text: Box<str>,
    /// Where each starts, and the end of the last.
    starts: Box<[u32]>,
    /// Each name's place.
    places: HashTable<u32>,
    hasher: RandomState,
}

/// Entry `i` of `bounds` to the next.
fn span(bounds: &[u32], i: usize) -> Option<core::ops::Range<usize>> {
    Some(at(*bounds.get(i)?)..at(*bounds.get(i.checked_add(1)?)?))
}

impl Names {
    fn len(&self) -> usize {
        self.starts.len().saturating_sub(1)
    }

    fn at(&self, i: usize) -> &str {
        span(&self.starts, i)
            .and_then(|range| self.text.get(range))
            .unwrap_or("")
    }

    /// Each name, in the order of their places.
    fn iter(&self) -> impl Iterator<Item = &str> {
        let ends = self.starts.iter().skip(1);
        let ranges = self.starts.iter().zip(ends);
        ranges.map(|(&start, &end)| self.text.get(at(start)..at(end)).unwrap_or(""))
    }

    /// What [`Names::find`] looks for: the same in every `Names` with this one's hasher.
    fn hash<'n>(&self, name: &'n str) -> Hashed<'n> {
        Hashed {
            hash: self.hasher.hash_one(name),
            name,
        }
    }

    /// The place of a name that a `Names` with the same hasher has hashed.
    fn find(&self, wanted: Hashed<'_>) -> Option<usize> {
        let text = self.text.as_bytes();
        let is = |&place: &u32| {
            let here = span(&self.starts, at(place)).and_then(|range| text.get(range));
            here == Some(wanted.name.as_bytes())
        };
        self.places.find(wanted.hash, is).map(|&place| at(place))
    }
}

/// A name with its hash.
#[derive(Clone, Copy)]
struct Hashed<'n> {
    hash: u64,
    name: &'n str,
}

/// A list for each of some names or files, end to end.
#[derive(Debug)]
struct Lists<T> {
    /// Where each starts, and the end of the last.
    offsets: Box<[u32]>,
    items: Box<[T]>,
}

impl<T> Default for Lists<T> {
    fn default() -> Self {
        Self {
            offsets: Box::default(),
            items: Box::default(),
        }
    }
}

impl<T> Lists<T> {
    fn at(&self, i: usize) -> &[T] {
        span(&self.offsets, i)
            .and_then(|range| self.items.get(range))
            .unwrap_or(&[])
    }
}

/// Names met while files are read, each at its place in the order met.
struct Met<'a> {
    names: Vec<Hashed<'a>>,
    places: HashTable<u32>,
    hasher: RandomState,
}

impl<'a> Met<'a> {
    fn new(hasher: &RandomState) -> Self {
        Self {
            names: Vec::new(),
            places: HashTable::new(),
            hasher: hasher.clone(),
        }
    }

    fn place(&mut self, name: &'a str) -> Result<u32, TooLarge> {
        let next = count(self.names.len())?;
        let names = &self.names;
        let of = |place: &u32| names.get(at(*place));
        let hash = self.hasher.hash_one(name);
        let is = |place: &u32| of(place).is_some_and(|met| met.name == name);
        let hash_of = |place: &u32| of(place).map_or(0, |met| met.hash);
        match self.places.entry(hash, is, hash_of) {
            Entry::Occupied(met) => Ok(*met.get()),
            Entry::Vacant(free) => {
                free.insert(next);
                self.names.push(Hashed { hash, name });
                Ok(next)
            }
        }
    }

    /// The names, each at its place.
    fn finish(mut self) -> Result<Names, TooLarge> {
        let size = self.names.iter().map(|met| met.name.len()).sum();
        count(size)?;
        let mut text = String::with_capacity(size);
        let mut starts = Vec::with_capacity(self.names.len().saturating_add(1));
        for met in &self.names {
            starts.push(count(text.len())?);
            text.push_str(met.name);
        }
        starts.push(count(text.len())?);
        let names = &self.names;
        self.places
            .shrink_to_fit(|&place| names.get(at(place)).map_or(0, |met| met.hash));
        Ok(Names {
            text: text.into(),
            starts: starts.into(),
            places: self.places,
            hasher: self.hasher,
        })
    }
}

/// `rows` by their place, one of `places`, each list in the order of the rows.
fn lists<T: Copy>(rows: &[(u32, T)], places: usize) -> Result<Lists<T>, TooLarge> {
    count(rows.len())?;
    // Each place's count, summed to where it ends; the rows, taken from the last, then bring each to where it starts.
    let mut offsets = vec![0_u32; places.saturating_add(1)];
    for (place, _) in rows {
        if let Some(n) = offsets.get_mut(at(*place)) {
            *n = n.saturating_add(1);
        }
    }
    let mut sum = 0_u32;
    for n in &mut offsets {
        sum = sum.saturating_add(*n);
        *n = sum;
    }
    let mut items: Vec<T> = rows.iter().map(|&(_, item)| item).collect();
    for &(place, item) in rows.iter().rev() {
        if let Some(end) = offsets.get_mut(at(place)) {
            *end = end.saturating_sub(1);
            if let Some(slot) = items.get_mut(at(*end)) {
                *slot = item;
            }
        }
    }
    Ok(Lists {
        offsets: offsets.into(),
        items: items.into(),
    })
}

/// Something of a file, told by the file's number.
pub(super) trait InFile: Copy + Ord {
    fn file(self) -> u32;
    fn with_file(self, file: u32) -> Self;
}

impl InFile for Hit {
    fn file(self) -> u32 {
        self.file
    }

    fn with_file(self, file: u32) -> Self {
        Self { file, ..self }
    }
}

impl InFile for Subtype {
    fn file(self) -> u32 {
        match self {
            Self::Declared(Hit { file, .. }) | Self::Local { file, .. } => file,
        }
    }

    fn with_file(self, file: u32) -> Self {
        match self {
            Self::Declared(hit) => Self::Declared(hit.with_file(file)),
            Self::Local { at, .. } => Self::Local { file, at },
        }
    }
}

impl InFile for u32 {
    fn file(self) -> u32 {
        self
    }

    fn with_file(self, file: u32) -> Self {
        file
    }
}

impl InFile for (u32, &'static [&'static str]) {
    fn file(self) -> u32 {
        self.0
    }

    fn with_file(self, file: u32) -> Self {
        (file, self.1)
    }
}

impl InFile for (u32, ClassChange) {
    fn file(self) -> u32 {
        self.0
    }

    fn with_file(self, file: u32) -> Self {
        (file, self.1)
    }
}

/// What few files say, each with its file: what the language decides ([`FileFacts`]) and the summary's own marks.
#[derive(Debug, Default)]
pub(super) struct Said {
    /// [`FileFacts::writes`].
    pub writes: Vec<(u32, &'static [&'static str])>,
    /// [`FileFacts::composed`].
    pub composed: Vec<Hit>,
    /// [`FileFacts::passes_on`].
    pub passes_on: Vec<Hit>,
    /// [`FileFacts::makes_proxies`].
    pub makes_proxies: Vec<u32>,
    /// [`FileFacts::changes`].
    pub changes: Vec<(u32, ClassChange)>,
    /// The files with a member that is in no type.
    pub compact: Vec<u32>,
    /// The files with a syntax error.
    pub broken: Vec<u32>,
    /// The files whose generator is not known: no resolver reads them.
    pub unread: Vec<u32>,
}

/// What some files declare and say.
#[derive(Debug, Default)]
struct Layer {
    names: Names,
    /// By name: every declaration.
    hits: Lists<Hit>,
    /// By name: the types among them.
    types: Lists<Hit>,
    /// The last segment of each name that a supertype clause writes, whether or not a type has it.
    above: Names,
    /// By that: the types that write it, once for each time.
    below: Lists<Subtype>,
    /// By file: `(parent, child)` for every declaration with a parent, by parent.
    children: Lists<(DeclId, DeclId)>,
    /// By file: the names that one with a syntax error uses outside its members ([`names_outside`]). A view that has the
    /// file by the same key has the same names at these places.
    outside: Lists<StrId>,
    adds: Box<[Added]>,
    members: Box<[AddedMembers]>,
    generators: Box<[(Generator, Unwritten)]>,
    said: Said,
}

impl Layer {
    /// The layer of `files`, each with the number its declarations are to carry, ascending. Its names are found by `hasher`.
    fn of<'a>(
        files: impl Iterator<Item = (u32, &'a FileSummary)>,
        facts: &dyn Fn(&FileSummary) -> FileFacts,
        hasher: &RandomState,
    ) -> Result<Self, TooLarge> {
        let (mut names, mut above) = (Met::new(hasher), Met::new(hasher));
        let (mut hits, mut types) = (Vec::new(), Vec::new());
        // Those the summaries leave out after all declared types: the order of `Subtype`.
        let (mut below, mut below_locals) = (Vec::new(), Vec::new());
        let mut children = Vec::new();
        let mut child_offsets = vec![0_u32];
        let (mut outside, mut outside_offsets) = (Vec::new(), vec![0_u32]);
        let (mut adds, mut members, mut generators) = (Vec::new(), Vec::new(), Vec::new());
        let mut said = Said::default();
        for (file, summary) in files {
            for (decl, d) in summary.declarations() {
                let hit = Hit { file, decl };
                let place = names.place(summary.str(d.name))?;
                hits.push((place, hit));
                if d.kind.is_type() {
                    types.push((place, hit));
                    for written in summary.list(d.supertypes) {
                        let place = above.place(last_segment(written))?;
                        below.push((place, Subtype::Declared(hit)));
                    }
                }
            }
            for (at, local) in (0_u32..).zip(summary.local_types()) {
                for written in summary.list(local.supertypes) {
                    let place = above.place(last_segment(written))?;
                    below_locals.push((place, Subtype::Local { file, at }));
                }
            }
            children.extend(parent_pairs(summary));
            child_offsets.push(count(children.len())?);
            outside.extend(names_outside(summary));
            outside_offsets.push(count(outside.len())?);
            let facts = facts(summary);
            let hit = |&decl: &DeclId| Hit { file, decl };
            said.composed.extend(facts.composed.iter().map(hit));
            said.passes_on.extend(facts.passes_on.iter().map(hit));
            said.writes
                .extend(facts.writes.iter().map(|&names| (file, names)));
            said.makes_proxies
                .extend(facts.makes_proxies.then_some(file));
            if facts.changes != ClassChange::None {
                said.changes.push((file, facts.changes));
            }
            said.compact
                .extend(has_loose_member(summary).then_some(file));
            said.broken.extend(summary.syntax_errors().then_some(file));
            said.unread
                .extend((facts.generator == Generator::Unknown).then_some(file));
            adds.push(facts.adds);
            members.push(facts.members);
            generators.push((facts.generator, facts.unwritten));
        }
        below.append(&mut below_locals);
        let (names, above) = (names.finish()?, above.finish()?);
        Ok(Self {
            hits: lists(&hits, names.len())?,
            types: lists(&types, names.len())?,
            below: lists(&below, above.len())?,
            names,
            above,
            children: Lists {
                offsets: Box::from(child_offsets.as_slice()),
                items: Box::from(children.as_slice()),
            },
            outside: Lists {
                offsets: Box::from(outside_offsets.as_slice()),
                items: Box::from(outside.as_slice()),
            },
            adds: Box::from(adds.as_slice()),
            // Copied for its size, as `FileSummary`'s parts are: `into_boxed_slice` may keep the grown block.
            members: Box::from(members.as_slice()),
            generators: Box::from(generators.as_slice()),
            said,
        })
    }
}

/// What the files of a view declared when it was made, for every view whose files are mostly the same: never changed.
#[derive(Debug, Default)]
pub(super) struct Base {
    /// In path order.
    files: Box<[(RelPath, SyntaxKey)]>,
    layer: Layer,
}

/// The bases that a table is over, newest last.
#[derive(Debug, Default)]
pub(super) struct Bases(Mutex<Vec<Weak<Base>>>);

/// How many bases a view is compared with before it gets one of its own.
const TRIED: usize = 4;

impl Bases {
    /// A table of `files`: over `held`, the base it was over before, or over another view's, or over a new one. The second value
    /// says whether the base was there.
    ///
    /// Pinned by: `name_table::tests::should_share_a_base_when_two_views_have_nearly_the_same_files` and
    /// `name_table::tests::should_drop_a_base_when_no_table_is_over_it`.
    pub(super) fn table(
        &self,
        held: Option<&Arc<Base>>,
        files: &[FileEntry],
        facts: &dyn Fn(&FileSummary) -> FileFacts,
    ) -> Result<(Table, bool), TooLarge> {
        if let Some(table) = held.map_or(Ok(None), |base| Table::over(base, files, facts))? {
            return Ok((table, true));
        }
        // Not under the lock: another view's request goes on while this one compares.
        let mut others: Vec<Arc<Base>> = {
            let mut bases = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            bases.retain(|base| base.strong_count() > 0);
            bases.iter().rev().filter_map(Weak::upgrade).collect()
        };
        others.retain(|base| held.is_none_or(|held| !Arc::ptr_eq(held, base)));
        for base in others.iter().take(TRIED) {
            if let Some(table) = Table::over(base, files, facts)? {
                return Ok((table, true));
            }
        }
        let table = Table::alone(files, facts)?;
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(Arc::downgrade(&table.base));
        Ok((table, false))
    }
}

/// What the files of one generation declare; see the module. A file's number is its place in the generation's listing.
#[derive(Debug, Default)]
pub(super) struct Table {
    base: Arc<Base>,
    /// Each file of the base: its number in the view, or [`HIDDEN`]. `None` where each has its own number.
    moved: Option<Box<[u32]>>,
    /// Each file of the view: its number in the base, or [`OWN`] and its place in `own`. `None` where each has its own
    /// number.
    source: Option<Box<[u32]>>,
    /// The view's own files, with their numbers in the view, and their names under the base's hasher.
    own: Layer,
    /// The names that the base and `own` both have: their places in the two, by the base's.
    both: Box<[(u32, u32)]>,
}

impl Table {
    /// A table over a base of its own.
    pub(super) fn alone(
        files: &[FileEntry],
        facts: &dyn Fn(&FileSummary) -> FileFacts,
    ) -> Result<Self, TooLarge> {
        if files.len() >= at(OWN) {
            return Err(TooLarge);
        }
        let layer = Layer::of(
            (0_u32..).zip(files.iter().map(|f| &*f.summary)),
            facts,
            &RandomState::new(),
        )?;
        let files = files.iter().map(|f| (f.path.clone(), f.key)).collect();
        Ok(Self {
            base: Arc::new(Base { files, layer }),
            moved: None,
            source: None,
            own: Layer::default(),
            both: Box::default(),
        })
    }

    /// The table of `files`, in path order, over `base`; `None` when too many differ ([`most_own`]).
    ///
    /// Pinned by: `name_table::tests::should_answer_as_a_table_alone_when_it_is_over_any_base`.
    pub(super) fn over(
        base: &Arc<Base>,
        files: &[FileEntry],
        facts: &dyn Fn(&FileSummary) -> FileFacts,
    ) -> Result<Option<Self>, TooLarge> {
        if files.len() >= at(OWN) {
            return Err(TooLarge);
        }
        let most = most_own(files.len());
        let mut moved = Vec::with_capacity(base.files.len());
        let mut source = Vec::with_capacity(files.len());
        let mut own: Vec<(u32, &FileSummary)> = Vec::new();
        let mut hidden = 0_usize;
        let mut old = (0_u32..).zip(&base.files).peekable();
        for (number, file) in (0_u32..).zip(files) {
            while old.next_if(|(_, (path, _))| *path < file.path).is_some() {
                moved.push(HIDDEN);
                hidden = hidden.saturating_add(1);
            }
            match old.next_if(|(_, (path, _))| *path == file.path) {
                Some((ordinal, (_, key))) if *key == file.key => {
                    moved.push(number);
                    source.push(ordinal);
                    continue;
                }
                Some(_) => {
                    moved.push(HIDDEN);
                    hidden = hidden.saturating_add(1);
                }
                None => {}
            }
            source.push(OWN | count(own.len())?);
            own.push((number, &*file.summary));
            if own.len() > most || hidden > most {
                return Ok(None);
            }
        }
        hidden = hidden.saturating_add(old.count());
        if hidden > most {
            return Ok(None);
        }
        moved.resize(base.files.len(), HIDDEN);
        let same = own.is_empty() && hidden == 0;
        let names = &base.layer.names;
        let own = Layer::of(own.into_iter(), facts, &names.hasher)?;
        let mut both: Vec<(u32, u32)> = (0_u32..)
            .take(own.names.len())
            .filter_map(|place| {
                let shared = names.find(names.hash(own.names.at(at(place))))?;
                Some((u32::try_from(shared).ok()?, place))
            })
            .collect();
        both.sort_unstable();
        Ok(Some(Self {
            base: Arc::clone(base),
            moved: (!same).then(|| moved.into()),
            source: (!same).then(|| source.into()),
            own,
            both: both.into(),
        }))
    }

    /// The base it is over: what the view's next table is first tried over.
    pub(super) const fn base(&self) -> &Arc<Base> {
        &self.base
    }

    /// The number in the view of file `file` of the base, if the view has it as the base does.
    fn moved(&self, file: u32) -> Option<u32> {
        match &self.moved {
            None => Some(file),
            Some(moved) => moved.get(at(file)).copied().filter(|&new| new != HIDDEN),
        }
    }

    /// `base`'s items that the view has, with its numbers, and `own`, in order. The two are in order, and a file kept from the
    /// base stays before the next one kept, so what is mapped is in order too.
    fn seen<'a, T: InFile>(&self, base: &'a [T], own: &'a [T]) -> Cow<'a, [T]> {
        if base.is_empty() {
            return Cow::Borrowed(own);
        }
        let as_they_are = || {
            base.iter()
                .all(|&item| self.moved(item.file()) == Some(item.file()))
        };
        if own.is_empty() && (self.moved.is_none() || as_they_are()) {
            return Cow::Borrowed(base);
        }
        let mut out = Vec::with_capacity(base.len().saturating_add(own.len()));
        let mut own = own.iter().copied().peekable();
        for &item in base {
            let Some(file) = self.moved(item.file()) else {
                continue;
            };
            let item = item.with_file(file);
            while let Some(before) = own.next_if(|&before| before < item) {
                out.push(before);
            }
            out.push(item);
        }
        out.extend(own);
        Cow::Owned(out)
    }

    /// Whether [`Table::seen`] has any.
    fn sees<T: InFile>(&self, base: &[T], own: &[T]) -> bool {
        !own.is_empty() || base.iter().any(|item| self.moved(item.file()).is_some())
    }

    /// The number of the name at `places`, as long as this table lives.
    fn slot_of(&self, places: (Option<usize>, Option<usize>)) -> Option<u32> {
        let own = |own| self.base.layer.names.len().saturating_add(own);
        u32::try_from(places.0.or(places.1.map(own))?).ok()
    }

    /// The places of the name at `slot` in the base's layer and in the view's own.
    fn places(&self, slot: u32) -> (Option<usize>, Option<usize>) {
        if let Some(own) = at(slot).checked_sub(self.base.layer.names.len()) {
            return (None, Some(own));
        }
        let shared = self.both.binary_search_by_key(&slot, |&(base, _)| base);
        let own = shared.ok().and_then(|i| self.both.get(i));
        (Some(at(slot)), own.map(|&(_, own)| at(own)))
    }

    fn at_places<T>(
        &self,
        (base, own): (Option<usize>, Option<usize>),
        of: impl Fn(&Layer) -> &Lists<T>,
    ) -> (&[T], &[T]) {
        let base = base.map_or(&[][..], |i| of(&self.base.layer).at(i));
        (base, own.map_or(&[][..], |i| of(&self.own).at(i)))
    }

    fn named(&self, name: &str) -> (Option<usize>, Option<usize>) {
        let (base, own) = (&self.base.layer.names, &self.own.names);
        let name = base.hash(name);
        (base.find(name), own.find(name))
    }

    /// Every declaration named `name`, in order.
    pub(super) fn hits(&self, name: &str) -> Cow<'_, [Hit]> {
        let (base, own) = self.at_places(self.named(name), |layer| &layer.hits);
        self.seen(base, own)
    }

    /// The declarations named `name` of the one file `file`, in order: read from the layer that holds the file, so its cost
    /// does not grow with how many others have one.
    ///
    /// Pinned by: `name_table::tests::should_answer_as_a_table_alone_when_it_is_over_any_base`.
    pub(super) fn hits_in(&self, file: u32, name: &str) -> impl ExactSizeIterator<Item = Hit> + '_ {
        let base = &self.base.layer;
        // The number that the layer's hits have for the file.
        let (layer, number) = match self.holds(file) {
            Some((layer, i)) if core::ptr::eq(layer, base) => (base, u32::try_from(i).ok()),
            _ => (&self.own, Some(file)),
        };
        let named = layer.names.find(base.names.hash(name));
        let named = named.map_or(&[][..], |i| layer.hits.at(i));
        let from = named.partition_point(|hit| Some(hit.file) < number);
        let to = named.partition_point(|hit| Some(hit.file) <= number);
        let here = named.get(from..to).unwrap_or(&[]);
        here.iter().map(move |hit| hit.with_file(file))
    }

    /// The types named `name`, in order.
    pub(super) fn types(&self, name: &str) -> Cow<'_, [Hit]> {
        let (base, own) = self.at_places(self.named(name), |layer| &layer.types);
        self.seen(base, own)
    }

    /// The types whose name is at `slot`, in order.
    pub(super) fn types_at(&self, slot: u32) -> Cow<'_, [Hit]> {
        let (base, own) = self.at_places(self.places(slot), |layer| &layer.types);
        self.seen(base, own)
    }

    /// Whether a type is named `name`: the slot, if one is.
    pub(super) fn type_slot(&self, name: &str) -> Option<u32> {
        let places = self.named(name);
        let (base, own) = self.at_places(places, |layer| &layer.types);
        self.sees(base, own).then(|| self.slot_of(places)).flatten()
    }

    /// Every type whose supertype clause writes a name with the last segment `name`, once for each time.
    pub(super) fn below(&self, name: &str) -> Cow<'_, [Subtype]> {
        let (base, own) = (&self.base.layer.above, &self.own.above);
        let name = base.hash(name);
        let places = (base.find(name), own.find(name));
        let (base, own) = self.at_places(places, |layer| &layer.below);
        self.seen(base, own)
    }

    /// Every name of the view, once, with its slot: the base's names, then those that only the view's own files have. **A name of
    /// the base may have no declaration left in the view** ([`Table::declares_at`]): a scan looks at every name and wants
    /// few, so that is asked of those alone.
    ///
    /// Pinned by: `name_table::tests::should_answer_as_a_table_alone_when_it_is_over_any_base`.
    pub(super) fn names(&self) -> impl Iterator<Item = (&str, u32)> {
        let (base, own) = (&self.base.layer.names, &self.own.names);
        let mut shared: Vec<usize> = self.both.iter().map(|&(_, own)| at(own)).collect();
        shared.sort_unstable();
        let mut shared = shared.into_iter().peekable();
        let of_own = (0..own.len())
            .filter(move |&j| shared.next_if_eq(&j).is_none())
            .filter_map(|j| Some((own.at(j), self.slot_of((None, Some(j)))?)));
        base.iter().zip(0_u32..).chain(of_own)
    }

    /// The declarations whose name is at `slot`, in order.
    pub(super) fn hits_at(&self, slot: u32) -> Cow<'_, [Hit]> {
        let (base, own) = self.at_places(self.places(slot), |layer| &layer.hits);
        self.seen(base, own)
    }

    /// Whether the view declares the name at `slot`.
    pub(super) fn declares_at(&self, slot: u32) -> bool {
        let (base, own) = self.at_places(self.places(slot), |layer| &layer.hits);
        self.sees(base, own)
    }

    /// The layer that holds file `file`, and its place there; `None` for a file that is not one of the view.
    fn holds(&self, file: u32) -> Option<(&Layer, usize)> {
        let Some(source) = &self.source else {
            return Some((&self.base.layer, at(file)));
        };
        let from = *source.get(at(file))?;
        Some(match from.checked_sub(OWN) {
            Some(own) => (&self.own, at(own)),
            None => (&self.base.layer, at(from)),
        })
    }

    /// `(parent, child)` for every declaration of `file` with a parent, by parent.
    pub(super) fn children(&self, file: u32) -> &[(DeclId, DeclId)] {
        self.holds(file)
            .map_or(&[], |(layer, i)| layer.children.at(i))
    }

    /// The names that `file` uses outside its members, if it has a syntax error ([`names_outside`]), by their text.
    ///
    /// Pinned by: `queries::snapshot::tests::should_know_the_names_outside_the_members_when_a_file_is_broken`.
    pub(super) fn outside(&self, file: u32) -> &[StrId] {
        self.holds(file)
            .map_or(&[], |(layer, i)| layer.outside.at(i))
    }

    /// [`FileFacts::adds`] of `file`; `None` for no file of the view.
    pub(super) fn adds(&self, file: u32) -> Option<Added> {
        let (layer, i) = self.holds(file)?;
        layer.adds.get(i).copied()
    }

    /// [`FileFacts::members`] of `file`; `None` for no file of the view.
    pub(super) fn members(&self, file: u32) -> Option<&AddedMembers> {
        let (layer, i) = self.holds(file)?;
        layer.members.get(i)
    }

    /// [`FileFacts::generator`] and [`FileFacts::unwritten`] of `file`; `None` for no file of the view.
    pub(super) fn generator(&self, file: u32) -> Option<(Generator, Unwritten)> {
        let (layer, i) = self.holds(file)?;
        layer.generators.get(i).copied()
    }

    /// What few files say, each list in order.
    pub(super) fn said(&self) -> Said {
        let (base, own) = (&self.base.layer.said, &self.own.said);
        Said {
            writes: self.seen(&base.writes, &own.writes).into_owned(),
            composed: self.seen(&base.composed, &own.composed).into_owned(),
            passes_on: self.seen(&base.passes_on, &own.passes_on).into_owned(),
            makes_proxies: self
                .seen(&base.makes_proxies, &own.makes_proxies)
                .into_owned(),
            changes: self.seen(&base.changes, &own.changes).into_owned(),
            compact: self.seen(&base.compact, &own.compact).into_owned(),
            broken: self.seen(&base.broken, &own.broken).into_owned(),
            unread: self.seen(&base.unread, &own.unread).into_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resolver::AddedTo;
    use jfl_domain::{
        Arity, ByteOffset, ByteRange, DeclKind, DeclarationInput, Digest, Language, Modifiers,
        RefShape, SummaryBuilder,
    };
    use proptest::prelude::*;

    /// A path in one content; which is which decides everything the file says.
    type Slot = Option<u8>;

    const NAMES: [&str; 6] = ["", "A", "Ab", "B", "get", "é"];

    fn name(k: usize) -> &'static str {
        NAMES.iter().cycle().nth(k).unwrap()
    }

    /// The file at `slot` with content `variant`: names, clauses, members and marks that overlap those of other slots.
    fn file(slot: usize, variant: u8) -> FileEntry {
        let v = usize::from(variant);
        let both = slot.saturating_add(v);
        let range = |start| {
            ByteRange::new(
                ByteOffset::new(start),
                ByteOffset::new(start.saturating_add(1)),
            )
            .unwrap()
        };
        let mut builder = SummaryBuilder::new(Language::Java);
        let above = [name(both), "java.util.Map.Entry", name(v)];
        let mut declare = |kind, parent, name, supertypes| {
            builder
                .declaration(&DeclarationInput {
                    kind,
                    modifiers: Modifiers::PUBLIC,
                    parent,
                    name,
                    name_range: range(0),
                    range: range(0),
                    signature: "",
                    params: &[],
                    supertypes,
                    permits: &[],
                    annotations: &[],
                    javadoc: None,
                })
                .unwrap()
        };
        if v.is_multiple_of(5) {
            // A file that declares nothing else.
            declare(DeclKind::Method, None, name(v), &[]);
        } else {
            let top = declare(DeclKind::Class, None, name(both), &above[..v % 4]);
            declare(DeclKind::Method, Some(top), name(slot), &[]);
            let inner = declare(DeclKind::Interface, Some(top), name(v), &above[..1]);
            declare(DeclKind::Field, Some(inner), name(both), &[]);
        }
        if v % 3 == 1 {
            builder.local_type(ByteOffset::new(3), "L", &above).unwrap();
        }
        // Behind every member, and told of a file with a syntax error alone.
        for name in [name(slot), name(v)] {
            builder
                .reference(name, range(9), RefShape::Name, Arity(0))
                .unwrap();
        }
        let mut digest = [variant; 32];
        digest[0] = u8::try_from(slot).unwrap();
        FileEntry {
            path: RelPath::new(&format!("src/F{slot:02}.java")).unwrap(),
            key: SyntaxKey::from_digest(Digest::from_bytes(digest)),
            summary: Arc::new(builder.finish().with_syntax_errors(v == 7)),
        }
    }

    fn files(slots: &[Slot]) -> Vec<FileEntry> {
        let present = slots.iter().enumerate();
        present
            .filter_map(|(slot, variant)| Some(file(slot, (*variant)?)))
            .collect()
    }

    /// Facts that differ from file to file: by how many declarations it has and the first one's name.
    fn facts(summary: &FileSummary) -> FileFacts {
        let first = summary.declarations().next().unwrap().1;
        let of = NAMES
            .iter()
            .position(|n| *n == summary.str(first.name))
            .unwrap();
        let few = of.is_multiple_of(2);
        FileFacts {
            adds: if few { Added::Any } else { Added::None },
            members: if few {
                AddedMembers::To(vec![(DeclId(u32::try_from(of).unwrap()), AddedTo::Any)])
            } else {
                AddedMembers::None
            },
            generator: [Generator::None, Generator::Named, Generator::Unknown][of % 3],
            unwritten: Unwritten {
                statics: few,
                ..Unwritten::default()
            },
            writes: if few {
                vec![&["p.A"], &["p.B"]]
            } else {
                Vec::new()
            },
            composed: if few { vec![DeclId(0)] } else { Vec::new() },
            passes_on: if few { Vec::new() } else { vec![DeclId(0)] },
            makes_proxies: few,
            changes: if few {
                ClassChange::Aspect
            } else {
                ClassChange::None
            },
        }
    }

    /// Everything a table says, slots aside: they are a table's own.
    fn told(table: &Table, files: usize) -> String {
        let mut out = String::new();
        let mut names: Vec<&str> = NAMES.to_vec();
        names.extend(["Entry", "absent"]);
        let mut scanned: Vec<(&str, Vec<Hit>)> = table
            .names()
            .filter(|&(_, slot)| table.declares_at(slot))
            .map(|(name, slot)| (name, table.hits_at(slot).into_owned()))
            .collect();
        scanned.sort_unstable();
        assert!(scanned.is_sorted_by(|a, b| a.0 < b.0), "{scanned:?}");
        for name in names {
            let (hits, types) = (table.hits(name), table.types(name));
            let listed = scanned.iter().find(|(n, _)| *n == name);
            assert_eq!(listed.map_or(&[][..], |(_, hits)| hits), &*hits, "{name}");
            for file in 0..=u32::try_from(files).unwrap() {
                let here: Vec<Hit> = table.hits_in(file, name).collect();
                let of_all = hits.iter().copied().filter(|hit| hit.file == file);
                assert_eq!(here, of_all.collect::<Vec<_>>(), "{name} in {file}");
            }
            let slot = table.type_slot(name);
            assert_eq!(slot.is_some(), !types.is_empty(), "{name}");
            let at = slot.map(|slot| table.types_at(slot));
            assert_eq!(at.as_deref().unwrap_or(&[]), &*types, "{name}");
            let below = table.below(name);
            assert!(hits.is_sorted() && types.is_sorted() && below.is_sorted());
            out.push_str(&format!("{name}: {hits:?} {types:?} {below:?}\n"));
        }
        for file in 0..=u32::try_from(files).unwrap() {
            out.push_str(&format!(
                "{file}: {:?} {:?} {:?} {:?} {:?}\n",
                table.children(file),
                table.outside(file),
                table.adds(file),
                table.members(file),
                table.generator(file)
            ));
        }
        out.push_str(&format!("{scanned:?} {:?}", table.said()));
        out
    }

    /// What `files` say, read off them one by one: no table.
    fn read_off(files: &[FileEntry]) -> String {
        let mut out = Vec::new();
        for (file, f) in (0_u32..).zip(files) {
            for (decl, d) in f.summary.declarations() {
                out.push((f.summary.str(d.name).to_owned(), Hit { file, decl }));
            }
        }
        out.sort();
        format!("{out:?}")
    }

    fn slots(files: usize) -> impl Strategy<Value = Vec<Slot>> {
        proptest::collection::vec(proptest::option::weighted(0.8, 0_u8..8), files)
    }

    proptest! {
        #![proptest_config(ProptestConfig {
            cases: 512,
            failure_persistence: None,
            ..ProptestConfig::default()
        })]

        #[test]
        fn should_answer_as_a_table_alone_when_it_is_over_any_base(
            first in slots(20),
            changes in proptest::collection::vec((0_usize..20, proptest::option::of(0_u8..8)), 0..8),
            other in slots(20),
        ) {
            // given: a base, a view a few files away from it and one that shares only what chance gives
            let base = Table::alone(&files(&first), &facts).unwrap();
            let mut near = first;
            for (slot, variant) in changes {
                near[slot] = variant;
            }

            for view in [near, other] {
                // when
                let view = files(&view);
                let over = Table::over(base.base(), &view, &facts).unwrap().unwrap();
                let alone = Table::alone(&view, &facts).unwrap();

                // then
                prop_assert!(Arc::ptr_eq(over.base(), base.base()));
                prop_assert_eq!(told(&over, view.len()), told(&alone, view.len()));
                let mut scanned: Vec<(String, Hit)> = over
                    .names()
                    .inspect(|&(_, slot)| assert_eq!(over.declares_at(slot), !over.hits_at(slot).is_empty()))
                    .flat_map(|(name, slot)| over.hits_at(slot).iter().map(|&hit| (name.to_owned(), hit)).collect::<Vec<_>>())
                    .collect();
                scanned.sort();
                prop_assert_eq!(format!("{scanned:?}"), read_off(&view));
            }
        }
    }

    #[test]
    fn should_borrow_what_the_base_says_when_no_file_of_a_name_differs() {
        // given: a view that differs in its last file
        let mut view = vec![Some(1), Some(2), Some(6)];
        let base = Table::alone(&files(&view), &facts).unwrap();
        view[2] = Some(3);
        let files = files(&view);

        // when
        let table = Table::over(base.base(), &files, &facts).unwrap().unwrap();

        // then
        let borrowed = |name| matches!(table.hits(name), Cow::Borrowed([_, ..]));
        assert_eq!(["A", "B"].map(borrowed), [true, false]);
    }

    /// `n` files of one content, but for those at `other`.
    fn many(n: usize, other: core::ops::Range<usize>) -> Vec<FileEntry> {
        let one = file(1, 1);
        let digest = |i: usize| {
            let mut bytes = [u8::from(other.contains(&i)); 32];
            bytes[..8].copy_from_slice(&i.to_le_bytes());
            Digest::from_bytes(bytes)
        };
        let made = (0..n).map(|i| FileEntry {
            path: RelPath::new(&format!("F{i:06}.java")).unwrap(),
            key: SyntaxKey::from_digest(digest(i)),
            summary: Arc::clone(&one.summary),
        });
        made.collect()
    }

    #[test]
    fn should_share_a_base_when_two_views_have_nearly_the_same_files() {
        // given: 1,600 files, of which 100 may differ
        let bases = Bases::default();
        let first = bases.table(None, &many(1600, 0..0), &facts).unwrap().0;
        let shares = |files: &[FileEntry]| {
            let table = bases.table(None, files, &facts).unwrap().0;
            Arc::ptr_eq(table.base(), first.base())
        };
        let mut fewer = many(1600, 0..0);
        fewer.truncate(1510);
        let mut far_fewer = many(1600, 0..0);
        far_fewer.truncate(1400);
        let without_the_first = many(1600, 0..0).split_off(1);
        let far_more = many(1800, 0..0);

        // when
        let shared = [
            many(1600, 0..0),
            many(1600, 7..107),
            many(1600, 7..108),
            fewer,
            far_fewer,
            without_the_first,
            far_more,
        ]
        .map(|files| shares(&files));

        // then
        assert_eq!(shared, [true, true, false, true, false, true, false]);
    }

    #[test]
    fn should_keep_the_base_it_had_when_another_is_as_near() {
        // given: two bases that are far from each other
        let bases = Bases::default();
        let first = bases.table(None, &many(1600, 0..0), &facts).unwrap().0;
        let second = bases.table(None, &many(1600, 0..200), &facts).unwrap().0;
        let between = many(1600, 0..100);

        // when
        let kept = bases.table(Some(first.base()), &between, &facts).unwrap().0;
        let found = bases.table(None, &between, &facts).unwrap().0;

        // then
        assert!(!Arc::ptr_eq(first.base(), second.base()));
        assert!(Arc::ptr_eq(kept.base(), first.base()));
        assert!(Arc::ptr_eq(found.base(), second.base()));
    }

    #[test]
    fn should_drop_a_base_when_no_table_is_over_it() {
        // given
        let bases = Bases::default();
        let first = bases.table(None, &many(100, 0..0), &facts).unwrap().0;
        let second = bases.table(None, &many(100, 0..1), &facts).unwrap().0;
        let base = Arc::downgrade(first.base());
        drop(first);
        let held = base.strong_count();

        // when
        drop(second);

        // then
        assert_eq!((held, base.strong_count()), (1, 0));
        let after = bases.table(None, &many(100, 0..0), &facts).unwrap().0;
        assert_eq!(bases.0.lock().unwrap().len(), 1);
        drop(after);
    }
}
