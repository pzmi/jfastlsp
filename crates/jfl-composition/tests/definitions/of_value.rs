//! A member behind a value whose type is proved, where the member is not (PREC-13): those of the type that may be meant are
//! likely, in place of every member of the view by the name.

use jfl_application::QueryCache;
use jfl_domain::Envelope;

use super::given::World;
use super::layout::last;

const PATH: &str = "m/src/main/java/p/U.java";

/// The definition at the last `at` of a file with `types` beside a class of another type that has members of the same names
/// and a user of a value `v`, which writes `code`; with no JAR known, or with those of [`super::cached`].
fn asked(types: &str, code: &str, at: &str, jars: bool) -> Envelope {
    let text = format!(
        "package p;\nimport lib.*;\nimport lib.Has;\nimport lib.Plain;\n{types}\nclass Other {{\n  int size;\n  void check() {{}}\n  void check(int a) {{}}\n  void check(int a, int b) {{}}\n}}\nclass U<T> {{\n  void use(V v, T t, U u) {{ {code}; }}\n}}\n"
    );
    let mut world = World::new(vec![(PATH.to_owned(), text.as_bytes().to_vec())]);
    let cache = if jars {
        super::cached::cache(&world)
    } else {
        QueryCache::new(jfl_composition::languages::resolvers())
    };
    let answer = world.def(PATH, last(&world, PATH, at), &cache);
    assert!(answer.exact().is_empty() && !answer.complete(), "{text}");
    answer
}

/// The lines of the members that are likely, from the first line of `types`.
fn likely(answer: &Envelope) -> Vec<u32> {
    let likely = answer.likely_definition().iter();
    likely
        .map(|hit| hit.location.range.start().line().saturating_sub(4))
        .collect()
}

const OF_THE_TYPE: &str = "overload not proved (of the type before it)";
const OR_ABOVE: &str = "a supertype outside the index may declare it (or a generator may add it)";

/// Types, what a user of `v` writes, the lines that are likely and why.
const CASES: &[(&str, &str, &[u32], &str)] = &[
    // two that take as many arguments
    (
        "class V {\n  void check(U a) {}\n  void check(V a) {}\n  void check(V a, V b) {}\n}",
        "v.check(t",
        &[1, 2],
        OF_THE_TYPE,
    ),
    // one, where a type above that no file declares may have another
    (
        "class V extends lib.Kept {\n  void check(U a) {}\n  void check(V a, V b) {}\n}",
        "v.check(u",
        &[1],
        OR_ABOVE,
    ),
    // inherited, and a field
    (
        "class W {\n  void check(U a) {}\n}\nclass V extends W implements lib.Kept {\n}",
        "v.check(u",
        &[1],
        OR_ABOVE,
    ),
    (
        "class W {\n  int size;\n}\nclass V extends W implements lib.Kept {\n}",
        "t(v.size",
        &[1],
        OR_ABOVE,
    ),
    // none that takes them: it is of the type above
    (
        "class V extends lib.Kept {\n  void check(U a) {}\n}",
        "v.check(u, u",
        &[],
        "",
    ),
    (
        "class V extends lib.Kept {\n  void check(U a) {}\n}",
        "v.check(1",
        &[],
        "",
    ),
    // nothing else can be meant while the call is being written
    (
        "class V {\n  void check(U a) {}\n  void check(V a) {}\n}",
        "v.check(1",
        &[1, 2],
        OF_THE_TYPE,
    ),
    // a value whose type is not known
    ("class V {\n  void check(U a) {}\n}", "t.check(u", &[], ""),
];

#[test]
fn should_offer_what_the_value_s_type_has_when_its_member_is_not_proved() {
    for (types, code, lines, why) in CASES {
        // given
        let at = if code.contains("size") {
            "v.size"
        } else {
            code.split_once('(').unwrap().0
        };
        let code = format!("{code})");
        // when
        let answer = asked(types, &code, at, false);
        // then
        assert_eq!(likely(&answer), *lines, "{types}: {code}");
        let mut offered = answer.likely_definition().iter();
        assert!(offered.all(|hit| hit.why.to_string() == *why), "{answer:?}");
    }
}

#[test]
fn should_list_the_value_s_type_s_alone_when_they_are_too_many_for_a_likely_one() {
    // given
    let each =
        ["U", "V", "Other", "int", "long", "char"].map(|t| format!("  void check({t} a) {{}}\n"));
    let types = format!("class V {{\n{}}}", each.concat());
    // when
    let answer = asked(&types, "v.check(t)", "v.check", false);
    // then
    assert_eq!((answer.possible().len(), likely(&answer).len()), (6, 0));
}

#[test]
fn should_withhold_them_when_a_cached_jar_has_the_name_in_a_type_above() {
    // given: the type above has a method and a field of the names, or neither
    let types = |above: &str| {
        format!(
            "class W {{\n  int size;\n  void check(U a) {{}}\n}}\nclass V extends W implements {above} {{\n}}"
        )
    };
    // when
    let offered = ["Has", "Plain"].map(|above| {
        ["v.check", "v.size"].map(|at| {
            let code = format!("{at}{}", if at == "v.check" { "(u)" } else { ".x()" });
            likely(&asked(&types(above), &code, at, true)).len()
        })
    });
    // then
    assert_eq!(offered, [[0, 0], [1, 1]]);
}
