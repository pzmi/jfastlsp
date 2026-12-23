//! The places where files of other JVM languages name what a references answer is about (IDX-34; plan
//! §2.1): `possible` hits, found by name in the file's text ([`crate::other_names`]).
//!
//! These places are every use the file makes of the target, unless its names cannot say so
//! ([`Mention::May`](crate::other_names::Mention)): then it is counted as a reason beside them.
//!
//! **What a hostile file can cost.** One pass over its text, then one over its places (two in Clojure), whatever the
//! length of its lines, and at most as many places as asked for; the deadline is read at each.
//!
//! Pinned by: `jfl-composition`'s `tests/definitions/other_languages.rs`.

use jfl_domain::{FileUri, Location, PositionEncoding, PossibleHit, Proximity, Reason, Why};

use super::{Deadline, OtherText, READS_IN_FLIGHT, Sources};
use crate::other_names::{NamedTarget, places};
use crate::source_tree::OtherFile;
use crate::view_service;

/// What [`Look::places`] found.
#[derive(Debug, Default)]
pub(super) struct Places {
    /// The places.
    pub(super) hits: Vec<PossibleHit>,
    /// How many files moved on since the pin.
    pub(super) stale: u32,
    /// Whether the deadline left a file, or a place in one, out.
    pub(super) cut: bool,
    /// Whether there are more places than were asked for.
    pub(super) capped: bool,
}

/// Where a query looks for places, and until when.
pub(super) struct Look<'a, S, D> {
    pub(super) root: &'a FileUri,
    pub(super) encoding: PositionEncoding,
    pub(super) sources: &'a S,
    pub(super) deadline: &'a D,
    /// Whether each hit says its rank ([`Proximity::OtherLanguage`]).
    pub(super) ranked: bool,
}

impl<S: Sources, D: Deadline> Look<'_, S, D> {
    /// The places of `files` that name `target`, at most `room` of them. No file is read whose places
    /// could not be listed.
    pub(super) async fn places<'f>(
        &self,
        files: impl Iterator<Item = &'f OtherFile>,
        target: &NamedTarget<'_>,
        room: usize,
    ) -> Places {
        let mut found = Places::default();
        let mut wanted = Vec::new();
        let mut counted = 0_usize;
        for file in files {
            let here = file.names().places(target);
            if here == 0 {
                continue;
            }
            if counted >= room {
                found.capped = true;
                break;
            }
            counted = counted.saturating_add(usize::try_from(here).unwrap_or(usize::MAX));
            wanted.push(file);
        }
        let read = view_service::bounded(READS_IN_FLIGHT, wanted, |file| async move {
            if self.deadline.passed() {
                return (file, None);
            }
            (file, Some(self.read(file).await))
        })
        .await;
        for (file, text) in read {
            let text = match text {
                None => {
                    found.cut = true;
                    continue;
                }
                Some(None) => {
                    found.stale = found.stale.saturating_add(1);
                    continue;
                }
                Some(Some(text)) => text,
            };
            let Ok(uri) = self.root.join(file.path()) else {
                continue;
            };
            let reading = file.names().reading();
            // One more than there is room for says that there are more.
            let left = room.saturating_sub(found.hits.len()).saturating_add(1);
            let here = places(reading, &text.text, target, left);
            // In the file's order, but that Clojure's own forms of a name come after all the others: the
            // sweep starts again once. The answer sorts its hits.
            let mut sweep = text.lines.sweep(self.encoding);
            for range in here {
                if self.deadline.passed() {
                    found.cut = true;
                    return found;
                }
                let Ok(range) = sweep.range(range) else {
                    continue;
                };
                if found.hits.len() == room {
                    found.capped = true;
                    return found;
                }
                found.hits.push(PossibleHit {
                    location: Location {
                        uri: uri.clone(),
                        range,
                    },
                    why: Why::with_detail(Reason::OtherLanguage, reading.label()),
                    proximity: self.ranked.then_some(Proximity::OtherLanguage),
                });
            }
        }
        found
    }

    async fn read(&self, file: &OtherFile) -> Option<OtherText> {
        let reading = file.names().reading();
        self.sources
            .other_text(self.root, file.path(), reading, file.key()?)
            .await
    }
}
