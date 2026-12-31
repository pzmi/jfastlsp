//! References against javac, and the completeness oracle (IDX-11; plan §2.1, ver §7.2): the
//! references query answered over this crate's indexer (its summaries for the scan, its parse for
//! the proofs), for every declaration of the fixture project `shop` and of the generated corpus.
//!
//! **The superset.** Every site javac binds to a declaration (the recording of
//! `tools/javac-bindings`, member references included) is in `exact ∪ possible` of that
//! declaration's references, whatever the answer says of its completeness; and every `exact` site
//! is one javac binds to it. Asked at a use too: javac's sites of the declaration it binds the use
//! to are in the answer, whether or not the use's binding was proved.
//!
//! **The completeness oracle** (ver §7.2). A seeded trial picks a declaration of a project and
//! adds one more use of it in a file that may use it (its own file for a private member, its
//! package for a package-private one, any file otherwise), indexes the project again, and asks for
//! the declaration's references: the new use is in `exact ∪ possible`, or the answer says
//! `complete=false`. A planted defect (an indexer that loses the sites of the edited file) makes it
//! fail, so the oracle can see a wrong `complete=true`.

use std::collections::{BTreeMap, BTreeSet};

use jfl_adapter_java::JavaIndexer;
use jfl_application::syntax_indexer::{Indexed, SyntaxIndexError, SyntaxIndexer};
use jfl_application::{QueryCache, QueryConfig, ReferencesQuery};
use jfl_domain::{
    DeclKind, Envelope, FileSummary, Language, Modifiers, Position, Proximity, SummaryBuilder,
};
use jfl_testkit::exec::InlinePool;

use super::generator::Rng;
use super::given::{
    Binding, ROOT, Recording, World, assert_fresh, declared, generated_files, indexer,
    ledger_files, position, recording, shop_files,
};

/// A place as the differential compares it: the file under the project, and the range.
type Place = (String, Position, Position);

/// The sites javac binds to each declaration of `world`'s summaries, by the declaration's file
/// and name start.
fn bound_sites<X: SyntaxIndexer>(
    world: &World<X>,
    recorded: &Recording,
) -> BTreeMap<(String, u32), Vec<Place>> {
    let mut summaries: BTreeMap<String, FileSummary> = BTreeMap::new();
    let mut out: BTreeMap<(String, u32), Vec<Place>> = BTreeMap::new();
    for ((path, start, end), binding) in &recorded.sites {
        let Binding::Decl {
            kind,
            name,
            path: dpath,
            start: dstart,
            end: dend,
        } = binding
        else {
            continue;
        };
        let summary = summaries
            .entry(dpath.clone())
            .or_insert_with(|| world.summary(dpath));
        let Some(at) = declared(summary, kind, name, *dstart, *dend) else {
            continue;
        };
        let text = world.text(path);
        out.entry((dpath.clone(), at)).or_default().push((
            path.clone(),
            position(text, *start),
            position(text, *end),
        ));
    }
    out
}

/// The places of `locations`, by file under the project.
fn places<'a>(locations: impl Iterator<Item = &'a jfl_domain::Location>) -> BTreeSet<Place> {
    locations
        .map(|l| {
            (
                l.uri
                    .path()
                    .strip_prefix(&format!("{ROOT}/"))
                    .unwrap_or(l.uri.path())
                    .to_owned(),
                l.range.start(),
                l.range.end(),
            )
        })
        .collect()
}

/// An offset inside a name, so no neighbouring site touches it.
fn inside(start: u32, end: u32) -> u32 {
    if end > start.saturating_add(1) {
        start.saturating_add(1)
    } else {
        start
    }
}

/// What the references differential found over one project.
#[derive(Debug, Default)]
pub(super) struct Tally {
    /// Declarations asked.
    targets: usize,
    /// Sites javac binds to them.
    javac: usize,
    /// Sites answered `exact`.
    exact: usize,
    /// Answers that claimed `complete`.
    complete: usize,
    /// The constructors' runs without a name that were held against an answer.
    runs: usize,
    /// javac's sites missing from `exact ∪ possible`.
    missing: Vec<String>,
    /// `exact` sites javac does not bind to the declaration.
    wrong: Vec<String>,
}

impl Tally {
    /// Checks one answer against `want`, javac's sites of the declaration it was asked about.
    fn check(&mut self, here: &str, envelope: &Envelope, want: &[Place]) {
        let all = places(
            envelope
                .exact()
                .iter()
                .chain(envelope.possible().iter().map(|p| &p.location)),
        );
        let exact = places(envelope.exact().iter());
        let want_set: BTreeSet<Place> = want.iter().cloned().collect();
        self.exact = self.exact.saturating_add(exact.len());
        self.complete = self
            .complete
            .saturating_add(usize::from(envelope.complete()));
        for w in &want_set {
            if !all.contains(w) {
                self.missing.push(format!(
                    "{here}: javac's {w:?} is in neither exact nor possible (complete={})",
                    envelope.complete()
                ));
            }
        }
        for e in exact.difference(&want_set) {
            self.wrong
                .push(format!("{here}: exact {e:?} is not javac's"));
        }
    }

    /// A place where a constructor runs unnamed is in the answer, or the answer does not say that it is complete.
    fn check_runs(&mut self, here: &str, envelope: &Envelope, runs: &[Place]) {
        self.runs = self.runs.saturating_add(runs.len());
        if envelope.complete() {
            let possible = envelope.possible().iter().map(|p| &p.location);
            let all = places(envelope.exact().iter().chain(possible));
            for run in runs.iter().filter(|r| !all.contains(r)) {
                self.missing.push(format!(
                    "{here}: it runs at {run:?}, and the answer says complete"
                ));
            }
        }
    }
}

/// Asks the references of every declaration of `world` and checks each answer against javac.
pub(super) fn differential(world: &mut World, recorded: &Recording) -> Tally {
    let bound = bound_sites(world, recorded);
    let cache = QueryCache::new(jfl_composition::languages::resolvers());
    let runs = constructor_runs(world, recorded);
    let mut tally = Tally::default();
    let paths: Vec<String> = world.files().iter().map(|(p, _)| p.clone()).collect();
    for path in &paths {
        let summary = world.summary(path);
        for (_, d) in summary.declarations() {
            let (start, end) = (d.name_range.start().get(), d.name_range.end().get());
            let envelope = world.refs(path, inside(start, end), &cache);
            let want = bound
                .get(&(path.clone(), start))
                .map_or(&[][..], Vec::as_slice);
            tally.targets = tally.targets.saturating_add(1);
            tally.javac = tally.javac.saturating_add(want.len());
            let here = format!("{path}:{start} `{}` {:?}", summary.str(d.name), d.kind);
            tally.check(&here, &envelope, want);
            let run = runs.get(&(path.clone(), start));
            tally.check_runs(&here, &envelope, run.map_or(&[][..], Vec::as_slice));
        }
    }
    assert_eq!(
        tally.runs,
        recorded.runs.len(),
        "a constructor that runs without its name was asked for by no declaration"
    );
    tally
}

/// Asks the references at every use javac binds to a declaration of `world`, and checks the
/// answer against javac's sites of that declaration.
fn differential_at_uses(world: &mut World, recorded: &Recording) -> Tally {
    let bound = bound_sites(world, recorded);
    let cache = QueryCache::new(jfl_composition::languages::resolvers());
    let mut tally = Tally::default();
    let mut summaries: BTreeMap<String, FileSummary> = BTreeMap::new();
    for ((path, start, end), binding) in &recorded.sites {
        let Binding::Decl {
            kind,
            name,
            path: dpath,
            start: dstart,
            end: dend,
        } = binding
        else {
            continue;
        };
        let summary = summaries
            .entry(dpath.clone())
            .or_insert_with(|| world.summary(dpath));
        let Some(at) = declared(summary, kind, name, *dstart, *dend) else {
            continue;
        };
        let has_site = world
            .summary(path)
            .references()
            .iter()
            .any(|r| r.range.start().get() == *start && r.range.end().get() == *end);
        if !has_site {
            continue;
        }
        let envelope = world.refs(path, inside(*start, *end), &cache);
        let want = bound
            .get(&(dpath.clone(), at))
            .map_or(&[][..], Vec::as_slice);
        tally.targets = tally.targets.saturating_add(1);
        tally.javac = tally.javac.saturating_add(want.len());
        tally.check(&format!("{path}:{start} `{name}`"), &envelope, want);
    }
    tally
}

/// Where each constructor runs without its name, by its declaration's file and place.
fn constructor_runs(world: &World, recorded: &Recording) -> BTreeMap<(String, u32), Vec<Place>> {
    let mut out: BTreeMap<(String, u32), Vec<Place>> = BTreeMap::new();
    for run in &recorded.runs {
        let (declared_in, from, to) = &run.constructor;
        let summary = world.summary(declared_in);
        let at = declared(&summary, "CONSTRUCTOR", "<init>", *from, *to)
            .unwrap_or_else(|| panic!("no constructor is declared at {:?}", run.constructor));
        let (path, start, end) = &run.site;
        let text = world.text(path);
        let bytes = usize::try_from(*start).unwrap()..usize::try_from(*end).unwrap();
        let name = text.get(bytes).unwrap_or("");
        let word = |c: char| c.is_alphanumeric() || c == '_' || c == '$';
        assert!(
            !name.is_empty() && name.chars().all(word),
            "no name is at {:?}",
            run.site
        );
        let place = (path.clone(), position(text, *start), position(text, *end));
        out.entry((declared_in.clone(), at))
            .or_default()
            .push(place);
    }
    out
}

pub(super) fn assert_clean(tally: &Tally) {
    assert!(
        tally.missing.is_empty() && tally.wrong.is_empty(),
        "{} missing and {} wrong over {} declarations:\n{}\n{}",
        tally.missing.len(),
        tally.wrong.len(),
        tally.targets,
        tally.missing.join("\n"),
        tally.wrong.join("\n")
    );
}

#[test]
fn should_hold_every_javac_site_and_only_javac_s_as_exact_when_any_declaration_of_shop_is_asked() {
    // given
    let mut world = World::shop();
    let recorded = recording("shop");
    assert_fresh(&world, &recorded, "shop");
    // when
    let tally = differential(&mut world, &recorded);
    // then
    assert_clean(&tally);
    assert!(tally.javac >= SHOP_JAVAC_SITES, "{tally:?}");
    assert!(tally.exact >= SHOP_REFS_EXACT, "{tally:?}");
    assert!(tally.complete >= SHOP_REFS_COMPLETE, "{tally:?}");
}

#[test]
fn should_hold_every_javac_site_and_only_javac_s_as_exact_when_any_declaration_of_the_generated_corpus_is_asked()
 {
    // given
    let mut world = World::generated();
    let recorded = recording("generated");
    assert_fresh(&world, &recorded, "generated");
    // when
    let tally = differential(&mut world, &recorded);
    // then
    assert_clean(&tally);
    assert!(tally.javac >= GENERATED_JAVAC_SITES, "{tally:?}");
    assert!(tally.exact >= GENERATED_REFS_EXACT, "{tally:?}");
}

/// What hover counts and what the references list holds, for each type of `world` where they differ, and
/// how many types were asked.
fn miscounted(world: &mut World) -> (usize, Vec<String>) {
    let cache = QueryCache::new(jfl_composition::languages::resolvers());
    let config = jfl_application::QueryConfig::default();
    let paths: Vec<String> = world.files().iter().map(|(p, _)| p.clone()).collect();
    let mut types = 0_usize;
    let mut differ = Vec::new();
    for path in &paths {
        let summary = world.summary(path);
        for (_, d) in summary.declarations().filter(|(_, d)| d.kind.is_type()) {
            types = types.saturating_add(1);
            let at = inside(d.name_range.start().get(), d.name_range.end().get());
            let counts = world.hover_config(path, at, &config).references.unwrap();
            let list = world.refs(path, at, &cache);
            let counted = counts.exact.saturating_add(counts.possible);
            let listed = list.exact().len().saturating_add(list.possible().len());
            if usize::try_from(counted) != Ok(listed) {
                let name = summary.str(d.name);
                differ.push(format!(
                    "{path} `{name}`: {counted} counted, {listed} listed"
                ));
            }
        }
    }
    (types, differ)
}

#[test]
fn should_count_in_hover_what_the_list_holds_when_any_type_of_the_fixtures_is_asked() {
    // given: the fixture projects, and imports that name a type before their last segment, in it, and in both
    let twice = [
        (
            "a/T.java",
            "package a;\npublic class T {\n  public static class T2 {}\n  public static int s;\n}\n",
        ),
        (
            "T/T.java",
            "package T;\npublic class T {\n  public static int s;\n}\n",
        ),
        (
            "b/U.java",
            "package b;\nimport a.T;\nimport a.T.T2;\nimport static a.T.*;\nimport static a.T.s;\nclass U { T t; }\n",
        ),
        (
            "b/V.java",
            "package b;\nimport T.T;\nimport static T.T.s;\nclass V {}\n",
        ),
    ];
    let twice = twice.map(|(path, text)| (path.to_owned(), text.as_bytes().to_vec()));
    let mut worlds = [
        World::shop(),
        World::generated(),
        World::new(ledger_files()),
        World::new(twice.to_vec()),
    ];

    // when
    let counted = worlds.each_mut().map(miscounted);

    // then
    for (types, differ) in counted {
        assert!(types > 2, "{types} types");
        assert_eq!(differ, Vec::<String>::new());
    }
}

#[test]
fn should_hold_every_javac_site_of_the_bound_declaration_when_refs_are_asked_at_a_use() {
    // given
    let mut world = World::shop();
    let recorded = recording("shop");
    assert_fresh(&world, &recorded, "shop");
    // when
    let tally = differential_at_uses(&mut world, &recorded);
    // then
    assert_clean(&tally);
    assert!(tally.targets >= SHOP_USES, "{tally:?}");
}

/// How many javac sites bind to `shop`'s declarations: fewer means the project or the recording
/// shrank (floors, as IDX-11 landed: never lowered to get green).
const SHOP_JAVAC_SITES: usize = 184;
/// `exact` references over `shop`'s declarations when IDX-11 landed.
const SHOP_REFS_EXACT: usize = 66;
/// Answers over `shop`'s declarations that claimed `complete` when IDX-11 landed.
const SHOP_REFS_COMPLETE: usize = 176;
/// Uses of `shop` asked.
const SHOP_USES: usize = 183;
/// The same floors for the generated corpus.
const GENERATED_JAVAC_SITES: usize = 601;
const GENERATED_REFS_EXACT: usize = 232;

// The completeness oracle (ver §7.2).

/// An indexer that loses the reference sites of every file holding `marker`: the planted
/// defect of the oracle's own test (a file the index ignores while claiming it indexed).
#[derive(Debug, Clone)]
struct Ignoring {
    inner: JavaIndexer<InlinePool>,
    marker: &'static str,
}

impl SyntaxIndexer for Ignoring {
    fn language(&self) -> Language {
        Language::Java
    }

    fn grammar(&self) -> jfl_application::syntax_indexer::GrammarId {
        self.inner.grammar()
    }

    fn summariser_version(&self) -> jfl_domain::RaisedBy {
        self.inner.summariser_version()
    }

    fn index(
        &self,
        bytes: Vec<u8>,
    ) -> impl Future<Output = Result<Indexed, SyntaxIndexError>> + Send {
        let ignore = String::from_utf8_lossy(&bytes).contains(self.marker);
        let indexed = self.inner.index_blocking(&bytes).map(|mut indexed| {
            if ignore {
                indexed.summary = indexed.summary.without_references();
            }
            indexed
        });
        core::future::ready(indexed)
    }
}

/// The name of the class a trial adds.
const PROBE: &str = "ProbeCaller";

/// One trial's outcome.
#[derive(Debug, PartialEq, Eq)]
enum Trial {
    /// The added use is in the answer.
    Found,
    /// The added use is not, and the answer says it is incomplete.
    Incomplete,
    /// The added use is not, and the answer claims `complete`: a counterexample.
    Counterexample(String),
    /// No declaration of a kind the trial can use was picked.
    Skipped,
}

/// Whether `d` is accessible only from its package (the rule `references` applies).
fn package_private(summary: &FileSummary, d: &jfl_domain::Declaration) -> bool {
    let access = Modifiers::PUBLIC
        .with(Modifiers::PROTECTED)
        .with(Modifiers::PRIVATE);
    if d.modifiers.bits() & access.bits() != 0
        || matches!(
            d.kind,
            DeclKind::EnumConstant | DeclKind::RecordComponent | DeclKind::AnnotationElement
        )
    {
        return false;
    }
    d.parent
        .and_then(|p| summary.declaration(p))
        .is_none_or(|p| !matches!(p.kind, DeclKind::Interface | DeclKind::Annotation))
}

/// The use a trial writes of `d`, and where its name starts in it.
fn use_of(summary: &FileSummary, d: &jfl_domain::Declaration) -> Option<(String, usize)> {
    let name = summary.str(d.name);
    let args = |n: usize| vec!["null"; n].join(", ");
    let params = usize::try_from(d.params.len).ok()?;
    let (code, at) = match d.kind {
        DeclKind::Method | DeclKind::RecordComponent | DeclKind::AnnotationElement => {
            let n = if d.kind == DeclKind::Method {
                params
            } else {
                0
            };
            (format!("x.{name}({})", args(n)), 2)
        }
        DeclKind::Field | DeclKind::EnumConstant => (format!("x.{name}"), 2),
        DeclKind::Constructor => {
            let owner = d.parent.and_then(|p| summary.declaration(p))?;
            if owner.kind != DeclKind::Class || owner.modifiers.contains(Modifiers::ABSTRACT) {
                return None;
            }
            (format!("new {name}({})", args(params)), 4)
        }
        kind if kind.is_type() => (format!("({name}) x"), 1),
        _ => return None,
    };
    Some((
        format!("return {code};"),
        "return ".len().saturating_add(at),
    ))
}

/// One seeded trial over `files` (module documentation), indexed by `make`'s indexer, its use
/// added to a file under `module` (`""` for any).
fn trial<X: SyntaxIndexer>(
    files: &[(String, Vec<u8>)],
    summaries: &[FileSummary],
    module: &str,
    seed: u64,
    make: impl Fn() -> X,
) -> Trial {
    let mut rng = Rng(seed);
    let decls: Vec<(usize, jfl_domain::DeclId)> = summaries
        .iter()
        .enumerate()
        .flat_map(|(f, s)| s.declarations().map(move |(id, _)| (f, id)))
        .collect();
    let Some(&(file, id)) = usize::try_from(rng.below(count(decls.len())))
        .ok()
        .and_then(|i| decls.get(i))
    else {
        return Trial::Skipped;
    };
    let (Some(summary), Some((path, _))) = (summaries.get(file), files.get(file)) else {
        return Trial::Skipped;
    };
    let Some(d) = summary.declaration(id) else {
        return Trial::Skipped;
    };
    if d.modifiers.contains(Modifiers::PRIVATE) {
        // Only its top-level type may use it: kept out of the trials, which add a type.
        return Trial::Skipped;
    }
    let Some((body, name_at)) = use_of(summary, d) else {
        return Trial::Skipped;
    };
    // The file the use goes in: any, or one of the declaration's package.
    let package = summary.package().unwrap_or("");
    let hosts: Vec<usize> = (0..files.len())
        .filter(|&f| {
            files
                .get(f)
                .is_some_and(|(path, _)| path.starts_with(module))
        })
        .filter(|&f| {
            !package_private(summary, d)
                || summaries
                    .get(f)
                    .is_some_and(|s| s.package().unwrap_or("") == package)
        })
        .collect();
    let Some(&host) = usize::try_from(rng.below(count(hosts.len())))
        .ok()
        .and_then(|i| hosts.get(i))
    else {
        return Trial::Skipped;
    };
    let mut edited = files.to_vec();
    let Some((host_path, host_bytes)) = edited.get_mut(host) else {
        return Trial::Skipped;
    };
    let prefix = format!("\nclass {PROBE}{seed:x} {{\n    Object probe(Object x) {{\n        ");
    let start = host_bytes
        .len()
        .saturating_add(prefix.len())
        .saturating_add(name_at);
    host_bytes.extend_from_slice(format!("{prefix}{body}\n    }}\n}}\n").as_bytes());
    let name = summary.str(d.name);
    let added = (
        host_path.clone(),
        u32::try_from(start).ok(),
        u32::try_from(start.saturating_add(name.len())).ok(),
    );
    let (host_path, Some(added_start), Some(added_end)) = added else {
        return Trial::Skipped;
    };
    let mut world = World::with_indexer(edited, make());
    let offset = inside(d.name_range.start().get(), d.name_range.end().get());
    let envelope = world.refs(
        path,
        offset,
        &QueryCache::new(jfl_composition::languages::resolvers()),
    );
    let text = world.text(&host_path);
    let want: Place = (
        host_path.clone(),
        position(text, added_start),
        position(text, added_end),
    );
    let all = places(
        envelope
            .exact()
            .iter()
            .chain(envelope.possible().iter().map(|p| &p.location)),
    );
    if all.contains(&want) {
        Trial::Found
    } else if envelope.complete() {
        Trial::Counterexample(format!(
            "seed {seed:#x}: `{name}` ({:?}) of {path}, used in {host_path}: missing, complete=true",
            d.kind
        ))
    } else {
        Trial::Incomplete
    }
}

/// The trials of `seeds` over `files`, their uses added under `module`.
fn oracle<X: SyntaxIndexer>(
    files: &[(String, Vec<u8>)],
    module: &str,
    seeds: core::ops::Range<u64>,
    make: impl Fn() -> X + Copy,
) -> Vec<Trial> {
    let indexer = indexer();
    let summaries: Vec<FileSummary> = files
        .iter()
        .map(|(_, b)| {
            indexer.index_blocking(b).map_or_else(
                |_| SummaryBuilder::new(Language::Java).finish(),
                |i| i.summary,
            )
        })
        .collect();
    seeds
        .map(|seed| trial(files, &summaries, module, ORACLE_SEED ^ seed, make))
        .collect()
}

/// `n` as a bound for [`Rng::below`].
fn count(n: usize) -> u64 {
    u64::try_from(n).unwrap_or(u64::MAX)
}

/// The oracle's base seed; each trial XORs its number in.
const ORACLE_SEED: u64 = 0x1D11_2026_1124_0001;

/// Trials per project in the gate's budget.
const TRIALS: u64 = 48;

fn summarise(trials: &[Trial]) -> (usize, usize, Vec<String>) {
    let found = trials.iter().filter(|t| **t == Trial::Found).count();
    let incomplete = trials.iter().filter(|t| **t == Trial::Incomplete).count();
    let counter = trials
        .iter()
        .filter_map(|t| match t {
            Trial::Counterexample(c) => Some(c.clone()),
            _ => None,
        })
        .collect();
    (found, incomplete, counter)
}

#[test]
fn should_find_every_added_use_or_say_incomplete_when_the_oracle_adds_one_to_each_project() {
    // given
    let projects = [("shop", shop_files()), ("generated", generated_files())];
    for (name, files) in &projects {
        // when
        let trials = oracle(files, "", 0..TRIALS, indexer);
        // then
        let (found, incomplete, counter) = summarise(&trials);
        assert!(counter.is_empty(), "{name}: {}", counter.join("\n"));
        assert!(
            found >= ORACLE_FOUND,
            "{name}: only {found} of {TRIALS} trials found their use ({incomplete} incomplete)"
        );
    }
}

#[test]
fn should_find_every_added_use_or_say_incomplete_when_each_module_of_the_ledger_gets_one() {
    // given
    let files = ledger_files();
    for module in ["ledger-core/", "ledger-api/", "ledger-app/"] {
        // when
        let trials = oracle(&files, module, 0..TRIALS, indexer);
        // then
        let (found, incomplete, counter) = summarise(&trials);
        assert!(counter.is_empty(), "{module}: {}", counter.join("\n"));
        assert!(
            found >= LEDGER_FOUND,
            "{module}: only {found} of {TRIALS} trials found their use ({incomplete} incomplete)"
        );
    }
}

#[test]
fn should_find_a_counterexample_when_the_index_ignores_the_edited_file() {
    // given: the planted defect, an index that drops the edited file's sites and calls it
    // indexed
    let files = shop_files();
    let ignoring = || Ignoring {
        inner: indexer(),
        marker: PROBE,
    };
    // when
    let trials = oracle(&files, "", 0..TRIALS, ignoring);
    // then
    let (found, _, counter) = summarise(&trials);
    assert_eq!(found, 0);
    assert!(
        !counter.is_empty(),
        "the oracle saw no wrong complete=true under the planted defect"
    );
}

/// Trials that must find their use: fewer means the trials stopped testing anything (every
/// answer incomplete or skipped).
const ORACLE_FOUND: usize = 40;
/// The same floor for each module of the ledger, which has fewer uses a trial can write.
const LEDGER_FOUND: usize = 34;

/// `shop` with `extra` files added, and the references of `Tally.post(int)` over it.
fn tally_post_with(extra: &[(&str, &str)]) -> Envelope {
    let mut files = shop_files();
    for (path, text) in extra {
        files.push(((*path).to_owned(), text.as_bytes().to_vec()));
    }
    files.sort();
    let mut world = World::new(files);
    let path = "src/main/java/com/acme/refs/Tally.java";
    let at = world.text(path).find("post(int amount)").unwrap();
    world.refs(
        path,
        u32::try_from(at).unwrap().saturating_add(1),
        &QueryCache::new(jfl_composition::languages::resolvers()),
    )
}

#[test]
fn should_stay_complete_and_say_generated_code_is_not_covered_when_a_file_uses_a_known_annotation_processor()
 {
    // given: a file of the view that imports Lombok
    let lombok = (
        "src/main/java/com/acme/refs/Mapped.java",
        "package com.acme.refs;\n\nimport lombok.Getter;\n\n@Getter\nclass Mapped {\n    int weight;\n}\n",
    );
    // when
    let plain = tally_post_with(&[]);
    let processed = tally_post_with(&[lombok]);
    // then
    assert!(plain.complete(), "{:?}", plain.incomplete_because());
    assert!(processed.complete(), "{:?}", processed.incomplete_because());
    assert_eq!(plain.not_covered(), []);
    assert_eq!(
        processed.not_covered(),
        [jfl_domain::NotCovered::GeneratedCode { files: 1 }]
    );
}

#[test]
fn should_leave_every_site_possible_and_say_declared_twice_when_a_type_is_in_two_source_sets() {
    // given: a second `com.acme.refs.Tally`, as a test source set would hold
    let copy = (
        "src/test/java/com/acme/refs/Tally.java",
        include_str!(
            "../../../../fixtures/java/projects/shop/src/main/java/com/acme/refs/Tally.java"
        ),
    );
    // when
    let once = tally_post_with(&[]);
    let twice = tally_post_with(&[copy]);
    // then: the sites proved once are only possible now
    assert!(!once.exact().is_empty());
    assert!(twice.exact().is_empty());
    assert!(twice.possible().len() >= once.exact().len() + once.possible().len());
    assert_eq!(
        twice.incomplete_because(),
        [jfl_domain::IncompleteReason::TargetDeclaredTwice]
    );
}

#[test]
fn should_say_syntax_errors_when_a_file_of_the_view_does_not_parse() {
    // given: a file of the view with a syntax error, whose recovery may lose a use of `post`
    let broken = (
        "src/main/java/com/acme/refs/Broken.java",
        "package com.acme.refs;\n\nclass Broken {\n    void f(Tally t) {\n        t.post(1\n    }\n}\n",
    );
    let mut files = shop_files();
    files.push((broken.0.to_owned(), broken.1.as_bytes().to_vec()));
    files.sort();
    let mut world = World::new(files);
    let path = "src/main/java/com/acme/refs/Tally.java";
    let at = u32::try_from(world.text(path).find("post(int amount)").unwrap())
        .unwrap()
        .saturating_add(1);
    // when
    let references = world.refs(
        path,
        at,
        &QueryCache::new(jfl_composition::languages::resolvers()),
    );
    let definition = world.def(
        path,
        at,
        &QueryCache::new(jfl_composition::languages::resolvers()),
    );
    // then: both answers withdraw `complete` for it
    let reason = jfl_domain::IncompleteReason::SyntaxErrors { files: 1 };
    assert_eq!(
        references.incomplete_because(),
        core::slice::from_ref(&reason)
    );
    assert_eq!(definition.incomplete_because(), [reason]);
}

#[test]
fn should_say_syntax_errors_of_symbols_when_a_file_that_does_not_parse_lost_one() {
    // given: a file whose syntax error hides its second class, on a line that says nothing of what is open
    let torn = "package a;\n\nclass Torn { void open(int n { n( class Hidden {}\n";
    let whole = "package a;\n\nclass Whole {}\n";
    let files = [("a/Torn.java", torn), ("a/Whole.java", whole)];
    let files = files.map(|(path, text)| (path.to_owned(), text.as_bytes().to_vec()));
    let mut world = World::new(files.to_vec());

    // when
    let (outline, found) = world.symbols("a/Torn.java", "Hidden");
    let (other, _) = world.symbols("a/Whole.java", "Hidden");

    // then: neither answer that lacks it is complete; the outline of a file that parses is
    let reason = [jfl_domain::IncompleteReason::SyntaxErrors { files: 1 }];
    assert!(outline.symbols.iter().all(|s| s.name != "Hidden"));
    assert!(found.symbols.is_empty(), "{found:?}");
    assert_eq!(outline.completeness.reasons(), reason);
    assert_eq!(found.completeness.reasons(), reason);
    assert!(other.completeness.is_complete());
}

#[test]
fn should_count_build_scripts_and_build_src_only_for_build_logic_when_a_view_has_them() {
    // given: Groovy build scripts, a Groovy source in `buildSrc` and a Java plugin beside it,
    // which only the build's scripts and `buildSrc` can see; each names both targets or the plugin's
    let plugin = "buildSrc/src/main/java/conventions/Conventions.java";
    let mut files = shop_files();
    for (path, text) in [
        ("build.gradle", "conventions.pin(1)\nledger.post(2)\n"),
        ("settings.gradle", "// pin, post\n"),
        (
            "buildSrc/src/main/groovy/conventions/Lock.groovy",
            "package conventions\nclass Lock { def pin(c) { c.pin(3) } }\n",
        ),
        (
            plugin,
            "package conventions;\n\npublic class Conventions {\n    public void pin(int level) {}\n}\n",
        ),
    ] {
        files.push((path.to_owned(), text.as_bytes().to_vec()));
    }
    files.sort();
    let mut world = World::new(files);
    let tally = "src/main/java/com/acme/refs/Tally.java";
    let post = u32::try_from(world.text(tally).find("post(int amount)").unwrap())
        .unwrap()
        .saturating_add(1);
    let pin = u32::try_from(world.text(plugin).find("pin(int level)").unwrap())
        .unwrap()
        .saturating_add(1);
    // when
    let main = world.refs(
        tally,
        post,
        &QueryCache::new(jfl_composition::languages::resolvers()),
    );
    let build_logic = world.refs(
        plugin,
        pin,
        &QueryCache::new(jfl_composition::languages::resolvers()),
    );
    // then: the main source set's target has no place in a script; the plugin's has one in all three
    // scripts' and sources' files
    let scripts = |e: &Envelope| -> Vec<String> {
        let uris = e
            .possible()
            .iter()
            .map(|hit| hit.location.uri.path().to_owned());
        let mut files: Vec<String> = uris
            .filter(|path| !path.ends_with(".java"))
            .filter_map(|path| path.rsplit('/').next().map(ToOwned::to_owned))
            .collect();
        files.dedup();
        files
    };
    assert!(main.complete(), "{:?}", main.incomplete_because());
    assert!(scripts(&main).is_empty(), "{:?}", scripts(&main));
    assert_eq!(
        scripts(&build_logic),
        ["build.gradle", "Lock.groovy", "settings.gradle"]
    );
}

#[test]
fn should_prove_the_nearest_files_when_the_allowance_reaches_no_more() {
    // given: uses of `a.A` in its file, in its package and in two files that
    // import it, the nearest last by path; each can be proved
    let used = |head: &str, name: &str, used: &str| {
        let text = format!("{head}\nclass {name} {{\n    {used} one() {{ return null; }}\n}}\n");
        text.into_bytes()
    };
    let nested = "package z;\n\npublic class A {\n    A own() { return null; }\n}\n";
    let files = [
        (
            "a/Far.java",
            used("package a;\n\nimport z.*;\nimport z.A;\n", "Far", "A"),
        ),
        (
            "b/Other.java",
            used("package b;\n\nimport z.A;\n", "Other", "A"),
        ),
        ("z/A.java", nested.as_bytes().to_vec()),
        (
            "z/Beside.java",
            used("package z;\n\nimport z.A;\n", "Beside", "A"),
        ),
    ];
    let mut world = World::new(files.map(|(p, b)| (p.to_owned(), b)).to_vec());
    let offset = u32::try_from(world.text("z/A.java").find("A {").unwrap()).unwrap();
    let mut asked = |allowance: usize| {
        let config = QueryConfig {
            proofs_allowance: allowance,
            ..QueryConfig::default()
        };
        let found = world.refs_config("z/A.java", offset, &config, |_| {});
        let files: BTreeSet<String> = places(found.exact().iter())
            .into_iter()
            .map(|place| place.0)
            .collect();
        let mut all = places(found.exact().iter());
        all.extend(places(found.possible().iter().map(|p| &p.location)));
        let unsaid = found.possible().iter().filter(|hit| {
            hit.why.detail() != Some("not checked: nearer files used up the allowance for proofs")
        });
        (
            files,
            all,
            unsaid.count(),
            found.complete(),
            found.incomplete_because().to_vec(),
        )
    };

    // when: an allowance for one file, two, three, and all
    let answers = [1, 5_000, 10_000, usize::MAX].map(&mut asked);

    // then: the nearest are proved, the rest `possible` saying why; the list and what it says of itself
    // are the same
    let near = ["z/A.java", "z/Beside.java", "a/Far.java", "b/Other.java"];
    let [.., whole] = &answers;
    for (answer, reached) in answers.iter().zip(1_usize..) {
        let (files, all, unsaid, ..) = answer;
        let wanted = near.iter().take(reached);
        assert_eq!(files, &wanted.map(|p| (*p).to_owned()).collect());
        assert_eq!((all, *unsaid), (&whole.1, 0), "{reached}");
        assert_eq!((&answer.3, &answer.4), (&whole.3, &whole.4), "{reached}");
    }
    assert_eq!(answers, [1, 5_000, 10_000, usize::MAX].map(&mut asked));
}

#[test]
fn should_list_every_site_before_it_proves_one_when_the_deadline_is_near() {
    // given: more files that use `a.A` than are read at once
    use super::implementations::After;
    let mut files = vec![(
        "a/A.java".to_owned(),
        b"package a;\n\npublic class A {}\n".to_vec(),
    )];
    for n in 0..40 {
        files.push((
            format!("b/B{n}.java"),
            format!("package b;\n\nimport a.A;\n\nclass B{n} {{\n    A one;\n}}\n").into_bytes(),
        ));
    }
    let mut world = World::new(files);
    let offset = u32::try_from(world.text("a/A.java").find("A {").unwrap()).unwrap();
    let mut listed = |deadline: &After| {
        let cache = QueryCache::new(jfl_composition::languages::resolvers());
        let found = world.refs_with("a/A.java", offset, deadline, &cache);
        let missed = found
            .incomplete_because()
            .contains(&jfl_domain::IncompleteReason::Deadline);
        (missed, found.exact().len(), found.possible().len())
    };
    let whole = listed(&After::new(usize::MAX));

    // when: the deadline passes at each reading in turn, until nothing is missed
    let first = (1..10_000)
        .map(|n| listed(&After::new(n)))
        .find(|(missed, ..)| !missed);

    // then: every site is listed (each field and each import, which can be proved), and not one was
    // proved yet
    assert_eq!(whole, (false, 80, 0));
    assert_eq!(first, Some((false, 0, 80)));
}

#[test]
fn should_say_a_file_with_a_use_is_stale_when_it_changed_after_the_pin() {
    // given
    use super::implementations::After;
    use jfl_application::queries::Missed;
    let mut world = World::new(vec![
        (
            "a/A.java".to_owned(),
            b"package a;\n\npublic interface A {}\n".to_vec(),
        ),
        (
            "a/B.java".to_owned(),
            b"package a;\n\nclass B implements A {}\n".to_vec(),
        ),
    ]);
    let offset = u32::try_from(world.text("a/A.java").find("A {").unwrap()).unwrap();
    let moved = b"// moved\npackage a;\n\nclass B implements A {}\n";

    // when: the file is rewritten after the request pinned its generation, with all the time there is
    let (_, uses, _) = world.lists_after(
        "a/A.java",
        offset,
        || After::new(usize::MAX),
        |tree| tree.write("m/a/B.java", moved).unwrap(),
    );

    // then
    assert_eq!(uses.missed, Missed::Stale(1));
    assert!(uses.envelope.possible().is_empty());
}

#[test]
fn should_send_no_list_short_without_saying_so_when_the_deadline_passes_at_any_reading() {
    // given: more files that name `a.A` than are read at once, asked at a use, whose binding takes time too
    use super::implementations::After;
    use jfl_application::queries::{ListName, Listed, Missed, Unbound};
    let mut files = vec![(
        "a/A.java".to_owned(),
        b"package a;\n\npublic interface A {}\n".to_vec(),
    )];
    for n in 0..40 {
        files.push((
            format!("b/B{n}.java"),
            format!("package b;\n\nimport a.A;\n\nclass B{n} implements A {{\n    A one;\n}}\n")
                .into_bytes(),
        ));
    }
    let mut world = World::new(files);
    let offset = u32::try_from(world.text("b/B0.java").find("A one").unwrap()).unwrap();
    let all = |listed: &Listed| {
        let envelope = &listed.envelope;
        let possible = envelope.possible().iter().map(|p| &p.location);
        places(envelope.exact().iter().chain(possible))
    };
    let (_, uses, below) = world.lists("b/B0.java", offset, || After::new(usize::MAX));
    let whole = [all(&uses), all(&below)];

    // when: the deadline passes at each reading in turn, until no list is said to miss anything
    let mut said = Vec::new();
    for n in 1..10_000 {
        let (name, uses, below) = world.lists("b/B0.java", offset, || After::new(n));
        // then: a list not said to miss anything is the whole one, and a name not known is said to be
        assert!(
            name == ListName::Name("A".to_owned()) || name == ListName::Unknown(Unbound::Deadline),
            "at reading {n}: {name:?}"
        );
        for (listed, whole) in [&uses, &below].into_iter().zip(&whole) {
            if listed.missed == Missed::Nothing {
                assert_eq!(&all(listed), whole, "at reading {n}");
            }
        }
        said.push((name, uses.missed, below.missed));
        if (uses.missed, below.missed) == (Missed::Nothing, Missed::Nothing) {
            break;
        }
    }
    assert_eq!(whole.each_ref().map(BTreeSet::len), [120, 40]);
    let unbound = Missed::Unbound(Unbound::Deadline);
    let late = ListName::Unknown(Unbound::Deadline);
    assert!(said.contains(&(late, unbound, unbound)), "{said:?}");
    for missed in [Missed::Deadline, Missed::Nothing] {
        assert!(said.iter().any(|(_, uses, _)| *uses == missed), "{said:?}");
        assert!(said.iter().any(|(.., below)| *below == missed), "{said:?}");
    }
}

#[test]
fn should_keep_a_site_possible_saying_why_when_the_deadline_cuts_its_proof() {
    // given: `a.A` and the uses of it `b.B` imports, which the syntax-tree resolver proves
    use super::implementations::{After, CUT_PROOF};
    let mut world = World::new(vec![
        (
            "a/A.java".to_owned(),
            b"package a;\n\npublic class A {}\n".to_vec(),
        ),
        (
            "b/B.java".to_owned(),
            b"package b;\n\nimport a.A;\n\nclass B {\n    A one;\n\n    A two() { return null; }\n}\n"
                .to_vec(),
        ),
    ]);
    let offset = u32::try_from(world.text("a/A.java").find("A {").unwrap()).unwrap();
    let whole = world.refs_with(
        "a/A.java",
        offset,
        &After::new(usize::MAX),
        &QueryCache::new(jfl_composition::languages::resolvers()),
    );
    let all = |e: &Envelope| {
        let mut out: Vec<Place> = places(e.exact().iter())
            .into_iter()
            .chain(places(e.possible().iter().map(|p| &p.location)))
            .collect();
        out.sort();
        out
    };
    assert!(!whole.exact().is_empty());

    // when: the deadline passes at each reading in turn, until one run never reaches it
    let mut kept = 0_usize;
    for n in 1..10_000 {
        let deadline = After::new(n);
        let cut = world.refs_with(
            "a/A.java",
            offset,
            &deadline,
            &QueryCache::new(jfl_composition::languages::resolvers()),
        );
        if !deadline.ever_passed() {
            assert_eq!(all(&cut), all(&whole), "at reading {n}");
            break;
        }
        if cut
            .incomplete_because()
            .contains(&jfl_domain::IncompleteReason::Deadline)
        {
            continue;
        }
        // then: a cut proof costs precision only: every site kept, completeness unchanged, the
        // site that lost its proof `possible` saying why
        assert_eq!(all(&cut), all(&whole), "at reading {n}");
        assert_eq!(cut.complete(), whole.complete(), "at reading {n}");
        let proved = places(whole.exact().iter());
        for hit in cut.possible() {
            if places(std::iter::once(&hit.location)).is_subset(&proved) {
                kept = kept.saturating_add(1);
                assert_eq!(hit.why.detail(), Some(CUT_PROOF), "at reading {n}");
            }
        }
    }
    assert!(kept >= 1, "{kept}");
}

#[test]
fn should_say_that_no_use_was_checked_when_the_deadline_passes_while_the_file_is_looked_up() {
    // given: twenty uses in the last of sixty types, the others in chains of ten without the field, so
    // that looking it up in the file reads the deadline some times before any proof
    use super::implementations::{After, CUT_PROOF};
    let mut user = "package b;\n\nimport a.K;\n\nclass U {\n".to_owned();
    for i in 0..60 {
        let above = if i % 10 == 9 {
            String::new()
        } else {
            format!(" extends C{}", i + 1)
        };
        user.push_str(&format!("    static class C{i}{above} {{}}\n"));
    }
    user.push_str("    static class Last extends K {\n        void m() {\n");
    user.push_str(&"            foo++;\n".repeat(20));
    user.push_str("        }\n    }\n}\n");
    let declaring = "package a;\n\npublic class K {\n    public int foo;\n}\n";
    let mut world = World::new(vec![
        ("a/K.java".to_owned(), declaring.as_bytes().to_vec()),
        ("b/U.java".to_owned(), user.into_bytes()),
    ]);
    let offset = u32::try_from(declaring.find("foo").unwrap()).unwrap();
    let mut asked = |deadline: &After| {
        let cache = QueryCache::new(jfl_composition::languages::resolvers());
        world.refs_with("a/K.java", offset, deadline, &cache)
    };
    let whole = asked(&After::new(usize::MAX));
    assert_eq!(whole.exact().len(), 20);

    // when: the deadline passes at each reading in turn, until one run never reaches it
    let mut none_checked = 0_usize;
    for n in 1..10_000 {
        let deadline = After::new(n);
        let cut = asked(&deadline);
        if !deadline.ever_passed() {
            break;
        }
        let said = |hit: &&jfl_domain::PossibleHit| hit.why.detail() == Some(CUT_PROOF);
        if cut.complete() == whole.complete() && cut.possible().iter().filter(said).count() == 20 {
            none_checked = none_checked.saturating_add(1);
        }
    }

    // then: every use is kept and says so, at each reading of the look-up and not only at the proof's first
    assert!(none_checked > 4, "{none_checked}");
}

/// Each `possible` hit of `envelope` as its file's name and its rank, in the envelope's order.
fn ranks(envelope: &Envelope) -> Vec<(String, Option<Proximity>)> {
    envelope
        .possible()
        .iter()
        .map(|hit| {
            let name = hit
                .location
                .uri
                .path()
                .rsplit('/')
                .next()
                .unwrap_or("")
                .to_owned();
            (name, hit.proximity)
        })
        .collect()
}

#[test]
fn should_rank_possible_references_by_proximity_when_asked() {
    // given: `p.Outer.Inner#go()`, called on an unresolved receiver in its own file, its
    // package, files importing its declaring type (or the type around it, its members statically,
    // or its package on demand) and other files, one of them importing a type whose name only
    // starts like it
    let call = "    void f(Mystery m) { m.go(); }\n";
    let file = |path: &str, head: &str, class: &str| {
        (
            path.to_owned(),
            format!("{head}\nclass {class} {{\n{call}}}\n").into_bytes(),
        )
    };
    let outer = "package p;\n\npublic class Outer {\n    public static class Inner {\n        public void go() {}\n        void self(Mystery m) { m.go(); }\n    }\n}\n";
    let mut world = World::new(vec![
        ("src/p/Outer.java".to_owned(), outer.as_bytes().to_vec()),
        file("src/p/Same.java", "package p;\n", "Same"),
        file(
            "src/q/ImportsOuter.java",
            "package q;\nimport p.Outer;\n",
            "ImportsOuter",
        ),
        file(
            "src/q/ImportsInner.java",
            "package q;\nimport p.Outer.Inner;\n",
            "ImportsInner",
        ),
        file("src/r/Star.java", "package r;\nimport p.*;\n", "Star"),
        file(
            "src/r/Static.java",
            "package r;\nimport static p.Outer.*;\n",
            "Static",
        ),
        file(
            "src/s/Lookalike.java",
            "package s;\nimport p.OuterX;\n",
            "Lookalike",
        ),
        file(
            "src/s/Other.java",
            "package s;\nimport java.util.List;\n",
            "Other",
        ),
    ]);
    let cache = QueryCache::new(jfl_composition::languages::resolvers());
    let at = u32::try_from(outer.find("go()").unwrap()).unwrap();
    let use_at = u32::try_from(world.text("src/p/Same.java").find("go()").unwrap()).unwrap();
    let asked = ReferencesQuery {
        proximity: true,
        ..ReferencesQuery::default()
    };

    // when
    let ranked = world.refs_asked("src/p/Outer.java", at, asked, &cache);
    let unranked = world.refs("src/p/Outer.java", at, &cache);
    let from_a_use = world.refs_asked("src/p/Same.java", use_at, asked, &cache);

    // then: every candidate is kept and ranked by its file; not asked, none is ranked; asked at
    // an unproved use, the use's file comes first and no file imports a target
    let (same_file, same_package, imports, elsewhere) = (
        Some(Proximity::SameFile),
        Some(Proximity::SamePackage),
        Some(Proximity::ImportsDeclaringType),
        Some(Proximity::Elsewhere),
    );
    let named = |list: &[(&str, Option<Proximity>)]| -> Vec<(String, Option<Proximity>)> {
        list.iter().map(|(n, p)| ((*n).to_owned(), *p)).collect()
    };
    assert_eq!(
        ranks(&ranked),
        named(&[
            ("Outer.java", same_file),
            ("Same.java", same_package),
            ("ImportsInner.java", imports),
            ("ImportsOuter.java", imports),
            ("Star.java", imports),
            ("Static.java", imports),
            ("Lookalike.java", elsewhere),
            ("Other.java", elsewhere),
        ])
    );
    assert_eq!(
        ranks(&unranked),
        ranks(&ranked)
            .into_iter()
            .map(|(name, _)| (name, None))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        ranks(&from_a_use),
        named(&[
            ("Outer.java", same_package),
            ("Same.java", same_file),
            ("ImportsInner.java", elsewhere),
            ("ImportsOuter.java", elsewhere),
            ("Star.java", elsewhere),
            ("Static.java", elsewhere),
            ("Lookalike.java", elsewhere),
            ("Other.java", elsewhere),
        ])
    );
}

#[test]
fn should_parse_only_where_a_value_may_have_the_target_when_its_uses_are_asked() {
    // given: a use behind a value of each of four types: the target's, one below it, one that overrides it, another
    let files = [
        (
            "a/T.java",
            "package a;\npublic class T { public int f() { return 1; } }\n",
        ),
        (
            "a/Heir.java",
            "package a;\npublic class Heir extends T {}\n",
        ),
        (
            "a/Over.java",
            "package a;\npublic class Over extends T { public int f() { return 2; } }\n",
        ),
        (
            "a/Other.java",
            "package a;\npublic class Other { public int f() { return 3; } }\n",
        ),
    ];
    let users = ["T", "Heir", "Over", "Other"].map(|of| {
        let text = format!(
            "package n;\nimport a.{of};\nclass By{of} {{ int u({of} t) {{ return t.f(); }} }}\n"
        );
        (format!("n/By{of}.java"), text.into_bytes())
    });
    let files = files.map(|(path, text)| (path.to_owned(), text.as_bytes().to_vec()));
    let mut world = World::new([files, users].concat());
    let offset = u32::try_from(world.text("a/T.java").find("f()").unwrap()).unwrap();
    let config = QueryConfig {
        proofs_allowance: 1,
        ..QueryConfig::default()
    };
    // when: what an allowance for one file leaves says so of each use that asks for a parse
    let found = world.refs_config("a/T.java", offset, &config, |_| {});
    // then
    let left = found.possible().iter().filter(|hit| {
        hit.why.detail() == Some("not checked: nearer files used up the allowance for proofs")
    });
    let left: Vec<_> = places(left.map(|hit| &hit.location))
        .into_iter()
        .map(|p| p.0)
        .collect();
    let exact: Vec<_> = places(found.exact().iter())
        .into_iter()
        .map(|p| p.0)
        .collect();
    assert_eq!(found.possible().len(), 3, "{found:?}");
    let mut asked = [left, exact].concat();
    asked.retain(|path| path.starts_with("n/"));
    asked.sort();
    assert_eq!(asked, ["n/ByHeir.java", "n/ByT.java"]);
}

#[test]
fn should_say_a_list_s_numbers_when_a_hover_comes_after_it() {
    // given: a method with a use in its own file, three in another and one that only the build has to confirm
    let main = "m/src/main/java/p/T.java";
    let test = "m/src/test/java/p/UTest.java";
    let texts = [
        (
            main,
            "package p;\npublic class T {\n  public void run() {}\n  void own() { run(); }\n}\n",
        ),
        (
            "m/src/main/java/p/U.java",
            "package p;\nclass U {\n  void a(T t) { t.run(); t.run(); }\n  void b(Lost l) { l.run(); }\n}\n",
        ),
        (
            test,
            "package p;\nclass UTest {\n  void c(T t) { t.run(); }\n}\n",
        ),
    ];
    let files = texts.map(|(path, text)| (path.to_owned(), text.as_bytes().to_vec()));
    let mut world = World::new(files.to_vec());
    let at = |path: &str| {
        let (_, text) = texts.iter().find(|(p, _)| *p == path).unwrap();
        u32::try_from(text.find("run()").unwrap()).unwrap()
    };
    let cache = QueryCache::new(jfl_composition::languages::resolvers());
    let config = QueryConfig::default();
    let count = |world: &mut World| {
        let hover = world.hover_in(main, at(main), &config, &cache);
        let counts = hover.references.unwrap();
        [
            counts.exact,
            counts.possible,
            counts.unread,
            counts.unconfirmed,
        ]
    };
    let list = |world: &mut World, path, include_declaration, exact_only| {
        let query = ReferencesQuery {
            include_declaration,
            exact_only,
            ..ReferencesQuery::default()
        };
        world.refs_asked(path, at(path), query, &cache)
    };
    // when
    let first = count(&mut world);
    list(&mut world, main, false, true);
    let after_the_proved_alone = count(&mut world);
    list(&mut world, test, false, false);
    let after_one_at_a_use_that_waits = count(&mut world);
    let whole = [false, true].map(|include_declaration| {
        let listed = list(&mut world, main, include_declaration, false);
        let listed = [listed.exact().len(), listed.possible().len()];
        (listed, count(&mut world))
    });
    cache.set_libraries(std::sync::Arc::default());
    let after_the_jars_changed = count(&mut world);
    list(&mut world, main, false, false);
    let beside = b"package p;\nclass V {}\n";
    world
        .tree
        .write("m/m/src/main/java/p/V.java", beside)
        .unwrap();
    let after_a_file_came = count(&mut world);
    // then: the own file's use is proved and nobody checked the others, until a whole list was made
    let unread = [1, 4, 4, 0];
    assert_eq!(first, unread);
    assert_eq!(after_the_proved_alone, unread);
    assert_eq!(after_one_at_a_use_that_waits, unread);
    let numbers = [3, 2, 0, 1];
    assert_eq!(whole, [([3, 2], numbers), ([4, 2], numbers)]);
    assert_eq!(after_the_jars_changed, unread);
    assert_eq!(after_a_file_came, unread);
}
