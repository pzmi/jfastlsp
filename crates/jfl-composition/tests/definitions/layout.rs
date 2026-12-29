//! What is known of a test's name by the standard source layout (PREC-04, PREC-21): `X/src/test/java` is taken
//! to be compiled against `X/src/main/java`. No build is asked, so nothing is proved by it: it makes an answer likely
//! (ADR 0049). Each case is a view of its own, since no compilation shows which files a build leaves out;
//! `proof_programs.rs` lays random programs out so and holds them to javac.

use jfl_adapter_lsp::translate::{self, Echo};
use jfl_application::{QueryCache, QueryConfig};
use jfl_domain::{Envelope, IncompleteReason, Location, Premise, Reason};
use jfl_protocol::WireEnvelope;

use super::given::World;

const T: &str = "package p;\npublic class T { public static int f() { return 1; } }\n";
const TEST: &str = "package p;\nclass U { T t; }\n";

/// How the declaration that a name binds to is known.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Known {
    /// Not, or by the scope rules alone.
    No,
    /// Likely, for want of the build's word alone.
    Likely,
    /// `exact`.
    Proved,
}

/// See [`CASES`].
type Case = (&'static str, &'static [(&'static str, &'static str)], Known);

/// What each case shows, its files, and how `T` is known at `T t` in the last of them.
const CASES: &[Case] = &[
    (
        "the main sources of the test's module",
        &[
            ("m/src/main/java/p/T.java", T),
            ("m/src/test/java/p/U.java", TEST),
        ],
        Known::Likely,
    ),
    (
        "a module at the root",
        &[
            ("src/main/java/p/T.java", T),
            ("src/test/java/p/U.java", TEST),
        ],
        Known::Likely,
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
        Known::Likely,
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
        Known::Likely,
    ),
    (
        "beside the test, which needs no layout",
        &[
            ("m/src/test/java/p/T.java", T),
            ("m/src/test/java/p/U.java", TEST),
        ],
        Known::Proved,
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
        Known::Proved,
    ),
    (
        "another module's main sources",
        &[
            ("k/src/main/java/p/T.java", T),
            ("m/src/test/java/p/U.java", TEST),
        ],
        Known::No,
    ),
    (
        "a module inside the test's",
        &[
            ("m/k/src/main/java/p/T.java", T),
            ("m/src/test/java/p/U.java", TEST),
        ],
        Known::No,
    ),
    (
        "main sources, which do not see the tests",
        &[
            ("m/src/test/java/p/T.java", T),
            ("m/src/main/java/p/U.java", TEST),
        ],
        Known::No,
    ),
    (
        "main sources of a later release alone",
        &[
            ("m/src/main/java21/p/T.java", T),
            ("m/src/test/java/p/U.java", TEST),
        ],
        Known::No,
    ),
    (
        "a copy for a later release in `java21`",
        &[
            ("m/src/main/java/p/T.java", T),
            ("m/src/main/java21/p/T.java", T),
            ("m/src/test/java/p/U.java", TEST),
        ],
        Known::No,
    ),
    (
        "a copy for a later release in `main22`",
        &[
            ("m/src/main/java/p/T.java", T),
            ("m/src/main22/java/p/T.java", T),
            ("m/src/test/java/p/U.java", TEST),
        ],
        Known::No,
    ),
    (
        "a copy in the test fixtures",
        &[
            ("m/src/main/java/p/T.java", T),
            ("m/src/testFixtures/java/p/T.java", T),
            ("m/src/test/java/p/U.java", TEST),
        ],
        Known::No,
    ),
    (
        "a copy in a sample project",
        &[
            ("m/src/main/java/p/T.java", T),
            ("samples/s/src/main/java/p/T.java", T),
            ("m/src/test/java/p/U.java", TEST),
        ],
        Known::No,
    ),
    (
        "test fixtures, whose use of the main sources is no convention of the two names",
        &[
            ("m/src/main/java/p/T.java", T),
            ("m/src/testFixtures/java/p/U.java", TEST),
        ],
        Known::No,
    ),
    (
        "a main file that is not in its package's directory",
        &[
            ("m/src/main/java/other/T.java", T),
            ("m/src/test/java/p/U.java", TEST),
        ],
        Known::No,
    ),
    (
        "a test that is not in its package's directory",
        &[
            ("m/src/main/java/p/T.java", T),
            ("m/src/test/java/other/U.java", TEST),
        ],
        Known::No,
    ),
    (
        "no package",
        &[
            ("m/src/main/java/T.java", "public class T {}\n"),
            ("m/src/test/java/U.java", "class U { T t; }\n"),
        ],
        Known::No,
    ),
    (
        "a Kotlin test that declares the name",
        &[
            ("m/src/main/java/p/T.java", T),
            ("m/src/test/kotlin/p/K.kt", "package p\nclass T\n"),
            ("m/src/test/java/p/U.java", TEST),
        ],
        Known::No,
    ),
    (
        "a Kotlin file of another module that declares the name",
        &[
            ("m/src/main/java/p/T.java", T),
            ("k/src/main/kotlin/p/K.kt", "package p\nclass T\n"),
            ("m/src/test/java/p/U.java", TEST),
        ],
        Known::No,
    ),
    (
        "a Kotlin file of another module that only uses it",
        &[
            ("m/src/main/java/p/T.java", T),
            ("k/src/main/kotlin/p/K.kt", "package p\nfun k() = T.f()\n"),
            ("m/src/test/java/p/U.java", TEST),
        ],
        Known::Likely,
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
        Known::No,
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
        Known::No,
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
        Known::No,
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
        Known::No,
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

/// How `envelope`'s one hit is known.
pub(super) fn known(envelope: &Envelope) -> Known {
    let waits = |reason| reason == Reason::BuildUnconfirmed;
    match (envelope.exact(), envelope.possible()) {
        ([_], []) => Known::Proved,
        ([], [hit]) if waits(hit.why.reason()) => Known::Likely,
        (exact, possible) => {
            assert!(exact.is_empty(), "{envelope:?}");
            let none_waits = possible.iter().all(|hit| !waits(hit.why.reason()));
            assert!(none_waits, "{envelope:?}");
            Known::No
        }
    }
}

fn cache() -> QueryCache {
    QueryCache::new(jfl_composition::languages::resolvers())
}

#[test]
fn should_know_a_type_as_likely_only_when_a_test_and_its_main_sources_are_laid_out_so() {
    for (what, files, want) in CASES {
        // given
        let mut world = world(files);
        let (test, _) = files.last().unwrap();
        let at = last(&world, test, " T t").saturating_sub(2);
        // when
        let answer = world.def(test, at, &cache());
        // then: only a proof is complete, and a likely one is offered as the definition all the same
        assert_eq!(known(&answer), *want, "{what}: {answer:?}");
        assert_eq!(answer.complete(), *want == Known::Proved, "{what}");
        if *want == Known::Likely {
            // A file of another language that can see the test is a reason of its own, as beside any likely one.
            let layout = IncompleteReason::TargetUnconfirmed(Premise::StandardLayout);
            assert!(answer.incomplete_because().contains(&layout), "{what}");
            assert_eq!(answer.likely_definition(), answer.possible(), "{what}");
            assert_eq!(answer.target(), None, "{what}");
        }
    }
}

/// `T` in Latin-1, which the indexer refuses: the file has no summary.
pub(super) const UNREADABLE: &[u8] = b"package p;\n/* caf\xe9 */ public class T {}\n";

#[test]
fn should_take_nothing_from_the_layout_when_a_java_file_of_the_module_cannot_be_read() {
    // given: a test's use, main's `T`, and a file that cannot be read, which may be the test's own `T`
    let cases = [
        ("m/src/test/java/p/T.java", Known::No),
        ("m/src/test/java/p/X.java", Known::No),
        ("m/src/test/java21/p/T.java", Known::No),
        // Below another directory it refuses nothing: the build would have to add it to the module.
        ("m/T.java", Known::Likely),
        ("k/src/test/java/p/T.java", Known::Likely),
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
        assert_eq!(known(&definition), want, "{unread}");
        assert_eq!(known(&uses), want, "{unread}: {uses:?}");
        assert!(!definition.complete() && !uses.complete(), "{unread}");
    }
}

#[test]
fn should_take_nothing_from_the_layout_when_a_java_file_of_the_module_is_still_to_be_read() {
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
        // then: none is ever known by the layout, the test's `T` read or not
        assert_eq!(uses.exact(), []);
        assert_eq!(known(&uses), Known::No);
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
        assert_eq!(known(&answer), Known::Proved);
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
fn should_say_the_layout_of_all_that_waits_for_it_when_a_type_is_behind_a_member_or_created() {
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
    assert_eq!(
        created.status_line(),
        "likely, not proved: the build has not confirmed it (standard source layout)"
    );
    // and hover shows what is likely meant, as it does what is proved
    let [described] = created.declarations.as_slice() else {
        panic!("{created:?}")
    };
    assert!(described.signature.contains("class T"), "{described:?}");
    assert_eq!(known(&before_dot), Known::Likely);
    assert_eq!(known(&called), Known::Likely);
    assert_eq!(known(&uses), Known::Likely);
    assert!(uses.possible()[0].location.uri.path().ends_with(test));
}

#[test]
fn should_list_a_use_as_possible_when_the_layout_alone_binds_it() {
    // given: main's own use of `T`, which the language binds, and a test's
    let (main, own, test) = (
        "m/src/main/java/p/T.java",
        "m/src/main/java/p/Own.java",
        "m/src/test/java/p/U.java",
    );
    let mut world = world(&[
        (main, T),
        (own, "package p;\nclass Own { T t; }\n"),
        (test, TEST),
    ]);
    let declared = last(&world, main, "class T");
    // when
    let uses = world.refs(main, declared, &cache());
    // then: the declaration asked about is certain, so the list is whole, and only the test's use waits for the build
    let [proved] = uses.exact() else {
        panic!("{uses:?}")
    };
    let [waits] = uses.possible() else {
        panic!("{uses:?}")
    };
    assert!(proved.uri.path().ends_with(own));
    assert!(waits.location.uri.path().ends_with(test));
    assert_eq!(waits.why, Premise::StandardLayout.why());
    assert!(uses.complete());
}

#[test]
fn should_not_wait_for_the_build_when_the_layout_binds_a_use_to_another_type_of_the_name() {
    // given: a test's use of its module's `T`, and a `T` of another package whose uses are asked
    let (main, test) = ("m/src/main/java/q/T.java", "m/src/test/java/p/U.java");
    let mut world = world(&[
        (main, "package q;\npublic class T {}\n"),
        ("m/src/main/java/p/T.java", T),
        (test, TEST),
    ]);
    let declared = last(&world, main, "class T");
    // when
    let uses = world.refs(main, declared, &cache());
    // then: still a candidate, likely another's, and not one that the build only has to confirm
    let [other] = uses.possible() else {
        panic!("{uses:?}")
    };
    assert_eq!(uses.exact(), []);
    assert_eq!(other.why.reason(), Reason::NameAndArity);
    let why = other.why.to_string();
    assert!(why.contains(Premise::StandardLayout.text()), "{why}");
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
    assert_eq!(known(&called), Known::Likely);
}

#[test]
fn should_prove_nothing_of_a_list_when_the_layout_alone_names_its_target() {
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
    let to_likely = |envelope: &Envelope| -> Vec<Location> {
        let hits = envelope.possible().iter();
        hits.map(|hit| hit.location.clone()).collect()
    };
    let sorted = |envelope: &Envelope| {
        let mut places = [envelope.exact().to_vec(), to_likely(envelope)].concat();
        places.sort_unstable();
        places
    };
    // then: asked at a use, the places are the same, none is proved, and the reason is that the target is only likely
    let layout = [IncompleteReason::TargetUnconfirmed(Premise::StandardLayout)];
    assert!(asked.complete() && below.complete());
    for (list, of) in [(&at_a_use, &asked), (&below_at_a_use, &below)] {
        assert_eq!(sorted(list), sorted(of));
        assert_eq!((list.exact(), list.target()), (&[][..], None));
        assert_eq!(list.incomplete_because(), layout);
    }
    // and no chain of subtypes rests on it
    assert_eq!((below.exact().len(), below.possible().len()), (0, 1));
}

#[test]
fn should_name_the_layout_when_a_chain_of_subtypes_lacks_the_build_s_word_alone() {
    // given: a test's class below `T` with a method of its own, and one below that
    let (main, test) = ("m/src/main/java/p/T.java", "m/src/test/java/p/U.java");
    let mut world = world(&[
        (main, "package p;\npublic class T { public void go() {} }\n"),
        (
            test,
            "package p;\nclass U extends T { public void go() {} }\nclass V extends U { public void go() {} }\n",
        ),
    ]);
    let (class, method) = (last(&world, main, "class T"), last(&world, main, "go"));
    // when
    let below = world.impls(main, class, &cache());
    let overriding = world.impls(main, method, &cache());
    // then: both types and both methods, each for the one reason
    for list in [below, overriding] {
        let whys: Vec<_> = list.possible().iter().map(|hit| hit.why.clone()).collect();
        assert_eq!(list.exact(), []);
        assert_eq!(
            whys,
            [Premise::StandardLayout.why(), Premise::StandardLayout.why()],
            "{list:?}"
        );
    }
}

#[test]
fn should_name_the_layout_when_a_generated_accessor_is_called_on_a_value_that_rests_on_it() {
    // given: a getter that Lombok writes for a main class, called in the module's tests and beside it
    let (main, own, test) = (
        "m/src/main/java/p/T.java",
        "m/src/main/java/p/Own.java",
        "m/src/test/java/p/U.java",
    );
    let call = |class: &str| {
        format!("package p;\nclass {class} {{ int u(T t) {{ return t.getN(); }} }}\n")
    };
    let (beside, tests) = (call("Own"), call("U"));
    let mut world = world(&[
        (
            main,
            "package p;\nimport lombok.Getter;\npublic class T { @Getter private int n; }\n",
        ),
        (own, &beside),
        (test, &tests),
    ]);
    let field = last(&world, main, "n;");
    let called = last(&world, test, "getN");
    // when
    let definition = world.def(test, called, &cache());
    let uses = world.refs(main, field, &cache());
    // then
    let [led] = definition.possible() else {
        panic!("{definition:?}")
    };
    let layout = Premise::StandardLayout.text();
    assert_eq!(led.why.reason(), Reason::GeneratedMember);
    assert!(led.why.to_string().contains(layout), "{led:?}");
    let named: Vec<_> = uses
        .possible()
        .iter()
        .filter(|hit| hit.why.reason() == Reason::GeneratedMember)
        .map(|hit| {
            let at = hit.location.uri.path();
            (at.ends_with(test), hit.why.to_string().contains(layout))
        })
        .collect();
    assert_eq!(named, [(false, false), (true, true)], "{uses:?}");
}

#[test]
fn should_prove_nothing_of_a_list_when_its_other_hits_are_proved_of_the_likely_target() {
    // given: a main class below `T` and one that uses it, both proved of it, and a test's use of `T`
    let (main, test) = ("m/src/main/java/p/T.java", "m/src/test/java/p/U.java");
    let mut world = world(&[
        (main, T),
        (
            "m/src/main/java/p/Low.java",
            "package p;\nclass Low extends T {}\n",
        ),
        (test, TEST),
    ]);
    let (declared, used) = (last(&world, main, "class T"), last(&world, test, " T"));
    // when
    let (uses, below) = (
        world.refs(main, declared, &cache()),
        world.impls(main, declared, &cache()),
    );
    let (uses_at_a_use, below_at_a_use) = (
        world.refs(test, used, &cache()),
        world.impls(test, used, &cache()),
    );
    // then
    assert_eq!((uses.exact().len(), below.exact().len()), (1, 1));
    assert_eq!(
        (uses_at_a_use.exact(), below_at_a_use.exact()),
        (&[][..], &[][..])
    );
    for list in [&uses_at_a_use, &below_at_a_use] {
        let layout = Premise::StandardLayout.why();
        assert!(
            list.possible().iter().all(|hit| hit.why == layout),
            "{list:?}"
        );
        assert!(!list.complete());
    }
}

#[test]
fn should_send_every_use_that_waits_for_the_build_when_more_uses_of_the_name_are_nearer() {
    // given: 60 calls beside the declaration whose receiver is not known, and three tests that use it
    let main = "m/src/main/java/p/T.java";
    let near = "  { unknown().go(); }\n".repeat(60);
    let declares = format!("package p;\npublic class T {{\n  public void go() {{}}\n{near}}}\n");
    let call = |class: &str| format!("package p;\nclass {class} {{ void u(T t) {{ t.go(); }} }}\n");
    let tests =
        ["A", "B", "C"].map(|class| (format!("m/src/test/java/p/{class}.java"), call(class)));
    let mut files = vec![(main, declares.as_str())];
    files.extend(
        tests
            .iter()
            .map(|(path, text)| (path.as_str(), text.as_str())),
    );
    let mut world = world(&files);
    let declared = last(&world, main, "void go");
    // when
    let uses = world.refs(main, declared, &cache());
    let wire = WireEnvelope::from_domain(&uses, None);
    let unset = serde_json::Value::Null;
    let sent = translate::references(
        &wire,
        translate::references_mode(&unset),
        translate::references_limit(&unset),
        &Echo::default(),
    );
    // then: all three arrive, first, and as many of the others as without them
    assert_eq!(
        (uses.exact().len(), uses.possible().len()),
        (0, 63),
        "{uses:?}"
    );
    let arrived = |path: &str| {
        sent.locations
            .iter()
            .take(3)
            .any(|at| at.uri.0.ends_with(path))
    };
    assert!(
        tests.iter().all(|(path, _)| arrived(path)),
        "{:?}",
        sent.locations
    );
    assert_eq!(sent.locations.len(), 53);
}
