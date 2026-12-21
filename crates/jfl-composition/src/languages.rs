//! The syntax indexers and the name resolvers by language (IDX-17): the one place that names
//! each indexed language's adapters. The view service reaches the indexers as one
//! [`SyntaxIndexers`](jfl_application::SyntaxIndexers) set and routes each file to its language's
//! (`jfl_application::languages`).
//!
//! With Java the only indexed language, the set is the Java adapter itself (every
//! [`SyntaxIndexer`](jfl_application::SyntaxIndexer) is the set of its one language). A second
//! language replaces [`Indexers`] by a struct holding one indexer per language, whose
//! `SyntaxIndexers` methods `match` on the [`Language`](jfl_domain::Language) and call that
//! language's adapter; [`indexers`] builds it, and the test below fails until every language of
//! the registry has one.
//!
//! The resolvers (IDX-17's second slice) sit beside them: the queries reach them as one
//! [`NameResolvers`](jfl_application::NameResolvers) set, held by the query cache, which routes
//! each file to its summary's language; with Java the only one, the set is `jfl-lang-java`'s
//! [`JavaResolver`] (every [`NameResolver`](jfl_application::NameResolver) is the set of its one
//! language), and a second language replaces [`resolvers`]'s value by a struct whose `resolver`
//! method `match`es on the language. Each set has its test below.
//!
//! The daemon's syntax diagnostics (`daemon::diagnostics`) take their indexer from here too, as
//! `Indexers<()>`, and call it on their own thread through [`index_blocking`], which routes by
//! language as the set does: the coordinator classifies each open document by its name
//! (`jfl_application::languages`), and a document no indexed language reads is not parsed at all
//! (IDX-17's third slice). A second language adds its arm to [`index_blocking`]'s `match`, which
//! fails to compile until it does.

use std::sync::Arc;

use jfl_adapter_java::{Grammar, GrammarSpec, JavaIndexer};
use jfl_application::NameResolvers;
use jfl_application::syntax_indexer::{Indexed, SyntaxIndexError};
use jfl_domain::Language;
use jfl_lang_java::JavaResolver;

/// Every indexed language's indexer, its blocking jobs on `P` (`()` for a caller that runs each
/// parse on its own thread).
pub type Indexers<P> = JavaIndexer<P>;

/// The indexers the daemon serves with, their parses on `pool`. Fails only when a grammar cannot
/// be loaded (a build of the wrong ABI), which the daemon reports and does not start past.
///
/// Pinned by: `languages::tests::should_wire_an_indexer_for_every_indexed_language_when_built`.
pub fn indexers<P>(pool: P) -> Result<Indexers<P>, String> {
    let java = Grammar::new(&GrammarSpec::orchard()).map_err(|e| e.to_string())?;
    Ok(JavaIndexer::new(java, pool))
}

/// `bytes` indexed on the caller's thread by `language`'s indexer of `indexers`: the blocking
/// form of [`SyntaxIndexers::index`](jfl_application::SyntaxIndexers::index), for a caller that
/// runs each parse on its own thread (the daemon's syntax diagnostics, their benchmark).
///
/// Pinned by: `languages::tests::should_index_by_the_language_when_the_blocking_form_is_called`.
///
/// # Errors
///
/// The indexer's refusal of the text, as [`SyntaxIndexError`].
pub fn index_blocking(
    indexers: &Indexers<()>,
    language: Language,
    bytes: &[u8],
) -> Result<Indexed, SyntaxIndexError> {
    match language {
        Language::Java => indexers.index_blocking(bytes),
    }
}

/// Every indexed language's name resolver, as the query cache holds them
/// ([`jfl_application::QueryCache::new`]).
///
/// Pinned by: `languages::tests::should_wire_a_resolver_for_every_indexed_language_when_built`.
#[must_use]
pub fn resolvers() -> Arc<dyn NameResolvers> {
    Arc::new(JavaResolver::new())
}

#[cfg(test)]
mod tests {
    use jfl_application::{INDEXED_LANGUAGES, SyntaxIndexers};
    use jfl_testkit::exec::InlinePool;

    use super::*;

    #[test]
    fn should_wire_an_indexer_for_every_indexed_language_when_built() {
        // given
        let set = indexers(InlinePool).unwrap();
        // when
        let unwired: Vec<&str> = INDEXED_LANGUAGES
            .iter()
            .filter(|indexed| set.key_inputs(indexed.language).is_none())
            .map(|indexed| indexed.language.name())
            .collect();
        // then
        assert_eq!(unwired, Vec::<&str>::new());
    }

    #[test]
    fn should_index_by_the_language_when_the_blocking_form_is_called() {
        // given: Java text with one syntax error
        let set = indexers(()).unwrap();
        let text = b"class A { int x = 1 }\n";
        // when
        let indexed = index_blocking(&set, Language::Java, text).unwrap();
        // then: Java's indexer read it
        assert_eq!(indexed.summary.language(), Language::Java);
        assert_eq!(indexed.diagnostics.len(), 1, "{:?}", indexed.diagnostics);
    }

    #[test]
    fn should_wire_a_resolver_for_every_indexed_language_when_built() {
        // given
        let set = resolvers();
        // when
        let unwired: Vec<&str> = INDEXED_LANGUAGES
            .iter()
            .filter(|indexed| {
                set.resolver(indexed.language)
                    .is_none_or(|r| r.language() != indexed.language)
            })
            .map(|indexed| indexed.language.name())
            .collect();
        // then
        assert_eq!(unwired, Vec::<&str>::new());
    }
}
