//! A call that fits no method of the view, where a type outside it stands above them, is offered none (PREC-18): it is
//! of the method that the outside type has.

use jfl_application::QueryCache;
use jfl_domain::IncompleteReason;

use super::given::World;
use super::layout::last;

const PATH: &str = "m/src/main/java/p/U.java";

fn cache() -> QueryCache {
    QueryCache::new(jfl_composition::languages::resolvers())
}

fn world(text: &str) -> World {
    World::new(vec![(PATH.to_owned(), text.as_bytes().to_vec())])
}

/// The methods `check` of a class below `lib.Kept`, which is in no file, a call in a class below that one, and how many
/// of the methods are offered.
const CASES: &[(&str, &str, usize)] = &[
    // the number of arguments
    ("void check(U a) {}", "check(a, b)", 0),
    ("void check(U a) {}", "check()", 0),
    ("void check(U a, Object... b) {}", "check()", 0),
    ("void check(U a, Object... b) {}", "check(a)", 1),
    ("void check(U a, Object... b) {}", "check(a, b, c)", 1),
    // a literal
    ("void check(U a, U b) {}", "check(\"a\", b)", 0),
    ("void check(U a, U b) {}", "check(a, /* b */ 1)", 0),
    ("void check(U a, U b) {}", "check(a, null)", 1),
    ("void check(String a) {}", "check(1)", 0),
    ("void check(short a) {}", "check(1)", 0),
    ("void check(long a) {}", "check(1)", 1),
    ("void check(Object a) {}", "check(1)", 1),
    ("void check(final @A({1, 2}) U[] a) {}", "check(true)", 0),
    ("void check(U... a) {}", "check(a, 'b')", 0),
    // one of several is enough, and then all are offered
    (
        "void check(U a) {}\n  void check(U a, U b) {}",
        "check(a)",
        2,
    ),
    ("void check(U a) {}\n  void check(U[] a) {}", "check(1)", 0),
    // what is not known fits
    ("<V> void check(V a) {}", "check(1)", 1),
    ("void check(T a) {}", "check(1)", 1),
    ("void check(U a) {}", "check(1 + b)", 1),
    ("void check(U a) {}", "check((\"a\"))", 1),
    ("void check(U a) {}", "check(\"a\".trim())", 1),
    ("void check(U a) {}", "check(\\u0031)", 1),
    ("void check(U a, U b) {}", "check(new M<A, B>(), b)", 1),
];

#[test]
fn should_offer_no_method_when_the_call_fits_none_and_an_unread_type_is_above() {
    for (methods, call, want) in CASES {
        // given
        let text = format!(
            "package p;\nimport lib.Kept;\nclass U<T> extends Kept {{\n  {methods}\n}}\nclass V extends U<String> {{\n  void use(U a, U b, U c) {{ {call}; }}\n}}\n"
        );
        let mut world = world(&text);
        // when
        let answer = world.def(PATH, last(&world, PATH, "{ check"), &cache());
        // then
        assert_eq!(answer.likely_definition().len(), *want, "{methods}: {call}");
        assert_eq!(answer.possible().len(), *want, "{methods}: {call}");
        assert!(answer.exact().is_empty() && !answer.complete(), "{call}");
        assert!(
            answer
                .incomplete_because()
                .contains(&IncompleteReason::TargetUnresolved),
            "{call}"
        );
    }
}

#[test]
fn should_offer_the_method_when_it_seems_not_to_fit_and_every_type_above_is_read() {
    // given: nothing else can be meant, so what does not compile is offered what it names
    let text = "package p;\nclass U {\n  void check(U a) {}\n  void check(U[] a) {}\n}\nclass V extends U {\n  void use() { check(1); }\n}\n";
    let mut world = world(text);
    // when
    let answer = world.def(PATH, last(&world, PATH, "{ check"), &cache());
    // then
    assert_eq!(answer.likely_definition().len(), 2);
}

/// The methods `check` offered for `check(1)`, of a file in place of `U.java` beside `B.java`.
fn offered_beside(b: &str, text: &str) -> usize {
    let mut world = World::new(vec![
        (PATH.to_owned(), text.as_bytes().to_vec()),
        ("m/src/main/java/p/B.java".to_owned(), b.as_bytes().to_vec()),
    ]);
    let answer = world.def(PATH, last(&world, PATH, "{ check"), &cache());
    assert!(answer.exact().is_empty() && !answer.complete(), "{text}");
    answer.likely_definition().len()
}

#[test]
fn should_offer_what_an_import_on_demand_names_when_its_type_is_read() {
    // given: a call that is still being written
    let methods = "  static void check(B a) {}\n  static void check(B[] a) {}\n}\n";
    let read = format!("package p;\nclass B {{\n{methods}");
    let heir = format!("package p;\nclass B extends lib.Kept {{\n{methods}");
    let call = "class U {\n  void use() { check(1); }\n}\n";
    let one = format!("package q;\nimport static p.B.*;\n{call}");
    let two = format!("package q;\nimport static p.B.*;\nimport static lib.Kept.*;\n{call}");
    // when
    let offered = [(&read, &one), (&heir, &one), (&read, &two)];
    let offered = offered.map(|(b, text)| offered_beside(b, text));
    // then: a type above the imported one, or a second one imported, may have a method that takes it
    assert_eq!(offered, [2, 0, 0]);
}

#[test]
fn should_withhold_what_does_not_fit_when_an_anonymous_class_is_around() {
    // given: no summary holds the methods of an anonymous class, though every type above it is read
    let read = "package p;\ninterface B {\n  void run();\n}\n";
    let around = |own: &str| {
        format!(
            "package p;\nclass U {{\n  void check(U a) {{}}\n  void use() {{\n    B b = new B() {{\n      {own}\n      public void run() {{ check(1); }}\n    }};\n  }}\n}}\n"
        )
    };
    // when
    let offered = ["void check(int a) {}", ""].map(|own| offered_beside(read, &around(own)));
    // then: with a method of its own the call is that one's, and the two are not told apart
    assert_eq!(offered, [0, 0]);
}

#[test]
fn should_withhold_a_method_that_does_not_fit_when_it_is_of_a_class_around() {
    // given: a nested class below a type that is not read, whose method hides the outer class's
    let text = "package p;\nclass U {\n  void check(U a) {}\n  class V extends lib.Kept {\n    void use(U a) { check(a); check(1); }\n  }\n}\n";
    let mut world = world(text);
    // when
    let [fits, none] = ["{ check", "; check"].map(|at| {
        let answer = world.def(PATH, last(&world, PATH, at), &cache());
        answer.likely_definition().len()
    });
    // then
    assert_eq!([fits, none], [1, 0]);
}

#[test]
fn should_keep_a_use_among_the_references_when_its_definition_is_withheld() {
    // given: what lists uses does not ask whether they fit, for a use left out is one lost
    let text = "package p;\nclass U extends lib.Kept {\n  void check(U a) {}\n  void use() { check(1); }\n}\n";
    let mut world = world(text);
    // when
    let definition = world.def(PATH, last(&world, PATH, "{ check"), &cache());
    let references = world.refs(PATH, last(&world, PATH, "void check"), &cache());
    // then
    assert!(definition.possible().is_empty());
    let uses = references.possible().iter();
    let lines: Vec<u32> = uses.map(|hit| hit.location.range.start().line()).collect();
    assert_eq!(lines, [3]);
}
