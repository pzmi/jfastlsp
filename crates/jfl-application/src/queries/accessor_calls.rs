//! The calls of a field's generated accessors, among its references (PROJ-06): `order.getTotal()` reads the field `total`, though
//! no source writes the method.
//!
//! **A call is listed where its definition leads to the field, and nowhere else** ([`NameResolver::accessed`]). So it is always
//! `possible`, with [`Reason::GeneratedMember`], and the answer never `complete`: [`IncompleteReason::AccessorUses`] names the
//! accessors, for a call that could not be worked out is not in the list. A method reference (`Order::getTotal`) is none of these
//! calls yet, so it is among what is not listed.
//!
//! **What is looked at.** The names of accessors are common (`getId`), so what has one is narrowed before anything is parsed:
//! - a file that names no type with the accessor is not read ([`AccessorNames::owners`]). A call in it on a value that another file gives its
//!   type is then missing, though its definition leads to the field. Pinned by: `jfl-composition`'s
//!   `tests/definitions/accessor_uses.rs::should_miss_a_call_when_its_file_names_no_type_with_the_accessor`;
//! - a file is parsed only for the calls that the tables let lead to the field ([`NameResolver::may_lead`]).
//!
//! A call in a file of another JVM language is not looked for: the files that may hold one are counted
//! ([`OtherSources::calling`](crate::source_tree::OtherSources::calling)).
//!
//! The parses take what the proofs of the field's own uses leave of [`QueryConfig::proofs_allowance`](super::QueryConfig), the nearest files
//! first. What the allowance, the deadline or a budget does not reach is counted in the reason, and only costs calls: the field's own uses are all
//! there. A file that changed since the pin is counted with the others that did.
//!
//! Pinned by: `jfl-composition`'s `tests/definitions/accessor_uses.rs`.

use std::collections::BTreeMap;
use std::sync::Arc;

use jfl_domain::{RefShape, ReferenceSite};

use super::references::{Job, within};
use super::snapshot::{FileEntry, Hit, Lookup, Snapshot};
use super::{Deadline, Facts, FileText, READS_IN_FLIGHT, Sources, facts_of};
use crate::resolver::{Accessor, AccessorNames, NameResolver, Reach};
use crate::view_service;

/// The calls of a field's accessors by their names, file by file.
pub(super) struct Calls {
    target: Hit,
    accessors: AccessorNames,
    /// The package of the field's file.
    package: String,
    pub(super) by_file: BTreeMap<u32, Vec<ReferenceSite>>,
}

/// A call that leads to the field, and what the method is, in words.
pub(super) struct Led {
    pub(super) file: u32,
    pub(super) site: ReferenceSite,
    pub(super) how: String,
}

/// What [`Job::led`] finds.
#[derive(Default)]
pub(super) struct Found {
    /// The calls, by file and place.
    pub(super) calls: Vec<Led>,
    /// The files with calls that were not looked at for want of time or allowance.
    pub(super) unread: u32,
    /// The files that changed since the pin.
    pub(super) stale: u32,
    /// Whether it was time that ended first.
    pub(super) late: bool,
    /// Whether there were more calls to look at than there is room for.
    pub(super) capped: bool,
}

impl Calls {
    /// The calls to look for; `None` where no accessor of `target` is known.
    pub(super) fn of(rules: &dyn NameResolver, lookup: &Lookup<'_>, target: Hit) -> Option<Self> {
        let accessors = lookup.granting(|given| rules.accessors(given, target));
        let package = lookup.file(target.file)?.summary.package().unwrap_or("");
        (!accessors.members.is_empty()).then(|| Self {
            target,
            package: package.to_owned(),
            accessors,
            by_file: BTreeMap::new(),
        })
    }

    /// The names of the accessors.
    pub(super) fn names(&self) -> Vec<String> {
        names_of(self.accessors.members.iter())
    }

    /// The names of those that another file may call.
    pub(super) fn names_elsewhere(&self) -> Vec<String> {
        names_elsewhere(&self.accessors.members)
    }

    /// Adds the calls of `f`, the `file`th of the snapshot, by their names.
    pub(super) fn scan(&mut self, file: u32, f: &FileEntry) {
        let summary = &f.summary;
        let near = summary.package().unwrap_or("") == self.package;
        let own = file == self.target.file;
        let reached = |reach| match reach {
            Reach::View => true,
            Reach::Package => near,
            Reach::File => own,
        };
        let members = self.accessors.members.iter().filter(|m| reached(m.reach));
        // By their ids, for most files have none of the names and the sites of a view are many.
        let wanted: Vec<_> = members
            .flat_map(|m| summary.ids_of(&m.name).map(|id| (id, m.arity)))
            .collect();
        if wanted.is_empty() {
            return;
        }
        let calls = summary.references().iter().filter(|site| {
            matches!(site.shape, RefShape::Call | RefShape::QualifiedCall)
                && wanted.contains(&(site.name, site.arity.0))
        });
        let calls: Vec<ReferenceSite> = calls.copied().collect();
        if calls.is_empty() || !(own || self.names_an_owner(f)) {
            return;
        }
        self.by_file.insert(file, calls);
    }

    /// Whether `f` uses or declares the name of a type that has the accessors.
    fn names_an_owner(&self, f: &FileEntry) -> bool {
        let Some(owners) = &self.accessors.owners else {
            return true;
        };
        let summary = &f.summary;
        let mut used = summary.references().iter().map(|site| site.name);
        let declared = summary.declarations().filter(|(_, d)| d.kind.is_type());
        used.any(|name| owners.contains(summary.str(name)))
            || declared
                .map(|(_, d)| d.name)
                .any(|name| owners.contains(summary.str(name)))
    }
}

/// The names of those of `members` that another file may call.
pub(super) fn names_elsewhere(members: &[Accessor]) -> Vec<String> {
    names_of(members.iter().filter(|m| m.reach != Reach::File))
}

fn names_of<'m>(members: impl Iterator<Item = &'m Accessor>) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for member in members {
        // A getter and a setter that `fluent` calls alike.
        if !names.contains(&member.name) {
            names.push(member.name.clone());
        }
    }
    names
}

/// The calls of one file.
struct Work {
    file: u32,
    text: Arc<FileText>,
    /// Those that may lead to the field; none: the file is not parsed.
    sites: Vec<ReferenceSite>,
}

impl<S: Sources, D: Deadline> Job<'_, S, D> {
    /// Those of `calls` that lead to the field, nearest first by `rank` as far as the bounds go: the bytes that may be parsed, and the
    /// calls that may be looked at. A call that the tables rule out costs neither, however many have the name. The texts read are added to `texts`.
    pub(super) async fn led<R: Ord>(
        &self,
        calls: Calls,
        texts: &mut BTreeMap<u32, Arc<FileText>>,
        rank: impl Fn(u32) -> R,
        (allowance, mut room): (usize, usize),
    ) -> Found {
        let mut found = Found::default();
        let target = calls.target;
        let snapshot: &Snapshot = self.snapshot;
        let wanted = calls
            .by_file
            .keys()
            .filter(|file| !texts.contains_key(file));
        let wanted = wanted.filter_map(|&file| {
            let f = snapshot.file(file)?;
            Some((usize::try_from(file).ok()?, &f.path, &f.key))
        });
        let root = self.root;
        let (read, stale, late) =
            super::read_texts(root, wanted.collect(), self.sources, self.deadline).await;
        found.stale = stale;
        found.late = late;
        let read = read.into_iter();
        texts.extend(read.filter_map(|(file, text)| Some((u32::try_from(file).ok()?, text))));
        let mut unread = 0_u32;
        let mut work: Vec<Work> = Vec::new();
        for (file, sites) in calls.by_file {
            let Some(text) = texts.get(&file) else {
                unread = unread.saturating_add(1);
                continue;
            };
            let Some(rules) = self.bound.resolvers.resolver(text.language) else {
                continue;
            };
            let lookup = Lookup::new(snapshot, Some(self.deadline));
            let may =
                lookup.granting(|given| rules.may_lead(given, file, &sites, &text.text, target));
            let sites = sites.into_iter().zip(may).filter(|(_, may)| *may);
            work.push(Work {
                file,
                text: Arc::clone(text),
                sites: sites.map(|(site, _)| site).collect(),
            });
        }
        // Those that changed are counted as such.
        found.unread = unread.saturating_sub(stale);
        work.retain(|work| !work.sites.is_empty());
        work.sort_by_cached_key(|work| (rank(work.file), work.file));
        for work in &mut work {
            found.capped |= work.sites.len() > room;
            work.sites.truncate(room);
            room = room.saturating_sub(work.sites.len());
        }
        work.retain(|work| !work.sites.is_empty());
        let sizes = work.iter().map(|work| Some(work.text.text.len()));
        let (reached, _spent) = within(sizes, allowance);
        let work = work.into_iter().zip(reached);
        let looked = view_service::bounded(READS_IN_FLIGHT, work, |(work, reached)| async move {
            let led = if reached && !self.deadline.passed() {
                self.led_in(work, target).await
            } else {
                None
            };
            (reached, led)
        })
        .await;
        for (reached, led) in looked {
            match led {
                Some((led, whole)) => {
                    found.calls.extend(led);
                    found.unread = found.unread.saturating_add(u32::from(!whole));
                }
                None => {
                    found.unread = found.unread.saturating_add(1);
                    found.late |= reached && self.deadline.passed();
                }
            }
        }
        found
            .calls
            .sort_by_key(|led| (led.file, led.site.range.start()));
        found
    }

    /// The calls of one file that lead to `target`, over one parse, and whether each was looked at (the syntax
    /// tree may say nothing of one); `None` where a budget or the deadline ended first.
    async fn led_in(&self, work: Work, target: Hit) -> Option<(Vec<Led>, bool)> {
        let Work { file, text, sites } = work;
        let rules = self.bound.resolvers.resolver(text.language)?;
        let entry = self.snapshot.file(file)?;
        let ranges = sites.iter().map(|site| site.range).collect();
        let facts = facts_of(self.sources, &entry.summary, &text, ranges, self.deadline).await;
        let (mut found, mut whole) = (Vec::new(), true);
        for (site, syntax) in sites.into_iter().zip(facts) {
            let syntax = match syntax {
                Facts::Read(Some(syntax)) => syntax,
                Facts::Read(None) => {
                    whole = false;
                    continue;
                }
                Facts::Late => return None,
            };
            // As a definition asks: a call that is proved to be of a written method leads nowhere else.
            let lookup = Lookup::new(self.snapshot, Some(self.deadline));
            let proved = super::prove(rules, &lookup, file, &site, &syntax);
            let led = match proved {
                Some(_) => None,
                None => super::accessed(rules, &lookup, file, &site, &syntax),
            };
            if lookup.cut() {
                return None;
            }
            let led = led.filter(|led| led.field == target);
            found.extend(led.map(|led| Led {
                file,
                site,
                how: super::how_led(self.snapshot, led),
            }));
        }
        Some((found, whole))
    }
}
