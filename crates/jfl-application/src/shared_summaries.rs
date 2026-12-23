//! The summaries held in memory, one per [`SyntaxKey`] whatever holds them (IDX-29): two
//! worktrees at nearby commits hold the same [`FileSummary`] for every file they have in common,
//! so an extra worktree costs its own index and name tables, not a second copy of the summaries
//! (plan §1.7, §4.6).
//!
//! **Held weakly.** The generations own their summaries ([`Arc`]s in their entries); this map only
//! finds them again. A summary is freed when the last generation, name table or waiting store
//! write that holds it lets go, so nothing here needs a bound or an eviction, and a lookup racing
//! that release either gets a live summary or misses. What outlives it is the map's entry and the
//! `Arc`'s empty shell, about 200 bytes; [`SharedSummaries::share`] sweeps the dead ones each time
//! the map has doubled since the last sweep (and holds 1,024), so the map stays within twice what
//! lived then and a sweep's cost is spread over the inserts before it.
//!
//! **The store does not hear of a share**: a summary found here is no use of its entry there, so the
//! store's cap may evict the entry of content held for long. That costs a parse when the content is
//! opened again after every holder has gone, never a wrong or a missing answer.
//!
//! **Never a wrong share.** The key names the content: it digests the file's bytes, the grammar's
//! name (each language has its own, a convention: IDX-23) and version, and the summariser's version (plan §5.4), so
//! two different contents, languages or grammar versions have different keys (pinned by
//! `jfl-domain`'s `keys::tests::should_change_each_key_when_any_of_its_inputs_changes`). A summary
//! behind an `Arc` is immutable.
//!
//! **Reuse considered:** a weak-value map crate (`weak-table`) or a cache crate (`moka`): the views
//! are the owners, so there is nothing to evict, and what is left is this one method over `std`.

use std::collections::BTreeMap;
use std::sync::{Arc, Weak};

use jfl_domain::{FileSummary, SyntaxKey};

/// Below this many entries the map is never swept.
const SWEEP_FROM: usize = 1024;

/// The live summaries by key; see the module. The names of files of other languages
/// ([`OtherNames`](crate::other_names::OtherNames)) are shared in one of their own, the same way.
#[derive(Debug)]
pub struct SharedSummaries<T = FileSummary> {
    by_key: BTreeMap<SyntaxKey, Weak<T>>,
    /// The entries the last sweep left.
    swept: usize,
}

impl<T> Default for SharedSummaries<T> {
    fn default() -> Self {
        Self {
            by_key: BTreeMap::new(),
            swept: 0,
        }
    }
}

impl<T> SharedSummaries<T> {
    /// The summary under `key`, if anything still holds it.
    #[must_use]
    pub fn get(&self, key: &SyntaxKey) -> Option<Arc<T>> {
        self.by_key.get(key)?.upgrade()
    }

    /// The one summary to hold under `key`: the one already held, or `summary`, which is found
    /// from now on.
    ///
    /// Pinned by: `shared_summaries::tests::should_give_the_held_summary_when_its_key_is_shared_again`
    /// and `shared_summaries::tests::should_sweep_the_freed_entries_when_the_map_doubles`.
    pub fn share(&mut self, key: SyntaxKey, summary: Arc<T>) -> Arc<T> {
        if let Some(held) = self.get(&key) {
            return held;
        }
        if self.by_key.len() >= self.swept.saturating_mul(2).max(SWEEP_FROM) {
            self.by_key.retain(|_, held| held.strong_count() > 0);
            self.swept = self.by_key.len();
        }
        self.by_key.insert(key, Arc::downgrade(&summary));
        summary
    }
}

#[cfg(test)]
mod tests {
    use jfl_domain::{Digest, Language, SummaryBuilder};

    use super::*;

    fn key(n: usize) -> SyntaxKey {
        let mut bytes = [0; 32];
        for (to, from) in bytes.iter_mut().zip(n.to_le_bytes()) {
            *to = from;
        }
        SyntaxKey::from_digest(Digest::from_bytes(bytes))
    }

    fn summary() -> Arc<FileSummary> {
        Arc::new(SummaryBuilder::new(Language::Java).finish())
    }

    #[test]
    fn should_give_the_held_summary_when_its_key_is_shared_again() {
        // given
        let mut shared: SharedSummaries = SharedSummaries::default();
        let first = shared.share(key(1), summary());

        // when
        let again = shared.share(key(1), summary());
        let other = shared.share(key(2), summary());

        // then
        assert!(Arc::ptr_eq(&first, &again));
        assert!(!Arc::ptr_eq(&first, &other));
        assert!(shared.get(&key(1)).is_some_and(|s| Arc::ptr_eq(&s, &first)));
    }

    #[test]
    fn should_take_the_new_summary_when_nothing_holds_the_old_one() {
        // given
        let mut shared = SharedSummaries::default();
        let first = shared.share(key(1), summary());
        let freed = Arc::downgrade(&first);
        drop(first);
        let found = shared.get(&key(1)).is_some();

        // when
        let second = shared.share(key(1), summary());

        // then: the map held nothing alive, and finds the new one
        assert!(!found);
        assert_eq!(freed.strong_count(), 0);
        assert!(
            shared
                .get(&key(1))
                .is_some_and(|s| Arc::ptr_eq(&s, &second))
        );
    }

    #[test]
    fn should_sweep_the_freed_entries_when_the_map_doubles() {
        // given: one summary kept among many let go
        let mut shared = SharedSummaries::default();
        let kept = shared.share(key(0), summary());

        // when
        for n in 1..=10 * SWEEP_FROM {
            shared.share(key(n), summary());
        }

        // then
        assert!(shared.by_key.len() <= SWEEP_FROM);
        assert!(shared.get(&key(0)).is_some_and(|s| Arc::ptr_eq(&s, &kept)));
    }
}
