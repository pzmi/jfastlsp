//! What one build of a worktree knows of another's types (PREC-23). A sample, an included build or a `buildSrc` is mostly
//! compiled against a published version of the library beside it, so a name that leads from one into another is likely and
//! not proved, until the build says that the two are compiled together. No build is asked: each case is a view of its own.

use jfl_application::QueryCache;
use jfl_domain::{Envelope, IncompleteReason, Premise};

use super::given::World;
use super::layout::{Known, known, last};

/// The library's type.
const T: &str = "package p;\npublic class T {\n  public static int f() { return 1; }\n  public static final int K = 1;\n  public void m() {}\n  public static class In {}\n}\n";
const LIB: &str = "lib/src/main/java/p/T.java";
const USER: &str = "s/src/main/java/q/U.java";
const IMPORTS: &str = "package q;\nimport p.T;\nclass U { T t; }\n";

fn world(files: &[(&str, &str)]) -> World {
    let files = files.iter();
    World::new(
        files
            .map(|(path, text)| ((*path).to_owned(), text.as_bytes().to_vec()))
            .collect(),
    )
}

fn cache() -> QueryCache {
    QueryCache::new(jfl_composition::languages::resolvers())
}

fn def(world: &mut World, path: &str, text: &str) -> Envelope {
    let at = last(world, path, text);
    world.def(path, at, &cache())
}

#[test]
fn should_know_a_type_as_likely_when_a_name_leads_into_another_build() {
    // given: each way in, and how the name is known inside one build
    let cases = [
        ("an import", IMPORTS, "{ T", Known::Proved),
        ("the import itself", IMPORTS, "import p.T", Known::Proved),
        (
            "a full name",
            "package q;\nclass U { p.T t; }\n",
            "p.T",
            Known::No,
        ),
        (
            "a static import of a method",
            "package q;\nimport static p.T.f;\nclass U { int x = f(); }\n",
            "= f",
            Known::Proved,
        ),
        (
            "a static import of a field",
            "package q;\nimport static p.T.K;\nclass U { int x = K; }\n",
            "= K",
            Known::Proved,
        ),
        (
            "a static import on demand",
            "package q;\nimport static p.T.*;\nclass U { int x = f(); }\n",
            "= f",
            Known::No,
        ),
        (
            "an import on demand",
            "package q;\nimport p.*;\nclass U { T t; }\n",
            "{ T",
            Known::No,
        ),
        (
            "what a supertype has",
            "package q;\nimport p.T;\nclass U extends T { void h() { m(); } }\n",
            "{ m",
            Known::Proved,
        ),
        (
            "what a supertype by its full name has",
            "package q;\nclass U extends p.T { void h() { m(); } }\n",
            "{ m",
            Known::No,
        ),
        (
            "what a value's type has",
            "package q;\nimport p.T;\nclass U { void h(T t) { t.m(); } }\n",
            "t.m",
            Known::Proved,
        ),
        (
            "a member type",
            "package q;\nimport p.T;\nclass U { T.In t; }\n",
            "T.In",
            Known::No,
        ),
        (
            "its own",
            "package q;\nimport p.T;\nclass U { void h() { own(); } void own() {} }\n",
            "{ own",
            Known::Proved,
        ),
    ];
    let mut wrong = Vec::new();
    for (what, text, at, inside) in cases {
        // when
        let mut one = world(&[(LIB, T), (USER, text), ("settings.gradle", "")]);
        let mut two = world(&[(LIB, T), (USER, text), ("s/settings.gradle", "")]);
        let answers = [def(&mut one, USER, at), def(&mut two, USER, at)];
        // then
        let across = match inside {
            Known::Proved if what != "its own" => Known::Likely,
            same => same,
        };
        let got = answers.each_ref().map(known);
        let waits = IncompleteReason::TargetUnconfirmed(Premise::OneBuild);
        let says = answers[1].incomplete_because().contains(&waits);
        if got != [inside, across] || says != (across == Known::Likely) {
            wrong.push((what, got, answers));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn should_offer_the_same_place_when_a_name_leads_into_another_build() {
    // given: names that nothing proves inside one build either
    for (text, at) in [
        ("package q;\nimport p.T;\nclass U { T.In t; }\n", "T.In"),
        (
            "package q;\nimport p.T;\nclass U { Class<?> c = T.In.class; }\n",
            "T.In",
        ),
        (
            "package q;\nimport p.T;\nclass U { void h(T t) { t.m(); } }\n",
            "t.m",
        ),
    ] {
        let at_member = |world: &mut World| {
            let at = last(world, USER, at);
            world.def(USER, at, &cache())
        };
        let mut one = world(&[(LIB, T), (USER, text), ("settings.gradle", "")]);
        let mut two = world(&[(LIB, T), (USER, text), ("s/settings.gradle", "")]);
        // when
        let answers = [at_member(&mut one), at_member(&mut two)];
        // then
        let places = answers.each_ref().map(|answer| {
            let hits = answer.exact().iter().map(|hit| hit.range);
            let likely = answer
                .likely_definition()
                .iter()
                .map(|hit| hit.location.range);
            hits.chain(likely).collect::<Vec<_>>()
        });
        assert_eq!(places[0].len(), 1, "{text}: {answers:?}");
        assert_eq!(places[0], places[1], "{text}: {answers:?}");
        assert!(answers[1].exact().is_empty(), "{text}: {answers:?}");
    }
}

/// Pinned here: the scope rules are asked again with the premises granted though they bound the name without them.
#[test]
fn should_offer_what_the_inner_class_inherits_when_the_outer_one_has_the_name_too() {
    // given: `m` is `T`'s, which hides the one of the class around
    let text = "package q;\nimport p.T;\nclass U extends T { public void m() {} }\nclass W extends U { class I extends p.T { void i() { m(); } } }\n";
    for settings in ["settings.gradle", "s/settings.gradle"] {
        let mut world = world(&[(LIB, T), (USER, text), (settings, "")]);
        // when
        let answer = def(&mut world, USER, "{ m");
        // then
        assert!(answer.exact().is_empty(), "{settings}: {answer:?}");
        let [place] = answer.possible() else {
            panic!("{settings}: {answer:?}");
        };
        assert!(
            place.location.uri.path().ends_with(LIB),
            "{settings}: {answer:?}"
        );
    }
}

#[test]
fn should_find_the_border_when_the_builds_of_a_worktree_are_laid_out_so() {
    // given: where `T` and the file that imports it are, and the files that make the builds
    type Case = (
        &'static str,
        &'static str,
        &'static str,
        &'static [(&'static str, &'static str)],
        Known,
    );
    let cases: &[Case] = &[
        ("no build file", LIB, USER, &[], Known::Proved),
        (
            "one build",
            LIB,
            USER,
            &[("settings.gradle.kts", "")],
            Known::Proved,
        ),
        (
            "a sample's build",
            LIB,
            USER,
            &[("s/settings.gradle.kts", "")],
            Known::Likely,
        ),
        (
            "a sample inside a sample",
            "s/src/main/java/p/T.java",
            "s/in/src/main/java/q/U.java",
            &[("s/settings.gradle", ""), ("s/in/settings.gradle", "")],
            Known::Likely,
        ),
        (
            "two modules of a sample",
            "s/a/src/main/java/p/T.java",
            "s/b/src/main/java/q/U.java",
            &[("s/settings.gradle", "")],
            Known::Proved,
        ),
        (
            "the library's build, named from outside it",
            "s/src/main/java/p/T.java",
            "lib/src/main/java/q/U.java",
            &[("s/settings.gradle", "")],
            Known::Likely,
        ),
        (
            "a build that is included",
            LIB,
            USER,
            &[
                ("settings.gradle", "includeBuild 's'"),
                ("s/settings.gradle", ""),
            ],
            Known::Likely,
        ),
        (
            "build logic without a settings file",
            LIB,
            "buildSrc/src/main/java/q/U.java",
            &[("settings.gradle", "")],
            Known::Likely,
        ),
        (
            "the build logic of a sample",
            "s/src/main/java/p/T.java",
            "s/buildSrc/src/main/java/q/U.java",
            &[("s/settings.gradle", "")],
            Known::Likely,
        ),
        (
            "a package that is called as build logic is",
            LIB,
            "s/src/main/java/buildSrc/q/U.java",
            &[("settings.gradle", "")],
            Known::Proved,
        ),
        (
            "a fixture's settings file",
            LIB,
            USER,
            &[("s/src/test/resources/it/settings.gradle", "")],
            Known::Proved,
        ),
        // The limit: Maven's file does not say whether a parent builds the two together.
        (
            "a sample with Maven's file alone",
            LIB,
            USER,
            &[("pom.xml", "<project/>"), ("s/pom.xml", "<project/>")],
            Known::Proved,
        ),
    ];
    let mut wrong = Vec::new();
    for (what, library, user, builds, want) in cases {
        let files = [(*library, T), (*user, IMPORTS)];
        let mut world = world(&[&files, *builds].concat());
        // when
        let answer = def(&mut world, user, "{ T");
        // then
        if known(&answer) != *want {
            wrong.push((what, answer));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn should_answer_by_the_new_border_when_a_settings_file_comes_or_goes() {
    // given
    let mut world = world(&[(LIB, T), (USER, IMPORTS)]);
    let mut seen = vec![known(&def(&mut world, USER, "{ T"))];
    // when
    world.tree.write("m/s/settings.gradle", b"").unwrap();
    seen.push(known(&def(&mut world, USER, "{ T")));
    world.tree.remove("m/s/settings.gradle").unwrap();
    seen.push(known(&def(&mut world, USER, "{ T")));
    // then
    assert_eq!(seen, [Known::Proved, Known::Likely, Known::Proved]);
}

#[test]
fn should_keep_a_list_complete_when_it_has_uses_of_another_build() {
    // given: the library's own use, and one of a sample
    let own = (
        "lib/src/main/java/p/V.java",
        "package p;\nclass V { T t; int x = T.f(); }\n",
    );
    let user = (
        USER,
        "package q;\nimport p.T;\nclass U { T t; int x = T.f(); }\n",
    );
    let mut world = world(&[(LIB, T), own, user, ("s/settings.gradle", "")]);
    for (text, exact, possible) in [("class T", 2, 3), ("int f", 1, 1)] {
        // when
        let at = last(&world, LIB, text);
        let list = world.refs(LIB, at, &cache());
        // then: what the sample names is listed and not proved
        assert_eq!(
            (list.exact().len(), list.possible().len()),
            (exact, possible),
            "{list:?}"
        );
        assert!(list.complete(), "{list:?}");
    }
}
