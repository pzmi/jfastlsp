//! The `NameResolver` port (IDX-17's second slice; plan §5.6, §6.4): a language's rules for what
//! a name binds to, over a pinned generation's name tables. **One resolver per language**, as
//! with the indexers ([`crate::syntax_indexer::SyntaxIndexers`]): each names its [`Language`]
//! ([`NameResolver::language`]), and the queries reach them through [`NameResolvers`], which
//! routes a file to its summary's language. One resolver is the set of its one language;
//! composition wires the set (`jfl-composition`'s `languages` module) beside the indexers, and
//! Java's is `jfl-lang-java` (the owner's option (a), 2026-12-21, on the IDX-17 card).
//!
//! **What stays here, and why.** The queries (definition, hover, references, symbols), the
//! envelope, the allowlist of `exact` (`queries::admit`) and every completeness rule that is not
//! a language's own read only the neutral vocabulary of [`crate::queries::snapshot`]: a
//! declaration ([`Hit`]), what a name binds to ([`Outcome`]) and why it is not proved, the name
//! tables and one query's budget and deadline ([`Lookup`]). A resolver never builds an envelope.
//!
//! **What the queries check, and what they trust (ADR 0014).** What
//! [`NameResolver::resolve_site`] binds is never `exact` by itself: `queries::admit` demotes its
//! `Exact` and `Overloads` to `possible`. Five methods are trusted, since the queries cannot
//! re-derive a language's rules, so `exact` and `complete=true` are exactly as sound as these:
//! - [`NameResolver::prove`]: its hit is admitted as `exact` (in a definition and in a references
//!   scan). The queries check only that it is a declaration of the tables declaring the site's
//!   name; `admit` drops any other.
//! - [`NameResolver::reach`] and [`NameResolver::may_use`]: what a references scan leaves out, so
//!   a wrong one drops a real use from an answer that may then say `complete`.
//! - [`NameResolver::implicit_uses`]: whether `complete` is withdrawn for uses without the name.
//! - [`NameResolver::facts`]: whether `complete` is withdrawn for members a generator adds.
//!
//! The `name_resolver` contract suite checks what holds whatever the language. A proof names a
//! declaration of the site's name, is deterministic, and a references scan for it keeps it. A
//! spent budget claims nothing a full one does not. An unseen target may be used implicitly.
//! Facts depend on the summary alone. Whether the rules are the language's own is that
//! language's tests' job: for Java, `jfl-lang-java`'s tests and `jfl-composition`'s javac
//! differential (`tests/definitions/`).
//!
//! **Synchronous and object-safe**: a resolver reads tables already in memory (no port of its
//! own to await), so the set is held as `dyn` by the [`crate::QueryCache`] and no query's
//! signature names a language. The scope facts a proof reads ([`SiteSyntax`]) are the indexer's,
//! read by the query before it asks the resolver.
//!
//! The `name_resolver` contract suite (`jfl_testkit::contracts::name_resolver`) checks every
//! implementation against the same cases: the testkit's by-name fake and `jfl-lang-java`'s
//! `JavaResolver`.

use core::fmt;

use jfl_domain::{ByteRange, FileSummary, Language, ReferenceSite};

use crate::queries::snapshot::{Hit, Lookup, Outcome};
use crate::syntax_indexer::SiteSyntax;

/// What a file's language decides about it when the name tables are built: kept per file, so a
/// generation's update asks again only for the files that changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileFacts {
    /// Its types may hold members its summary lacks (Java: Lombok rewrites the classes it
    /// annotates), so a member lookup through them also says "outside the index".
    pub generated: bool,
    /// It uses a known source generator (Java: an annotation processor), whose output is not in
    /// the view: references are then incomplete (`GeneratedSourcesUnknown`).
    pub processor: bool,
}

impl FileFacts {
    /// What a file of a language with no resolver is taken to be: both, so that every answer
    /// that reads it is less complete, never more.
    pub const UNKNOWN: Self = Self {
        generated: true,
        processor: true,
    };
}

/// Where the uses of a target can be, by its language's access rules alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    /// Any file of the view.
    View,
    /// Only the target's own file (Java: a `private` member, JLS 6.6.1).
    File,
    /// Only files of the target's package (Java: package-private access, JLS 6.6.1).
    Package,
}

/// One language's name resolution. Every method is a pure function of its arguments: a lookup
/// that spends the [`Lookup`]'s budget, or a reading of a file's text.
pub trait NameResolver: Send + Sync + fmt::Debug {
    /// The language whose names it resolves.
    fn language(&self) -> Language;

    /// What the language decides about the file `summary` summarises ([`FileFacts`]).
    fn facts(&self, summary: &FileSummary) -> FileFacts;

    /// Whether `site` (of a file whose text is `text`) has a shape [`NameResolver::prove`] could
    /// prove: a filter before the indexer's parse, never evidence.
    fn provable(&self, site: &ReferenceSite, text: &str) -> bool;

    /// What the name at `site` of `file` binds to by the language's scope rules, which rank
    /// candidates: the queries admit an `Exact` or `Overloads` from here only as `possible`
    /// (`queries::admit`). At most `cap` candidates of an unknown receiver are listed.
    fn resolve_site(
        &self,
        lookup: &Lookup<'_>,
        file: u32,
        text: &str,
        site: &ReferenceSite,
        cap: usize,
    ) -> Outcome;

    /// The declaration `site` of `file` binds to, proved from the syntax tree around it
    /// (`syntax`) and the tables; `None` when it is not proved. What the queries answer `exact`.
    fn prove(
        &self,
        lookup: &Lookup<'_>,
        file: u32,
        site: &ReferenceSite,
        syntax: &SiteSyntax,
    ) -> Option<Hit>;

    /// Where the uses of `target` can be ([`Reach`]).
    fn reach(&self, lookup: &Lookup<'_>, target: Hit) -> Reach;

    /// Whether `site` may use `target` as far as its shape and argument count tell, with no name
    /// resolution: `false` only when the language cannot bind it there.
    fn may_use(&self, lookup: &Lookup<'_>, target: Hit, site: &ReferenceSite) -> bool;

    /// Whether `target` may be used without its name being written (an implicit call), which no
    /// list of sites can hold.
    fn implicit_uses(&self, lookup: &Lookup<'_>, target: Hit) -> bool;

    /// Whether the qualified name or call starting at byte `start` of `text` has `this` as its
    /// receiver.
    fn receiver_is_this(&self, text: &str, start: usize) -> bool;

    /// The ranges within `range` of `text` that spell the identifier `name` (outside comments).
    fn identifiers(&self, text: &str, range: ByteRange, name: &str) -> Vec<ByteRange>;

    /// The words of a documentation comment (`comment`, markers included), as hover shows them.
    fn documentation(&self, comment: &str) -> String;
}

/// The resolvers of every language the view indexes: what the queries hold.
pub trait NameResolvers: Send + Sync + fmt::Debug {
    /// `language`'s resolver, `None` when none is wired.
    fn resolver(&self, language: Language) -> Option<&dyn NameResolver>;

    /// [`NameResolver::facts`] by the resolver of `summary`'s language; [`FileFacts::UNKNOWN`]
    /// when none is wired.
    fn facts(&self, summary: &FileSummary) -> FileFacts {
        self.resolver(summary.language())
            .map_or(FileFacts::UNKNOWN, |r| r.facts(summary))
    }
}

/// One resolver is the set of its one language.
///
/// Pinned by: `resolver::tests::should_route_a_language_to_its_resolver_when_one_resolver_is_the_set`.
impl<R: NameResolver> NameResolvers for R {
    fn resolver(&self, language: Language) -> Option<&dyn NameResolver> {
        (language == self.language()).then_some(self as &dyn NameResolver)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jfl_domain::SummaryBuilder;

    /// A Java resolver that only says what a file is.
    #[derive(Debug)]
    struct Facts;

    impl NameResolver for Facts {
        fn language(&self) -> Language {
            Language::Java
        }

        fn facts(&self, _: &FileSummary) -> FileFacts {
            FileFacts {
                generated: false,
                processor: true,
            }
        }

        fn provable(&self, _: &ReferenceSite, _: &str) -> bool {
            false
        }

        fn resolve_site(
            &self,
            _: &Lookup<'_>,
            _: u32,
            _: &str,
            _: &ReferenceSite,
            _: usize,
        ) -> Outcome {
            Outcome::Unknown
        }

        fn prove(&self, _: &Lookup<'_>, _: u32, _: &ReferenceSite, _: &SiteSyntax) -> Option<Hit> {
            None
        }

        fn reach(&self, _: &Lookup<'_>, _: Hit) -> Reach {
            Reach::View
        }

        fn may_use(&self, _: &Lookup<'_>, _: Hit, _: &ReferenceSite) -> bool {
            true
        }

        fn implicit_uses(&self, _: &Lookup<'_>, _: Hit) -> bool {
            true
        }

        fn receiver_is_this(&self, _: &str, _: usize) -> bool {
            false
        }

        fn identifiers(&self, _: &str, _: ByteRange, _: &str) -> Vec<ByteRange> {
            Vec::new()
        }

        fn documentation(&self, comment: &str) -> String {
            comment.to_owned()
        }
    }

    #[test]
    fn should_route_a_language_to_its_resolver_when_one_resolver_is_the_set() {
        // given
        let set = Facts;
        let summary = SummaryBuilder::new(Language::Java).finish();
        // when
        let facts = NameResolvers::facts(&set, &summary);
        // then
        assert_eq!(
            facts,
            FileFacts {
                generated: false,
                processor: true,
            }
        );
        assert!(Language::ALL.iter().all(|language| {
            set.resolver(*language)
                .is_some_and(|r| r.language() == *language)
                == (*language == Language::Java)
        }));
    }
}
