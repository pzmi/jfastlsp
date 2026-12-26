//! [`ByNameResolver`]: a `NameResolver` that knows no language's scope rules. Every site is a
//! receiver of unknown type, so its candidates are every declaration of its name in the tables
//! (capped), never one proved; it proves nothing, filters no site out of a references scan, and
//! says every target may be used without its name, and every file's facts are
//! [`FileFacts::UNKNOWN`] (members it may lack, a generator it may run), so it knows none by name. It reads no text's
//! syntax: every type use is unsure, no file's declared names are plain, no creation is known to
//! open no class body and no two methods are proved to take the same parameters, and no site is
//! placed in a type's header. It reads imports by their names alone, whatever kind they are: an
//! import with a segment of the name may name it, and one of a declaring type's names, of
//! something inside it, or of its package imports it. What a resolver may say when it knows
//! nothing: never wrong, and never complete.
//!
//! Pinned by the `name_resolver` contract suite (`contracts::name_resolver::tests`).

use jfl_application::queries::snapshot::{Hit, Lookup, Outcome, Subtype};
use jfl_application::resolver::{
    Clause, FileFacts, Generator, NameResolver, Proof, Reach, TypeUses,
};
use jfl_application::scope_facts::SiteSyntax;
use jfl_domain::{ByteOffset, ByteRange, FileSummary, Language, RefShape, ReferenceSite};

/// Resolution by name alone, for `language`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ByNameResolver {
    language: Language,
}

impl ByNameResolver {
    /// A resolver by name for `language`'s files.
    #[must_use]
    pub const fn new(language: Language) -> Self {
        Self { language }
    }
}

/// Whether `c` may be part of an identifier, for [`ByNameResolver`]'s plain reading of a text.
fn word(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$'
}

impl NameResolver for ByNameResolver {
    fn language(&self) -> Language {
        self.language
    }

    fn facts(&self, _: &FileSummary) -> FileFacts {
        FileFacts::UNKNOWN
    }

    fn pass_on_none(&self) -> &'static [&'static str] {
        &[]
    }

    fn generators(&self) -> &'static [(&'static str, Generator)] {
        &[]
    }

    fn provable(
        &self,
        _: &Lookup<'_>,
        _: u32,
        sites: &[ReferenceSite],
        _: &str,
        _: Option<Hit>,
    ) -> Vec<bool> {
        vec![false; sites.len()]
    }

    fn resolve_site(
        &self,
        lookup: &Lookup<'_>,
        file: u32,
        _: &str,
        site: &ReferenceSite,
        cap: usize,
    ) -> Outcome {
        let Some(f) = lookup.file(file) else {
            return Outcome::Unknown;
        };
        if !lookup.step() {
            return Outcome::Unknown;
        }
        let all = lookup.declarations_named(f.summary.str(site.name));
        Outcome::Receiver {
            hits: all.iter().take(cap).copied().collect(),
            capped: all.len() > cap,
            method_ref: site.shape == RefShape::MethodRef,
        }
    }

    fn prove(&self, _: &Lookup<'_>, _: u32, _: &ReferenceSite, _: &SiteSyntax) -> Option<Proof> {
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

    fn heirs(&self, _: &Lookup<'_>, _: Hit) -> Option<jfl_application::resolver::Heirs> {
        None
    }

    fn names_a_known_type(&self, _: &Lookup<'_>, _: Subtype, _: &str) -> bool {
        false
    }

    fn receiver_is_this(&self, _: &str, _: usize) -> bool {
        false
    }

    fn identifiers(&self, text: &str, range: ByteRange, name: &str) -> Vec<ByteRange> {
        let (Ok(start), Ok(end)) = (
            usize::try_from(range.start().get()),
            usize::try_from(range.end().get()),
        ) else {
            return Vec::new();
        };
        let Some(region) = text.get(start..end) else {
            return Vec::new();
        };
        if name.is_empty() {
            return Vec::new();
        }
        region
            .match_indices(name)
            .filter(|&(at, _)| {
                let before = region.get(..at).and_then(|b| b.chars().next_back());
                let after = region
                    .get(at.saturating_add(name.len())..)
                    .and_then(|a| a.chars().next());
                !before.is_some_and(word) && !after.is_some_and(word)
            })
            .filter_map(|(at, _)| {
                let from = u32::try_from(start.checked_add(at)?).ok()?;
                let to = from.checked_add(u32::try_from(name.len()).ok()?)?;
                ByteRange::new(ByteOffset::new(from), ByteOffset::new(to)).ok()
            })
            .collect()
    }

    fn documentation(&self, comment: &str) -> String {
        comment.to_owned()
    }

    fn opens_class_body(&self, _: &str, _: usize) -> Option<bool> {
        None
    }

    fn type_uses(&self, _: &str) -> Box<dyn TypeUses> {
        Box::new(Unplain)
    }

    fn same_parameters(&self, _: &Lookup<'_>, _: Hit, _: Hit) -> bool {
        false
    }

    fn in_type_header(&self, _: &SiteSyntax, _: ByteRange) -> bool {
        false
    }

    fn imports_naming(&self, summary: &FileSummary, name: &str) -> Vec<ByteRange> {
        summary
            .imports()
            .iter()
            .flat_map(|import| {
                let qualifiers = summary.str(import.name).rsplit('.').skip(1);
                qualifiers.filter(|s| *s == name).map(|_| import.range)
            })
            .collect()
    }

    fn imports_type(&self, summary: &FileSummary, declaring: &[String], package: &str) -> bool {
        summary.imports().iter().any(|import| {
            let name = summary.str(import.name);
            name == package
                || declaring.iter().any(|qualified| {
                    name.strip_prefix(qualified.as_str())
                        .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
                })
        })
    }
}

/// [`ByNameResolver`]'s reading of a file's code: nothing in it is plain.
#[derive(Debug, Clone, Copy)]
struct Unplain;

impl TypeUses for Unplain {
    fn supertype_clause(&self, _: usize) -> Clause {
        Clause::Unsure
    }

    fn declared_names(&self) -> Option<Vec<ByteRange>> {
        None
    }

    fn opens_brace(&self, _: usize, _: usize) -> bool {
        true
    }
}
