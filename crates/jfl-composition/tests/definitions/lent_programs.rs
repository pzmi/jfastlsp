//! What a subtype lends, against javac (IDX-53): random programs (`lent_generator.rs`), the methods of
//! each asked for their references and their implementations, and what the compiled classes say
//! (`tools/javac-bindings/LentMethods.java`: reflection over the classes javac made).
//!
//! **The property.** A `complete` answer about a method's references is wrong when a class of the program
//! lends the method to a library's type, whose callers write no name; a `complete` answer about its
//! implementations is wrong when it leaves out a method that a class below has for it.
//!
//! **Beside another language** (IDX-55) each program is asked again with some of its files as Groovy's,
//! whose type headers read as Java's do: the classes are the same, so what javac said of them holds, and
//! what the view knows of those files is only their names. A class of methods alone is a script instead,
//! whose class only the file's name says; and some programs have a file that puts an interface on any
//! object (`as`), which lends the `run()` of every class.
//!
//! The gate asks the programs of fixed seeds that compile, of a recording (`tests/fixtures/javac/lent.tsv`)
//! that holds each one's digest, so it needs no JDK; `just lent-programs write` records it again after the
//! generator changes, and `just lent-programs fuzz <from> <seeds>` asks others.

use std::collections::{BTreeMap, BTreeSet};

use jfl_application::QueryCache;
use jfl_domain::{DeclKind, Envelope, Position};

use super::generator::Rng;
use super::given::{ROOT, World, fixtures, fnv1a64, indexer, position};
use super::lent_generator::{Program, program};

/// What the compiled classes of one program say.
#[derive(Debug, Default)]
struct Truth {
    digest: String,
    /// The methods a library's caller may call through its own type.
    lent: BTreeSet<String>,
    /// The methods that implement each.
    implementations: BTreeMap<String, BTreeSet<String>>,
}

fn truths(recording: &str) -> BTreeMap<u64, Truth> {
    let mut truths: BTreeMap<u64, Truth> = BTreeMap::new();
    for line in recording.lines() {
        let fields: Vec<&str> = line.split('\t').collect();
        let truth = truths.entry(fields[1].parse().unwrap()).or_default();
        match fields.as_slice() {
            ["program", _, digest] => (*digest).clone_into(&mut truth.digest),
            ["lent", _, method] => {
                truth.lent.insert((*method).to_owned());
            }
            ["impl", _, method, by] => {
                let all = truth.implementations.entry((*method).to_owned());
                all.or_default().insert((*by).to_owned());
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

/// A method of the view: its class's binary name with its own, its file and the offset of its name.
struct Method {
    key: String,
    path: String,
    at: u32,
}

fn methods(world: &World) -> Vec<Method> {
    let mut out = Vec::new();
    let indexer = indexer();
    let java = |path: &str| path.starts_with("main/") && path.ends_with(".java");
    let sources = world.files().iter().filter(|(p, _)| java(p));
    for (path, text) in sources {
        let summary = indexer.index_blocking(text).unwrap().summary;
        for (_, d) in summary.declarations() {
            if !matches!(d.kind, DeclKind::Method | DeclKind::RecordComponent) {
                continue;
            }
            let mut class = Vec::new();
            let mut up = d.parent;
            while let Some(owner) = up.and_then(|id| summary.declaration(id)) {
                class.push(summary.str(owner.name));
                up = owner.parent;
            }
            class.reverse();
            out.push(Method {
                key: format!(
                    "{}.{}#{}/{}",
                    summary.package().unwrap(),
                    class.join("$"),
                    summary.str(d.name),
                    d.params.len
                ),
                path: path.clone(),
                at: d.name_range.start().get(),
            });
        }
    }
    out
}

/// Whether `answer` has the method `key`: at its name, or, for a class the summary leaves out, at
/// the class.
fn lists(world: &World, methods: &[Method], answer: &Envelope, key: &str) -> bool {
    let places: Vec<(&str, Position)> = answer
        .exact()
        .iter()
        .chain(answer.possible().iter().map(|hit| &hit.location))
        .map(|l| (l.uri.path(), l.range.start()))
        .collect();
    let has = |path: &str, at: u32| {
        let place = (format!("{ROOT}/{path}"), position(world.text(path), at));
        places.contains(&(place.0.as_str(), place.1))
    };
    let mut declared = methods.iter().filter(|m| m.key == key).peekable();
    if declared.peek().is_some() {
        return declared.any(|m| has(&m.path, m.at));
    }
    let (class, _) = key.split_once('#').unwrap();
    let path = format!(
        "main/{}.java",
        class.split('$').next().unwrap().replace('.', "/")
    );
    if !world.files().iter().any(|(p, _)| *p == path) {
        // A file of another language: no answer lists what it declares.
        return false;
    }
    let name = class.rsplit('$').next().unwrap();
    let name = name.trim_start_matches(|c: char| c.is_ascii_digit());
    let text = world.text(&path);
    if name.is_empty() {
        // An anonymous class: at its creation, wherever that is.
        let file = format!("{ROOT}/{path}");
        return places.iter().any(|(p, _)| *p == file);
    }
    let at = text.find(&format!("class {name} ")).unwrap();
    has(&path, u32::try_from(at.saturating_add(6)).unwrap())
}

#[derive(Debug, Default)]
struct Tally {
    programs: usize,
    lent: usize,
    /// The programs with a script, and the methods lent by [`PROXY`] alone.
    scripts: usize,
    proxied: usize,
    /// Methods that are not lent, and how many of their answers are `complete`.
    free: usize,
    free_complete: usize,
    /// Implementations the classes have, those that a `complete` answer lists among them.
    implementations: usize,
    listed: usize,
    wrong: Vec<String>,
}

fn count(n: &mut usize, counts: bool) {
    *n = n.saturating_add(usize::from(counts));
}

/// The file of Groovy by which every `run()` is lent, and what it holds.
const PROXY: (&str, &str) = (
    "main/g/Use.groovy",
    "package g\ntrait T implements Runnable {}\nvoid use(Object o) { new Thread(o as T).start() }\n",
);

/// `text`, a Java file, as a Groovy script of the same class, when the class is nothing but methods with a
/// body (and has no `run()`, which a script's own is).
fn script(name: &str, text: &str) -> Option<String> {
    let (before, body) = text.split_once(&format!("public abstract class {name} {{"))?;
    let body = body.strip_suffix("\n}\n")?;
    let other = ["\n", "abstract", " run(", "static"];
    let plain = !body.trim().is_empty() && !other.iter().any(|word| body.contains(word));
    plain.then(|| format!("{before}{}\n", body.trim()))
}

/// The program of `seed` with some of its files, at least one, in Groovy.
fn beside_groovy(seed: u64, mut program: Program) -> Program {
    if Rng(seed ^ 0x0074_7261_6974).chance(10) {
        let (path, text) = PROXY;
        program.insert(path.to_owned(), text.to_owned());
    }
    let mut rng = Rng(seed ^ 0x6772_6f6f_7679);
    let java = |p: &&String| p.starts_with("main/") && p.ends_with(".java");
    let main = program.keys().filter(java).cloned();
    let main: Vec<String> = main.collect();
    // One that can be a script, where there is one: few are.
    let name = |path: &str| {
        let file = path.rsplit('/').next().unwrap();
        file.strip_suffix(".java").unwrap().to_owned()
    };
    let scripts = main
        .iter()
        .filter(|p| script(&name(p), &program[*p]).is_some());
    let scripts: Vec<String> = scripts.cloned().collect();
    let one = rng.pick(if scripts.is_empty() { &main } else { &scripts });
    let one = one.clone();
    program
        .into_iter()
        .map(|(path, text)| {
            let moved = path.starts_with("main/") && (path == one || rng.chance(25));
            match path.strip_suffix(".java").filter(|_| moved) {
                Some(stem) => {
                    let name = stem.rsplit('/').next().unwrap();
                    let text = script(name, &text).unwrap_or(text);
                    (format!("{stem}.groovy"), text)
                }
                None => (path, text),
            }
        })
        .collect()
}

/// Asks each program of `truths`, as `view` gives it, and counts.
fn ask(truths: &BTreeMap<u64, Truth>, view: fn(u64, Program) -> Program) -> Tally {
    let mut tally = Tally::default();
    for (&seed, truth) in truths {
        let program = program(seed);
        assert_eq!(
            digest(&program),
            truth.digest,
            "program {seed} is not the one recorded: run `just lent-programs write`"
        );
        count(&mut tally.programs, true);
        let unseen = |path: &str| path.starts_with("lib/") || path.starts_with("gen/");
        let seen = view(seed, program).into_iter().filter(|(p, _)| !unseen(p));
        let mut world = World::new(seen.map(|(p, text)| (p, text.into_bytes())).collect());
        let cache = QueryCache::new(jfl_composition::languages::resolvers());
        let methods = methods(&world);
        let script = |(path, text): &(String, Vec<u8>)| {
            let text = core::str::from_utf8(text).unwrap();
            let types = ["class ", "interface ", "record ", "enum ", "trait "];
            path.ends_with(".groovy") && !types.iter().any(|word| text.contains(word))
        };
        count(&mut tally.scripts, world.files().iter().any(script));
        let proxy = world.files().iter().any(|(path, _)| path == PROXY.0);
        for method in &methods {
            let answer = world.refs(&method.path, method.at, &cache);
            let lent = truth.lent.contains(&method.key);
            let proxied = proxy && method.key.ends_with("#run/0");
            count(&mut tally.proxied, proxied && !lent);
            if lent || proxied {
                count(&mut tally.lent, true);
                if answer.complete() {
                    tally
                        .wrong
                        .push(format!("{seed}: references of {}", method.key));
                }
            } else {
                count(&mut tally.free, true);
                count(&mut tally.free_complete, answer.complete());
            }
            let Some(by) = truth.implementations.get(&method.key) else {
                continue;
            };
            let answer = world.impls(&method.path, method.at, &cache);
            for by in by {
                count(&mut tally.implementations, true);
                if !answer.complete() {
                    continue;
                }
                if lists(&world, &methods, &answer, by) {
                    count(&mut tally.listed, true);
                } else {
                    tally
                        .wrong
                        .push(format!("{seed}: implementations of {}: {by}", method.key));
                }
            }
        }
    }
    tally
}

#[test]
fn should_never_say_complete_when_a_random_program_lends_or_implements_a_method_unseen() {
    // given
    let recording = std::fs::read_to_string(fixtures().join("lent.tsv")).unwrap();
    // when
    let tally = ask(&truths(&recording), |_, program| program);
    // then: no wrong `complete`, over programs that lend, and with answers that are complete
    assert_eq!(tally.wrong, Vec::<String>::new());
    assert!(
        tally.programs > 100 && tally.lent > 50 && tally.implementations > 50,
        "{tally:?}"
    );
    assert!(tally.free_complete > 100 && tally.listed > 50, "{tally:?}");
}

#[test]
fn should_never_say_complete_when_a_random_program_lends_a_method_in_another_language() {
    // given
    let recording = std::fs::read_to_string(fixtures().join("lent.tsv")).unwrap();
    // when
    let tally = ask(&truths(&recording), beside_groovy);
    // then
    assert_eq!(tally.wrong, Vec::<String>::new());
    let by_a_class = tally.lent.saturating_sub(tally.proxied);
    assert!(
        tally.programs > 100 && by_a_class > 30 && tally.implementations > 30,
        "{tally:?}"
    );
    assert!(tally.scripts > 15 && tally.proxied > 5, "{tally:?}");
    assert!(tally.free_complete > 70 && tally.listed > 0, "{tally:?}");
}

/// What `just lent-programs` runs: compiled only for it, so nothing in the environment changes what the
/// gate asks.
#[cfg(feature = "long-fuzz")]
mod daemon_or_jvm {
    use std::fmt::Write as _;

    use super::{ask, beside_groovy, truths};
    use crate::lent_generator::{gate, program};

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
    fn should_never_say_complete_when_a_recipe_names_the_programs() {
        // given
        let recording = std::fs::read_to_string(given("JFL_FUZZ_TRUTH")).unwrap();
        // when
        let truths = truths(&recording);
        let java = ask(&truths, |_, program| program);
        let beside = ask(&truths, beside_groovy);
        // then
        for (tally, what) in [(&java, "Java alone"), (&beside, "beside Groovy")] {
            println!(
                "{what}: {} programs; {} lent; {} not lent, {} complete; {} implementations, {} in a complete answer",
                tally.programs,
                tally.lent,
                tally.free,
                tally.free_complete,
                tally.implementations,
                tally.listed
            );
        }
        assert!(java.wrong.is_empty(), "{:#?}", java.wrong);
        assert!(beside.wrong.is_empty(), "{:#?}", beside.wrong);
    }
}
