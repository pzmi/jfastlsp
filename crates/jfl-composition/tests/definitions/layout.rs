//! What is proved of a test's name by the standard source layout (PREC-04, ADR 0046): `X/src/test/java` is taken
//! to be compiled against `X/src/main/java`. Each case is a view of its own, since no compilation shows which
//! files a build leaves out; `proof_programs.rs` lays random programs out so and holds them to javac.

use jfl_application::{QueryCache, QueryConfig};
use jfl_domain::{Envelope, Evidence, IncompleteReason};

use super::given::World;

const T: &str = "package p;\npublic class T { public static int f() { return 1; } }\n";
const TEST: &str = "package p;\nclass U { T t; }\n";

/// See [`CASES`].
type Case = (
    &'static str,
    &'static [(&'static str, &'static str)],
    Option<Evidence>,
);

/// What each case shows, its files, and what the proof of `T` at `T t` in the last of them rests on; `None`:
/// it is not proved.
const CASES: &[Case] = &[
    (
        "the main sources of the test's module",
        &[
            ("m/src/main/java/p/T.java", T),
            ("m/src/test/java/p/U.java", TEST),
        ],
        Some(Evidence::StandardLayout),
    ),
    (
        "a module at the root",
        &[
            ("src/main/java/p/T.java", T),
            ("src/test/java/p/U.java", TEST),
        ],
        Some(Evidence::StandardLayout),
    ),
    (
        "a second type of a main file",
        &[
            (
                "m/src/main/java/p/S.java",
                "package p;\nclass S {}\nclass T {}\n",
            ),
            ("m/src/test/java/p/U.java", TEST),
        ],
        Some(Evidence::StandardLayout),
    ),
    (
        "a type of another package by the name",
        &[
            ("m/src/main/java/p/T.java", T),
            (
                "m/src/main/java/q/T.java",
                "package q;\npublic class T {}\n",
            ),
            ("m/src/test/java/p/U.java", TEST),
        ],
        Some(Evidence::StandardLayout),
    ),
    (
        "beside the test, which needs no layout",
        &[
            ("m/src/test/java/p/T.java", T),
            ("m/src/test/java/p/U.java", TEST),
        ],
        Some(Evidence::Language),
    ),
    (
        "imported by its name, which needs none",
        &[
            ("m/src/main/java/p/T.java", T),
            (
                "m/src/test/java/p/U.java",
                "package p;\nimport p.T;\nclass U { T t; }\n",
            ),
        ],
        Some(Evidence::Language),
    ),
    (
        "another module's main sources",
        &[
            ("k/src/main/java/p/T.java", T),
            ("m/src/test/java/p/U.java", TEST),
        ],
        None,
    ),
    (
        "a module inside the test's",
        &[
            ("m/k/src/main/java/p/T.java", T),
            ("m/src/test/java/p/U.java", TEST),
        ],
        None,
    ),
    (
        "main sources, which do not see the tests",
        &[
            ("m/src/test/java/p/T.java", T),
            ("m/src/main/java/p/U.java", TEST),
        ],
        None,
    ),
    (
        "main sources of a later release alone",
        &[
            ("m/src/main/java21/p/T.java", T),
            ("m/src/test/java/p/U.java", TEST),
        ],
        None,
    ),
    (
        "a copy for a later release in `java21`",
        &[
            ("m/src/main/java/p/T.java", T),
            ("m/src/main/java21/p/T.java", T),
            ("m/src/test/java/p/U.java", TEST),
        ],
        None,
    ),
    (
        "a copy for a later release in `main22`",
        &[
            ("m/src/main/java/p/T.java", T),
            ("m/src/main22/java/p/T.java", T),
            ("m/src/test/java/p/U.java", TEST),
        ],
        None,
    ),
    (
        "a copy in the test fixtures",
        &[
            ("m/src/main/java/p/T.java", T),
            ("m/src/testFixtures/java/p/T.java", T),
            ("m/src/test/java/p/U.java", TEST),
        ],
        None,
    ),
    (
        "a copy in a sample project",
        &[
            ("m/src/main/java/p/T.java", T),
            ("samples/s/src/main/java/p/T.java", T),
            ("m/src/test/java/p/U.java", TEST),
        ],
        None,
    ),
    (
        "test fixtures, whose use of the main sources is no convention of the two names",
        &[
            ("m/src/main/java/p/T.java", T),
            ("m/src/testFixtures/java/p/U.java", TEST),
        ],
        None,
    ),
    (
        "a main file that is not in its package's directory",
        &[
            ("m/src/main/java/other/T.java", T),
            ("m/src/test/java/p/U.java", TEST),
        ],
        None,
    ),
    (
        "a test that is not in its package's directory",
        &[
            ("m/src/main/java/p/T.java", T),
            ("m/src/test/java/other/U.java", TEST),
        ],
        None,
    ),
    (
        "no package",
        &[
            ("m/src/main/java/T.java", "public class T {}\n"),
            ("m/src/test/java/U.java", "class U { T t; }\n"),
        ],
        None,
    ),
    (
        "a Kotlin test that declares the name",
        &[
            ("m/src/main/java/p/T.java", T),
            ("m/src/test/kotlin/p/K.kt", "package p\nclass T\n"),
            ("m/src/test/java/p/U.java", TEST),
        ],
        None,
    ),
    (
        "a Kotlin file of another module that declares the name",
        &[
            ("m/src/main/java/p/T.java", T),
            ("k/src/main/kotlin/p/K.kt", "package p\nclass T\n"),
            ("m/src/test/java/p/U.java", TEST),
        ],
        None,
    ),
    (
        "a Kotlin file of another module that only uses it",
        &[
            ("m/src/main/java/p/T.java", T),
            ("k/src/main/kotlin/p/K.kt", "package p\nfun k() = T.f()\n"),
            ("m/src/test/java/p/U.java", TEST),
        ],
        Some(Evidence::StandardLayout),
    ),
    (
        "a single-type import of another type of the name",
        &[
            ("m/src/main/java/p/T.java", T),
            (
                "m/src/test/java/p/U.java",
                "package p;\nimport lib.T;\nclass U { T t; }\n",
            ),
        ],
        None,
    ),
    (
        "a test below a class outside the view, which may have a member type of the name",
        &[
            ("m/src/main/java/p/T.java", T),
            (
                "m/src/test/java/p/U.java",
                "package p;\nclass U extends lib.Base { T t; }\n",
            ),
        ],
        None,
    ),
    (
        "a test below a main class, by which no hierarchy is closed",
        &[
            ("m/src/main/java/p/T.java", T),
            ("m/src/main/java/p/Base.java", "package p;\nclass Base {}\n"),
            (
                "m/src/test/java/p/U.java",
                "package p;\nclass U extends Base { T t; }\n",
            ),
        ],
        None,
    ),
    (
        "a type parameter of the name",
        &[
            ("m/src/main/java/p/T.java", T),
            (
                "m/src/test/java/p/U.java",
                "package p;\nclass U<T> { T t; }\n",
            ),
        ],
        None,
    ),
];

fn world(files: &[(&str, &str)]) -> World {
    let files = files
        .iter()
        .map(|(path, text)| ((*path).to_owned(), text.as_bytes().to_vec()));
    World::new(files.collect())
}

/// Where `text` ends in the file `path`: its last character.
pub(super) fn last(world: &World, path: &str, text: &str) -> u32 {
    let at = world.text(path).rfind(text).unwrap();
    u32::try_from(at.saturating_add(text.len()).saturating_sub(1)).unwrap()
}

/// What the proof that `envelope` has rests on, if it has one.
pub(super) fn evidence(envelope: &Envelope) -> Option<Evidence> {
    envelope.exact().first().map(|hit| envelope.evidence(hit))
}

fn cache() -> QueryCache {
    QueryCache::new(jfl_composition::languages::resolvers())
}

#[test]
fn should_rest_a_proof_on_the_layout_only_when_a_test_and_its_main_sources_are_laid_out_so() {
    for (what, files, want) in CASES {
        // given
        let mut world = world(files);
        let (test, _) = files.last().unwrap();
        let at = last(&world, test, " T t").saturating_sub(2);
        // when
        let answer = world.def(test, at, &cache());
        // then: and a definition proved so is complete
        assert_eq!(evidence(&answer), *want, "{what}: {answer:?}");
        assert_eq!(answer.complete(), want.is_some(), "{what}");
    }
}

/// `T` in Latin-1, which the indexer refuses: the file has no summary.
pub(super) const UNREADABLE: &[u8] = b"package p;\n/* caf\xe9 */ public class T {}\n";

#[test]
fn should_rest_no_proof_on_the_layout_when_a_java_file_of_the_module_cannot_be_read() {
    // given: a test's use, main's `T`, and a file that cannot be read, which may be the test's own `T`
    let cases = [
        ("m/src/test/java/p/T.java", None),
        ("m/src/test/java/p/X.java", None),
        ("m/src/test/java21/p/T.java", None),
        // Below another directory it refuses nothing, as ADR 0046 says.
        ("m/T.java", Some(Evidence::StandardLayout)),
        ("k/src/test/java/p/T.java", Some(Evidence::StandardLayout)),
    ];
    for (unread, want) in cases {
        let (main, test) = ("m/src/main/java/p/T.java", "m/src/test/java/p/U.java");
        let mut world = World::new(vec![
            (main.to_owned(), T.into()),
            (test.to_owned(), TEST.into()),
            (unread.to_owned(), UNREADABLE.to_vec()),
        ]);
        let (at, declared) = (last(&world, test, " T"), last(&world, main, "class T"));
        // when
        let definition = world.def(test, at, &cache());
        let uses = world.refs(main, declared, &cache());
        // then
        assert_eq!(evidence(&definition), want, "{unread}");
        assert_eq!(evidence(&uses), want, "{unread}: {uses:?}");
        assert!(!definition.complete() && !uses.complete(), "{unread}");
    }
}

#[test]
fn should_rest_no_proof_on_the_layout_when_a_java_file_of_the_module_is_still_to_be_read() {
    // given: a view of more files than its open reads, the test's own `T` in the last of them
    let main = "m/src/main/java/p/T.java";
    let mut files: Vec<(String, Vec<u8>)> = (0..300)
        .map(|i| {
            (
                format!("a/F{i}.java"),
                format!("package a;\nclass F{i} {{}}\n").into(),
            )
        })
        .collect();
    files.push((main.to_owned(), T.into()));
    files.push(("m/src/test/java/p/U.java".to_owned(), TEST.into()));
    files.push((
        "m/src/test/java/p/Z.java".to_owned(),
        "package p;\nclass T {}\n".into(),
    ));
    let mut world = World::new(files);
    let declared = last(&world, main, "class T");
    // when: the uses of main's `T` are asked at each step
    let mut unproved = 0_usize;
    loop {
        let uses = world.refs(main, declared, &cache());
        // then: none is ever proved, the test's `T` read or not
        assert_eq!(uses.exact(), []);
        unproved =
            unproved.saturating_add(usize::from(!uses.possible().is_empty() && !uses.complete()));
        if !world.settle_one() {
            break;
        }
    }
    // and it was asked with the use read and the other `T` not
    assert!(unproved > 0);
}

#[test]
fn should_prove_the_type_beside_when_another_of_its_name_cannot_be_read() {
    // given: a use with its `T` in the same directory, whose files are compiled together whatever the other holds
    for (dir, unread) in [
        ("m/src/test/java/p", "m/src/main/java/p/T.java"),
        ("m/src/main/java/p", "m/src/main/java21/p/T.java"),
        ("m/src/main/java/p", "m/src/test/java/p/T.java"),
    ] {
        let test = format!("{dir}/U.java");
        let mut world = World::new(vec![
            (format!("{dir}/T.java"), T.into()),
            (test.clone(), TEST.into()),
            (unread.to_owned(), UNREADABLE.to_vec()),
        ]);
        let at = last(&world, &test, " T");
        // when
        let answer = world.def(&test, at, &cache());
        // then
        let [found] = answer.exact() else {
            panic!("{unread}: {answer:?}")
        };
        assert!(found.uri.path().ends_with(&format!("{dir}/T.java")));
        assert_eq!(answer.evidence(found), Evidence::Language);
    }
}

const MODULE: [(&str, &str); 2] = [
    ("m/src/main/java/p/T.java", T),
    (
        "m/src/test/java/p/U.java",
        "package p;\nclass U { Object u() { new T(); return T.f(); } }\nclass V extends T { T t; }\n",
    ),
];

#[test]
fn should_say_the_layout_of_all_that_it_proves_when_a_type_is_behind_a_member_or_created() {
    // given
    let mut world = world(&MODULE);
    let (main, test) = (MODULE[0].0, MODULE[1].0);
    let created = last(&world, test, "new T");
    let before_dot = last(&world, test, "return T");
    let called = last(&world, test, "T.f");
    let f = last(&world, main, "f");
    // when
    let created = world.hover_config(test, created, &QueryConfig::default());
    let before_dot = world.def(test, before_dot, &cache());
    let called = world.def(test, called, &cache());
    let uses = world.refs(main, f, &cache());
    // then
    assert_eq!(created.status_line(), "exact by standard source layout");
    assert_eq!(evidence(&before_dot), Some(Evidence::StandardLayout));
    assert_eq!(evidence(&called), Some(Evidence::StandardLayout));
    let [used] = uses.exact() else {
        panic!("{uses:?}")
    };
    assert!(used.uri.path().ends_with(test));
    assert_eq!(uses.evidence(used), Evidence::StandardLayout);
}

#[test]
fn should_say_the_layout_of_a_member_when_the_type_of_the_value_before_it_rests_on_it() {
    // given
    let test = "m/src/test/java/p/U.java";
    let used = "package p;\nclass U { Object u(T t) { return t.f(); } }\n";
    let mut world = world(&[(MODULE[0].0, T), (test, used)]);
    let called = last(&world, test, "t.f");
    // when
    let called = world.def(test, called, &cache());
    // then
    assert_eq!(evidence(&called), Some(Evidence::StandardLayout));
}

#[test]
fn should_leave_a_list_incomplete_when_the_layout_alone_names_its_target() {
    // given
    let mut world = world(&MODULE);
    let (main, test) = (MODULE[0].0, MODULE[1].0);
    let (declared, used) = (
        last(&world, main, "class T"),
        last(&world, test, "extends T"),
    );
    // when
    let asked = world.refs(main, declared, &cache());
    let at_a_use = world.refs(test, used, &cache());
    let below = world.impls(main, declared, &cache());
    let below_at_a_use = world.impls(test, used, &cache());
    // then: the lists are the same, and the one that knows its target by the layout says that it does not
    // know it from the syntax
    assert_eq!(at_a_use.exact(), asked.exact());
    assert_eq!(at_a_use.possible(), asked.possible());
    let unresolved = [IncompleteReason::TargetByLayout];
    assert!(asked.complete() && below.complete());
    assert_eq!(at_a_use.incomplete_because(), unresolved);
    assert_eq!(below_at_a_use.incomplete_because(), unresolved);
    // and no chain of subtypes rests on it
    assert_eq!((below.exact().len(), below.possible().len()), (0, 1));
}
