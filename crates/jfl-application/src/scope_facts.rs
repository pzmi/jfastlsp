//! The scope facts (IDX-24): what a language's indexer reads from the syntax tree around one
//! reference site, for that language's resolver to prove a binding from
//! ([`SyntaxIndexer::site_syntax`](crate::syntax_indexer::SyntaxIndexer::site_syntax),
//! [`NameResolver::prove`](crate::resolver::NameResolver::prove)).
//!
//! **Their home, and why here.** The indexer that writes them (`jfl-adapter-java`) and the
//! resolver that reads them (`jfl-lang-java`) are adapters, which never name each other (plan
//! §6.3), so the vocabulary lives where both see it. It is a language-tagged [`SiteSyntax`]
//! whose payload is the language's own ([`java`] for Java): the queries carry it from the indexer
//! to the resolver of the same language and never open it, and what they need to know of a site
//! they ask the resolver ([`NameResolver::in_type_header`](crate::resolver::NameResolver::in_type_header)).
//!
//! Rejected: `jfl-domain`, which would make a Java frame vocabulary part of the pure summary
//! vocabulary that IDX-23 makes language-neutral; and a neutral frame vocabulary shared by every
//! language, which one language cannot show the shape of (a second language's resolver decides
//! what is common, and promotes it then).
//!
//! `#[non_exhaustive]`, so a reader in another crate (a resolver, the contract suite) already
//! says what it does with another language's facts: a resolver proves nothing from them.

pub mod java;

/// The syntax tree's facts about one reference site, in its language's shape.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SiteSyntax {
    /// A Java site's facts, written by Java's indexer and read by Java's resolver.
    Java(java::JavaSiteSyntax),
}
