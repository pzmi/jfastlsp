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
//! - `facts` is a function of the summary: the same summary gets the same facts;
//! - a use the summary records as a supertype of a type (the one site of that name in the type's
//!   header), and a local class's supertypes in a literal text, are read in that type's supertype
//!   clause or as unsure, never as in no clause or in another's: else the implementations query
//!   (LSP-03) would drop a real subtype's use;
//! - the names a file declares (`TypeUses::declared_names`), when plain, include every type its
//!   summary holds, and (in a literal text) a local class in a method body, which no summary
//!   holds and which is what the query follows: else a class below it would be unfollowed;
//! - a block a literal text opens between two offsets is seen (`TypeUses::opens_brace`), one
//!   opened by a Unicode escape included: else a use in a found type's body would be taken for
//!   one in its header and skipped;
//! - a creation with a class body is never read as one without (`opens_class_body`, literal
//!   texts): else an anonymous class would be dropped;
//! - methods proved to take the same parameters (`same_parameters`, which admits an override as
//!   `exact`) list the same parameter types;
//! - no site whose syntax shows no type header around it is placed in one (`in_type_header`,
//!   over the canned syntax, which places every site in a body or the unit): else the
//!   implementations query would take a body site's proof for a chain edge;
//! - a file importing something inside a type by its qualified name (`a.Outer.Inner`, a static
//!   member `a.Outer.m`) has that import once per qualifier of the type's name among the ones that
//!   may name the type (`imports_naming`), an import of the type itself is not one of them (a reference site
//!   holds its last segment), and every range it gives is one of the file's imports: else a references
//!   scan for the type would miss a qualifier, count an import twice, or read past the imports;
//! - a file importing a type by its qualified name is ranked as importing it (`imports_type`).
//!
//! What the suite cannot check is whether a language's rules are its language's: that `facts`
//! names every file whose members a generator adds, that `reach` and `may_use` drop only sites
//! that cannot use the target, that a proof is the declaration the compiler binds, and that a
//! use read as in no supertype clause is in none. Those
//! are the language's own tests' (for Java: `jfl-lang-java`'s tests and `jfl-composition`'s
//! javac differential, `tests/definitions/`).
//!
//! The suite's own tests run it against deliberately broken implementations and assert each
//! fails the case it should, and that case alone.

use std::sync::Arc;

use jfl_application::INDEXED_LANGUAGES;
use jfl_application::queries::snapshot::{FileEntry, Hit, Lookup, Outcome, Snapshot, Subtype};
use jfl_application::resolver::{Clause, NameResolver, Reach};
use jfl_application::scope_facts::SiteSyntax;
use jfl_application::scope_facts::java::{Around, JavaSiteSyntax, SiteForm};
use jfl_domain::{
    ByteOffset, ByteRange, DeclId, DeclKind, Digest, Language, RefShape, ReferenceSite, RelPath,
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
    let cases: [(&'static str, Case); 20] = [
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
            "knows_no_type_that_nothing_declares",
            knows_no_type_that_nothing_declares,
        ),
        (
            "decides_facts_from_the_summary_alone",
            decides_facts_from_the_summary_alone,
        ),
        (
            "reads_recorded_supertypes_in_their_clause",
            reads_recorded_supertypes_in_their_clause,
        ),
        (
            "declares_every_type_the_summary_holds",
            declares_every_type_the_summary_holds,
        ),
        ("declares_its_local_classes", declares_its_local_classes),
        ("sees_the_blocks_it_opens", sees_the_blocks_it_opens),
        (
            "keeps_creations_with_a_class_body",
            keeps_creations_with_a_class_body,
        ),
        (
            "proves_the_same_parameters_only_for_one_list",
            proves_the_same_parameters_only_for_one_list,
        ),
        (
            "places_no_body_site_in_a_header",
            places_no_body_site_in_a_header,
        ),
        (
            "names_a_type_where_an_import_names_it",
            names_a_type_where_an_import_names_it,
        ),
        (
            "ranks_the_importers_of_a_type",
            ranks_the_importers_of_a_type,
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
                summariser_version: jfl_domain::RaisedBy::card("T-1"),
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

/// Canned syntax around `site` of `file`, as `language`'s indexer might give it: the
/// compilation unit alone, and the declarations around the site (innermost first) read from the
/// summary's ranges, each a body. Neither is the tree's own reading, so a resolver may prove less
/// from them, never a declaration of another name; and neither places the site in a header.
fn canned(
    language: Language,
    snapshot: &Snapshot,
    file: u32,
    site: &ReferenceSite,
) -> Vec<SiteSyntax> {
    match language {
        Language::Java => canned_java(snapshot, file, site)
            .into_iter()
            .map(SiteSyntax::Java)
            .collect(),
    }
}

/// [`canned`] for Java.
fn canned_java(snapshot: &Snapshot, file: u32, site: &ReferenceSite) -> Vec<JavaSiteSyntax> {
    let unit = JavaSiteSyntax {
        form: form(site),
        around: vec![Around::Unit],
        shadowed: false,
        qualifier: None,
        chain: None,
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
        JavaSiteSyntax {
            form: form(site),
            around,
            shadowed: false,
            qualifier: None,
            chain: None,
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
        let lookup = Lookup::new(snapshot, None);
        if resolver.provable(&lookup, file, &[site], &text, None) != [true] {
            continue;
        }
        for syntax in canned(resolver.language(), snapshot, file, &site) {
            let lookup = Lookup::new(snapshot, None);
            if let Some(proof) = resolver.prove(&lookup, file, &site, &syntax) {
                out.push((file, site, syntax, proof.hit));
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
        if again.map(|proof| proof.hit) != Some(hit) {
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
    if !resolver.implicit_uses(&Lookup::new(snapshot, None), unseen) {
        return Err(format!(
            "{unseen:?}, outside the tables, has no implicit use"
        ));
    }
    match resolver.heirs(&Lookup::new(snapshot, None), unseen) {
        None => Ok(()),
        Some(heirs) => Err(format!(
            "{unseen:?}, outside the tables, has the heirs {heirs:?}"
        )),
    }
}

fn knows_no_type_that_nothing_declares(
    resolver: &dyn NameResolver,
    snapshot: &Snapshot,
) -> Result<(), String> {
    const NOWHERE: &str = "DeclaredByNoFileImpl";
    let lookup = Lookup::new(snapshot, None);
    let mut problems = Vec::new();
    for (file, f) in (0_u32..).zip(snapshot.files()) {
        for (decl, _) in f.summary.declarations().filter(|(_, d)| d.kind.is_type()) {
            let below = Subtype::Declared(Hit { file, decl });
            if resolver.names_a_known_type(&lookup, below, NOWHERE) {
                problems.push(format!("{NOWHERE} above {below:?} is a known type"));
            }
        }
    }
    report(problems)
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

/// Every file of the tables with its text, in file order.
fn texts(snapshot: &Snapshot) -> Result<Vec<(u32, String)>, String> {
    let corpus = golden::corpus(PROJECT)?;
    let mut out = Vec::new();
    for (at, f) in snapshot.files().iter().enumerate() {
        let file = u32::try_from(at).map_err(|e| e.to_string())?;
        let want = format!("{PROJECT}/{}", f.path.as_str());
        let bytes = corpus
            .iter()
            .find(|t| t.path == want)
            .map(|t| t.bytes.clone())
            .ok_or_else(|| format!("{want}: no text"))?;
        out.push((file, String::from_utf8(bytes).map_err(|e| e.to_string())?));
    }
    Ok(out)
}

fn offset(at: ByteOffset) -> Result<usize, String> {
    usize::try_from(at.get()).map_err(|e| e.to_string())
}

fn reads_recorded_supertypes_in_their_clause(
    resolver: &dyn NameResolver,
    snapshot: &Snapshot,
) -> Result<(), String> {
    let mut problems = Vec::new();
    let mut read = 0_usize;
    for (file, text) in texts(snapshot)? {
        let Some(f) = snapshot.file(file) else {
            continue;
        };
        let code = resolver.type_uses(&text);
        for (_, d) in f.summary.declarations() {
            if !d.kind.is_type() {
                continue;
            }
            // The header: from the type's name to its body's brace.
            let from = offset(d.name_range.end())?;
            let to = text
                .get(from..)
                .and_then(|rest| rest.find('{'))
                .and_then(|brace| from.checked_add(brace))
                .unwrap_or(from);
            for written in f.summary.list(d.supertypes) {
                let bare = written.split('<').next().unwrap_or(written);
                let name = bare.rsplit('.').next().unwrap_or(bare);
                let mut in_header = Vec::new();
                for site in f.summary.references() {
                    let start = offset(site.range.start())?;
                    if site.shape == RefShape::TypeUse
                        && f.summary.str(site.name) == name
                        && (from..to).contains(&start)
                    {
                        in_header.push(start);
                    }
                }
                // One site of the name in the header is the clause's; with more, a bound or a
                // type argument may be among them.
                let [start] = in_header.as_slice() else {
                    continue;
                };
                read = read.saturating_add(1);
                match code.supertype_clause(*start) {
                    Clause::Unsure => {}
                    Clause::Of(range) if range == d.name_range => {}
                    other => problems.push(format!(
                        "{}: `{written}` at {start}, a supertype of the type at {:?}: {other:?}",
                        f.path.as_str(),
                        d.name_range
                    )),
                }
            }
        }
    }
    if read == 0 {
        problems.push("the project has no recorded supertype use to read".to_owned());
    }
    // A local class, which no summary records: its clause is the shape the query looks for.
    let text = LOCAL;
    let code = resolver.type_uses(text);
    let class = word_at(text, "L extends")?;
    for supertype in ["B implements", "S {}"] {
        let start = offset(word_at(text, supertype)?.start())?;
        match code.supertype_clause(start) {
            Clause::Unsure => {}
            Clause::Of(range) if range == class => {}
            other => problems.push(format!(
                "the local class's `{supertype}` at {start}: {other:?}, want {class:?} or unsure"
            )),
        }
    }
    report(problems)
}

/// A local class in a method body, extending and implementing.
const LOCAL: &str = "class H {\n  void m() {\n    class L extends B implements S {}\n  }\n}\n";

/// A type's body and a block in it opened by Unicode escapes (`\u007b`), a local class inside.
const ESCAPED: &str =
    "class H implements S \\u007b\n  \\u007b class L extends S {} \\u007d\n  void m() {}\n}\n";

/// The range of the first word of `at`'s first occurrence in `text`.
fn word_at(text: &str, at: &str) -> Result<ByteRange, String> {
    let from = text
        .find(at)
        .ok_or_else(|| format!("`{at}` is not in the text"))?;
    let len = at.find(' ').unwrap_or(at.len());
    let from32 = u32::try_from(from).map_err(|e| e.to_string())?;
    let to = from32
        .checked_add(u32::try_from(len).map_err(|e| e.to_string())?)
        .ok_or("an offset past u32")?;
    range(from32, to)
}

fn declares_its_local_classes(resolver: &dyn NameResolver, _: &Snapshot) -> Result<(), String> {
    let Some(names) = resolver.type_uses(LOCAL).declared_names() else {
        return Ok(());
    };
    let mut problems = Vec::new();
    let want = word_at(LOCAL, "L extends")?;
    if !names.contains(&want) {
        problems.push(format!(
            "the local class at {want:?} is not among {names:?}"
        ));
    }
    report(problems)
}

fn sees_the_blocks_it_opens(resolver: &dyn NameResolver, _: &Snapshot) -> Result<(), String> {
    let code = resolver.type_uses(LOCAL);
    let host_end = offset(word_at(LOCAL, "H {")?.end())?;
    let mut problems = Vec::new();
    for at in ["L extends", "B implements", "}\n}"] {
        let to = offset(word_at(LOCAL, at)?.start())?;
        if !code.opens_brace(host_end, to) {
            problems.push(format!(
                "no block seen between {host_end} and `{at}` at {to}"
            ));
        }
    }
    // A block opened by an escape, a brace once decoded: no reading may say none is there.
    let code = resolver.type_uses(ESCAPED);
    let host_end = offset(word_at(ESCAPED, "H implements")?.end())?;
    let to = offset(word_at(ESCAPED, "L extends")?.start())?;
    if !code.opens_brace(host_end, to) {
        problems.push(format!(
            "no block seen between {host_end} and the local class at {to} behind an escape"
        ));
    }
    report(problems)
}

fn declares_every_type_the_summary_holds(
    resolver: &dyn NameResolver,
    snapshot: &Snapshot,
) -> Result<(), String> {
    let mut problems = Vec::new();
    for (file, text) in texts(snapshot)? {
        let Some(f) = snapshot.file(file) else {
            continue;
        };
        let Some(names) = resolver.type_uses(&text).declared_names() else {
            continue;
        };
        for (_, d) in f.summary.declarations() {
            if d.kind.is_type() && !names.contains(&d.name_range) {
                problems.push(format!(
                    "{}: the type `{}` at {:?} is not among the names it declares",
                    f.path.as_str(),
                    f.summary.str(d.name),
                    d.name_range
                ));
            }
        }
    }
    report(problems)
}

fn keeps_creations_with_a_class_body(
    resolver: &dyn NameResolver,
    _: &Snapshot,
) -> Result<(), String> {
    let text = "class C {\n  Object a = new A() { };\n  Object b = new A(1, \"(\") /* } */ {};\n  Object c = new A<B>() {};\n}\n";
    let mut problems = Vec::new();
    for (i, (at, _)) in text.match_indices("new A").enumerate() {
        let end = at.saturating_add("new A".len());
        if resolver.opens_class_body(text, end) == Some(false) {
            problems.push(format!(
                "creation {i} (`A` ending at {end}) read as opening no body"
            ));
        }
    }
    report(problems)
}

fn proves_the_same_parameters_only_for_one_list(
    resolver: &dyn NameResolver,
    snapshot: &Snapshot,
) -> Result<(), String> {
    let methods: Vec<Hit> = (0_u32..)
        .zip(snapshot.files())
        .flat_map(|(file, f)| {
            f.summary
                .declarations()
                .filter(|(_, d)| d.kind == DeclKind::Method)
                .map(move |(decl, _)| Hit { file, decl })
        })
        .collect();
    let lookup = Lookup::new(snapshot, None);
    let mut problems = Vec::new();
    for &a in &methods {
        for &b in &methods {
            if resolver.same_parameters(&lookup, a, b) && snapshot.params(a) != snapshot.params(b) {
                problems.push(format!(
                    "{} and {}: {:?} and {:?} proved the same",
                    snapshot.qualified(a),
                    snapshot.qualified(b),
                    snapshot.params(a),
                    snapshot.params(b)
                ));
            }
        }
    }
    report(problems)
}

fn places_no_body_site_in_a_header(
    resolver: &dyn NameResolver,
    snapshot: &Snapshot,
) -> Result<(), String> {
    let mut problems = Vec::new();
    for (file, _, site) in sites(snapshot)? {
        let Some(f) = snapshot.file(file) else {
            continue;
        };
        for syntax in canned(resolver.language(), snapshot, file, &site) {
            for (_, d) in f.summary.declarations().filter(|(_, d)| d.kind.is_type()) {
                if resolver.in_type_header(&syntax, d.name_range) {
                    problems.push(format!(
                        "file {file} at {}: placed in the header of the type at {:?} by {syntax:?}",
                        site.range.start().get(),
                        d.name_range
                    ));
                }
            }
        }
    }
    report(problems)
}

/// Every type the tables declare: its qualified name, its simple name and its file's package.
fn types(snapshot: &Snapshot) -> Vec<(String, String, String)> {
    (0_u32..)
        .zip(snapshot.files())
        .flat_map(|(file, f)| {
            f.summary
                .declarations()
                .filter(|(_, d)| d.kind.is_type())
                .map(move |(decl, d)| {
                    (
                        snapshot.qualified(Hit { file, decl }),
                        f.summary.str(d.name).to_owned(),
                        f.summary.package().unwrap_or("").to_owned(),
                    )
                })
        })
        .collect()
}

fn names_a_type_where_an_import_names_it(
    resolver: &dyn NameResolver,
    snapshot: &Snapshot,
) -> Result<(), String> {
    let mut problems = Vec::new();
    let mut read = 0_usize;
    for (qualified, name, _) in types(snapshot) {
        for f in snapshot.files() {
            let imports = f.summary.imports();
            let named = resolver.imports_naming(&f.summary, &name);
            for range in &named {
                if !imports.iter().any(|i| i.range == *range) {
                    problems.push(format!(
                        "{}: `{name}` named at {range:?}, which is no import",
                        f.path.as_str()
                    ));
                }
            }
            // An import of the type (its last segment is a site), or of something inside it (a
            // nested type, a static member): the type's name is then a qualifier, which no
            // reference site holds.
            let of_the_type = |n: &str| {
                n.strip_prefix(qualified.as_str())
                    .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
            };
            for import in imports
                .iter()
                .filter(|i| of_the_type(f.summary.str(i.name)))
            {
                read = read.saturating_add(1);
                let qualifiers = f.summary.str(import.name).rsplit('.').skip(1);
                let want = qualifiers.filter(|s| *s == name).count();
                let got = named.iter().filter(|r| **r == import.range).count();
                if got != want {
                    problems.push(format!(
                        "{}: the import `{}` at {:?} names `{name}` before its last segment {want} \
                         times, not {got}",
                        f.path.as_str(),
                        f.summary.str(import.name),
                        import.range
                    ));
                }
            }
        }
    }
    if read == 0 {
        problems.push("the project has no import of its own types to read".to_owned());
    }
    report(problems)
}

fn ranks_the_importers_of_a_type(
    resolver: &dyn NameResolver,
    snapshot: &Snapshot,
) -> Result<(), String> {
    let mut problems = Vec::new();
    for (qualified, _, package) in types(snapshot) {
        let declaring = [qualified];
        for f in snapshot.files() {
            let imports = f.summary.imports();
            if imports
                .iter()
                .any(|i| f.summary.str(i.name) == declaring[0])
                && !resolver.imports_type(&f.summary, &declaring, &package)
            {
                problems.push(format!(
                    "{}: imports `{}` and is not ranked as importing it",
                    f.path.as_str(),
                    declaring[0]
                ));
            }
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
    use jfl_application::resolver::{
        Added, AddedMembers, ClassChange, FileFacts, Generator, Proof, TypeUses, Unwritten,
    };
    use jfl_domain::{Evidence, FileSummary};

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
        /// Says no target, seen or not, is inherited by a type.
        DeniesHeirs,
        /// Knows the type every name denotes.
        KnowsEveryType,
        /// Gives a summary different facts each time.
        FactsWaver(AtomicU32),
        /// Reads every type use as in no supertype clause.
        ReadsClausesAsNo,
        /// Declares only the types inside a block of code: the local ones, not the members.
        DeclaresOnlyLocals,
        /// Reads every creation as opening no class body.
        SeesNoBodies,
        /// Proves every two methods to take the same parameters.
        MatchesEveryList,
        /// Declares only the types outside every block of code, as a summary holds them.
        DeclaresOnlyMembers,
        /// Sees no block opened anywhere.
        SeesNoBraces,
        /// Sees only the braces written as such, not one an escape spells.
        SeesOnlyWrittenBraces,
        /// Places every site in every type's header.
        ReadsEveryHeader,
        /// Reads no import as naming anything.
        IgnoresImports,
        /// Names a type at its reference sites too, besides the imports.
        NamesBeyondImports,
        /// Reads only an import's last segment, which a reference site already holds.
        ReadsOnlyLastSegments,
        /// Reads an import's last segment besides its qualifiers.
        CountsLastSegments,
        /// Ranks no file as importing anything.
        RanksNoImporter,
    }

    /// A reading of a file's code with [`Broken`]'s fault.
    struct Reading {
        fake: Box<dyn TypeUses>,
        no_clauses: bool,
        /// The names `declared` gives, for [`Broken::DeclaresOnlyMembers`] and
        /// [`Broken::DeclaresOnlyLocals`].
        names: Option<Vec<ByteRange>>,
        no_braces: bool,
        /// The text, for [`Broken::SeesOnlyWrittenBraces`].
        written: Option<String>,
    }

    /// The name after each `class`, `interface`, `enum` or `record` outside every block that
    /// follows a `)` (a method's, a constructor's, a lambda's or a statement's body): the member
    /// types a summary holds, without the local ones; or, with `locals`, only those inside one.
    fn declared(text: &str, locals: bool) -> Vec<ByteRange> {
        let bytes = text.as_bytes();
        let ident = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b == b'$';
        let mut blocks: Vec<bool> = Vec::new();
        let mut prev = b' ';
        let mut out = Vec::new();
        let mut i = 0_usize;
        let mut named = false;
        while let Some(&b) = bytes.get(i) {
            if ident(b) {
                let start = i;
                while bytes.get(i).copied().is_some_and(ident) {
                    i = i.saturating_add(1);
                }
                let word = text.get(start..i).unwrap_or("");
                if named && blocks.contains(&true) == locals {
                    let at = |o: usize| u32::try_from(o).ok().map(ByteOffset::new);
                    if let (Some(from), Some(to)) = (at(start), at(i))
                        && let Ok(range) = ByteRange::new(from, to)
                    {
                        out.push(range);
                    }
                }
                named = matches!(word, "class" | "interface" | "enum" | "record");
                prev = b'a';
                continue;
            }
            match b {
                b'{' => blocks.push(prev == b')'),
                b'}' => {
                    blocks.pop();
                }
                _ => {}
            }
            if !b.is_ascii_whitespace() {
                prev = b;
                named = false;
            }
            i = i.saturating_add(1);
        }
        out
    }

    impl TypeUses for Reading {
        fn supertype_clause(&self, start: usize) -> Clause {
            if self.no_clauses {
                Clause::No
            } else {
                self.fake.supertype_clause(start)
            }
        }

        fn declared_names(&self) -> Option<Vec<ByteRange>> {
            match &self.names {
                Some(names) => Some(names.clone()),
                None => self.fake.declared_names(),
            }
        }

        fn opens_brace(&self, from: usize, to: usize) -> bool {
            match &self.written {
                Some(text) => text.get(from..to).is_none_or(|s| s.contains('{')),
                None => !self.no_braces && self.fake.opens_brace(from, to),
            }
        }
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
                    adds: Added::None,
                    members: AddedMembers::None,
                    generator: Generator::None,
                    unwritten: Unwritten::default(),
                    writes: Vec::new(),
                    composed: Vec::new(),
                    passes_on: Vec::new(),
                    makes_proxies: false,
                    changes: ClassChange::None,
                },
                _ => FAKE.facts(summary),
            }
        }

        fn generators(&self) -> &'static [(&'static str, Generator)] {
            FAKE.generators()
        }

        fn pass_on_none(&self) -> &'static [&'static str] {
            FAKE.pass_on_none()
        }

        fn provable(
            &self,
            lookup: &Lookup<'_>,
            file: u32,
            sites: &[ReferenceSite],
            text: &str,
            target: Option<Hit>,
        ) -> Vec<bool> {
            if matches!(self, Self::ProvesAcrossNames) {
                return vec![true; sites.len()];
            }
            FAKE.provable(lookup, file, sites, text, target)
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
        ) -> Option<Proof> {
            match self {
                Self::ProvesAcrossNames => Some(Proof {
                    hit: FIRST,
                    evidence: Evidence::Language,
                }),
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

        fn heirs(
            &self,
            lookup: &Lookup<'_>,
            target: Hit,
        ) -> Option<jfl_application::resolver::Heirs> {
            if matches!(self, Self::DeniesHeirs) {
                return Some(jfl_application::resolver::Heirs::default());
            }
            FAKE.heirs(lookup, target)
        }

        fn names_a_known_type(&self, lookup: &Lookup<'_>, below: Subtype, written: &str) -> bool {
            matches!(self, Self::KnowsEveryType) || FAKE.names_a_known_type(lookup, below, written)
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

        fn opens_class_body(&self, text: &str, name_end: usize) -> Option<bool> {
            match self {
                Self::SeesNoBodies => Some(false),
                _ => FAKE.opens_class_body(text, name_end),
            }
        }

        fn type_uses(&self, text: &str) -> Box<dyn TypeUses> {
            Box::new(Reading {
                fake: FAKE.type_uses(text),
                no_clauses: matches!(self, Self::ReadsClausesAsNo),
                names: match self {
                    Self::DeclaresOnlyMembers => Some(declared(text, false)),
                    Self::DeclaresOnlyLocals => Some(declared(text, true)),
                    _ => None,
                },
                no_braces: matches!(self, Self::SeesNoBraces),
                written: matches!(self, Self::SeesOnlyWrittenBraces).then(|| text.to_owned()),
            })
        }

        fn same_parameters(&self, lookup: &Lookup<'_>, a: Hit, b: Hit) -> bool {
            matches!(self, Self::MatchesEveryList) || FAKE.same_parameters(lookup, a, b)
        }

        fn in_type_header(&self, syntax: &SiteSyntax, header: ByteRange) -> bool {
            matches!(self, Self::ReadsEveryHeader) || FAKE.in_type_header(syntax, header)
        }

        fn imports_naming(&self, summary: &FileSummary, name: &str) -> Vec<ByteRange> {
            match self {
                Self::IgnoresImports => Vec::new(),
                Self::NamesBeyondImports => {
                    let mut named = FAKE.imports_naming(summary, name);
                    named.extend(
                        summary
                            .references()
                            .iter()
                            .filter(|site| summary.str(site.name) == name)
                            .map(|site| site.range),
                    );
                    named
                }
                Self::ReadsOnlyLastSegments => summary
                    .imports()
                    .iter()
                    .filter(|i| summary.str(i.name).rsplit('.').next() == Some(name))
                    .map(|i| i.range)
                    .collect(),
                Self::CountsLastSegments => {
                    let mut named = FAKE.imports_naming(summary, name);
                    named.extend(Self::ReadsOnlyLastSegments.imports_naming(summary, name));
                    named
                }
                _ => FAKE.imports_naming(summary, name),
            }
        }

        fn imports_type(&self, summary: &FileSummary, declaring: &[String], package: &str) -> bool {
            !matches!(self, Self::RanksNoImporter) && FAKE.imports_type(summary, declaring, package)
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
                Broken::DeniesHeirs,
                "assumes_implicit_uses_it_cannot_rule_out",
            ),
            (
                Broken::KnowsEveryType,
                "knows_no_type_that_nothing_declares",
            ),
            (
                Broken::FactsWaver(AtomicU32::new(0)),
                "decides_facts_from_the_summary_alone",
            ),
            (
                Broken::ReadsClausesAsNo,
                "reads_recorded_supertypes_in_their_clause",
            ),
            (
                Broken::DeclaresOnlyLocals,
                "declares_every_type_the_summary_holds",
            ),
            (Broken::DeclaresOnlyMembers, "declares_its_local_classes"),
            (Broken::SeesNoBraces, "sees_the_blocks_it_opens"),
            (Broken::SeesOnlyWrittenBraces, "sees_the_blocks_it_opens"),
            (Broken::SeesNoBodies, "keeps_creations_with_a_class_body"),
            (
                Broken::MatchesEveryList,
                "proves_the_same_parameters_only_for_one_list",
            ),
            (Broken::ReadsEveryHeader, "places_no_body_site_in_a_header"),
            (
                Broken::IgnoresImports,
                "names_a_type_where_an_import_names_it",
            ),
            (
                Broken::NamesBeyondImports,
                "names_a_type_where_an_import_names_it",
            ),
            (
                Broken::ReadsOnlyLastSegments,
                "names_a_type_where_an_import_names_it",
            ),
            (
                Broken::CountsLastSegments,
                "names_a_type_where_an_import_names_it",
            ),
            (Broken::RanksNoImporter, "ranks_the_importers_of_a_type"),
        ];
        for (resolver, case) in broken {
            // when
            let failed = failed(&resolver);
            // then
            assert_eq!(failed, [case], "{resolver:?}");
        }
    }
}
