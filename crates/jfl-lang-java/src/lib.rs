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
//! - `lent`: whether a type below a method's own lends it to another supertype;
//! - `processors`: which annotation processor a file uses, and what the code it writes may use;
//! - [`jdk`]: the names of some types of the JDK, from a table that is shipped (nothing asks it yet: PROJ-07);
//! - [`JavaResolver`]: the port's implementation over them, and `JavaCode`, its reading of a
//!   file's type uses for the implementations query (`scan::Code`).
//!
//! Moved as they were from `jfl-application`'s `queries` module; their behaviour is pinned by the
//! same tests, moved beside them (`tests/queries.rs`, the unit tests) and by `jfl-composition`'s
//! `tests/definitions/` (javac's bindings of the fixture projects).

use std::collections::BTreeMap;

use jfl_application::library_names::LibraryNames;
use jfl_application::queries::snapshot::{Hit, Lookup, Outcome, Subtype};
use jfl_application::resolver::{
    Accessed, AccessorNames, Clause, FileFacts, Generator, Heirs, NameResolver, OfValue, Proof,
    Reach, TypeUses,
};
use jfl_application::scope_facts::SiteSyntax;
use jfl_application::scope_facts::java::Around;
use jfl_domain::{
    ByteOffset, ByteRange, DeclId, FileSummary, Language, Modifiers, RefShape, ReferenceSite,
};

mod denoted;
pub mod jdk;
mod lent;
mod processors;
mod references;
mod resolve;
mod scan;

use resolve::prove::Wanted;
use resolve::{Member, Resolver};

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

/// What the tables are asked for a site: the same for every site of a file that asks the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Question<'a> {
    /// [`Resolver::may_be_member`].
    Member {
        name: &'a str,
        member: Member,
        arity: Option<u8>,
        this: bool,
    },
    /// [`Resolver::may_be_type`].
    Type {
        name: &'a str,
        /// The innermost type whose body the site is in.
        within: Option<DeclId>,
    },
    /// [`Resolver::may_be_type_before_dot`].
    BeforeDot {
        name: &'a str,
        /// The innermost type whose body the site is in.
        within: Option<DeclId>,
    },
    /// [`Resolver::may_have_behind_field`].
    BehindField {
        /// The innermost type whose body the site is in.
        within: Option<DeclId>,
        value: &'a str,
        /// Whether the site has `this` before the value.
        this: bool,
        name: &'a str,
        member: Member,
        arity: Option<u8>,
    },
    /// [`Resolver::may_have`] of the type that a value's own text says it has.
    BehindMade {
        written: &'a str,
        name: &'a str,
        member: Member,
        arity: Option<u8>,
    },
    /// [`Resolver::may_have`] of a type that the file writes before the variable `value`.
    Behind {
        value: &'a str,
        name: &'a str,
        member: Member,
        arity: Option<u8>,
    },
    /// [`Resolver::may_lead_behind_a_call`].
    BehindCall {
        name: &'a str,
        arity: u8,
        /// Whether that call may be `build()`.
        build: bool,
    },
}

/// The text that is read for a value's type at the price of one lookup, in bytes.
const TEXT_A_STEP: usize = 16 * 1024;

/// Whether each of `sites` has a shape the syntax-tree resolver's allowlist can prove, and the tables something it
/// may be proved to be: a bare name or call, or one behind `this`, of a member that a type of the file has or an
/// import names; one before a dot that may be a type's instead; a type, an annotation or an instance creation of a name that may be a type's; a qualified name or call
/// whose receiver is such a name, or a field or another variable of a type that has the member, or `new T(…)` or `((T) o)` of one, which is what is `wanted`; a type that an import names. Or what may lead there ([`Resolver::accessed`]), where that is `wanted`. A filter before the parse, never evidence: when the
/// text scanner misreads a receiver (a comment between `this` and the dot) the site is only left unproved.
///
/// Each question is asked of the tables once, and each site is one lookup more, so a file costs one budget at most and
/// reads the deadline on the way.
///
/// Pinned by: `resolve::tests::should_ask_once_for_all_sites_when_they_ask_the_same_of_a_file`,
/// `resolve::tests::should_stop_reading_the_text_when_many_values_have_a_member_of_one_name`, and
/// `jfl-composition`'s `tests/definitions/main.rs` (the floors of proved sites).
fn provable(
    resolver: &Resolver<'_, '_>,
    file: u32,
    sites: &[ReferenceSite],
    text: &str,
    wanted: Wanted,
) -> Vec<bool> {
    let bodies = resolver.bodies(file, text);
    let mut known = BTreeMap::new();
    let mut types: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    let mut answers = Vec::with_capacity(sites.len());
    for site in sites {
        let mut ask = |question| {
            *known.entry(question).or_insert_with(|| match question {
                Question::Member {
                    name,
                    member,
                    arity,
                    this,
                } => {
                    (wanted.proves() && resolver.may_be_member(file, name, member, arity, this))
                        || resolver.may_lead_around(file, name, member, arity, wanted)
                }
                Question::Type { name, within } => resolver.may_be_type(file, name, within),
                Question::BeforeDot { name, within } => {
                    resolver.may_be_type_before_dot(file, name, within)
                }
                Question::BehindField {
                    within,
                    value,
                    this,
                    name,
                    member,
                    arity,
                } => {
                    let (value, member) = ((value, this), (name, member, arity));
                    resolver.may_have_behind_field(file, within, value, member, wanted)
                }
                Question::BehindMade {
                    written,
                    name,
                    member,
                    arity,
                } => resolver.may_have(written, name, member, arity, wanted),
                Question::BehindCall { name, arity, build } => {
                    resolver.may_lead_behind_a_call(file, name, arity, build, wanted)
                }
                Question::Behind {
                    value,
                    name,
                    member,
                    arity,
                } => {
                    let types = types.entry(value).or_insert_with(|| {
                        // Each value reads the text again, so the text is paid for: none is read once the budget is spent.
                        let paid = (0..=text.len() / TEXT_A_STEP).all(|_| resolver.step());
                        if paid {
                            scan::types_of(text, value)
                        } else {
                            Vec::new()
                        }
                    });
                    let mut types = types.iter();
                    types.any(|written| resolver.may_have(written, name, member, arity, wanted))
                }
            })
        };
        let provable = resolver.step()
            && match question(resolver, file, site, text, &bodies) {
                Err(provable) => provable,
                Ok(question @ Question::Member { name, .. }) if before_dot(site, text) => {
                    let within = body_around(resolver, file, &bodies, site);
                    ask(question) || ask(Question::BeforeDot { name, within })
                }
                Ok(
                    question @ Question::BeforeDot {
                        name: value,
                        within,
                    },
                ) if matches!(
                    site.shape,
                    RefShape::QualifiedName | RefShape::QualifiedCall
                ) =>
                {
                    let name = resolver.file(file).map_or("", |f| f.summary.str(site.name));
                    let (member, arity) = (kind_of(site), arity_of(site));
                    let made = Question::BehindMade {
                        written: value,
                        name,
                        member,
                        arity,
                    };
                    // Of a call on a type only its accessors are asked, where nothing is proved.
                    let on_type = if wanted.proves() { question } else { made };
                    // What may be a field's name is passed over where nothing is proved.
                    ask(on_type)
                        || (wanted.leads() && ask(made))
                        || ask(Question::BehindField {
                            within,
                            value,
                            this: false,
                            name,
                            member,
                            arity,
                        })
                        || ask(Question::Behind {
                            value,
                            name,
                            member,
                            arity,
                        })
                }
                Ok(question) => ask(question),
            };
        let provable = provable
            || (wanted.leads() && behind_call(resolver, file, site, text).is_some_and(&mut ask));
        // An answer the budget or the deadline cut is none.
        answers.push(provable || resolver.left() == 0);
    }
    answers
}

/// What decides whether `site` may lead somewhere from behind a call, where it is a call there.
fn behind_call<'a>(
    resolver: &'a Resolver<'_, '_>,
    file: u32,
    site: &ReferenceSite,
    text: &str,
) -> Option<Question<'a>> {
    if site.shape != RefShape::QualifiedCall {
        return None;
    }
    let start = usize::try_from(site.range.start().get()).ok()?;
    let call = scan::may_follow_a_call(text, start)?;
    Some(Question::BehindCall {
        name: resolver.file(file)?.summary.str(site.name),
        arity: site.arity.0,
        build: call == scan::Call::Build,
    })
}

/// The innermost type of [`Resolver::bodies`] that has `site` in its body: the last whose body starts before the site,
/// or the first around that one which ends after it.
fn body_around(
    resolver: &Resolver<'_, '_>,
    file: u32,
    bodies: &[(ByteOffset, DeclId)],
    site: &ReferenceSite,
) -> Option<DeclId> {
    let after = bodies.partition_point(|(start, _)| *start <= site.range.start());
    let (_, last) = bodies.get(after.checked_sub(1)?)?;
    let mut around = resolver.types_around(file, Some(*last)).into_iter();
    around.find(|&decl| {
        let declared = resolver.decl(Hit { file, decl });
        declared.is_some_and(|d| site.range.end() <= d.range.end())
    })
}

/// Whether `site` is a bare name before a dot. A comment between them hides it: the site is then only asked less.
fn before_dot(site: &ReferenceSite, text: &str) -> bool {
    let end = usize::try_from(site.range.end().get()).ok();
    let after = end.and_then(|end| text.get(end..)).unwrap_or("");
    site.shape == RefShape::Name && after.trim_start().starts_with('.')
}

/// The kind of member that `site` names, if any.
const fn kind_of(site: &ReferenceSite) -> Member {
    match site.shape {
        RefShape::Call | RefShape::QualifiedCall => Member::Method,
        _ => Member::Field,
    }
}

/// How many arguments `site` gives, if it calls.
fn arity_of(site: &ReferenceSite) -> Option<u8> {
    site.shape.has_arity().then_some(site.arity.0)
}

/// What decides whether `site` is [`provable`], or the answer where no question of the file does.
fn question<'a>(
    resolver: &'a Resolver<'_, '_>,
    file: u32,
    site: &ReferenceSite,
    text: &'a str,
    bodies: &[(ByteOffset, DeclId)],
) -> Result<Question<'a>, bool> {
    let name = resolver.file(file).ok_or(false)?.summary.str(site.name);
    let within = || body_around(resolver, file, bodies, site);
    let member = |this| Question::Member {
        name,
        member: kind_of(site),
        arity: arity_of(site),
        this,
    };
    match site.shape {
        RefShape::Name | RefShape::Call => Ok(member(false)),
        RefShape::TypeUse | RefShape::Annotation | RefShape::New => Ok(Question::Type {
            name,
            within: within(),
        }),
        RefShape::QualifiedName | RefShape::QualifiedCall => {
            if let Some(imported) = resolver.in_import(file, site) {
                return Err(imported);
            }
            let start = usize::try_from(site.range.start().get()).map_err(|_| false)?;
            match scan::before(text, start) {
                scan::Before::This => Ok(member(true)),
                scan::Before::Ident { start, end }
                    if scan::before(text, start) == scan::Before::Nothing =>
                {
                    let name = text.get(start..end).ok_or(false)?;
                    Ok(Question::BeforeDot {
                        name,
                        within: within(),
                    })
                }
                scan::Before::Ident { start, end }
                    if scan::before(text, start) == scan::Before::This =>
                {
                    Ok(Question::BehindField {
                        within: within(),
                        value: text.get(start..end).ok_or(false)?,
                        this: true,
                        name,
                        member: kind_of(site),
                        arity: arity_of(site),
                    })
                }
                scan::Before::Other => {
                    let written = scan::type_of_value(text, start).ok_or(false)?;
                    Ok(Question::BehindMade {
                        written,
                        name,
                        member: kind_of(site),
                        arity: arity_of(site),
                    })
                }
                _ => Err(false),
            }
        }
        RefShape::MethodRef => Err(false),
    }
}

impl NameResolver for JavaResolver {
    fn language(&self) -> Language {
        Language::Java
    }

    fn facts(&self, summary: &FileSummary) -> FileFacts {
        processors::facts(summary)
    }

    fn pass_on_none(&self) -> &'static [&'static str] {
        &processors::PASS_ON_NONE
    }

    fn generators(&self) -> &'static [(&'static str, Generator)] {
        &processors::PROCESSOR_PACKAGES
    }

    fn provable(
        &self,
        lookup: &Lookup<'_>,
        file: u32,
        sites: &[ReferenceSite],
        text: &str,
        target: Option<Hit>,
    ) -> Vec<bool> {
        let wanted = target.map_or(Wanted::Any, Wanted::UsesOf);
        provable(&Resolver(lookup), file, sites, text, wanted)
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

    fn may_fit(
        &self,
        lookup: &Lookup<'_>,
        libraries: &LibraryNames,
        (file, text): (u32, &str),
        site: &ReferenceSite,
        outcome: &Outcome,
    ) -> bool {
        Resolver(lookup).may_fit(libraries, (file, text), site, outcome)
    }

    fn library_types(&self, summary: &FileSummary) -> Vec<String> {
        resolve::library::types_of(summary)
    }

    fn prove(
        &self,
        lookup: &Lookup<'_>,
        file: u32,
        site: &ReferenceSite,
        syntax: &SiteSyntax,
    ) -> Option<Proof> {
        let SiteSyntax::Java(syntax) = syntax else {
            return None;
        };
        Resolver(lookup).prove(file, site, syntax)
    }

    fn accessed(
        &self,
        lookup: &Lookup<'_>,
        file: u32,
        site: &ReferenceSite,
        syntax: &SiteSyntax,
    ) -> Option<Accessed> {
        let SiteSyntax::Java(syntax) = syntax else {
            return None;
        };
        Resolver(lookup).accessed(file, site, syntax)
    }

    fn of_value(
        &self,
        lookup: &Lookup<'_>,
        libraries: &LibraryNames,
        (file, text): (u32, &str),
        site: &ReferenceSite,
        syntax: &SiteSyntax,
    ) -> Option<OfValue> {
        let SiteSyntax::Java(syntax) = syntax else {
            return None;
        };
        Resolver(lookup).of_value(libraries, (file, text), site, syntax)
    }

    fn accessors(&self, lookup: &Lookup<'_>, target: Hit) -> AccessorNames {
        Resolver(lookup).accessors(target)
    }

    fn implemented_by(&self, lookup: &Lookup<'_>, class: Hit, method: Hit) -> Option<Accessed> {
        Resolver(lookup).implemented_by(class, method)
    }

    fn may_lead(
        &self,
        lookup: &Lookup<'_>,
        file: u32,
        sites: &[ReferenceSite],
        text: &str,
        target: Hit,
    ) -> Vec<bool> {
        provable(
            &Resolver(lookup),
            file,
            sites,
            text,
            Wanted::CallsTo(target),
        )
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

    fn heirs(&self, lookup: &Lookup<'_>, target: Hit) -> Option<Heirs> {
        references::heirs(&Resolver(lookup), target, lookup.decl(target)?)
    }

    fn names_a_known_type(&self, lookup: &Lookup<'_>, below: Subtype, written: &str) -> bool {
        Resolver(lookup).knows(below, written)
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

    fn in_type_header(&self, syntax: &SiteSyntax, header: ByteRange) -> bool {
        in_type_header(syntax, header)
    }

    fn imports_naming(&self, summary: &FileSummary, name: &str) -> Vec<ByteRange> {
        references::imports_naming(summary, name)
    }

    fn imports_type(&self, summary: &FileSummary, declaring: &[String], package: &str) -> bool {
        references::imports_type(summary, declaring, package)
    }
}

/// Whether `syntax` places its site in the header of the type whose name is `header`: the first
/// node around it that is not code is that type's header (IDX-24; moved from the implementations
/// query). A site in the type's body, an initializer or a member, is resolved in another scope.
///
/// Pinned by: `tests::should_place_a_site_in_a_type_header_only_when_its_first_frame_is_that_header`
/// (both ways) and the `name_resolver` contract's `places_no_body_site_in_a_header` (never a body
/// site); `jfl-composition`'s `tests/definitions/implementations.rs` (against javac) catches only
/// a header site left unplaced.
fn in_type_header(syntax: &SiteSyntax, header: ByteRange) -> bool {
    let SiteSyntax::Java(syntax) = syntax else {
        return false;
    };
    syntax.around.iter().find(|a| **a != Around::Code) == Some(&Around::TypeHeader(header))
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

#[cfg(test)]
mod tests {
    use super::*;
    use jfl_application::scope_facts::java::{JavaSiteSyntax, SiteForm};

    fn range(from: u32, to: u32) -> ByteRange {
        ByteRange::new(ByteOffset::new(from), ByteOffset::new(to)).unwrap()
    }

    fn site(around: Vec<Around>) -> SiteSyntax {
        SiteSyntax::Java(JavaSiteSyntax {
            form: SiteForm::Type,
            around,
            shadowed: false,
            qualifier: None,
            chain: None,
        })
    }

    #[test]
    fn should_place_a_site_in_a_type_header_only_when_its_first_frame_is_that_header() {
        // given
        let a = range(6, 7);
        let b = range(20, 21);
        let cases = [
            (
                vec![Around::Code, Around::TypeHeader(a), Around::Unit],
                true,
            ),
            (vec![Around::TypeHeader(a), Around::Unit], true),
            (
                vec![Around::Code, Around::TypeHeader(b), Around::Unit],
                false,
            ),
            (vec![Around::Code, Around::TypeBody(a), Around::Unit], false),
            (
                vec![Around::TypeHeader(b), Around::TypeBody(a), Around::Unit],
                false,
            ),
            (
                vec![Around::Denied("lambda_expression"), Around::TypeHeader(a)],
                false,
            ),
            (vec![Around::Unit], false),
        ];
        for (around, want) in cases {
            // when
            let placed = JavaResolver::new().in_type_header(&site(around.clone()), a);
            // then
            assert_eq!(placed, want, "{around:?}");
        }
    }
}
