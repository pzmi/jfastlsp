//! Java's name resolution (IDX-17's second slice): the JLS rules the queries bind a Java name
//! by, behind `jfl-application`'s `NameResolver` port. Role: adapter, with no grants (the
//! owner's option (a), 2026-12-21): it depends on `jfl-domain` and `jfl-application` only, reads
//! nothing but the tables and texts it is handed, and composition wires it beside the Java
//! indexer (`jfl-composition`'s `languages` module).
//!
//! It holds the rules apart from the tree-sitter grammar (`jfl-adapter-java`): no C is built for
//! it, and the scope facts a proof reads (`SiteSyntax`) come from the indexer through the query.
//!
//! - `resolve`: the scope rules (which rank candidates) and the member walks;
//! - `resolve::prove`: the syntax-tree resolver, the allowlist of `exact`;
//! - `scan`: Java's lexical rules over a file's text (comments, literals, text blocks, `$` in
//!   identifiers, Javadoc's words);
//! - `references`: a references query's rules (shapes, arities, access, implicit uses);
//! - [`JavaResolver`]: the port's implementation over them, and `JavaCode`, its reading of a
//!   file's type uses for the implementations query (`scan::Code`).
//!
//! Moved as they were from `jfl-application`'s `queries` module; their behaviour is pinned by the
//! same tests, moved beside them (`tests/queries.rs`, the unit tests) and by `jfl-composition`'s
//! `tests/definitions/` (javac's bindings of the fixture projects).

use jfl_application::queries::snapshot::{Hit, Lookup, Outcome};
use jfl_application::resolver::{Clause, FileFacts, NameResolver, Reach, TypeUses};
use jfl_application::syntax_indexer::SiteSyntax;
use jfl_domain::{
    ByteOffset, ByteRange, FileSummary, Language, Modifiers, RefShape, ReferenceSite,
};

mod references;
mod resolve;
mod scan;

use resolve::Resolver;

/// Java's [`NameResolver`]: the rules of `resolve`, `resolve::prove`, `scan` and `references`.
///
/// Pinned by: `tests/contract.rs` (the `name_resolver` contract suite), `tests/queries.rs` and
/// `jfl-composition`'s `tests/definitions/` (against javac).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct JavaResolver;

impl JavaResolver {
    /// The resolver.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

/// Whether `site` has a shape the syntax-tree resolver's allowlist can prove: a bare name or
/// call, a type, an annotation or an instance creation, or a qualified name or call whose
/// receiver is `this`. A filter before the parse, never evidence: when the text scanner misreads a
/// receiver (a comment between `this` and the dot) the site is only left unproved.
///
/// Pinned by: `jfl-composition`'s `tests/definitions/main.rs` (the floors of proved sites).
fn provable(site: &ReferenceSite, text: &str) -> bool {
    match site.shape {
        RefShape::Name
        | RefShape::Call
        | RefShape::TypeUse
        | RefShape::Annotation
        | RefShape::New => true,
        RefShape::QualifiedName | RefShape::QualifiedCall => {
            usize::try_from(site.range.start().get())
                .is_ok_and(|start| scan::before(text, start) == scan::Before::This)
        }
        RefShape::MethodRef => false,
    }
}

impl NameResolver for JavaResolver {
    fn language(&self) -> Language {
        Language::Java
    }

    fn facts(&self, summary: &FileSummary) -> FileFacts {
        resolve::facts(summary)
    }

    fn provable(&self, site: &ReferenceSite, text: &str) -> bool {
        provable(site, text)
    }

    fn resolve_site(
        &self,
        lookup: &Lookup<'_>,
        file: u32,
        text: &str,
        site: &ReferenceSite,
        cap: usize,
    ) -> Outcome {
        Resolver(lookup).resolve_site(file, text, site, cap)
    }

    fn prove(
        &self,
        lookup: &Lookup<'_>,
        file: u32,
        site: &ReferenceSite,
        syntax: &SiteSyntax,
    ) -> Option<Hit> {
        Resolver(lookup).prove(file, site, syntax)
    }

    fn reach(&self, lookup: &Lookup<'_>, target: Hit) -> Reach {
        match lookup.decl(target) {
            Some(d) if d.modifiers.contains(Modifiers::PRIVATE) => Reach::File,
            Some(d) if references::package_private(lookup.snapshot(), target, d) => Reach::Package,
            _ => Reach::View,
        }
    }

    fn may_use(&self, lookup: &Lookup<'_>, target: Hit, site: &ReferenceSite) -> bool {
        lookup
            .decl(target)
            .is_none_or(|d| references::compatible(&Resolver(lookup), target, d, site))
    }

    fn implicit_uses(&self, lookup: &Lookup<'_>, target: Hit) -> bool {
        lookup
            .decl(target)
            .is_none_or(|d| references::implicit(&Resolver(lookup), target, d))
    }

    fn receiver_is_this(&self, text: &str, start: usize) -> bool {
        scan::before(text, start) == scan::Before::This
    }

    fn identifiers(&self, text: &str, range: ByteRange, name: &str) -> Vec<ByteRange> {
        scan::identifiers(text, range, name)
    }

    fn documentation(&self, comment: &str) -> String {
        scan::javadoc_words(comment)
    }

    fn opens_class_body(&self, text: &str, name_end: usize) -> Option<bool> {
        scan::opens_class_body(text, name_end)
    }

    fn type_uses(&self, text: &str) -> Box<dyn TypeUses> {
        Box::new(JavaCode(scan::Code::new(text)))
    }

    fn same_parameters(&self, lookup: &Lookup<'_>, a: Hit, b: Hit) -> bool {
        Resolver(lookup).same_parameters(a, b, 0)
    }
}

/// A Java file's code for the implementations query ([`TypeUses`]): `scan::Code`'s readings, its
/// byte offsets as ranges. An offset past `u32` reads as unsure, never as no.
///
/// Pinned by: `scan::tests` (the readings) and `tests/contract.rs` (the port's cases).
struct JavaCode(scan::Code);

/// The range `from..to`, if both offsets fit.
fn byte_range(from: usize, to: usize) -> Option<ByteRange> {
    let at = |o: usize| u32::try_from(o).ok().map(ByteOffset::new);
    ByteRange::new(at(from)?, at(to)?).ok()
}

impl TypeUses for JavaCode {
    fn supertype_clause(&self, start: usize) -> Clause {
        match self.0.supertype_clause(start) {
            scan::Clause::No => Clause::No,
            scan::Clause::Of(from, to) => byte_range(from, to).map_or(Clause::Unsure, Clause::Of),
            scan::Clause::Unsure => Clause::Unsure,
        }
    }

    fn declared_names(&self) -> Option<Vec<ByteRange>> {
        self.0
            .declared_names()?
            .into_iter()
            .map(|(from, to)| byte_range(from, to))
            .collect()
    }

    fn opens_brace(&self, from: usize, to: usize) -> bool {
        self.0.opens_brace(from, to)
    }
}
