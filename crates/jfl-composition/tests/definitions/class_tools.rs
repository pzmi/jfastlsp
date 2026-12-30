//! A tool of the build other than Lombok that changes classes while they are compiled (PREC-22): a plugin of javac, or AspectJ
//! where some declaration adds a member or a supertype to a class. What a class does not have by its file then proves nothing,
//! and a list may lack a use or a type below. No compiler of either was asked: the cases hold the answers to what the tools'
//! documentation says they can do.

use jfl_application::QueryCache;
use jfl_domain::{Envelope, IncompleteReason, Premise};

use super::given::World;
use super::layout::{Known, known, last};

/// `g()` in `In` is the method of `A`, unless a tool gives `In` one, by itself or by a supertype.
const A: (&str, &str) = (
    "m/src/main/java/a/A.java",
    "package a;\npublic class A {\n  public void g() {}\n  class In { void h() { g(); } }\n}\n",
);
/// Another project: a use of `A`'s method, and one of its own.
const B: (&str, &str) = (
    "k/src/main/java/b/B.java",
    "package b;\nimport a.A;\nclass B {\n  void h(A a) { a.g(); }\n  void own() { p(); }\n  void p() {}\n}\n",
);
const ASPECTJ: &str = "apply plugin: 'io.freefair.aspectj'\n";
const ADDS: &str = "package x;\naspect X { public void a.A.In.g() {} }\n";
const ADVISES: &str = "package x;\naspect X { before() : call(* *.g()) {} }\n";
const MIXES: &str = "package x;\nimport org.aspectj.lang.annotation.DeclareParents;\nclass X { @DeclareParents(\"a.A.In\") static Y y; }\n";

/// What each case shows, the files beside `A` and `B`, and how three uses are known: `A`'s in its own project and in the other,
/// and the other's own.
type Case = (
    &'static str,
    &'static [(&'static str, &'static str)],
    [Known; 3],
);

const NONE: [Known; 3] = [Known::Proved; 3];
/// Of `A`'s project alone.
const ONE: [Known; 3] = [Known::Likely, Known::Likely, Known::Proved];
const ALL: [Known; 3] = [Known::Likely; 3];

/// The bytes of a file of these tests: an `é` stands for that character in ISO-8859-1, so the file is no UTF-8.
fn bytes(text: &str) -> Vec<u8> {
    let byte = |c: char| u8::try_from(u32::from(c)).unwrap();
    text.chars().map(byte).collect()
}

const CASES: &[Case] = &[
    ("nothing", &[], NONE),
    (
        "a plugin of javac",
        &[("m/build.gradle", "options.compilerArgs << '-Xplugin:Made'")],
        ALL,
    ),
    (
        "a plugin whose name is not written",
        &[("k/build.gradle.kts", "args.add(\"-Xplugin:\" + name)")],
        ALL,
    ),
    (
        "a plugin that changes no class",
        &[(
            "build.gradle",
            "options.compilerArgs << '-Xplugin:ErrorProne -Xep:A:OFF'",
        )],
        NONE,
    ),
    (
        "a plugin turned on by build logic",
        &[(
            "buildSrc/src/main/kotlin/J.kt",
            "fun j() = listOf(\"-Xplugin:Made\")",
        )],
        ALL,
    ),
    (
        "a source that only writes the word",
        &[(
            "k/src/main/kotlin/J.kt",
            "fun j() = listOf(\"-Xplugin:Made\")",
        )],
        NONE,
    ),
    (
        "a plugin in Maven's file",
        &[("pom.xml", "<arg>-Xplugin:Made</arg>")],
        ALL,
    ),
    (
        "a plugin in a test's own project",
        &[(
            "m/src/test/resources/it/pom.xml",
            "<arg>-Xplugin:Made</arg>",
        )],
        NONE,
    ),
    (
        "a plugin of the repository's own",
        &[(
            "p/src/main/resources/META-INF/services/com.sun.source.util.Plugin",
            "p.Made",
        )],
        ALL,
    ),
    (
        "a source written for Manifold",
        &[(
            "k/src/main/java/b/M.java",
            "package b;\nimport manifold.ext.rt.api.Extension;\n@Extension class M {}\n",
        )],
        ALL,
    ),
    (
        "AspectJ, with nothing that adds",
        &[
            ("m/build.gradle", ASPECTJ),
            ("m/src/main/java/x/X.aj", ADVISES),
        ],
        NONE,
    ),
    (
        "AspectJ, with a member for another class",
        &[
            ("m/build.gradle", ASPECTJ),
            ("m/src/main/aspectj/x/X.aj", ADDS),
        ],
        ONE,
    ),
    (
        "a project that has an aspect's file and no build file",
        &[("m/src/main/java/x/X.aj", ADDS)],
        ONE,
    ),
    (
        "an aspect of another project",
        &[
            ("m/m.gradle", ASPECTJ),
            ("p/build.gradle", ""),
            ("p/src/main/java/x/X.aj", ADDS),
        ],
        ONE,
    ),
    (
        "an aspect written in Java, which AspectJ compiles",
        &[
            ("m/build.gradle", ASPECTJ),
            ("m/src/main/java/x/X.java", MIXES),
        ],
        ONE,
    ),
    (
        "an aspect in AspectJ's own syntax in a Java file, which AspectJ compiles",
        &[
            ("m/build.gradle", ASPECTJ),
            ("m/src/main/java/x/X.java", ADDS),
        ],
        ONE,
    ),
    (
        "a supertype declared in a Java file of another project, which AspectJ compiles",
        &[
            ("m/build.gradle", ASPECTJ),
            (
                "p/src/main/java/x/X.java",
                "package x;\npublic class X { static aspect Y { declare parents: a.A.In implements Z; } }\n",
            ),
        ],
        ONE,
    ),
    (
        "an aspect in a Java file that cannot be read, which AspectJ compiles",
        &[
            ("m/build.gradle", ASPECTJ),
            (
                "m/src/main/java/x/X.java",
                "package x; // caf\u{e9}\nclass X { @org.aspectj.lang.annotation.DeclareParents(\"a.A.In\") static Y y; }\n",
            ),
        ],
        ONE,
    ),
    (
        "a Java file that cannot be read, and no AspectJ",
        &[("m/src/main/java/x/X.java", "class X {} // caf\u{e9}\n")],
        NONE,
    ),
    (
        "a Java file with a syntax error, and no AspectJ",
        &[("m/src/main/java/x/X.java", ADDS)],
        NONE,
    ),
    (
        "an aspect written in Java, which AspectJ does not compile",
        &[
            ("m/build.gradle", "api 'org.aspectj:aspectjweaver'"),
            ("m/src/main/java/x/X.java", MIXES),
        ],
        NONE,
    ),
    (
        "AspectJ for every project",
        &[
            ("build.gradle", ASPECTJ),
            ("m/src/main/java/x/X.java", MIXES),
        ],
        ALL,
    ),
    (
        "AspectJ by a script that any project may apply",
        &[
            ("gradle/weave.gradle", ASPECTJ),
            ("m/src/main/java/x/X.java", MIXES),
        ],
        ALL,
    ),
    (
        "AspectJ made known and not turned on",
        &[
            (
                "build.gradle",
                "plugins { id 'io.freefair.aspectj' version '8' apply false }",
            ),
            ("m/src/main/java/x/X.java", MIXES),
        ],
        NONE,
    ),
];

fn world(files: &[(&str, &str)]) -> World {
    let files = [A, B].iter().chain(files);
    let files = files.map(|(path, text)| ((*path).to_owned(), bytes(text)));
    World::new(files.collect())
}

fn cache() -> QueryCache {
    QueryCache::new(jfl_composition::languages::resolvers())
}

/// The definitions at the three uses.
fn uses(world: &mut World, cache: &QueryCache) -> [Envelope; 3] {
    [(A.0, "{ g"), (B.0, "a.g"), (B.0, "{ p")].map(|(path, text)| {
        let at = last(world, path, text);
        world.def(path, at, cache)
    })
}

#[test]
fn should_prove_nothing_by_a_class_when_a_tool_of_the_build_may_change_it() {
    for (what, files, want) in CASES {
        // given
        let mut world = world(files);
        // when
        let answers = uses(&mut world, &cache());
        // then: the class as it is written is a lead, and the answer says what it waits for
        assert_eq!(answers.each_ref().map(known), *want, "{what}: {answers:?}");
        for answer in &answers {
            let likely = known(answer) == Known::Likely;
            let waits = IncompleteReason::TargetUnconfirmed(Premise::WrittenClasses);
            assert_eq!(
                answer.incomplete_because().contains(&waits),
                likely,
                "{what}"
            );
            assert!(!(likely && answer.complete()), "{what}: {answer:?}");
        }
    }
}

#[test]
fn should_say_that_a_list_may_lack_more_when_a_tool_may_change_classes() {
    for (what, files, want) in CASES {
        // given
        let mut world = world(files);
        let cache = cache();
        let (method, class) = (last(&world, A.0, "void g"), last(&world, A.0, "class A"));
        let own = last(&world, B.0, "void p");
        // when
        let lists = [
            world.refs(A.0, method, &cache),
            world.refs(B.0, own, &cache),
            world.impls(A.0, class, &cache),
        ];
        // then
        for list in &lists {
            let says = |reason: &IncompleteReason| matches!(reason, IncompleteReason::ClassesMayBeChanged { files } if *files > 0);
            let said = list.incomplete_because().iter().any(says);
            assert_eq!(said, *want != NONE, "{what}: {list:?}");
            assert!(!(said && list.complete()), "{what}");
        }
        // and every use is listed all the same, each proved where its classes are as they are written
        let [of_a, of_b, _] = &lists;
        let exact = want.iter().take(2).filter(|w| **w == Known::Proved).count();
        let listed = of_a.exact().len() + of_a.possible().len();
        assert_eq!((of_a.exact().len(), listed), (exact, 2), "{what}: {of_a:?}");
        let exact = usize::from(want[2] == Known::Proved);
        assert_eq!(
            (of_b.exact().len(), of_b.possible().len()),
            (exact, 1 - exact)
        );
    }
}

/// Types of a project that no tool compiles, with one target of each kind.
const KINDS: (&str, &str) = (
    "k/src/main/java/c/Base.java",
    "package c;
import a.Up;
public class Base {
  public Base(int a) {}
  public int count;
  public void close() {}
  public static void made() {}
  private void hidden() {}
  void near() {}
}
interface Job { void work(); static void help() {} private void inner() {} }
final class Last implements Job { Last(int a) {} public void work() {} public void rest() {} }
final class Far implements Up { public void up() {} }
enum Kind { ONE { void sized() {} }, TWO; void size() {} }
record Point(int x, int y) { public int y() { return y; } void move() {} }
@interface Note { int most(); }
interface Act { void act(); }
class Does { Act does = () -> {}; }
",
);
/// Types of the project that AspectJ compiles.
const WOVEN: (&str, &str) = (
    "m/src/main/java/a/Up.java",
    "package a;
public interface Up { void up(); }
class Sub extends c.Base { Sub() { super(1); } }
final class Near { int held; Near(int a) {} static void still() {} void moved() {} }
",
);
/// An aspect in Java that gives `Sub` one more type above it: `try` may then call `Base.close()` through it.
const LENDS: (&str, &str) = (
    "m/src/main/java/a/Lends.java",
    "package a;
import org.aspectj.lang.annotation.DeclareParents;
class Lends { @DeclareParents(\"a.Sub\") static AutoCloseable more; }
",
);

#[test]
fn should_keep_a_list_complete_when_every_use_is_written_though_aspectj_changes_classes() {
    // given: each target, and whether its list is complete where no tool changes a class, and where AspectJ does
    let (kinds, woven) = (KINDS.0, WOVEN.0);
    let cases = [
        ("a class", kinds, "class Base", true, true),
        ("a field", kinds, "int count", true, true),
        ("a static method", kinds, "void made", true, true),
        ("a private method", kinds, "void hidden", true, true),
        (
            "a method that a class below may lend",
            kinds,
            "void close",
            true,
            false,
        ),
        (
            "a method of an open class that is not public",
            kinds,
            "void near",
            true,
            false,
        ),
        (
            "a constructor that another super(1) may call",
            kinds,
            "public Base",
            true,
            false,
        ),
        ("an interface", kinds, "interface Job", true, true),
        (
            "an interface's method",
            kinds,
            "Job { void work",
            true,
            false,
        ),
        (
            "an interface's static method",
            kinds,
            "void help",
            true,
            true,
        ),
        (
            "an interface's private method",
            kinds,
            "void inner",
            true,
            true,
        ),
        ("a final class's constructor", kinds, "{ Last", true, true),
        (
            "a final class's method that implements one",
            kinds,
            "public void work",
            true,
            true,
        ),
        ("a final class's own method", kinds, "void rest", true, true),
        (
            "a final class's method that implements a changed type's",
            kinds,
            "void up",
            true,
            false,
        ),
        ("an enum's constant with a body", kinds, "{ ONE", true, true),
        ("an enum's method", kinds, "void size", true, true),
        ("a record's component", kinds, "(int x", false, false),
        ("a record's accessor", kinds, "public int y", false, false),
        ("a record's own method", kinds, "void move", true, true),
        ("an annotation's element", kinds, "int most", true, true),
        ("the type of a lambda", kinds, "interface Act", true, true),
        ("the method of a lambda", kinds, "void act", true, false),
        ("a changed class", woven, "class Near", true, true),
        ("a changed class's field", woven, "int held", true, true),
        (
            "a changed class's static method",
            woven,
            "void still",
            true,
            true,
        ),
        ("a changed class's method", woven, "void moved", true, false),
        (
            "a changed class's constructor",
            woven,
            "held; Near",
            true,
            false,
        ),
    ];
    let mut plain = world(&[KINDS, WOVEN]);
    let mut aspect = world(&[KINDS, WOVEN, LENDS, ("m/build.gradle", ASPECTJ)]);
    let mut plugin = world(&[KINDS, WOVEN, ("m/build.gradle", "'-Xplugin:Made'")]);
    let caches = [cache(), cache(), cache()];
    let mut wrong = Vec::new();
    for (what, path, text, without, with) in cases {
        // when
        let lists = [&mut plain, &mut aspect, &mut plugin]
            .into_iter()
            .zip(&caches);
        let lists = lists.map(|(world, cache)| {
            let at = last(world, path, text);
            world.refs(path, at, cache)
        });
        let lists: Vec<Envelope> = lists.collect();
        // then
        let complete: Vec<bool> = lists.iter().map(Envelope::complete).collect();
        if complete != [without, with, false] {
            wrong.push((what, lists));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn should_list_a_use_as_possible_when_only_a_supertype_that_aspectj_adds_gives_it() {
    // given: `Bare` has `LIMIT` and `made` by what an aspect gives it, and its file shows neither
    let mut world = world(&[
        KINDS,
        (
            "k/src/main/java/c/Has.java",
            "package c;\npublic interface Has { int LIMIT = 3; }\n",
        ),
        (
            "m/src/main/java/a/Bare.java",
            "package a;\nclass Bare {\n  int most() { return LIMIT; }\n}\n",
        ),
        (
            "k/src/main/java/a/Use.java",
            "package a;\nclass Use {\n  void use() { Bare.made(); }\n}\n",
        ),
        (
            "m/src/main/java/a/Gives.java",
            "package a;\nimport org.aspectj.lang.annotation.DeclareParents;\nclass Gives { @DeclareParents(\"a.Bare\") static c.Has more; }\n",
        ),
        ("m/build.gradle", ASPECTJ),
    ]);
    let cache = cache();
    for (path, text, user) in [
        ("k/src/main/java/c/Has.java", "int LIMIT", "/Bare.java"),
        (KINDS.0, "void made", "/Use.java"),
    ] {
        // when
        let at = last(&world, path, text);
        let list = world.refs(path, at, &cache);
        // then: it is listed, so the list is complete, and it is not proved
        assert!(list.complete(), "{text}: {list:?}");
        assert!(list.exact().is_empty(), "{text}: {list:?}");
        let places = list.possible().iter().map(|hit| &hit.location);
        let places: Vec<_> = places
            .map(|at| (at.uri.to_string().ends_with(user), at.range.start().line()))
            .collect();
        assert_eq!(places, [(true, 2)], "{text}: {list:?}");
    }
}

#[test]
fn should_answer_by_the_new_build_when_a_sign_comes_or_goes() {
    // given
    let mut world = world(&[]);
    let cache = cache();
    let mut seen = vec![uses(&mut world, &cache).each_ref().map(known)];
    // when: a plugin is turned on and off, then AspectJ and an aspect come, and the aspect adds no more
    for (path, text) in [
        ("m/m/build.gradle", "'-Xplugin:Made'"),
        ("m/m/build.gradle", ASPECTJ),
        ("m/m/src/main/java/x/X.aj", ADDS),
        ("m/m/src/main/java/x/X.aj", ADVISES),
        ("m/pom.xml", "-Xplugin:Made"),
    ] {
        world.tree.write(path, text.as_bytes()).unwrap();
        seen.push(uses(&mut world, &cache).each_ref().map(known));
    }
    world.tree.remove("m/pom.xml").unwrap();
    seen.push(uses(&mut world, &cache).each_ref().map(known));
    // then
    assert_eq!(seen, [NONE, ALL, NONE, ONE, NONE, ALL, NONE]);
}
