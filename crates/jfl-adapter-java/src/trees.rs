//! The parsed trees of the files whose sites the queries asked about last (IDX-18): a definition,
//! a hover or a references answer parses its files for the syntax facts ([`crate::scopes`]), and
//! an agent or an editor asks several sites of one file in a row, so the last few trees are kept
//! and each later site of the same text is a walk, not a parse.
//!
//! **Keyed by the text itself**, compared whole (the shared text first by pointer): the port hands
//! the indexer a text, never a key, and the same text parses to the same tree, so a kept tree
//! gives the facts a fresh parse would, the work budget included (the parse's units are charged
//! again before each walk, [`scopes::Parsed`]). A file that changed is another text and misses. **And by what of it was
//! parsed** ([`Part`], PREC-14): two members of a file may have a tree each, and neither answers for the other.
//!
//! **Bounded** by a count of trees and by bytes ([`TREE_CACHE_FILES`], [`TREE_CACHE_BYTES`]), which neither the texts
//! held, each counted once, nor the parts parsed of them come over: the least recently asked is let go first, and a
//! text over the byte bound is parsed and never kept. A tree's size follows its nodes, not its bytes: the corpus's largest
//! files cost about 11 to 14 times their text (the queries bench's `--memory`,
//! `doc/bench/README.md`), so a full cache holds about 14 MiB of trees for them; the worst case
//! is linear in the 1 MiB text bound, a larger multiple for a file of tiny tokens, and no more
//! than one fresh parse of the same texts allocates. The lock is held to find or insert an
//! entry, never across a parse.
//!
//! Pinned by: `trees::tests`, and every site of the fixture projects asked through the cache
//! against javac's bindings (`jfl-composition`'s `tests/definitions/main.rs`).

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, PoisonError};

use jfl_application::{FileText, Part};

use crate::scopes::Parsed;

/// The most trees kept. One cache serves every worktree and agent of the daemon, and files asked in turn that are one
/// more than it holds are all parsed again each time; for files of ordinary size [`TREE_CACHE_BYTES`] is the bound.
pub const TREE_CACHE_FILES: usize = 64;

/// The most bytes of text the kept trees may have been parsed from, and hold.
pub const TREE_CACHE_BYTES: usize = 1024 * 1024;

/// A tree, and what it was parsed from.
struct Held {
    text: Arc<FileText>,
    part: Part,
    parsed: Arc<Parsed>,
}

/// The bytes of the texts of `held`, each counted once, and of the parts parsed. An equal text is held as the same
/// one ([`Trees::put`]).
fn sizes(held: &VecDeque<Held>) -> (usize, usize) {
    let mut seen: Vec<*const FileText> = Vec::with_capacity(held.len());
    let (mut texts, mut parts) = (0_usize, 0_usize);
    for one in held {
        parts = parts.saturating_add(one.parsed.bytes);
        let at = Arc::as_ptr(&one.text);
        if !seen.contains(&at) {
            seen.push(at);
            texts = texts.saturating_add(one.text.text.len());
        }
    }
    (texts, parts)
}

/// The kept trees, least recently asked first.
pub(crate) struct Trees {
    files: usize,
    bytes: usize,
    held: Mutex<VecDeque<Held>>,
}

impl core::fmt::Debug for Trees {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        f.debug_struct("Trees")
            .field("files", &self.files)
            .field("bytes", &self.bytes)
            .field("held", &held.len())
            .finish()
    }
}

impl Trees {
    /// At most `files` trees of at most `bytes` of text in all; `0` keeps none.
    pub(crate) fn new(files: usize, bytes: usize) -> Self {
        Self {
            files,
            bytes,
            held: Mutex::new(VecDeque::new()),
        }
    }

    /// The tree of `part` of `text`: the kept one, or `parse`'s, kept unless it is over the bounds.
    pub(crate) fn get_or_parse(
        &self,
        text: &Arc<FileText>,
        part: &Part,
        parse: impl FnOnce() -> Parsed,
    ) -> Arc<Parsed> {
        if let Some(parsed) = self.get(text, part) {
            return parsed;
        }
        let parsed = Arc::new(parse());
        self.put(text, part, &parsed);
        parsed
    }

    fn get(&self, text: &Arc<FileText>, part: &Part) -> Option<Arc<Parsed>> {
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        let at = held.iter().position(|kept| {
            kept.part == *part && (Arc::ptr_eq(&kept.text, text) || kept.text.text == text.text)
        })?;
        let entry = held.remove(at)?;
        let parsed = Arc::clone(&entry.parsed);
        held.push_back(entry);
        Some(parsed)
    }

    fn put(&self, text: &Arc<FileText>, part: &Part, parsed: &Arc<Parsed>) {
        let len = text.text.len();
        if self.files == 0 || len > self.bytes {
            return;
        }
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        let same: Vec<&Held> = held
            .iter()
            .filter(|kept| Arc::ptr_eq(&kept.text, text) || kept.text.text == text.text)
            .collect();
        // Another thread may have parsed the same meanwhile: keep one.
        if same.iter().any(|kept| kept.part == *part) {
            return;
        }
        let text = Arc::clone(same.first().map_or(text, |kept| &kept.text));
        held.push_back(Held {
            text,
            part: part.clone(),
            parsed: Arc::clone(parsed),
        });
        loop {
            let (texts, parts) = sizes(&held);
            if held.len() <= self.files && texts.max(parts) <= self.bytes {
                break;
            }
            held.pop_front();
        }
    }

    /// How many trees are kept, the bytes of their texts and those parsed.
    #[cfg(test)]
    fn held(&self) -> (usize, usize, usize) {
        let held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        let (texts, parts) = sizes(&held);
        (held.len(), texts, parts)
    }
}

#[cfg(test)]
mod tests {
    use core::cell::Cell;

    use jfl_domain::{ByteOffset, ByteRange, Language};

    use super::*;
    use crate::extract::Worker;
    use crate::grammar::{Grammar, GrammarSpec};
    use crate::scopes::{facts, facts_of, parse_for_facts};

    fn text(source: &str) -> Arc<FileText> {
        Arc::new(FileText::new(Language::Java, source.to_owned()).unwrap())
    }

    fn whole() -> Part {
        Part::default()
    }

    /// The ranges of every occurrence of `name` in `source`.
    fn sites(source: &str, name: &str) -> Vec<ByteRange> {
        source
            .match_indices(name)
            .map(|(at, _)| {
                let start = u32::try_from(at).unwrap();
                let end = start
                    .checked_add(u32::try_from(name.len()).unwrap())
                    .unwrap();
                ByteRange::new(ByteOffset::new(start), ByteOffset::new(end)).unwrap()
            })
            .collect()
    }

    const SOURCE: &str = "package p;\nclass A extends B {\n  int size;\n  int size() { return size; }\n  void run(int n) { size(); this.size = n; new A(); }\n}\nclass B { int run; }\n";

    #[test]
    fn should_give_a_fresh_parse_s_facts_when_a_kept_tree_is_walked_again() {
        // given: the facts of every site of a few names, parsed afresh for each
        let grammar = Grammar::new(&GrammarSpec::orchard()).unwrap();
        let trees = Trees::new(TREE_CACHE_FILES, TREE_CACHE_BYTES);
        let shared = text(SOURCE);
        let escaped = text("class C { int \\u0061; void m() { a = 1; } }\n");
        let broken = text("class D { void m( { size(); } }\n");
        for (file, name) in [
            (&shared, "size"),
            (&shared, "run"),
            (&shared, "A"),
            (&escaped, "a"),
            (&broken, "size"),
        ] {
            let ranges = sites(&file.text, name);
            let fresh = facts(&grammar, &mut Worker::new(), &file.text, &ranges, &whole());
            // when: the same sites over the cache, twice (a parse, then the kept tree)
            let parse = || parse_for_facts(&grammar, &mut Worker::new(), &file.text, &whole());
            let first = facts_of(
                &trees.get_or_parse(file, &whole(), parse),
                &file.text,
                &ranges,
            );
            let again = facts_of(
                &trees.get_or_parse(file, &whole(), || unreachable!("kept")),
                &file.text,
                &ranges,
            );
            // then
            assert_eq!(first, fresh, "{name}");
            assert_eq!(again, fresh, "{name}");
        }
        assert!(
            facts(
                &grammar,
                &mut Worker::new(),
                SOURCE,
                &sites(SOURCE, "size"),
                &whole()
            )
            .0
            .iter()
            .any(Option::is_some)
        );
    }

    #[test]
    fn should_parse_once_when_an_equal_text_is_asked_again() {
        // given: a text, and another holding the same characters
        let grammar = Grammar::new(&GrammarSpec::orchard()).unwrap();
        let trees = Trees::new(TREE_CACHE_FILES, TREE_CACHE_BYTES);
        let parses = Cell::new(0_u32);
        let parse = |t: &str| {
            parses.set(parses.get().saturating_add(1));
            parse_for_facts(&grammar, &mut Worker::new(), t, &whole())
        };
        let first = text(SOURCE);
        let equal = text(SOURCE);
        let other = text("class Z {}\n");
        // when
        let a = trees.get_or_parse(&first, &whole(), || parse(&first.text));
        let b = trees.get_or_parse(&equal, &whole(), || parse(&equal.text));
        let _ = trees.get_or_parse(&other, &whole(), || parse(&other.text));
        // then
        assert!(Arc::ptr_eq(&a, &b));
        assert_eq!(parses.get(), 2);
    }

    #[test]
    fn should_keep_at_most_its_bounds_and_let_the_oldest_go_when_more_are_asked() {
        // given: room for three trees or 64 bytes of text
        let grammar = Grammar::new(&GrammarSpec::orchard()).unwrap();
        let trees = Trees::new(3, 64);
        let parses = Cell::new(0_u32);
        let ask = |t: &Arc<FileText>| {
            trees.get_or_parse(t, &whole(), || {
                parses.set(parses.get().saturating_add(1));
                parse_for_facts(&grammar, &mut Worker::new(), &t.text, &whole())
            })
        };
        let small: Vec<Arc<FileText>> = (0..4)
            .map(|i| text(&format!("class S{i} {{}}\n")))
            .collect();
        let large = text(&format!("class L {{ /* {} */ }}\n", "x".repeat(80)));
        // when: four small texts, then the first again, then one over the byte bound twice
        for t in &small {
            let _ = ask(t);
        }
        let held_after_four = trees.held();
        let _ = ask(small.first().unwrap());
        let _ = ask(&large);
        let _ = ask(&large);
        // then: three kept; the first was let go, so it parsed again; the large one never kept
        assert_eq!(held_after_four.0, 3);
        assert!(held_after_four.1 <= 64);
        assert_eq!(parses.get(), 7);
        assert_eq!(trees.held().0, 3);
    }

    #[test]
    fn should_let_the_oldest_go_when_the_texts_are_over_the_byte_bound_before_the_count() {
        // given: room for many trees, and for the text of two
        let grammar = Grammar::new(&GrammarSpec::orchard()).unwrap();
        let texts: Vec<Arc<FileText>> = (0..4)
            .map(|i| text(&format!("class S{i} {{}}\n")))
            .collect();
        let of_two = texts.iter().take(2).map(|t| t.text.len()).sum();
        let trees = Trees::new(TREE_CACHE_FILES, of_two);
        // when: four are asked
        for t in &texts {
            let _ = trees.get_or_parse(t, &whole(), || {
                parse_for_facts(&grammar, &mut Worker::new(), &t.text, &whole())
            });
        }
        // then: the last two are kept
        assert_eq!(trees.held(), (2, of_two, of_two));
        let kept = texts.iter().map(|t| trees.get(t, &whole()).is_some());
        assert_eq!(kept.collect::<Vec<_>>(), [false, false, true, true]);
    }

    /// `SOURCE` without the bytes of its class `B`.
    fn without_b() -> Part {
        let indexer = crate::JavaIndexer::new(Grammar::new(&GrammarSpec::orchard()).unwrap(), ());
        let summary = indexer.index_blocking(SOURCE.as_bytes()).unwrap().summary;
        let part = Part::least(&summary, SOURCE, &sites(SOURCE, "n; new")).unwrap();
        assert!(!part.cuts().is_empty());
        part
    }

    #[test]
    fn should_keep_the_parts_of_a_text_apart_when_two_of_them_are_asked() {
        // given: a text parsed whole and in part, each once
        let grammar = Grammar::new(&GrammarSpec::orchard()).unwrap();
        let trees = Trees::new(TREE_CACHE_FILES, TREE_CACHE_BYTES);
        let (one, equal) = (text(SOURCE), text(SOURCE));
        let part = without_b();
        let parse = |part: &Part| parse_for_facts(&grammar, &mut Worker::new(), SOURCE, part);
        let _ = trees.get_or_parse(&one, &whole(), || parse(&whole()));
        let _ = trees.get_or_parse(&equal, &part, || parse(&part));
        // when: each is asked again, for the name of the field that only the whole has
        let again = |part: &Part| trees.get_or_parse(&one, part, || unreachable!("kept"));
        let last = sites(SOURCE, "run").split_off(1);
        let facts = [again(&whole()), again(&part)].map(|tree| facts_of(&tree, SOURCE, &last).0);
        // then: each is its own tree, and their text counts once
        assert!(facts[0][0].is_some());
        assert_eq!(facts[1], [None]);
        let parsed = SOURCE.len() + part.kept(SOURCE.len());
        assert_eq!(trees.held(), (2, SOURCE.len(), parsed));
    }

    #[test]
    fn should_let_the_oldest_go_when_the_parts_of_one_text_are_over_the_byte_bound() {
        // given: room for the text, and for what is parsed of it once
        let grammar = Grammar::new(&GrammarSpec::orchard()).unwrap();
        let trees = Trees::new(TREE_CACHE_FILES, SOURCE.len());
        let one = text(SOURCE);
        let part = without_b();
        // when
        for part in [&whole(), &part] {
            let _ = trees.get_or_parse(&one, part, || {
                parse_for_facts(&grammar, &mut Worker::new(), SOURCE, part)
            });
        }
        // then: the later alone
        assert_eq!(trees.held(), (1, SOURCE.len(), part.kept(SOURCE.len())));
    }

    #[test]
    fn should_parse_whole_files_again_when_the_last_was_a_part() {
        // given: one parser
        let grammar = Grammar::new(&GrammarSpec::orchard()).unwrap();
        let mut worker = Worker::new();
        let names = sites(SOURCE, "run");
        let mut ask = |part: &Part| facts(&grammar, &mut worker, SOURCE, &names, part).0;
        let before = ask(&whole());
        // when
        let _ = ask(&without_b());
        let after = ask(&whole());
        // then
        assert_eq!(after, before);
    }

    #[test]
    fn should_keep_nothing_when_its_bounds_are_zero() {
        // given
        let grammar = Grammar::new(&GrammarSpec::orchard()).unwrap();
        let trees = Trees::new(0, TREE_CACHE_BYTES);
        let shared = text(SOURCE);
        // when
        let _ = trees.get_or_parse(&shared, &whole(), || {
            parse_for_facts(&grammar, &mut Worker::new(), &shared.text, &whole())
        });
        // then
        assert_eq!(trees.held(), (0, 0, 0));
    }
}
