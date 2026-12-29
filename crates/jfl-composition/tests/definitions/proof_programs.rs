//! What is proved of a name, against javac (PREC-03): random programs (`proof_generator.rs`), the definition
//! of every name of each, and what javac binds it to (`tools/javac-bindings/ProofSites.java`).
//!
//! **The property.** An `exact` answer is the declaration that javac binds the name to; a name that javac
//! binds to a variable, or to a declaration that the view does not have, has none.
//!
//! The gate asks the programs of fixed seeds of a recording (`tests/fixtures/javac/programs.tsv`) that holds
//! each one's digest, so it needs no JDK; `just proof-programs write` records it again after the generator
//! changes, and `just proof-programs fuzz <from> <seeds>` asks others. **It holds fewer programs than seeds**: javac
//! still refuses most of them without the lines it named, and those are left out. The gate's first 1,000 seeds give
//! 171, and 149 of its 150 lattices of interfaces are taken (`proof_generator.rs`).
//!
//! **The other property (IDX-73), over programs whose variables have the fields' names (`local_generator.rs`):** a use
//! that javac binds to a declaration is among that declaration's references, exact or possible. The index leaves
//! a use of a variable out, and an answer that lacks one that was a field's says that it is complete all the same.

use std::collections::{BTreeMap, BTreeSet};

use jfl_application::QueryCache;
use jfl_domain::{Premise, RefShape};

use super::given::{ROOT, World, fixtures, fnv1a64};
use super::proof_generator::{ERASED, FIELDS, LATTICES, LOCALS, Program, RECEIVERS, program};

/// A declaration: its file and its line, from 1.
type Place = (String, u32);

/// What javac says of one program.
#[derive(Debug, Default)]
struct Truth {
    digest: String,
    /// The lines it refuses, from 1, by file.
    dropped: BTreeMap<String, Vec<usize>>,
    /// What the name at an offset of a file is bound to.
    sites: BTreeMap<(String, u32), Place>,
}

fn truths(recording: &str) -> BTreeMap<u64, Truth> {
    let mut truths: BTreeMap<u64, Truth> = BTreeMap::new();
    for line in recording.lines() {
        let fields: Vec<&str> = line.split('\t').collect();
        let truth = truths.entry(fields[1].parse().unwrap()).or_default();
        match fields.as_slice() {
            ["program", _, digest] => (*digest).clone_into(&mut truth.digest),
            ["drop", _, path, lines] => {
                let lines = lines.split(',').map(|n| n.parse().unwrap());
                truth.dropped.insert((*path).to_owned(), lines.collect());
            }
            ["sites", _, path, sites] => {
                for site in sites.split(' ') {
                    let parts: Vec<&str> = site.split(':').collect();
                    truth.sites.insert(
                        ((*path).to_owned(), parts[0].parse().unwrap()),
                        (parts[1].to_owned(), parts[2].parse().unwrap()),
                    );
                }
            }
            other => panic!("an unknown line {other:?}"),
        }
    }
    truths
}

fn digest(program: &Program) -> String {
    let text: String = program
        .iter()
        .map(|(path, text)| format!("{path}\n{text}"))
        .collect();
    format!("{:016x}", fnv1a64(text.as_bytes()))
}

/// `text` without the lines `dropped`, each left empty.
fn without(text: &str, dropped: &[usize]) -> String {
    let lines = text.lines().zip(1_usize..);
    let kept = lines.map(|(line, n)| if dropped.contains(&n) { "" } else { line });
    kept.flat_map(|line| [line, "\n"]).collect()
}

#[derive(Debug, Default)]
struct Tally {
    programs: usize,
    /// Names bound to a declaration of the view, and those proved, or likely by the layout alone.
    bound: usize,
    proved: usize,
    /// Those proved that are written behind a type's name, and by a name alone.
    behind: usize,
    alone: usize,
    /// Those that the standard source layout alone keeps from a proof.
    by_layout: usize,
    wrong: Vec<String>,
    /// Names behind a dot outside the imports that javac binds in the view: members behind a value, `this` or a type.
    members: usize,
    /// Those of them that are proved.
    members_proved: usize,
}

fn count(n: &mut usize, counts: bool) {
    *n = n.saturating_add(usize::from(counts));
}

/// Where the view has a file of `main/`.
type Lay = fn(u64, &str) -> String;

/// As the generator wrote it.
fn as_written(_: u64, path: &str) -> String {
    path.to_owned()
}

/// By the standard source layout, each file in one of two modules' main or test sources, by the seed and its
/// path. Javac has compiled all of them together, as a test is with the main sources of its own module.
fn laid_out(seed: u64, path: &str) -> String {
    let sources = [
        "m/src/main/java",
        "m/src/test/java",
        "src/main/java",
        "src/test/java",
    ];
    let draw = fnv1a64(format!("{seed} {path}").as_bytes());
    // Mostly one module, whose tests then see something.
    let at = usize::try_from(draw % 10).unwrap();
    let at = [0, 1, 0, 1, 0, 1, 0, 1, 2, 3][at];
    let rest = path.strip_prefix("main/").unwrap();
    format!("{}/{rest}", sources[at])
}

/// The view of the program of `seed`, its files where `lay` puts them, without the lines that javac refuses.
fn view(seed: u64, truth: &Truth, lay: Lay) -> World {
    let program = program(seed);
    assert_eq!(
        digest(&program),
        truth.digest,
        "program {seed} is not the one recorded: run `just proof-programs write`"
    );
    let seen = program.into_iter().filter(|(p, _)| p.starts_with("main/"));
    let seen = seen.map(|(path, text)| {
        let dropped = truth.dropped.get(&path).map_or(&[][..], Vec::as_slice);
        let text = without(&text, dropped);
        (lay(seed, &path), text.into_bytes())
    });
    World::new(seen.collect())
}

/// The uses that javac binds to the declarations of each program's lines, how many there are, how many of them
/// are not among the references of the declaration, and how many answers were complete.
#[derive(Debug, Default)]
struct Uses {
    programs: usize,
    bound: usize,
    complete: usize,
    missing: Vec<String>,
}

/// Where each line of `text` starts.
fn line_starts(text: &[u8]) -> Vec<usize> {
    let after = text.iter().zip(1_usize..).filter(|(b, _)| **b == b'\n');
    [0].into_iter().chain(after.map(|(_, at)| at)).collect()
}

/// The line and the column of `at` in a text of ASCII, both from 0, as an answer has them.
fn position(lines: &[usize], at: u32) -> (u32, u32) {
    let at = usize::try_from(at).unwrap();
    let after = lines.partition_point(|&start| start <= at);
    let line = after.checked_sub(1).unwrap();
    let column = at.checked_sub(lines[line]).unwrap();
    (u32::try_from(line).unwrap(), u32::try_from(column).unwrap())
}

/// Asks the references of each declaration of the programs of `truths`.
fn uses(truths: &BTreeMap<u64, Truth>) -> Uses {
    let mut uses = Uses::default();
    for (&seed, truth) in truths {
        count(&mut uses.programs, true);
        let mut world = view(seed, truth, as_written);
        let cache = QueryCache::new(jfl_composition::languages::resolvers());
        let files = world.files().iter();
        let lines: BTreeMap<String, Vec<usize>> = files
            .map(|(path, text)| (path.clone(), line_starts(text)))
            .collect();
        let mut of: BTreeMap<&Place, Vec<(&str, u32)>> = BTreeMap::new();
        let sites = truth.sites.iter();
        for ((path, at), to) in sites.filter(|((p, _), _)| p.starts_with("main/")) {
            of.entry(to).or_default().push((path, *at));
        }
        for ((path, line), sites) in of.into_iter().filter(|((p, _), _)| p.starts_with("main/")) {
            // A line may declare several: each site is of the one with its name.
            let summary = world.summary(path);
            for (_, d) in summary.declarations() {
                let at = d.name_range.start().get();
                if position(&lines[path], at).0.saturating_add(1) != *line {
                    continue;
                }
                let name = summary.str(d.name);
                let named = |&&(path, at): &&(&str, u32)| {
                    let after = &world.text(path)[usize::try_from(at).unwrap()..];
                    after.split(|c: char| !c.is_alphanumeric()).next() == Some(name)
                };
                let sites: Vec<(&str, u32)> = sites.iter().filter(named).copied().collect();
                let answer = world.refs(path, at, &cache);
                count(&mut uses.complete, answer.complete());
                let possible = answer.possible().iter().map(|p| &p.location);
                let found: BTreeSet<(&str, (u32, u32))> = answer
                    .exact()
                    .iter()
                    .chain(possible)
                    .map(|l| {
                        let path = l.uri.path().strip_prefix(&format!("{ROOT}/")).unwrap();
                        (path, (l.range.start().line(), l.range.start().column()))
                    })
                    .collect();
                for (path, at) in sites {
                    count(&mut uses.bound, true);
                    if !found.contains(&(path, position(&lines[path], at))) {
                        let complete = answer.complete();
                        let missing = format!("{seed} {path}:{at} `{name}` (complete={complete})");
                        uses.missing.push(missing);
                    }
                }
            }
        }
    }
    uses
}

#[test]
fn should_hold_every_use_javac_binds_when_variables_are_named_like_the_fields_asked() {
    // given
    let [.., locals] = recorded();
    // when
    let uses = uses(&locals);
    // then: none is missing, over answers of which many say that they are complete
    assert_eq!(uses.missing, Vec::<String>::new());
    assert!(
        uses.programs == 12 && uses.bound > 5_000 && uses.complete > 100,
        "{uses:?}"
    );
}

#[test]
fn should_prove_what_javac_binds_when_a_random_program_has_variables_named_like_fields() {
    // given
    let [.., locals] = recorded();
    // when
    let tally = ask(&locals, as_written);
    // then
    assert_eq!(tally.wrong, Vec::<String>::new());
    assert!(tally.programs == 12 && tally.proved > 80, "{tally:?}");
}

/// Asks each program of `truths`, its files where `lay` puts them, and counts.
fn ask(truths: &BTreeMap<u64, Truth>, lay: Lay) -> Tally {
    let mut tally = Tally::default();
    for (&seed, truth) in truths {
        count(&mut tally.programs, true);
        let mut world = view(seed, truth, lay);
        let put = |path: &str| match path.starts_with("main/") {
            true => lay(seed, path),
            false => path.to_owned(),
        };
        let sites: BTreeMap<(String, u32), Place> = truth
            .sites
            .iter()
            .map(|((path, at), (to, line))| ((put(path), *at), (put(to), *line)))
            .collect();
        let cache = QueryCache::new(jfl_composition::languages::resolvers());
        let paths: Vec<String> = world.files().iter().map(|(p, _)| p.clone()).collect();
        for path in paths {
            let summary = world.summary(&path);
            for site in summary.references() {
                let at = site.range.start().get();
                let bound = sites.get(&(path.clone(), at));
                count(
                    &mut tally.bound,
                    bound.is_some_and(|(p, _)| !p.starts_with("lib/")),
                );
                let member = bound.is_some_and(|(p, _)| !p.starts_with("lib/"))
                    && matches!(
                        site.shape,
                        RefShape::QualifiedName | RefShape::QualifiedCall
                    )
                    && !in_import(world.text(&path), at);
                count(&mut tally.members, member);
                let answer = world.def(&path, at, &cache);
                // What waits for the build is held to javac as a proof is: with the layout confirmed it is one.
                let waits = answer.possible().iter();
                let mut waits = waits.filter(|hit| hit.why == Premise::StandardLayout.why());
                let by_layout = waits.next().map(|hit| &hit.location);
                count(&mut tally.by_layout, by_layout.is_some());
                assert!(by_layout.is_none() || !answer.complete());
                let Some(proved) = answer.exact().first().or(by_layout) else {
                    continue;
                };
                count(&mut tally.proved, true);
                count(&mut tally.members_proved, member);
                let before = usize::try_from(at).unwrap();
                let before = &world.text(&path)[..before];
                count(&mut tally.behind, before.ends_with('.'));
                count(&mut tally.alone, before.ends_with(' '));
                let proved: Place = (
                    proved
                        .uri
                        .path()
                        .strip_prefix(&format!("{ROOT}/"))
                        .unwrap()
                        .to_owned(),
                    proved.range.start().line().saturating_add(1),
                );
                if bound != Some(&proved) {
                    let line = before.matches('\n').count();
                    let line = world.text(&path).lines().nth(line).unwrap();
                    tally.wrong.push(format!(
                        "{seed} {path}: {} of `{}` is {proved:?}, javac's {bound:?}",
                        summary.str(site.name),
                        line.trim()
                    ));
                }
            }
        }
    }
    tally
}

/// Whether the line of the byte `at` is an import.
fn in_import(text: &str, at: u32) -> bool {
    let before = text.get(..usize::try_from(at).unwrap()).unwrap();
    let line = before.rsplit('\n').next().unwrap();
    line.trim_start().starts_with("import ")
}

/// The recorded programs: those that share names, the lattices of interfaces, the members behind values and behind fields, the methods
/// written again by their erasure, and those of variables with the fields' names.
fn recorded() -> [BTreeMap<u64, Truth>; 6] {
    let recording = std::fs::read_to_string(fixtures().join("programs.tsv")).unwrap();
    let mut shared = truths(&recording);
    let mut lattices = shared.split_off(&LATTICES);
    let mut receivers = lattices.split_off(&RECEIVERS);
    let mut fields = receivers.split_off(&FIELDS);
    let mut erased = fields.split_off(&ERASED);
    let locals = erased.split_off(&LOCALS);
    [shared, lattices, receivers, fields, erased, locals]
}

/// What makes the world of each recorded program, as written.
pub(crate) fn worlds() -> impl Iterator<Item = impl Fn() -> World> {
    let programs = recorded().into_iter().flatten();
    programs.map(|(seed, truth)| move || view(seed, &truth, as_written))
}

#[test]
fn should_prove_what_javac_binds_when_a_random_program_shares_names() {
    // given
    let [shared, ..] = recorded();
    // when
    let tally = ask(&shared, as_written);
    // then: no wrong proof, over programs with proofs of each sort
    assert_eq!(tally.wrong, Vec::<String>::new());
    assert!(
        tally.programs > 100 && tally.behind > 50 && tally.alone > 100,
        "{tally:?}"
    );
    assert_eq!(tally.by_layout, 0);
}

#[test]
fn should_prove_what_javac_binds_when_a_random_program_is_laid_out_as_main_and_test_sources() {
    // given
    let [shared, ..] = recorded();
    // when
    let tally = ask(&shared, laid_out);
    // then
    assert_eq!(tally.wrong, Vec::<String>::new());
    assert!(tally.programs > 100 && tally.by_layout > 50, "{tally:?}");
}

#[test]
fn should_prove_what_javac_binds_when_random_interfaces_are_reached_by_several_paths() {
    // given
    let [_, lattices, ..] = recorded();
    // when
    let tally = ask(&lattices, as_written);
    // then: more than the 1,245 that are proved without the rule for an interface reached twice
    assert_eq!(tally.wrong, Vec::<String>::new());
    assert!(tally.programs > 100 && tally.proved > 1370, "{tally:?}");
}

#[test]
fn should_prove_what_javac_binds_when_a_random_member_is_behind_a_value() {
    // given
    let [_, _, receivers, ..] = recorded();
    // when
    let tally = ask(&receivers, as_written);
    // then: of 1,181 members 519 are proved; without the rule for `new`, a cast and `var`, 413
    assert_eq!(tally.wrong, Vec::<String>::new());
    assert!(
        tally.programs > 100 && tally.members_proved > 500,
        "{tally:?}"
    );
}

#[test]
fn should_prove_what_javac_binds_when_a_random_member_behind_a_value_is_laid_out() {
    // given
    let [_, _, receivers, ..] = recorded();
    // when
    let tally = ask(&receivers, laid_out);
    // then: 455 are proved, 358 without that rule; by the layout 45 names are
    assert_eq!(tally.wrong, Vec::<String>::new());
    assert!(
        tally.members_proved > 435 && tally.by_layout > 40,
        "{tally:?}"
    );
}

#[test]
fn should_prove_what_javac_binds_when_a_random_member_is_behind_a_field() {
    // given
    let [_, _, _, fields, ..] = recorded();
    // when
    let tally = ask(&fields, as_written);
    // then: of 701 names behind a dot 324 are proved; without the rule for a field 186, nearly all behind `this`
    assert_eq!(tally.wrong, Vec::<String>::new());
    assert!(
        tally.programs > 130 && tally.members_proved > 295,
        "{tally:?}"
    );
}

#[test]
fn should_prove_what_javac_binds_when_a_random_member_behind_a_field_is_laid_out() {
    // given
    let [_, _, _, fields, ..] = recorded();
    // when
    let tally = ask(&fields, laid_out);
    // then: 307 are proved; by the layout 107 names are, 93 without the rule for a field
    assert_eq!(tally.wrong, Vec::<String>::new());
    assert!(
        tally.members_proved > 285 && tally.by_layout > 100,
        "{tally:?}"
    );
}

#[test]
fn should_prove_what_javac_binds_when_a_random_method_overrides_one_by_its_erasure() {
    // given
    let [_, _, _, _, erased, _] = recorded();
    // when
    let tally = ask(&erased, as_written);
    // The references of each declaration take most of the time, so not of all.
    let uses = uses(&erased.into_iter().take(40).collect());
    // then: no wrong proof, and no use missing in an answer; the rule leaves proofs
    assert_eq!(tally.wrong, Vec::<String>::new());
    assert_eq!(uses.missing, Vec::<String>::new());
    assert!(
        tally.programs > 100 && tally.members_proved > 100,
        "{tally:?}"
    );
}

/// What `just proof-programs` runs: compiled only for it, so nothing in the environment changes what the
/// gate asks.
#[cfg(feature = "long-fuzz")]
mod daemon_or_jvm {
    use std::fmt::Write as _;

    use super::{as_written, ask, laid_out, truths, uses};
    use crate::proof_generator::{gate, program};

    fn given(name: &str) -> String {
        std::env::var(name).unwrap()
    }

    #[test]
    fn should_write_the_programs_when_a_recipe_names_the_seeds() {
        // given
        let seeds = if given("JFL_FUZZ_MODE") == "fuzz" {
            let from: u64 = given("JFL_FUZZ_FROM").parse().unwrap();
            let count: u64 = given("JFL_FUZZ_SEEDS").parse().unwrap();
            (from..from.saturating_add(count)).collect()
        } else {
            gate()
        };
        // when
        let mut out = String::new();
        for seed in seeds {
            for (path, text) in program(seed) {
                write!(out, "=== {seed} {path}\n{text}").unwrap();
            }
        }
        // then
        std::fs::write(given("JFL_FUZZ_PROGRAMS"), out).unwrap();
    }

    #[test]
    fn should_prove_what_javac_binds_when_a_recipe_names_the_programs() {
        // given
        let recording = std::fs::read_to_string(given("JFL_FUZZ_TRUTH")).unwrap();
        // when
        let truths = truths(&recording);
        let tallies = [ask(&truths, as_written), ask(&truths, laid_out)];
        let uses = uses(&truths);
        // then
        for tally in &tallies {
            println!(
                "{} programs; {} names bound in the view, {} proved, {} behind a name, {} alone, {} by the layout",
                tally.programs,
                tally.bound,
                tally.proved,
                tally.behind,
                tally.alone,
                tally.by_layout
            );
        }
        for tally in &tallies {
            assert!(tally.wrong.is_empty(), "{:#?}", tally.wrong);
        }
        println!("{} uses bound in the view", uses.bound);
        assert!(uses.missing.is_empty(), "{:#?}", uses.missing);
    }
}
