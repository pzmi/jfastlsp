//! What a file with a member outside any type takes from the answers (PREC-20). It is a compact source file (JEP 512), which
//! is no error, or one in which a brace is misplaced, which looks the same: **which methods it declares is known, by name
//! and parameter count, and not which type has which.**
//!
//! **The property.** One or two braces of such a file are moved, and what is asked of it and of the others is compared with
//! the file before: no answer is `exact` where that one's is not, and none is `complete` without all that it has. The
//! gate asks the breaks that the pinned JDK's javac refuses for nothing but that (`tests/fixtures/javac/compact.tsv`), so it
//! needs no JDK; `just broken-programs` records and asks others, as those of `broken.rs`.

use std::collections::BTreeSet;

use jfl_application::{QueryCache, QueryConfig};
use jfl_domain::{Envelope, Location};

use super::generator::Rng;
use super::given::{ROOT, World, fixtures, fnv1a64, indexer};

/// What javac says of a compact source file and of no other: a preview feature of its release.
const COMPACT: &str = "compiler.err.preview.feature.disabled.plural";

fn cache() -> QueryCache {
    QueryCache::new(jfl_composition::languages::resolvers())
}

fn world(files: &[(&str, &str)]) -> World {
    let file = |(path, text): &(&str, &str)| ((*path).to_owned(), text.as_bytes().to_vec());
    World::new(files.iter().map(file).collect())
}

fn at(text: &str, name: &str) -> u32 {
    u32::try_from(text.find(name).unwrap()).unwrap()
}

const MAIN: &str = "  public static void main(String[] a) { }\n";

/// `upper`, whose `m()` is asked about, and `A.java`: the type that has the method below has lost it to another one.
struct Moved {
    kind: &'static str,
    upper: &'static str,
    /// Another file.
    beside: Option<(&'static str, &'static str)>,
    text: &'static str,
}

const MOVED: [Moved; 6] = [
    Moved {
        kind: "from a nested class to the class around it",
        upper: "interface B {\n  void m();\n}\n",
        beside: None,
        text: "class A {\n  static class I implements B {\n    void g() { }}\n    public void m() { }\n  }\n",
    },
    Moved {
        kind: "from a nested class to the class around it, below a class",
        upper: "class B {\n  public void m() { }\n}\n",
        beside: None,
        text: "class A {\n  static class I extends B {\n    void g() { }}\n    public void m() { }\n  }\n",
    },
    Moved {
        kind: "from a nested interface to the class around it",
        upper: "interface B {\n  void m();\n}\n",
        beside: None,
        text: "class A {\n  interface I extends B {\n    void g(); }\n    default void m() { }\n  }\n",
    },
    Moved {
        kind: "from a nested class that lends it",
        upper: "interface B {\n  void m();\n}\n",
        beside: Some(("C.java", "class C extends A.E implements B { }\n")),
        text: "class A {\n  static class E {\n    void g() { }}\n    public void m() { }\n  }\n",
    },
    Moved {
        kind: "from a class to one that seems to be in it",
        upper: "class B {\n  public void m() { }\n}\n",
        beside: None,
        text: "class A extends B {\n  void g() { }\n  static class I { \n  public void m() { }\n}\n}\n",
    },
    Moved {
        kind: "from a class to no type",
        upper: "class B {\n  public void m() { }\n}\n",
        beside: None,
        text: "class A extends B {\n  void g() { }}\n  public void m() { }\n",
    },
];

#[test]
fn should_list_what_may_be_a_subtype_s_when_a_brace_is_misplaced() {
    for moved in &MOVED {
        // given
        let text = format!("{}{MAIN}", moved.text);
        let mut files = vec![("B.java", moved.upper), ("A.java", text.as_str())];
        files.extend(moved.beside);
        let mut world = world(&files);
        // when
        let answer = world.impls("B.java", at(moved.upper, "m()"), &cache());
        // then
        assert_eq!(answer.exact().len(), 0, "{}: {answer:?}", moved.kind);
        assert_eq!(answer.possible().len(), 1, "{}: {answer:?}", moved.kind);
        assert!(answer.complete(), "{}: {answer:?}", moved.kind);
    }
}

#[test]
fn should_list_each_method_once_and_no_other_s_when_a_file_is_a_compact_source_file() {
    // given: another count, a method of a type found below, and a subtype without a name
    let upper = "class B {\n  public void m() { }\n}\n";
    let cases = [
        (
            "class A extends B {\n  void g() { }}\n  public void m(int a) { }\n",
            0,
        ),
        (
            "class A extends B {\n  public void m() { }}\n  void g() { }\n",
            1,
        ),
        (
            "class A {\n  B b = new B() { };}\n  public void m() { }\n",
            2,
        ),
        ("class A {\n  void g() { }}\n  public void h() { }\n", 0),
    ];
    for (text, count) in cases {
        let text = format!("{text}{MAIN}");
        let mut world = world(&[("B.java", upper), ("A.java", &text)]);
        // when
        let answer = world.impls("B.java", at(upper, "m()"), &cache());
        // then
        assert_eq!(answer.exact().len(), 0, "{text}: {answer:?}");
        assert_eq!(answer.possible().len(), count, "{text}: {answer:?}");
    }
}

#[test]
fn should_not_be_complete_when_the_method_asked_about_may_be_another_type_s() {
    // given: `m` is `I`'s, which `D` is below, and seems to be `A`'s or no type's
    let below = "class D extends A.I {\n  public void m() { }\n}\n";
    let texts = [
        "class A {\n  static class I {\n    void g() { }}\n    public void m() { }\n  }\n",
        "class A {\n  static class I {\n    void g() { }}}\n    public void m() { }\n",
    ];
    for text in texts {
        let text = format!("{text}{MAIN}");
        let mut world = world(&[("A.java", &text), ("D.java", below)]);
        // when
        let answer = world.impls("A.java", at(&text, "m()"), &cache());
        // then
        assert!(!answer.complete(), "{text}: {answer:?}");
        assert_eq!(answer.exact().len(), 0, "{text}: {answer:?}");
    }
}

#[test]
fn should_not_be_complete_when_the_type_that_has_the_method_is_in_a_body() {
    // given: what is before `E` and what it has, in ways that hide a name from who looks for it in the text
    let method = "    public void m() { }\n";
    let before = [
        "",
        "  String p = \"/*\";\n",
        "  char c = '\"'; String p = \"/*\";\n",
        "  String p = \"\"\"\n   /*\n   \"\"\";\n",
        "  String p = \"/*\", q = \"*/\";\n",
        "  String z = \"\\u0041\";\n",
        "  // it is */ here\n",
    ];
    let inside = [
        "    String p = \"src/**/*.java\";\n    public void m() { }\n",
        "    String p = \"http://a\"; public void m() { }\n",
        "    public void \\u006d() { }\n",
        "    public void m\u{200b}() { }\n",
        "    // a\r    public void m() { }\n",
    ];
    let closed = (
        "  String p = \"/*\";\n",
        "    public void m() { /* a */ }\n",
    );
    let texts = before.map(|before| (before, method)).into_iter();
    let texts = texts.chain(inside.map(|inside| ("", inside)));
    let upper = "interface J {\n  void m();\n}\n";
    let below = "abstract class D extends A {\n  abstract class N extends E implements J { }\n}\n";
    for (before, inside) in texts.chain([closed]) {
        let text = format!(
            "class A {{\n{before}  void o() {{\n  class E {{\n{inside}  }}\n  }}\n}}\n{MAIN}"
        );
        let mut world = world(&[("J.java", upper), ("D.java", below), ("A.java", &text)]);
        assert!(!world.summary("A.java").syntax_errors(), "{text}");
        // when
        let answer = world.impls("J.java", at(upper, "m()"), &cache());
        // then
        assert!(!answer.complete(), "{text}: {answer:?}");
    }
}

#[test]
fn should_read_no_file_when_a_compact_source_file_has_no_such_method() {
    // given: the name in it, as a variable's and in a string, and a type in a body
    let upper = "interface J {\n  void m();\n}\n";
    let plain = format!("void f() {{ int m = 1; String s = \"m\"; m(); }}\n{MAIN}");
    let held = format!("void f() {{ class E {{ public void m() {{ }} }} }}\n{MAIN}");
    for (text, complete) in [(plain, true), (held, false)] {
        let mut world = world(&[("J.java", upper), ("S.java", &text), ("T.java", &text)]);
        world.settle("J.java");
        let mut read = |path: &str| {
            let before = world.tree.reads();
            let answer = world.impls(path, at(upper, "m()"), &cache());
            (world.tree.reads().checked_sub(before).unwrap(), answer)
        };
        // when: the second time what is read is what the query reads
        let _ = read("J.java");
        let (reads, answer) = read("J.java");
        // then: the file of the request alone
        assert_eq!(reads, 1, "{text}");
        assert_eq!(answer.complete(), complete, "{text}: {answer:?}");
        assert_eq!(answer.possible().len(), 0, "{text}: {answer:?}");
    }
}

#[test]
fn should_list_no_method_that_implements_nothing_when_a_file_is_a_compact_source_file() {
    // given
    let upper = "interface J {\n  void main(String[] a);\n}\n";
    for (word, count) in [("static ", 0), ("private ", 0), ("", 1)] {
        let text = format!("void f() {{ }}\n{word}void main(String[] a) {{ }}\n");
        let mut world = world(&[("J.java", upper), ("S.java", &text)]);
        // when
        let answer = world.impls("J.java", at(upper, "main"), &cache());
        // then
        assert_eq!(answer.possible().len(), count, "{word}: {answer:?}");
        assert!(answer.complete(), "{word}: {answer:?}");
    }
}

#[test]
fn should_count_what_the_list_has_when_a_file_is_a_compact_source_file() {
    // given: uses and declarations in no type, behind the end of the class that had them
    let upper = "class B {\n  public void m() { }\n  public void h() { }\n  int f;\n}\n";
    let text = "class A extends B {\n  void g() { }}\n  void k(A a) { h(); a.m(); f = 1; }\n  public void m() { }\n  static void main(String[] a) { }\n";
    let other = "class C {\n  void k(A a) { a.m(); a.h(); }\n}\n";
    let mut world = world(&[("B.java", upper), ("A.java", text), ("C.java", other)]);
    for (path, name, count) in [
        ("B.java", "m()", 2),
        ("B.java", "h()", 2),
        ("B.java", "f;", 1),
        ("A.java", "m() {", 2),
    ] {
        let at = at(world.text(path), name);
        // when
        let hover = world.hover_config(path, at, &QueryConfig::default());
        let list = world.refs(path, at, &cache());
        // then
        let counts = hover.references.unwrap();
        let all = counts.exact.saturating_add(counts.possible);
        assert_eq!(all, count, "{path} {name}");
        assert_eq!(counts.complete, list.complete(), "{path} {name}");
    }
}

/// A program whose first file has its braces moved, and the others.
type Program = [(&'static str, &'static str); 5];

const B: (&str, &str) = (
    "B.java",
    "public class B implements J {
  public void m() { }
  public void m(int a) { }
  public int h() { m(); return 1; }
}
",
);

const J: (&str, &str) = (
    "J.java",
    "interface J {
  void m();
  default void k(String s) { }
}
",
);

/// In each: types beside a method of the same name, one that lends its own, and one in another. A type that is `static` may
/// not be in a body, so the first keeps fewer of its breaks without an error than the others.
const PROGRAMS: [Program; 3] = [
    [
        (
            "A.java",
            "class A {
  int f = 1;
  void o() { if (f > 0) { m(1); } h(); }
  static class I extends B {
    void p() { m(); }
    public void m() { h(); }
    public int h() { return 2; }
    interface K extends J { default void m() { } }
  }
  public void m(int a) { new I().m(); }
  static class E {
    void q() { m(); }
    public void m() { }
    public void k(String s) { }
  }
  public int h() { return 3; }
  static class T extends E implements J { int f; }
  public static void main(String[] a) { }
}
",
        ),
        B,
        J,
        (
            "C.java",
            "class C extends A {
  void t(A a, B b, J j, A.I i, A.E e, A.T u, A.I.K k) {
    a.m(1); b.m(); j.m(); i.m(); i.h(); a.h(); e.k(\"\"); u.k(\"\"); u.m(); k.m(); i.m(1); a.o(); i.p();
    int x = a.f + u.f;
  }
}
",
        ),
        (
            "D.java",
            "class D extends A.E implements J {
  static class N extends A.I { public void m() { } }
  void t(D d, N n) { d.m(); d.k(\"\"); d.q(); m(); n.m(); n.h(); }
}
",
        ),
    ],
    [
        (
            "A.java",
            "class A {
  int f = 1;
  void o() { if (f > 0) { m(1); } h(); }
  class I extends B {
    void p() { m(); }
    public void m() { h(); }
    public int h() { return 2; }
    class K implements J { public void m() { } }
  }
  public void m(int a) { new I().m(); }
  class E {
    void q() { m(); }
    public void m() { }
    public void k(String s) { }
  }
  public int h() { return 3; }
  class T extends E implements J { int f; }
  public static void main(String[] a) { }
}
",
        ),
        B,
        J,
        (
            "C.java",
            "class C extends A {
  void t(A a, B b, J j, A.I i, A.E e, A.T u, A.I.K k) {
    a.m(1); b.m(); j.m(); i.m(); i.h(); a.h(); e.k(\"\"); u.k(\"\"); u.m(); k.m(); i.m(1); a.o(); i.p();
    int x = a.f + u.f;
  }
}
",
        ),
        (
            "D.java",
            "class D extends A {
  class M extends E implements J { }
  class N extends A.I { public void m() { } }
  void t(M d, N n) { d.m(); d.k(\"\"); d.q(); m(2); n.m(); n.h(); }
}
",
        ),
    ],
    [
        (
            "A.java",
            "class A {
  int f = 1;
  void o() { if (f > 0) { m(1); } h(); }
  interface I extends J {
    default void p() { m(); }
    default void m() { h(); }
    int h();
    interface K extends J { default void m() { } }
  }
  public void m(int a) { new T(1).m(); }
  enum E implements J {
    X { public void m() { } }, Y;
    void q() { m(); }
    public void m() { }
    public void k(String s) { }
  }
  public int h() { return 3; }
  record T(int f) implements I { public int h() { return f; } }
  public static void main(String[] a) { }
}
",
        ),
        B,
        J,
        (
            "C.java",
            "class C extends A {
  void t(A a, B b, J j, A.I i, A.E e, A.T u, A.I.K k) {
    a.m(1); b.m(); j.m(); i.m(); i.h(); a.h(); e.k(\"\"); u.k(\"\"); u.m(); k.m(); a.o(); i.p();
    int x = a.f + u.f();
  }
}
",
        ),
        (
            "D.java",
            "abstract class D extends B implements A.I {
  static class N implements A.I { public void m() { } public int h() { return 4; } }
  void t(D d, N n) { d.m(); d.k(\"\"); d.p(); m(); n.m(); n.h(); }
}
",
        ),
    ],
];

/// The program whose first file the break of `seed` is of.
fn program(seed: u64) -> &'static Program {
    let at = seed.checked_rem(3).unwrap();
    &PROGRAMS[usize::try_from(at).unwrap()]
}

/// The first file of the [`program`] with one brace, or two, in another place.
fn broken(seed: u64) -> String {
    let mut rng = Rng(seed);
    let mut text = program(seed)[0].1.to_owned();
    let twice = rng.chance(30);
    for _ in 0..=u8::from(twice) {
        let places = |text: &str, marks: &[u8]| -> Vec<usize> {
            let bytes = text.bytes().enumerate();
            let is = bytes.filter(|(_, b)| marks.contains(b));
            is.map(|(at, _)| at).collect()
        };
        let from = *rng.pick(&places(&text, b"}"));
        text.remove(from);
        let to = *rng.pick(&places(&text, b"{};"));
        text.insert(to.saturating_add(1), '}');
    }
    text
}

/// What is in a file and in each break of it at byte `at` of `text`: what is before it, spaces and braces aside.
fn ordinal(text: &str, at: usize) -> usize {
    let before = text[..at].bytes();
    let kept = before.filter(|b| !b.is_ascii_whitespace() && *b != b'}');
    kept.count()
}

/// A file and [`ordinal`] in it.
type Place = (String, usize);

struct Asked {
    what: String,
    exact: BTreeSet<Place>,
    all: BTreeSet<Place>,
    complete: bool,
}

/// The answers about every name that a file of `program` declares or uses, with `text` for the first.
fn asked(program: &Program, text: &str) -> Vec<Asked> {
    let mut files = *program;
    files[0].1 = text;
    let mut world = world(&files);
    let mut out = Vec::new();
    for (path, of) in &files {
        let place = |l: &Location| -> Place {
            let path = l.uri.path().strip_prefix(ROOT).unwrap()[1..].to_owned();
            let (_, of) = files.iter().find(|(p, _)| *p == path).unwrap();
            let start = l.range.start();
            let lines = of.split_inclusive('\n');
            let above = lines.take(usize::try_from(start.line()).unwrap());
            let at: usize = above.map(str::len).sum();
            let at = at.saturating_add(usize::try_from(start.column()).unwrap());
            let place = ordinal(of, at);
            (path, place)
        };
        let mut keep = |kind: &str, at: u32, answer: &Envelope| {
            let exact: BTreeSet<Place> = answer.exact().iter().map(place).collect();
            let possible = answer.possible().iter().map(|hit| place(&hit.location));
            let at = ordinal(of, usize::try_from(at).unwrap());
            out.push(Asked {
                what: format!("{kind} at {at} of {path}"),
                all: possible.chain(exact.iter().cloned()).collect(),
                exact,
                complete: answer.complete(),
            });
        };
        let summary = world.summary(path);
        if *path != "A.java" {
            for site in summary.references() {
                let at = site.range.start().get();
                keep("definition", at, &world.def(path, at, &cache()));
            }
        }
        for (_, d) in summary.declarations() {
            let at = d.name_range.start().get();
            keep("references", at, &world.refs(path, at, &cache()));
            keep("implementations", at, &world.impls(path, at, &cache()));
        }
    }
    out
}

/// Asks what each break of `verdicts` leaves that javac refuses as a compact source file and nothing reports: what is wrong,
/// how many breaks those are, and how many of their lists of implementations are complete.
fn ask(verdicts: &str) -> (Vec<String>, usize, usize) {
    let of_whole = PROGRAMS
        .each_ref()
        .map(|program| asked(program, program[0].1));
    let (mut wrong, mut seen, mut complete) = (Vec::new(), BTreeSet::new(), 0_usize);
    for line in verdicts.lines() {
        let [seed, digest, verdict] = line.split('\t').collect::<Vec<_>>()[..] else {
            panic!("an unknown line {line}");
        };
        let seed: u64 = seed.parse().unwrap();
        let text = broken(seed);
        assert_eq!(
            digest,
            format!("{:016x}", fnv1a64(text.as_bytes())),
            "break {seed} is not the one recorded: run `just broken-programs write`"
        );
        let indexed = indexer().index_blocking(text.as_bytes()).unwrap();
        let found = !indexed.diagnostics.is_empty() || indexed.summary.syntax_errors();
        // Each text once: there are only so many places for a brace.
        if verdict != COMPACT || found || !seen.insert(text.clone()) {
            continue;
        }
        let of_whole = &of_whole[usize::try_from(seed.checked_rem(3).unwrap()).unwrap()];
        for answer in asked(program(seed), &text) {
            let whole = of_whole.iter().find(|whole| whole.what == answer.what);
            let Some(whole) = whole else {
                // A name in a body, where it was in none, or the other way round.
                continue;
            };
            let what = &answer.what;
            let more = answer.exact.difference(&whole.exact);
            wrong.extend(more.map(|place| format!("{seed}: {what}: {place:?} exact")));
            if answer.complete {
                let below = what.starts_with("implementations");
                complete = complete.saturating_add(usize::from(below));
                let lost = whole.all.difference(&answer.all);
                wrong.extend(lost.map(|place| format!("{seed}: {what}: {place:?} lost")));
            }
        }
    }
    (wrong, seen.len(), complete)
}

#[test]
fn should_lose_nothing_of_a_complete_answer_when_a_break_leaves_a_compact_source_file() {
    // given
    let recording = std::fs::read_to_string(fixtures().join("compact.tsv")).unwrap();
    // when
    let (wrong, breaks, complete) = ask(&recording);
    // then
    assert_eq!(wrong, Vec::<String>::new());
    assert!(breaks > 40 && complete > 100, "{breaks} {complete}");
}

/// What `just broken-programs` runs, as `broken.rs`'s.
#[cfg(feature = "long-fuzz")]
mod daemon_or_jvm {
    use super::{ask, broken};

    fn given(name: &str) -> String {
        std::env::var(name).unwrap()
    }

    #[test]
    fn should_write_the_breaks_when_a_recipe_names_the_seeds() {
        // given
        let [from, count] = if given("JFL_FUZZ_MODE") == "fuzz" {
            ["JFL_FUZZ_FROM", "JFL_FUZZ_SEEDS"].map(|name| given(name).parse().unwrap())
        } else {
            [1, 3000_u64]
        };
        let out = std::path::PathBuf::from(given("JFL_FUZZ_PROGRAMS"));
        // when
        std::fs::create_dir_all(&out).unwrap();
        for seed in from..from.saturating_add(count) {
            std::fs::write(out.join(format!("{seed}.java")), broken(seed)).unwrap();
        }
        // then
        assert!(out.join(format!("{from}.java")).is_file());
    }

    #[test]
    fn should_never_prove_more_when_a_recipe_names_the_breaks() {
        // given
        let verdicts = std::fs::read_to_string(given("JFL_FUZZ_TRUTH")).unwrap();
        // when
        let (wrong, breaks, complete) = ask(&verdicts);
        // then
        println!(
            "{breaks} breaks that leave a compact source file, {complete} complete lists of implementations"
        );
        assert_eq!(wrong, Vec::<String>::new());
    }
}
