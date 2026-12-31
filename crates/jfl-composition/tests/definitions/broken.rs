//! What a file with a syntax error takes from the answers (PREC-20): its summary may lack what the file declares, or have it
//! in another type, so nothing is proved from what is not there and little from what is.
//!
//! **The property.** One break in one file of a program, and what is asked of the others: whatever break javac's parser
//! refuses, no answer is `complete`, and none is `exact` where the whole program's is not. The gate asks breaks of
//! fixed seeds, whose verdicts are recorded (`tests/fixtures/javac/broken.tsv`), so it needs no JDK; `just broken-programs
//! write` records them again after a change of the breaks, and `just broken-programs fuzz <from> <seeds>` asks others.

use std::collections::BTreeSet;

use jfl_application::QueryCache;
use jfl_domain::{Envelope, Location, Premise, Reason};

use super::generator::Rng;
use super::given::{ROOT, World, fixtures, fnv1a64, indexer};

fn cache() -> QueryCache {
    QueryCache::new(jfl_composition::languages::resolvers())
}

fn world(files: &[(&str, &str)]) -> World {
    let file = |(path, text): &(&str, &str)| ((*path).to_owned(), text.as_bytes().to_vec());
    World::new(files.iter().map(file).collect())
}

/// Where the last `before` of the file `path` ends.
fn after(world: &World, path: &str, before: &str) -> u32 {
    let at = world.text(path).rfind(before).unwrap();
    u32::try_from(at.saturating_add(before.len())).unwrap()
}

/// Where a name is: path, line and column.
type Place = (String, u32, u32);

fn place(of: &Location) -> Place {
    let start = of.range.start();
    (of.uri.path().to_owned(), start.line(), start.column())
}

/// The places of `answer` that are exact.
fn exact(answer: &Envelope) -> BTreeSet<Place> {
    answer.exact().iter().map(place).collect()
}

/// Those that only a syntax error keeps from a proof.
fn likely(answer: &Envelope) -> BTreeSet<Place> {
    let possible = answer.possible().iter();
    let likely = possible.filter(|hit| hit.why.reason() == Reason::SyntaxError);
    likely.map(|hit| place(&hit.location)).collect()
}

/// One break of `p/B.java`, and a name in another file that it must take the proof from.
struct Case {
    /// What is lost or moved.
    kind: &'static str,
    /// The other files; the first has the name.
    beside: &'static [(&'static str, &'static str)],
    /// What is before the name.
    before: &'static str,
    whole: &'static str,
    /// `whole` after the break.
    broken: &'static str,
    /// Whether the parser reports an error; the walk finds the others (`strict.rs`).
    reported: bool,
}

const A: (&str, &str) = (
    "p/A.java",
    "package p;\npublic class A {\n  public void m() { }\n  public void over(String s) { }\n  public static int S = 1;\n  public static class N { public void n() { } }\n}\n",
);

const CALL: (&str, &str) = (
    "p/C.java",
    "package p;\nclass C {\n  void t(B b) { b.m(); }\n}\n",
);

const CASES: &[Case] = &[
    Case {
        kind: "a method that a brace takes away, and one of the class above is left",
        beside: &[CALL, A],
        before: "b.",
        whole: "package p;\nclass B extends A {\n  void f() { if (true) { f(); } }\n  public void m() { }\n}\n",
        broken: "package p;\nclass B extends A {\n  void f() { if (true) { f();  }\n  public void m() { }\n}\n",
        reported: true,
    },
    Case {
        kind: "a method behind a class that ends too early",
        beside: &[CALL, A],
        before: "b.",
        whole: "package p;\nclass B extends A {\n  void f() { }\n  public void m() { }\n}\n",
        broken: "package p;\nclass B extends A {\n  void f() { }}\n  public void m() { }\n\n",
        reported: false,
    },
    Case {
        kind: "a field that a brace makes a local variable",
        beside: &[
            (
                "p/C.java",
                "package p;\nclass C {\n  int t() { return B.S; }\n}\n",
            ),
            A,
        ],
        before: "B.",
        whole: "package p;\nclass B extends A {\n  void f() { }\n  public static int S = 2;\n}\n",
        broken: "package p;\nclass B extends A {\n  void f() { \n  public static int S = 2;}\n}\n",
        reported: false,
    },
    Case {
        kind: "a method between two character literals without their ends",
        beside: &[CALL, A],
        before: "b.",
        whole: "package p;\nclass B extends A {\n  char c = ';'; public void m() { } char d = ';';\n}\n",
        broken: "package p;\nclass B extends A {\n  char c = '; public void m() { } char d = ';\n}\n",
        reported: false,
    },
    Case {
        kind: "a method whose result is what is left of a modifier",
        beside: &[CALL, A],
        before: "b.",
        whole: "package p;\nclass B extends A {\n  public void m() { }\n  public void k() { }\n}\n",
        broken: "package p;\nclass B extends A {\n  public \n  public void k() { }\n}\n",
        reported: false,
    },
    Case {
        kind: "a method without its result",
        beside: &[CALL, A],
        before: "b.",
        whole: "package p;\nclass B extends A {\n  public void m() { }\n}\n",
        broken: "package p;\nclass B extends A {\n  public m() { }\n}\n",
        reported: false,
    },
    Case {
        kind: "a method that seems to be of the class nested before it",
        beside: &[
            (
                "p/C.java",
                "package p;\nclass C {\n  void t(B.In in) { in.m(); }\n}\n",
            ),
            A,
        ],
        before: "in.",
        whole: "package p;\nclass B {\n  static class In extends A { void f() { } }\n  public void m() { }\n}\n",
        broken: "package p;\nclass B {\n  static class In extends A { void f() { } \n  public void m() { }\n}\n",
        reported: true,
    },
    Case {
        kind: "a method of the same number of parameters",
        beside: &[
            (
                "p/C.java",
                "package p;\nclass C {\n  void t(B b) { b.over(1); }\n}\n",
            ),
            A,
        ],
        before: "b.",
        whole: "package p;\nclass B {\n  void over(int a) { }\n  void over(long a) { }\n}\n",
        broken: "package p;\nclass B {\n  void over(int a) { }\n  void over(long ) { }\n}\n",
        reported: true,
    },
    Case {
        kind: "a constructor",
        beside: &[(
            "p/C.java",
            "package p;\nclass C {\n  Object t() { return new B(1); }\n}\n",
        )],
        before: "new ",
        whole: "package p;\nclass B {\n  B(int a) { }\n  B(long a) { }\n}\n",
        broken: "package p;\nclass B {\n  B(int a) { }\n  B(long ) { }\n}\n",
        reported: true,
    },
    Case {
        kind: "an inherited type that hides the one beside the file",
        beside: &[
            ("p/C.java", "package p;\nclass C extends B {\n  T t;\n}\n"),
            ("p/T.java", "package p;\nclass T { }\n"),
        ],
        before: "\n  ",
        whole: "package p;\nclass B {\n  void f() { }\n  static class T { }\n}\n",
        broken: "package p;\nclass B {\n  void f() { \n  static class T { }}\n}\n",
        reported: false,
    },
    Case {
        kind: "a nested type that seems to be one of the package",
        beside: &[
            (
                "p/C.java",
                "package p;\nimport q.*;\nclass C {\n  T t;\n}\n",
            ),
            ("q/T.java", "package q;\npublic class T { }\n"),
        ],
        before: "\n  ",
        whole: "package p;\nclass B {\n  void f() { }\n  static class T { }\n}\n",
        broken: "package p;\nclass B {\n  void f() { }}\n  static class T { }\n\n",
        reported: false,
    },
    Case {
        kind: "what a static import names",
        beside: &[
            (
                "p/C.java",
                "package p;\nimport static p.B.s;\nclass C {\n  int t() { return s(); }\n}\n",
            ),
            (
                "p/Z.java",
                "package p;\npublic class Z {\n  public static int s() { return 1; }\n}\n",
            ),
        ],
        before: "return ",
        whole: "package p;\npublic class B extends Z {\n  void f() { }\n  public static int s() { return 2; }\n}\n",
        broken: "package p;\npublic class B extends Z {\n  void f() { }}\n  public static int s() { return 2; }\n\n",
        reported: false,
    },
    Case {
        kind: "a method two classes above",
        beside: &[
            (
                "p/C.java",
                "package p;\nclass C extends B { }\nclass E extends C {\n  void t(E e) { e.m(); }\n}\n",
            ),
            A,
        ],
        before: "e.",
        whole: "package p;\nclass B extends A {\n  void f() { }\n  public void m() { }\n}\n",
        broken: "package p;\nclass B extends A {\n  void f() { }}\n  public void m() { }\n\n",
        reported: false,
    },
    Case {
        kind: "a method that an outer class has beside a class nested in it",
        beside: &[
            (
                "p/C.java",
                "package p;\nclass C extends A {\n  class In extends B { void t() { m(); } }\n}\n",
            ),
            A,
        ],
        before: "{ ",
        whole: "package p;\nclass B {\n  void f() { }\n  public void m() { }\n}\n",
        broken: "package p;\nclass B {\n  void f() { }}\n  public void m() { }\n\n",
        reported: false,
    },
];

fn given(case: &Case, text: &str) -> World {
    let mut files = case.beside.to_vec();
    files.push(("p/B.java", text));
    world(&files)
}

#[test]
fn should_prove_nothing_of_a_type_when_its_file_has_a_syntax_error() {
    for case in CASES {
        let (path, _) = case.beside[0];
        for (text, whole) in [(case.whole, true), (case.broken, false)] {
            // given
            let mut world = given(case, text);
            let indexed = indexer().index_blocking(text.as_bytes()).unwrap();
            let reported = !indexed.diagnostics.is_empty();
            assert_eq!(reported, !whole && case.reported, "{}", case.kind);
            // when
            let answer = world.def(path, after(&world, path, case.before), &cache());
            // then: the whole view may prove it; what is left of the broken one is neither proved nor all
            let proved = exact(&answer).len();
            assert_eq!(answer.complete(), whole && proved == 1, "{}", case.kind);
            assert!(whole || proved == 0, "{}: {answer:?}", case.kind);
        }
    }
}

#[test]
fn should_lead_to_the_method_and_to_no_other_of_its_name_when_a_brace_before_it_is_missing() {
    // given: `I.c`, and a method of its name that `i.c()` cannot mean
    let whole = "package p;\ninterface I {\n  default void a() {\n    c();\n  }\n\n  int c();\n}\n";
    let other = "package p;\nclass A {\n  public int c() { return 1; }\n}\n";
    let user = "package p;\nclass C {\n  void t(I i) { i.c(); }\n}\n";
    let broken = [
        whole.replacen("\n  }\n", "\n", 1),
        whole.replacen("c();\n  }\n", "", 1),
        whole.replacen("a() {", "a()", 1),
        whole.replacen("    c();\n", "    if (a) {\n    c();\n", 1),
    ];
    for text in broken {
        let mut world = world(&[("p/A.java", other), ("p/I.java", &text), ("p/C.java", user)]);
        // when
        let answer = world.def("p/C.java", after(&world, "p/C.java", "i."), &cache());
        // then
        let led = answer
            .possible()
            .iter()
            .map(|hit| hit.location.uri.path().to_owned());
        assert_eq!(
            led.collect::<Vec<_>>(),
            [format!("{ROOT}/p/I.java")],
            "{text}"
        );
        assert!(answer.exact().is_empty() && !answer.complete(), "{text}");
    }
}

#[test]
fn should_know_a_member_as_likely_when_its_file_is_broken_elsewhere() {
    // given: a call from a file to one that is broken, one inside that, and one of an accessor that Lombok writes there
    let text = "package p;\nimport lombok.*;\n@Getter class B {\n  private int own;\n  void f() {\n    if (a) {\n  }\n\n  void g() {\n    h(1);\n  }\n\n  void h(int a) { }\n}\n";
    let user = "package p;\nclass C {\n  void t(B b) { b.h(2); b.getOwn(); }\n}\n";
    let other = "package p;\nclass D {\n  void h(int a) { }\n  int getOwn() { return 1; }\n}\n";
    let mut world = world(&[("p/B.java", text), ("p/C.java", user), ("p/D.java", other)]);
    let cases = [
        ("p/C.java", "{ b.", "void h"),
        ("p/C.java", "(2); b.", "int own"),
        ("p/B.java", "void g() {\n    ", "void h"),
    ];
    for (path, before, declared) in cases {
        // when
        let answer = world.def(path, after(&world, path, before), &cache());
        // then
        let line = text.lines().position(|line| line.contains(declared));
        let led: Vec<_> = answer.possible().iter().collect();
        let [led] = led[..] else {
            panic!("{path} {before}: {answer:?}");
        };
        let at = usize::try_from(led.location.range.start().line()).unwrap();
        assert_eq!(Some(at), line, "{answer:?}");
        assert!(
            led.why.to_string().contains(Premise::BrokenFile.text()),
            "{answer:?}"
        );
        // No build says more of a file that does not compile.
        assert!(!led.why.to_string().contains("by the build"), "{answer:?}");
        assert!(
            answer.exact().is_empty() && !answer.complete(),
            "{answer:?}"
        );
    }
}

#[test]
fn should_not_look_above_when_a_broken_file_names_what_its_type_seems_to_lack() {
    // given: `B`'s own `m`, whose header is broken, or that `B` does not have
    let upper = "package p;\nclass A {\n  void m() { }\n}\n";
    let user = "package p;\nclass C {\n  void t(B b) { b.m(); }\n}\n";
    let of = |member: &str| {
        format!("package p;\nclass B extends A {{\n  {member}\n  void f( {{ }}\n}}\n")
    };
    for (member, likely_above) in [
        ("void ( m) { }", false),
        ("int n;", true),
        ("void k() { m(); }", true),
        ("void m", false),
    ] {
        let mut world = world(&[
            ("p/A.java", upper),
            ("p/B.java", &of(member)),
            ("p/C.java", user),
        ]);
        // when
        let answer = world.def("p/C.java", after(&world, "p/C.java", "b."), &cache());
        // then
        assert_eq!(
            likely(&answer).len(),
            usize::from(likely_above),
            "{member}: {answer:?}"
        );
        assert!(
            answer.exact().is_empty() && !answer.complete(),
            "{answer:?}"
        );
    }
}

#[test]
fn should_prove_no_use_when_the_method_that_hides_it_is_lost() {
    // given: `b.m()` is `B`'s own, which the class seems not to have
    let case = CASES
        .iter()
        .find(|case| case.beside[0] == CALL && !case.reported);
    let case = case.unwrap();
    let mut whole = given(case, case.whole);
    let mut broken = given(case, case.broken);
    let at = u32::try_from(A.1.find("m()").unwrap()).unwrap();
    // when
    let of_whole = whole.refs(A.0, at, &cache());
    let of_broken = broken.refs(A.0, at, &cache());
    // then
    assert!(exact(&of_whole).is_empty() && exact(&of_broken).is_empty());
    assert!(!of_broken.complete(), "{of_broken:?}");
    assert_eq!(of_broken.possible().len(), 1, "{of_broken:?}");
}

#[test]
fn should_prove_no_implementation_when_the_method_may_be_another_type_s() {
    // given: `m()` is of `Deep`, which is not below `A`; behind a brace that moved it seems to be of `In`
    let whole = "package p;\nclass B {\n  static class In extends A {\n    class Deep { Deep() { } public void m() { } }\n  }\n}\n";
    let broken = whole.replacen(
        "Deep { Deep() { } public void m() { } }",
        "Deep { } Deep() { } public void m() { }",
        1,
    );
    for (text, count) in [(whole, 0), (broken.as_str(), 1)] {
        let mut world = world(&[A, ("p/B.java", text)]);
        let at = u32::try_from(A.1.find("m()").unwrap()).unwrap();
        // when
        let answer = world.impls(A.0, at, &cache());
        // then
        assert_eq!(answer.exact().len(), 0, "{answer:?}");
        assert_eq!(answer.possible().len(), count, "{answer:?}");
        assert_eq!(answer.complete(), count == 0);
    }
}

#[test]
fn should_still_prove_the_file_s_own_type_when_the_file_has_a_syntax_error() {
    // given: the type that a compiler looks for in the file, whatever is broken inside it
    let mut world = world(&[
        ("p/C.java", "package p;\nclass C {\n  B b;\n}\n"),
        ("p/B.java", "package p;\nclass B {\n  void f( { }\n}\n"),
    ]);
    // when
    let answer = world.def("p/C.java", after(&world, "p/C.java", "\n  "), &cache());
    // then
    assert_eq!(answer.exact().len(), 1, "{answer:?}");
    assert!(!answer.complete());
}

#[test]
fn should_prove_nothing_there_and_the_rest_as_before_when_a_file_is_a_compact_source_file() {
    // given: a file of Java 25's without a class around its methods, which a class that ends too early is as well: its
    // `h` was `A`'s, and hid the one above
    let upper = "package p;\npublic class B {\n  public void h() { }\n}\n";
    let whole = "import p.B;\nclass A extends B {\n  void f() { h(); }\n  public void h() { }\n  static void main(String[] a) { }\n}\n";
    let compact = "import p.B;\nclass A extends B {\n  void f() { h(); }\n}\n  public void h() { }\n  static void main(String[] a) { }\n";
    let other = "package q;\nclass C {\n  void g() { }\n  void f() { g(); }\n}\n";
    let [of_whole, of_compact] = [whole, compact].map(|text| {
        let mut world = world(&[("p/B.java", upper), ("A.java", text), ("q/C.java", other)]);
        // when
        ["A.java", "q/C.java"].map(|path| {
            let at = after(&world, path, "void f() { ");
            let answer = world.def(path, at, &cache());
            (answer.exact().len(), answer.complete())
        })
    });
    // then: the one file takes `complete` from no other
    assert_eq!(of_whole, [(1, true), (1, true)]);
    assert_eq!(of_compact, [(0, false), (1, true)]);
}

#[test]
fn should_list_what_is_in_no_type_when_it_may_be_a_subtype_s() {
    // given: a brace that ends `A` before its `m`, and leaves a compact source file; the same with a subtype without
    // a name, a method of another count, no subtype by the names, and the field of an accessor, whose generator takes `complete`
    let upper = "class B {\n  public void m() { }\n  public int getX() { return 1; }\n}\n";
    let end = "  public static void main(String[] a) { }\n";
    let accessor = "import lombok.*;\n@Data class A extends B {\n  void g() { }}\n  int x;\n";
    let cases = [
        (
            "m()",
            "class A extends B {\n  void g() { }}\n  public void m() { }\n",
            1,
        ),
        (
            "m()",
            "class A {\n  B b = new B() { };}\n  public void m() { }\n",
            2,
        ),
        (
            "m()",
            "class A extends B {\n  void g() { }}\n  public void m(int a) { }\n",
            0,
        ),
        (
            "m()",
            "class A {\n  void g() { }}\n  public void m() { }\n",
            1,
        ),
        ("getX()", accessor, 0),
        ("m()", accessor, 0),
    ];
    for (name, text, count) in cases {
        let text = format!("{text}{end}");
        let mut world = world(&[("B.java", upper), ("A.java", &text)]);
        let at = u32::try_from(upper.find(name).unwrap()).unwrap();
        // when
        let answer = world.impls("B.java", at, &cache());
        // then: no list is all there is without it
        let generated = text.contains("@Data");
        assert_eq!(answer.complete(), !generated, "{text}: {answer:?}");
        assert_eq!(answer.exact().len(), 0, "{text}: {answer:?}");
        assert_eq!(answer.possible().len(), count, "{text}: {answer:?}");
    }
}

#[test]
fn should_list_what_is_in_no_type_when_the_class_before_it_may_lend_it() {
    // given: `A` is `I`'s by the `m` that it inherits, which is behind `D`'s end
    let lender =
        "class D {\n  void g() { }}\n  public void m() { }\n  static void main(String[] a) { }\n";
    let upper = "interface I {\n  void m();\n}\n";
    let mut world = world(&[
        ("I.java", upper),
        ("D.java", lender),
        ("A.java", "class A extends D implements I { }\n"),
    ]);
    let at = u32::try_from(upper.find("m()").unwrap()).unwrap();
    // when
    let answer = world.impls("I.java", at, &cache());
    // then
    assert_eq!(answer.possible().len(), 1, "{answer:?}");
}

#[test]
fn should_not_be_complete_without_a_hit_when_what_is_asked_about_is_in_no_type() {
    // given: `A.m`, behind `A`'s end, with a use and a method below in other files
    let text =
        "class A {\n  void g() { }}\n  public void m() { }\n  static void main(String[] a) { }\n";
    let mut world = world(&[
        ("A.java", text),
        ("S.java", "class S extends A {\n  public void m() { }\n}\n"),
        ("C.java", "class C {\n  void k(A a) { a.m(); }\n}\n"),
    ]);
    let at = u32::try_from(text.find("m()").unwrap()).unwrap();
    // when
    let below = world.impls("A.java", at, &cache());
    let uses = world.refs("A.java", at, &cache());
    // then
    for answer in [below, uses] {
        let listed = answer.exact().len().saturating_add(answer.possible().len());
        assert!(listed == 1 || !answer.complete(), "{answer:?}");
    }
}

#[test]
fn should_lose_no_use_when_what_uses_or_hides_the_name_is_in_no_type() {
    // given: `h()` and `a.m()` with their class's end before them, and the `m` that `a.m()` is bound to behind it
    let upper = "class B {\n  public void m() { }\n  public void h() { }\n  int f;\n}\n";
    let text = "class A extends B {\n  void g() { }}\n  void k(A a) { h(); a.m(); f = 1; }\n  public void m() { }\n  static void main(String[] a) { }\n";
    let other = "class C {\n  void k(A a) { a.m(); a.h(); }\n}\n";
    let mut world = world(&[("B.java", upper), ("A.java", text), ("C.java", other)]);
    for (name, count) in [("m()", 2), ("h()", 2), ("f;", 1)] {
        let at = u32::try_from(upper.find(name).unwrap()).unwrap();
        // when
        let answer = world.refs("B.java", at, &cache());
        // then
        let listed = answer.exact().len().saturating_add(answer.possible().len());
        assert_eq!(listed, count, "{name}: {answer:?}");
        assert!(name != "m()" || answer.exact().is_empty(), "{answer:?}");
    }
}

/// The file that is broken: members of each kind, the most of them hiding one of [`UPPER`]'s.
const LOWER: &str = "package p;

import java.util.List;

public class B extends A {
    private int own = 1;
    public int f = 2;
    /** Says one. */
    void first(List<String> xs) {
        if (own > 1) {
            String s = \"one\";
            xs.add(s);
        }
        for (String x : xs) { own = x.length(); }
    }
    public static int S = 2;
    /* two */
    @Override
    public void m() { own = 3; }
    void mid() { Runnable r = () -> { own++; }; r.run(); }
    @Override
    public void over(int a) { own = a; }
    public static class N extends A.N { public void n() { } }
    void last() { int k = 0; k++; }
}
";

const UPPER: &str = "package p;
public class A {
    public int f = 1;
    public static int S = 1;
    public void m() { }
    public void over(int a) { }
    public static class N { public void n() { } }
}
";

const USER: &str = "package p;
class C {
    void t(B b, B.N n) {
        b.m();
        b.over(1);
        int x = b.f;
        int y = B.S;
        n.n();
        new B();
    }
}
class D extends B {
    void t() {
        m();
        over(2);
        int z = f;
        N n;
    }
}
";

/// The tokens of `text`, a comment and a literal each one: where they start and end.
fn tokens(text: &str) -> Vec<(usize, usize)> {
    let word = |b: &u8| b.is_ascii_alphanumeric() || *b == b'_';
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(first) = rest.bytes().next() {
        let up_to = |end: &str, after: &str| {
            let body = after.split(end).next().unwrap();
            body.len().saturating_add(end.len())
        };
        let len = if let Some(after) = rest.strip_prefix("/*") {
            up_to("*/", after).saturating_add(2)
        } else if let Some(after) = rest.strip_prefix('"') {
            up_to("\"", after).saturating_add(1)
        } else if word(&first) {
            rest.bytes().take_while(word).count()
        } else if rest.starts_with("++") || rest.starts_with("->") {
            2
        } else {
            1
        };
        let (at, after) = (text.len().saturating_sub(rest.len()), rest.split_at(len).1);
        if !first.is_ascii_whitespace() {
            out.push((at, at.saturating_add(len)));
        }
        rest = after;
    }
    out
}

/// [`LOWER`] with the break that `seed` draws, as an edit leaves one: a word or a mark that is missing or too many, a
/// line that ends early, some tokens gone, a brace in another place.
fn broken(seed: u64) -> String {
    const MARKS: [&str; 14] = [
        "}",
        "{",
        ")",
        "(",
        "\"",
        "/*",
        ";",
        "@Over",
        "int half",
        "foo.ge",
        "if (own",
        "return",
        "<<<<<<< HEAD\n",
        "public void half(int q) { if (q > 1) {",
    ];
    let mut rng = Rng(seed);
    let text = LOWER;
    // Behind the package and the import.
    let all = tokens(text).split_off(12);
    let &(from, to) = rng.pick(&all);
    let (before, token, after) = (&text[..from], &text[from..to], &text[to..]);
    match rng.below(8) {
        0 => format!("{before}{after}"),
        1 => format!("{before}{} {token}{after}", rng.pick(&MARKS)),
        2 => {
            let (_, lines) = text[from..].split_once('\n').unwrap();
            format!("{before}\n{lines}")
        }
        3 => format!("{before}{token} {token}{after}"),
        4 | 5 => {
            let gone = *rng.pick(&[2, 4, 9, 17, 30]);
            let rest = all.iter().filter(|(at, _)| *at >= from).nth(gone);
            format!("{before}{}", rest.map_or("", |&(at, _)| &text[at..]))
        }
        _ => {
            let is =
                |marks: &'static str| move |t: &&(usize, usize)| marks.contains(&text[t.0..t.1]);
            let braces: Vec<_> = all.iter().filter(is("}")).collect();
            let ends: Vec<_> = all.iter().filter(is(";}")).collect();
            let (&&(from, to), &&(_, end)) = (rng.pick(&braces), rng.pick(&ends));
            let left = format!("{} {}", &text[..from], &text[to..]);
            format!("{}}}{}", &left[..end], &left[end..])
        }
    }
}

/// An answer: the places, a path and what is there each; in the broken file, whose lines move, that is the name.
struct Told {
    /// What was asked.
    what: String,
    proved: BTreeSet<(String, String)>,
    likely: BTreeSet<(String, String)>,
    complete: bool,
}

/// The answers about every name of [`USER`] and [`UPPER`], with `text` for the class between them.
fn asked(text: &str) -> Vec<Told> {
    let mut world = world(&[("p/A.java", UPPER), ("p/B.java", text), ("p/C.java", USER)]);
    let mut told = Vec::new();
    let mut keep = |what: String, answer: &Envelope| {
        let named = |(path, line, at): Place| {
            let place = if path == format!("{ROOT}/p/B.java") {
                let line = text.lines().nth(usize::try_from(line).unwrap()).unwrap();
                let name = line.get(usize::try_from(at).unwrap()..).unwrap();
                let end = name.find(|c: char| !c.is_ascii_alphanumeric());
                name[..end.unwrap_or(name.len())].to_owned()
            } else {
                format!("{line}:{at}")
            };
            (path, place)
        };
        told.push(Told {
            what,
            proved: exact(answer).into_iter().map(named).collect(),
            likely: likely(answer).into_iter().map(named).collect(),
            complete: answer.complete(),
        });
    };
    for site in world.summary("p/C.java").references() {
        let at = site.range.start().get();
        let answer = world.def("p/C.java", at, &cache());
        keep(format!("the name at {at}"), &answer);
    }
    let upper = world.summary("p/A.java");
    for (_, d) in upper.declarations() {
        let (name, at) = (upper.str(d.name), d.name_range.start().get());
        let uses = world.refs("p/A.java", at, &cache());
        keep(format!("uses of `{name}` at {at}"), &uses);
        let below = world.impls("p/A.java", at, &cache());
        keep(format!("implementations of `{name}` at {at}"), &below);
    }
    told
}

/// What the breaks leave.
#[derive(Default)]
struct Left {
    /// What is wrong: a mark that is not there, an exact place that the whole program does not have, a `complete`.
    wrong: Vec<String>,
    /// How many places are likely, and those that the whole program does not prove.
    likely: usize,
    misled: Vec<String>,
    /// The breaks that javac refuses, and those that the parser reports none of.
    refused: usize,
    unreported: usize,
}

/// Of the likely places that the gate's breaks leave, how many may be another member of the name, above the one that is lost.
const MISLED: usize = 130;

/// Asks what each break of `verdicts` leaves.
fn ask(verdicts: &str) -> Left {
    let of_whole = asked(LOWER);
    let answered = of_whole.iter().filter(|told| !told.proved.is_empty());
    let complete = of_whole.iter().filter(|told| told.complete);
    assert!(answered.count() > 15 && complete.count() > 15);
    let mut left = Left::default();
    for line in verdicts.lines() {
        let [seed, digest, verdict] = line.split('\t').collect::<Vec<_>>()[..] else {
            panic!("an unknown line {line}");
        };
        let text = broken(seed.parse().unwrap());
        assert_eq!(
            digest,
            format!("{:016x}", fnv1a64(text.as_bytes())),
            "break {seed} is not the one recorded: run `just broken-programs write`"
        );
        if verdict == "taken" {
            continue;
        }
        left.refused = left.refused.saturating_add(1);
        let indexed = indexer().index_blocking(text.as_bytes()).unwrap();
        if indexed.diagnostics.is_empty() {
            left.unreported = left.unreported.saturating_add(1);
            if !indexed.summary.syntax_errors() {
                left.wrong.push(format!("{seed}: no mark ({verdict})"));
            }
        }
        for (told, of_whole) in asked(&text).iter().zip(&of_whole) {
            let what = &told.what;
            let more = |places: &BTreeSet<(String, String)>| {
                let more = places.difference(&of_whole.proved);
                more.map(|place| format!("{seed}: {what}: {place:?}"))
                    .collect::<Vec<_>>()
            };
            if told.complete {
                left.wrong.push(format!("{seed}: {what}: complete"));
            }
            left.wrong.extend(more(&told.proved));
            left.likely = left.likely.saturating_add(told.likely.len());
            left.misled.extend(more(&told.likely));
        }
    }
    left
}

#[test]
fn should_never_prove_more_than_the_whole_when_a_break_is_one_that_javac_refuses() {
    // given
    let recording = std::fs::read_to_string(fixtures().join("broken.tsv")).unwrap();
    // when
    let left = ask(&recording);
    // then
    assert_eq!(left.wrong, Vec::<String>::new());
    assert!(left.refused > 150 && left.unreported > 10);
    // A break that takes a member away, or its name, leaves the one above it: nothing tells the two apart. No more than these.
    let (likely, misled) = (left.likely, left.misled.len());
    assert!(
        likely > 1_500 && misled <= MISLED,
        "{misled} of {likely}: {:?}",
        left.misled
    );
}

/// What `just broken-programs` runs: compiled only for it, so nothing in the environment changes what the gate asks.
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
            [1, 200_u64]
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
        let left = ask(&verdicts);
        // then
        println!(
            "{} breaks that javac refuses, {} without an error of the parser's; {} likely places, {} of them not the whole's",
            left.refused,
            left.unreported,
            left.likely,
            left.misled.len()
        );
        assert_eq!(left.wrong, Vec::<String>::new());
    }
}
