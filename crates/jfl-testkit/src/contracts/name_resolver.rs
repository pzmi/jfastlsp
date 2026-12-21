//! The `name_resolver` contract (ver §5, plan §6.4): what every language's resolver promises the
//! queries, whatever its rules. Checked the same way against
//! [`crate::fakes::name_resolver::ByNameResolver`] (`name_resolver::tests` here) and against
//! `jfl-lang-java`'s `JavaResolver` in `crates/jfl-lang-java/tests/contract.rs`.
//!
//! The cases run over the name tables of the fixture project `fixtures/java/projects/shop`, built
//! from its golden summaries (orchard), at every reference site it has:
//! - a binding names only declarations of the site's name (an `exact` the queries admit is one of
//!   them, so a resolver that binds across names would make a wrong `exact`, ADR 0014);
//! - what it binds a site to, a references scan for that target keeps (`may_use`, `reach`): else
//!   a site a definition answers would be missing from the target's references;
//! - an unknown receiver's candidates are cut at the cap asked, and the outcome says so (the
//!   queries' `ResultsCapped`);
//! - the same question gets the same answer;
//! - `identifiers` finds a name by its text, whole words only, within the range asked (literal
//!   expectations, never computed from code an implementation shares);
//! - a proof (`prove`, the one resolver output the queries admit as `exact`), asked over canned
//!   syntax around each site the resolver calls `provable`, names a declaration of the site's
//!   name in the tables, is the same each time, and is kept by a references scan for it;
//! - a spent budget claims nothing a full one does not: what a lookup with no budget left binds
//!   is bound the same way with the full budget (a resolver that runs out says less, or says so
//!   by its `Lookup`'s cut, never something else);
//! - a target the resolver cannot see may be used without its name (`implicit_uses`), so the
//!   references query withdraws `complete` rather than trusting a scan by name;
//! - `facts` is a function of the summary: the same summary gets the same facts.
//!
//! What the suite cannot check is whether a language's rules are its language's: that `facts`
//! names every file whose members a generator adds, that `reach` and `may_use` drop only sites
//! that cannot use the target, and that a proof is the declaration the compiler binds. Those
//! are the language's own tests' (for Java: `jfl-lang-java`'s tests and `jfl-composition`'s
//! javac differential, `tests/definitions/`).
//!
//! The suite's own tests run it against deliberately broken implementations and assert each
//! fails the case it should, and that case alone.

use std::sync::Arc;

use jfl_application::INDEXED_LANGUAGES;
use jfl_application::queries::snapshot::{FileEntry, Hit, Lookup, Outcome, Snapshot};
use jfl_application::resolver::{NameResolver, Reach};
use jfl_application::syntax_indexer::{Around, SiteForm, SiteSyntax};
use jfl_domain::{
    ByteOffset, ByteRange, DeclId, DeclKind, Digest, RefShape, ReferenceSite, RelPath,
    SyntaxInputs, SyntaxKey,
};

use crate::fakes::hasher::FnvHasher;
use crate::golden;

/// A case the implementation failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Violation {
    /// The case's name.
    pub case: &'static str,
    /// What was wrong.
    pub detail: String,
}

type Case = fn(&dyn NameResolver, &Snapshot) -> Result<(), String>;

/// The fixture project the cases run over.
const PROJECT: &str = "projects/shop";

/// The most candidates a site lists, as the queries' default.
const CAP: usize = 64;

/// Runs every case; an empty list is a pass.
pub fn check(resolver: &dyn NameResolver) -> Vec<Violation> {
    let snapshot = match tables(resolver) {
        Ok(snapshot) => snapshot,
        Err(detail) => {
            return vec![Violation {
                case: "builds_the_tables",
                detail,
            }];
        }
    };
    let cases: [(&'static str, Case); 10] = [
        ("names_an_indexed_language", names_an_indexed_language),
        (
            "binds_only_declarations_of_the_name",
            binds_only_declarations_of_the_name,
        ),
        (
            "keeps_what_it_binds_in_a_references_scan",
            keeps_what_it_binds_in_a_references_scan,
        ),
        ("lists_at_most_the_cap", lists_at_most_the_cap),
        ("is_deterministic", is_deterministic),
        (
            "finds_identifiers_by_their_text",
            finds_identifiers_by_their_text,
        ),
        (
            "proves_only_declarations_of_the_name",
            proves_only_declarations_of_the_name,
        ),
        (
            "claims_no_more_on_a_spent_budget",
            claims_no_more_on_a_spent_budget,
        ),
        (
            "assumes_implicit_uses_it_cannot_rule_out",
            assumes_implicit_uses_it_cannot_rule_out,
        ),
        (
            "decides_facts_from_the_summary_alone",
            decides_facts_from_the_summary_alone,
        ),
    ];
    cases
        .into_iter()
        .filter_map(|(case, run)| {
            run(resolver, &snapshot)
                .err()
                .map(|detail| Violation { case, detail })
        })
        .collect()
}

/// The project's tables, its files in path order, with what `resolver` decides about each.
fn tables(resolver: &dyn NameResolver) -> Result<Snapshot, String> {
    let mut files = Vec::new();
    for (i, file) in (0_u8..).zip(golden::corpus(PROJECT)?) {
        let path = golden::golden_path("orchard", &file.path);
        let text =
            std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let indexed = golden::parse(&text, &file.bytes)?;
        let key = SyntaxKey::derive(
            &SyntaxInputs {
                file: Digest::from_bytes([i; 32]),
                grammar: "contract",
                grammar_version: "1",
                summariser_version: 1,
            },
            FnvHasher::default(),
        );
        let rel = file
            .path
            .strip_prefix(&format!("{PROJECT}/"))
            .unwrap_or(&file.path);
        files.push(FileEntry {
            path: RelPath::new(rel).map_err(|e| format!("{rel}: {e}"))?,
            key,
            summary: Arc::new(indexed.summary),
        });
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(Snapshot::new(files, &|summary| resolver.facts(summary)))
}

/// Every reference site of the tables: its file, the file's text and the site.
fn sites(snapshot: &Snapshot) -> Result<Vec<(u32, Arc<str>, ReferenceSite)>, String> {
    let texts = golden::corpus(PROJECT)?;
    let mut out = Vec::new();
    for (at, f) in snapshot.files().iter().enumerate() {
        let file = u32::try_from(at).map_err(|e| e.to_string())?;
        let want = format!("{PROJECT}/{}", f.path.as_str());
        let bytes = texts
            .iter()
            .find(|t| t.path == want)
            .map(|t| t.bytes.clone())
            .ok_or_else(|| format!("{want}: no text"))?;
        let text: Arc<str> = String::from_utf8(bytes).map_err(|e| e.to_string())?.into();
        for site in f.summary.references() {
            out.push((file, Arc::clone(&text), *site));
        }
    }
    if out.is_empty() {
        return Err("the project has no reference site".to_owned());
    }
    Ok(out)
}

/// The declarations an outcome lists.
fn hits(outcome: &Outcome) -> Vec<Hit> {
    match outcome {
        Outcome::Exact(hit) => vec![*hit],
        Outcome::Overloads {
            all, applicable, ..
        } => all.iter().chain(applicable).copied().collect(),
        Outcome::Unproved(hits, _) | Outcome::Receiver { hits, .. } => hits.clone(),
        Outcome::Outside | Outcome::Unknown => Vec::new(),
    }
}

fn names_an_indexed_language(resolver: &dyn NameResolver, _: &Snapshot) -> Result<(), String> {
    let language = resolver.language();
    if INDEXED_LANGUAGES.iter().any(|i| i.language == language) {
        Ok(())
    } else {
        Err(format!("{} is not an indexed language", language.name()))
    }
}

fn binds_only_declarations_of_the_name(
    resolver: &dyn NameResolver,
    snapshot: &Snapshot,
) -> Result<(), String> {
    let mut problems = Vec::new();
    for (file, text, site) in sites(snapshot)? {
        let lookup = Lookup::new(snapshot, None);
        let outcome = resolver.resolve_site(&lookup, file, &text, &site, CAP);
        for hit in hits(&outcome) {
            let (name, declared) = names(snapshot, file, &site, hit);
            if declared.as_deref() != Some(name.as_str()) {
                problems.push(format!(
                    "file {file} at {}: `{name}` bound to {declared:?}",
                    site.range.start().get()
                ));
            }
        }
    }
    report(problems)
}

fn keeps_what_it_binds_in_a_references_scan(
    resolver: &dyn NameResolver,
    snapshot: &Snapshot,
) -> Result<(), String> {
    let mut problems = Vec::new();
    for (file, text, site) in sites(snapshot)? {
        let lookup = Lookup::new(snapshot, None);
        let Outcome::Exact(target) = resolver.resolve_site(&lookup, file, &text, &site, CAP) else {
            continue;
        };
        problems.extend(kept(resolver, snapshot, file, target, &site));
    }
    report(problems)
}

/// Why a references scan for `target` would drop `site` of `file`, if it would.
fn kept(
    resolver: &dyn NameResolver,
    snapshot: &Snapshot,
    file: u32,
    target: Hit,
    site: &ReferenceSite,
) -> Vec<String> {
    let mut problems = Vec::new();
    let at = site.range.start().get();
    let scan = Lookup::new(snapshot, None);
    if !resolver.may_use(&scan, target, site) {
        problems.push(format!(
            "file {file} at {at}: bound to {target:?}, refused by may_use"
        ));
    }
    let package = |f: u32| snapshot.file(f).and_then(|f| f.summary.package());
    let reached = match resolver.reach(&scan, target) {
        Reach::View => true,
        Reach::File => target.file == file,
        Reach::Package => package(target.file) == package(file),
    };
    if !reached {
        problems.push(format!(
            "file {file} at {at}: bound to {target:?}, out of its reach"
        ));
    }
    problems
}

/// The name `site` of `file` uses, and the name `hit` declares, as the tables spell them.
fn names(
    snapshot: &Snapshot,
    file: u32,
    site: &ReferenceSite,
    hit: Hit,
) -> (String, Option<String>) {
    let used = snapshot
        .file(file)
        .map(|f| f.summary.str(site.name).to_owned())
        .unwrap_or_default();
    let declared = snapshot
        .file(hit.file)
        .zip(snapshot.decl(hit))
        .map(|(f, d)| f.summary.str(d.name).to_owned());
    (used, declared)
}

fn lists_at_most_the_cap(resolver: &dyn NameResolver, snapshot: &Snapshot) -> Result<(), String> {
    let mut problems = Vec::new();
    for (file, text, site) in sites(snapshot)? {
        let lookup = Lookup::new(snapshot, None);
        let at = site.range.start().get();
        let all = resolver.resolve_site(&lookup, file, &text, &site, CAP);
        let lookup = Lookup::new(snapshot, None);
        let one = resolver.resolve_site(&lookup, file, &text, &site, 1);
        if let (
            Outcome::Receiver { hits: all, .. },
            Outcome::Receiver {
                hits: one, capped, ..
            },
        ) = (&all, &one)
            && (one.len() > 1 || (all.len() > 1) != *capped)
        {
            problems.push(format!(
                "file {file} at {at}: {} of {} listed at a cap of 1, capped {capped}",
                one.len(),
                all.len()
            ));
        }
    }
    report(problems)
}

fn is_deterministic(resolver: &dyn NameResolver, snapshot: &Snapshot) -> Result<(), String> {
    let mut problems = Vec::new();
    for (file, text, site) in sites(snapshot)? {
        let first = resolver.resolve_site(&Lookup::new(snapshot, None), file, &text, &site, CAP);
        let again = resolver.resolve_site(&Lookup::new(snapshot, None), file, &text, &site, CAP);
        if first != again {
            problems.push(format!(
                "file {file} at {}: {first:?}, then {again:?}",
                site.range.start().get()
            ));
        }
    }
    report(problems)
}

/// The form a syntax tree would give `site`, from its shape alone.
const fn form(site: &ReferenceSite) -> SiteForm {
    match site.shape {
        RefShape::TypeUse => SiteForm::Type,
        RefShape::Call => SiteForm::Call,
        RefShape::New => SiteForm::New,
        RefShape::Name => SiteForm::Name,
        RefShape::Annotation => SiteForm::Annotation,
        _ => SiteForm::Other,
    }
}

/// Canned syntax around `site` of `file`, as an indexer might give it: the compilation unit
/// alone, and the declarations around the site (innermost first) read from the summary's
/// ranges. Neither is the tree's own reading, so a resolver may prove less from them, never a
/// declaration of another name.
fn canned(snapshot: &Snapshot, file: u32, site: &ReferenceSite) -> Vec<SiteSyntax> {
    let unit = SiteSyntax {
        form: form(site),
        around: vec![Around::Unit],
        shadowed: false,
    };
    let Some(f) = snapshot.file(file) else {
        return vec![unit];
    };
    let mut enclosing: Vec<_> = f
        .summary
        .declarations()
        .map(|(_, d)| d)
        .filter(|d| d.range.start() <= site.range.start() && site.range.end() <= d.range.end())
        .filter(|d| d.name_range.end() <= site.range.start())
        .collect();
    enclosing.sort_by_key(|d| std::cmp::Reverse(d.range.start()));
    let mut around = vec![Around::Code];
    around.extend(enclosing.iter().filter_map(|d| match d.kind {
        kind if kind.is_type() => Some(Around::TypeBody(d.name_range)),
        DeclKind::Method | DeclKind::Constructor => Some(Around::CallableBody(d.name_range)),
        _ => None,
    }));
    around.push(Around::Unit);
    vec![
        unit,
        SiteSyntax {
            form: form(site),
            around,
            shadowed: false,
        },
    ]
}

/// Every proof `resolver` gives over the canned syntax of the tables' sites it calls provable:
/// the site's file, the site and the proof.
fn proofs(
    resolver: &dyn NameResolver,
    snapshot: &Snapshot,
) -> Result<Vec<(u32, ReferenceSite, SiteSyntax, Hit)>, String> {
    let mut out = Vec::new();
    for (file, text, site) in sites(snapshot)? {
        if !resolver.provable(&site, &text) {
            continue;
        }
        for syntax in canned(snapshot, file, &site) {
            let lookup = Lookup::new(snapshot, None);
            if let Some(hit) = resolver.prove(&lookup, file, &site, &syntax) {
                out.push((file, site, syntax, hit));
            }
        }
    }
    Ok(out)
}

/// How many proofs `resolver` gives over the suite's canned syntax: a language's own contract
/// test asserts its resolver proves some, so that [`check`]'s proof case is not passed by
/// proving nothing.
///
/// # Errors
///
/// When the fixture project cannot be read.
pub fn proved(resolver: &dyn NameResolver) -> Result<usize, String> {
    let snapshot = tables(resolver)?;
    Ok(proofs(resolver, &snapshot)?.len())
}

fn proves_only_declarations_of_the_name(
    resolver: &dyn NameResolver,
    snapshot: &Snapshot,
) -> Result<(), String> {
    let mut problems = Vec::new();
    for (file, site, syntax, hit) in proofs(resolver, snapshot)? {
        let at = site.range.start().get();
        let (name, declared) = names(snapshot, file, &site, hit);
        if declared.as_deref() != Some(name.as_str()) {
            problems.push(format!("file {file} at {at}: `{name}` proved {declared:?}"));
            continue;
        }
        let again = resolver.prove(&Lookup::new(snapshot, None), file, &site, &syntax);
        if again != Some(hit) {
            problems.push(format!(
                "file {file} at {at}: proved {hit:?}, then {again:?}"
            ));
        }
        problems.extend(kept(resolver, snapshot, file, hit, &site));
    }
    report(problems)
}

fn claims_no_more_on_a_spent_budget(
    resolver: &dyn NameResolver,
    snapshot: &Snapshot,
) -> Result<(), String> {
    let mut problems = Vec::new();
    for (file, text, site) in sites(snapshot)? {
        let spent = Lookup::with_budget(snapshot, None, 0);
        let short = resolver.resolve_site(&spent, file, &text, &site, CAP);
        if spent.cut() {
            continue;
        }
        let full = resolver.resolve_site(&Lookup::new(snapshot, None), file, &text, &site, CAP);
        let more = hits(&short).into_iter().any(|h| !hits(&full).contains(&h));
        let exact = matches!(short, Outcome::Exact(_)) && short != full;
        if more || exact {
            problems.push(format!(
                "file {file} at {}: {short:?} on a spent budget, {full:?} on a full one",
                site.range.start().get()
            ));
        }
    }
    report(problems)
}

fn assumes_implicit_uses_it_cannot_rule_out(
    resolver: &dyn NameResolver,
    snapshot: &Snapshot,
) -> Result<(), String> {
    let beyond = u32::try_from(snapshot.files().len()).map_err(|e| e.to_string())?;
    let unseen = Hit {
        file: beyond,
        decl: DeclId(0),
    };
    if resolver.implicit_uses(&Lookup::new(snapshot, None), unseen) {
        Ok(())
    } else {
        Err(format!(
            "{unseen:?}, outside the tables, has no implicit use"
        ))
    }
}

fn decides_facts_from_the_summary_alone(
    resolver: &dyn NameResolver,
    snapshot: &Snapshot,
) -> Result<(), String> {
    let problems: Vec<String> = snapshot
        .files()
        .iter()
        .filter_map(|f| {
            let first = resolver.facts(&f.summary);
            let again = resolver.facts(&f.summary);
            (first != again).then(|| format!("{}: {first:?}, then {again:?}", f.path.as_str()))
        })
        .collect();
    report(problems)
}

fn range(start: u32, end: u32) -> Result<ByteRange, String> {
    ByteRange::new(ByteOffset::new(start), ByteOffset::new(end)).map_err(|e| e.to_string())
}

fn finds_identifiers_by_their_text(
    resolver: &dyn NameResolver,
    _: &Snapshot,
) -> Result<(), String> {
    let text = "import a.Outer.Inner;\nclass Outermost {}\n";
    let import = range(0, 21)?;
    let cases = [
        ("Outer", vec![range(9, 14)?]),
        ("Inner", vec![range(15, 20)?]),
        ("Out", Vec::new()),
        ("Outermost", Vec::new()),
    ];
    let mut problems = Vec::new();
    for (name, want) in cases {
        let got = resolver.identifiers(text, import, name);
        if got != want {
            problems.push(format!("`{name}` in the import: {got:?}, want {want:?}"));
        }
    }
    report(problems)
}

fn report(problems: Vec<String>) -> Result<(), String> {
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems.join("\n"))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};

    use super::*;
    use crate::fakes::name_resolver::ByNameResolver;
    use jfl_application::resolver::FileFacts;
    use jfl_domain::{FileSummary, Language};

    /// The fake with one thing broken; everything else is the fake's.
    #[derive(Debug)]
    enum Broken {
        /// Binds every site to the first declaration of the tables.
        BindsAcrossNames,
        /// Binds each site to a declaration of its name, then filters it out of references.
        DropsWhatItBinds,
        /// Lists every candidate of an unknown receiver, whatever the cap.
        IgnoresTheCap,
        /// Answers differently each time.
        Wavers(AtomicU32),
        /// Finds a name inside a longer one.
        MatchesInsideWords,
        /// Calls every site provable and proves it to the first declaration of the tables.
        ProvesAcrossNames,
        /// Guesses the first declaration of the tables once its budget is spent.
        GuessesWhenSpent,
        /// Says no target, seen or not, is used without its name.
        DeniesImplicitUses,
        /// Gives a summary different facts each time.
        FactsWaver(AtomicU32),
    }

    const FAKE: ByNameResolver = ByNameResolver::new(Language::Java);

    const FIRST: Hit = Hit {
        file: 0,
        decl: DeclId(0),
    };

    impl NameResolver for Broken {
        fn language(&self) -> Language {
            FAKE.language()
        }

        fn facts(&self, summary: &FileSummary) -> FileFacts {
            match self {
                Self::FactsWaver(n) if n.fetch_add(1, Ordering::Relaxed) % 2 == 1 => FileFacts {
                    generated: false,
                    processor: false,
                },
                _ => FAKE.facts(summary),
            }
        }

        fn provable(&self, site: &ReferenceSite, text: &str) -> bool {
            matches!(self, Self::ProvesAcrossNames) || FAKE.provable(site, text)
        }

        fn resolve_site(
            &self,
            lookup: &Lookup<'_>,
            file: u32,
            text: &str,
            site: &ReferenceSite,
            cap: usize,
        ) -> Outcome {
            match self {
                Self::BindsAcrossNames => Outcome::Exact(FIRST),
                Self::DropsWhatItBinds => hits(&FAKE.resolve_site(lookup, file, text, site, cap))
                    .first()
                    .copied()
                    .map_or(Outcome::Unknown, Outcome::Exact),
                Self::IgnoresTheCap => {
                    let name = lookup
                        .file(file)
                        .map(|f| f.summary.str(site.name).to_owned())
                        .unwrap_or_default();
                    Outcome::Receiver {
                        hits: lookup.declarations_named(&name).to_vec(),
                        capped: false,
                        method_ref: false,
                    }
                }
                Self::Wavers(n) => {
                    if n.fetch_add(1, Ordering::Relaxed) % 2 == 0 {
                        Outcome::Unknown
                    } else {
                        Outcome::Outside
                    }
                }
                Self::GuessesWhenSpent if lookup.left() == 0 => Outcome::Exact(FIRST),
                _ => FAKE.resolve_site(lookup, file, text, site, cap),
            }
        }

        fn prove(
            &self,
            lookup: &Lookup<'_>,
            file: u32,
            site: &ReferenceSite,
            syntax: &SiteSyntax,
        ) -> Option<Hit> {
            match self {
                Self::ProvesAcrossNames => Some(FIRST),
                _ => FAKE.prove(lookup, file, site, syntax),
            }
        }

        fn reach(&self, lookup: &Lookup<'_>, target: Hit) -> Reach {
            FAKE.reach(lookup, target)
        }

        fn may_use(&self, lookup: &Lookup<'_>, target: Hit, site: &ReferenceSite) -> bool {
            !matches!(self, Self::DropsWhatItBinds) && FAKE.may_use(lookup, target, site)
        }

        fn implicit_uses(&self, lookup: &Lookup<'_>, target: Hit) -> bool {
            !matches!(self, Self::DeniesImplicitUses) && FAKE.implicit_uses(lookup, target)
        }

        fn receiver_is_this(&self, text: &str, start: usize) -> bool {
            FAKE.receiver_is_this(text, start)
        }

        fn identifiers(&self, text: &str, range: ByteRange, name: &str) -> Vec<ByteRange> {
            match self {
                Self::MatchesInsideWords => text
                    .match_indices(name)
                    .filter_map(|(at, _)| {
                        let from = u32::try_from(at).ok()?;
                        let to = from.checked_add(u32::try_from(name.len()).ok()?)?;
                        (to <= range.end().get())
                            .then(|| ByteRange::new(ByteOffset::new(from), ByteOffset::new(to)))?
                            .ok()
                    })
                    .collect(),
                _ => FAKE.identifiers(text, range, name),
            }
        }

        fn documentation(&self, comment: &str) -> String {
            FAKE.documentation(comment)
        }
    }

    fn failed(resolver: &dyn NameResolver) -> Vec<&'static str> {
        check(resolver).into_iter().map(|v| v.case).collect()
    }

    #[test]
    fn should_pass_every_case_when_the_fake_is_checked() {
        // given
        let fake = FAKE;
        // when
        let violations = check(&fake);
        // then
        assert_eq!(violations, Vec::new());
    }

    #[test]
    fn should_fail_the_case_it_breaks_when_an_implementation_is_broken() {
        // given
        let broken = [
            (
                Broken::BindsAcrossNames,
                "binds_only_declarations_of_the_name",
            ),
            (
                Broken::DropsWhatItBinds,
                "keeps_what_it_binds_in_a_references_scan",
            ),
            (Broken::IgnoresTheCap, "lists_at_most_the_cap"),
            (Broken::Wavers(AtomicU32::new(0)), "is_deterministic"),
            (
                Broken::MatchesInsideWords,
                "finds_identifiers_by_their_text",
            ),
            (
                Broken::ProvesAcrossNames,
                "proves_only_declarations_of_the_name",
            ),
            (Broken::GuessesWhenSpent, "claims_no_more_on_a_spent_budget"),
            (
                Broken::DeniesImplicitUses,
                "assumes_implicit_uses_it_cannot_rule_out",
            ),
            (
                Broken::FactsWaver(AtomicU32::new(0)),
                "decides_facts_from_the_summary_alone",
            ),
        ];
        for (resolver, case) in broken {
            // when
            let failed = failed(&resolver);
            // then
            assert_eq!(failed, [case], "{resolver:?}");
        }
    }
}
