//! What an import proves beside a file that the tables do not hold (PREC-04): a Java file that cannot be read or
//! is still to be read, or one of another language, may declare the imported type a second time, and be the one
//! that a build compiles against.

use jfl_application::QueryCache;

use super::given::World;
use super::layout::{Known, UNREADABLE, known, last};

const T: &str = "package p;\npublic class T {\n  public static class N {}\n  public static int f;\n  public static int g() { return 1; }\n  protected int h;\n}\n";

/// What each case shows, the file that imports, where in it is asked, and the names of unread files that take
/// the proof. In a class of the view all of them are proved while every file is read.
const CASES: &[(&str, &str, &str, &str)] = &[
    ("a type", "import p.T;\nclass U { T t; }", "{ T", "T.java"),
    (
        "the import itself",
        "import p.T;\nclass U {}",
        "p.T",
        "T.java",
    ),
    (
        "a nested type, by the file of the one around it",
        "import p.T.N;\nclass U { N n; }",
        "{ N",
        "T.java",
    ),
    (
        "a static field",
        "import static p.T.f;\nclass U { int u() { return f; } }",
        "return f",
        "T.java",
    ),
    (
        "a static method",
        "import static p.T.g;\nclass U { int u() { return g(); } }",
        "return g",
        "T.java",
    ),
    (
        "a member behind the type",
        "import p.T;\nclass U { int u() { return T.g(); } }",
        "T.g",
        "T.java",
    ),
    (
        "a member behind a type, no static import having a field of its name",
        "import static p.S.*;\nimport p.T;\nclass U { int u() { return T.g(); } }",
        "T.g",
        "S.java",
    ),
    (
        "a member of a supertype",
        "import p.T;\nclass U extends T { int u() { return h; } }",
        "return h",
        "T.java",
    ),
    (
        "a member of a supertype by a static import",
        "import static p.T.N;\nclass U extends N { int u() { return k; } }",
        "return k",
        "T.java",
    ),
];

const S: &str = "package p;\npublic class S { public static int s; }\n";
const USER: &str = "k/src/main/java/q/U.java";

/// A view of `T`, `S`, a file at `path` that imports, and one at `unread` that cannot be read.
fn world(path: &str, user: &str, unread: Option<&str>) -> World {
    let t = T.replace("class N {}", "class N { protected int k; }");
    let mut files = vec![
        ("m/src/main/java/p/T.java".to_owned(), t.into_bytes()),
        ("m/src/main/java/p/S.java".to_owned(), S.into()),
        (path.to_owned(), user.as_bytes().to_vec()),
    ];
    files.extend(unread.map(|path| (path.to_owned(), UNREADABLE.to_vec())));
    World::new(files)
}

fn cache() -> QueryCache {
    QueryCache::new(jfl_composition::languages::resolvers())
}

/// Whether the definition at the end of `asked` in the file at `path` is proved.
fn proved(world: &mut World, path: &str, asked: &str) -> bool {
    let at = last(world, path, asked);
    !world.def(path, at, &cache()).exact().is_empty()
}

#[test]
fn should_refuse_an_import_s_proof_only_when_an_unreadable_file_has_the_type_s_name() {
    for (what, user, asked, name) in CASES {
        // given
        let user = format!("package q;\n{user}\n");
        let mut all_read = world(USER, &user, None);
        // A public type is in a file of its name, but that file may be in any directory.
        let mut same = world(USER, &user, Some(&format!("z/any/{name}")));
        let mut other = world(USER, &user, Some("m/src/test/java/p/X.java"));
        // when
        let says = [&mut all_read, &mut same, &mut other].map(|view| proved(view, USER, asked));
        // then: all read, one of the name, and one of another
        assert_eq!(says, [true, false, true], "{what}: {name}");
    }
}

#[test]
fn should_refuse_an_import_s_proof_when_any_file_is_unreadable_and_the_type_is_of_the_file_s_own_package()
 {
    // given: a type of the package need not be public to be imported, so it may be in a file of any name
    let path = "k/src/main/java/p/U.java";
    let user = "package p;\nimport p.T;\nclass U { T t; }\n";
    // when
    let [all_read, same, other] = [None, Some("z/any/T.java"), Some("z/any/X.java")]
        .map(|unread| proved(&mut world(path, user, unread), path, "{ T"));
    // then
    assert_eq!([all_read, same, other], [true, false, false]);
}

#[test]
fn should_refuse_an_import_s_proof_when_a_file_of_another_language_declares_the_type() {
    // given: Kotlin has a public type in a file of any name, and a file that cannot be told apart may declare any
    let cases: [(&str, &[u8], bool); 12] = [
        ("Any.kt", b"package p\n\nclass T\n", false),
        ("Any.kt", b"package p\n\nclass T // \xe9\n", false),
        ("Any.groovy", b"package \\u0070\n\nclass T {}\n", false),
        ("T.groovy", b"package p\n\nprintln 1\n", false),
        // a backslash before a letter spells no name in Groovy, whatever the string; an octal digit may, and what
        // was not tried in Scala is not known
        (
            "Any.groovy",
            b"package p\n\nclass T { def a = 'b'.split('(?=\\\\p{Lu})') }\n",
            false,
        ),
        (
            "Any.groovy",
            b"package p\n\nclass X { def a = 'b'.split('(?=\\\\p{Lu})') + /\\p{Lu}\\_/ + $/\\Q$ \\E/$ }\n",
            true,
        ),
        (
            "Any.scala",
            b"package p\n\nclass X { val a = \"\"\"\\p{Lu}\"\"\".r }\n",
            false,
        ),
        (
            "Any.groovy",
            b"package p\n\nclass X { def a = '\\160' }\n",
            false,
        ),
        ("Any.kt", b"package p\n\nclass X\n", true),
        ("Any.kt", b"package p.a\n\nclass X : T()\n", true),
        ("Any.kt", b"package a\n\nclass T\n", true),
        ("T.kt", b"package p\n\nclass X\n", true),
    ];
    for (user, asked) in [
        ("package q;\nimport p.T;\nclass U { T t; }\n", "{ T"),
        ("package q;\nimport p.T.N;\nclass U { N n; }\n", "{ N"),
    ] {
        for (name, text, want) in cases {
            let files = vec![
                (format!("k/src/main/other/p/{name}"), text.to_vec()),
                ("m/src/main/java/p/T.java".to_owned(), T.into()),
                (USER.to_owned(), user.into()),
            ];
            // when
            let says = proved(&mut World::new(files), USER, asked);
            // then
            let text = String::from_utf8_lossy(text);
            assert_eq!(says, want, "{asked}, beside {name}: {text}");
        }
    }
}

#[test]
fn should_ask_a_file_of_another_language_for_an_import_only_when_the_importing_file_sees_it() {
    // given: a second `p.T` of Groovy, a Java file that imports `p.T` beside it and one in `buildSrc`. Gradle puts what
    // `buildSrc` makes on the class path of the build's scripts alone, and what an included build makes may be a library
    const MAIN: &str = "k/src/main/java/q/U.java";
    const BUILD: &str = "buildSrc/src/main/java/q/U.java";
    const NESTED: &str = "build-logic/src/main/java/q/U.java";
    // the last three: what is said in the sources, in `buildSrc` and in the included build
    let cases = [
        ("k/src/main/groovy/p/Any.groovy", [false, false, false]),
        (
            "buildSrc/src/main/groovy/p/Any.groovy",
            [true, false, false],
        ),
        (
            "build-logic/src/main/groovy/p/Any.groovy",
            [false, false, false],
        ),
        (
            "build-logic/buildSrc/src/main/groovy/p/Any.groovy",
            [true, false, false],
        ),
        // no `buildSrc` of Gradle's: a package may have the name
        (
            "k/src/main/groovy/buildSrc/Any.groovy",
            [false, false, false],
        ),
        (
            "k/buildSrc/src/main/groovy/p/Any.groovy",
            [false, false, false],
        ),
    ];
    let user = "package q;\nimport p.T;\nclass U { T t; }\n";
    let texts: [(&[u8], bool); 3] = [
        (b"package p\n\nclass T {}\n", false),
        (b"package p\n\nclass X {}\n", true),
        // one that cannot be told apart
        (b"package p\n\nclass X { def a = '\\160' }\n", false),
    ];
    for (path, seen) in cases {
        for (text, other) in texts {
            let files = [
                ("m/src/main/java/p/T.java", T.as_bytes()),
                (MAIN, user.as_bytes()),
                (BUILD, user.as_bytes()),
                (NESTED, user.as_bytes()),
                ("settings.gradle", b""),
                ("build-logic/settings.gradle", b""),
                (path, text),
            ];
            let mut files = files.map(|(path, text)| (path.to_owned(), text.to_vec()));
            files.sort();
            let users = [MAIN, BUILD, NESTED];
            for order in [[0, 1, 2], [2, 1, 0]] {
                // when: in one view, which keeps what it has said of `p.T`
                let mut world = World::new(files.to_vec());
                let mut says = [false; 3];
                for at in order {
                    let place = last(&world, users[at], "{ T");
                    let answer = world.def(users[at], place, &cache());
                    // `buildSrc` and the included build are builds of their own, so there it is likely (`builds.rs`).
                    says[at] = known(&answer) != Known::No;
                }
                // then
                let text = String::from_utf8_lossy(text);
                assert_eq!(says, seen.map(|seen| seen || other), "{path}: {text}");
            }
        }
    }
}

#[test]
fn should_refuse_an_import_s_proof_when_a_file_of_the_type_s_name_is_still_to_be_read() {
    // given: a view of more files than its open reads, a second `p.T` in the last of them
    let mut files: Vec<(String, Vec<u8>)> = (0..300)
        .map(|i| {
            let text = format!("package a;\nclass F{i} {{}}\n");
            (format!("a/F{i}.java"), text.into_bytes())
        })
        .collect();
    let user = "package q;\nimport p.T;\nimport p.S;\nclass U { T t; S s; }\n";
    files.push(("m/src/main/java/p/T.java".to_owned(), T.into()));
    files.push(("m/src/main/java/p/S.java".to_owned(), S.into()));
    files.push((USER.to_owned(), user.into()));
    files.push((
        "z/T.java".to_owned(),
        "package p;\npublic class T {}\n".into(),
    ));
    let mut world = World::new(files);
    let (t, s) = (last(&world, USER, "{ T"), last(&world, USER, "; S"));
    // when: both are asked at each step of the reading
    let mut between = 0_usize;
    loop {
        let (of_t, of_s) = (world.def(USER, t, &cache()), world.def(USER, s, &cache()));
        // then: `T` is never proved, one `T` read or both
        assert_eq!(of_t.exact(), []);
        // and `S`, whose name no unread file has, is while files are still to be read
        between = between.saturating_add(usize::from(
            of_t.possible().len() == 1 && !of_s.exact().is_empty() && !of_s.complete(),
        ));
        if !world.settle_one() {
            break;
        }
    }
    assert!(between > 0);
}

#[test]
fn should_offer_only_the_type_asked_for_when_one_before_it_in_a_name_may_hold_others() {
    // given: Lombok may add to `A`, so what a name says inside it is no proof, and only a candidate
    let user = "package q;\nimport p.A;\nclass U {\n  A.B b;\n  A.B.C c;\n  A.B.C.D d;\n  A.B.C.X x;\n  A.B.Y.D y;\n}\nclass W { void put(A.B b) {} }\nclass V extends W { void put(A.B b) {} }\n";
    let a = "package p;\n@lombok.Builder public class A {\n  public static class B {\n    public static class C {\n      public static class D {}\n    }\n  }\n}\n";
    let mut world = World::new(vec![
        ("k/src/main/java/q/U.java".to_owned(), user.into()),
        ("m/src/main/java/p/A.java".to_owned(), a.into()),
    ]);
    let mut asked = |text: &str, name: &str| {
        let line = last(&world, USER, text);
        let within = text.rfind(name).unwrap().saturating_add(name.len());
        let back = u32::try_from(text.len().saturating_sub(within)).unwrap();
        let envelope = world.def(USER, line.saturating_sub(back), &cache());
        let lines = envelope.likely_definition().iter();
        let lines: Vec<u32> = lines.map(|hit| hit.location.range.start().line()).collect();
        (envelope.exact().len(), lines)
    };
    // when
    let says = [
        asked("A.B b", "B"),
        asked("A.B.C c", "C"),
        asked("A.B.C.D d", "C"),
        asked("A.B.C.D d", "D"),
        asked("A.B.C.X x", "X"),
        asked("A.B.Y.D y", "Y"),
        asked("A.B.Y.D y", "D"),
    ];
    // then: each its own declaration's line, never that of the type before it
    let none = || (0, vec![]);
    let want = [
        (0, vec![2]),
        (0, vec![3]),
        (0, vec![3]),
        (0, vec![4]),
        none(),
        none(),
        none(),
    ];
    assert_eq!(says, want);
    // when: two methods have a parameter of what is only a candidate
    let at = last(&world, USER, "class W { void put");
    let below = world.impls(USER, at, &cache());
    // then: the one is offered as overriding the other, and not proved to
    assert_eq!((below.exact().len(), below.possible().len()), (0, 1));
}

/// Whether the references of `Base.run` say `complete` in a view of the `java` files and a second one.
fn complete(java: &[(&str, &str)], second: (&str, &str)) -> bool {
    let files = java.iter().chain([&second]);
    let files = files.map(|&(path, text)| (path.to_owned(), text.into()));
    let mut world = World::new(files.collect());
    let at = last(&world, "m/src/main/java/q/Base.java", "void run");
    let envelope = world.refs("m/src/main/java/q/Base.java", at, &cache());
    envelope.complete()
}

#[test]
fn should_not_say_complete_when_a_second_declaration_of_a_supertype_may_lend_the_method() {
    // given: `p.Quiet` of Java says nothing of `run`, and a second one inherits it from `Runnable`, so a build
    // that has the second lets the JDK call `Base.run`; `p.Quiet` is the supertype of a type below, or of `Base`
    let quiet = (
        "m/src/main/java/p/Quiet.java",
        "package p;\npublic interface Quiet {}\n",
    );
    let nested = (
        "m/src/main/java/p/Quiet.java",
        "package p;\npublic class Quiet {\n  public interface In {}\n}\n",
    );
    let base = "package q;\npublic class Base {\n  public void run() {}\n}\n";
    let sub = "m/src/main/java/q/Sub.java";
    let cases = [
        (
            "below",
            vec![
                quiet,
                ("m/src/main/java/q/Base.java", base),
                (
                    sub,
                    "package q;\nimport p.Quiet;\nclass Sub extends Base implements Quiet {}\n",
                ),
            ],
        ),
        (
            "below, a nested type by a static import",
            vec![
                nested,
                ("m/src/main/java/q/Base.java", base),
                (
                    sub,
                    "package q;\nimport static p.Quiet.In;\nclass Sub extends Base implements In {}\n",
                ),
            ],
        ),
        (
            "above",
            vec![
                quiet,
                (
                    "m/src/main/java/q/Base.java",
                    "package q;\nimport p.Quiet;\npublic class Base implements Quiet {\n  public void run() {}\n}\n",
                ),
            ],
        ),
    ];
    let seconds = [
        (
            "k/src/main/java/p/Quiet.java",
            "package p;\npublic interface NAME extends Runnable { interface In extends Runnable {} }\n",
        ),
        (
            "k/src/main/kotlin/p/Any.kt",
            "package p\n\ninterface NAME : Runnable { interface In : Runnable }\n",
        ),
        (
            "k/src/main/groovy/p/Any.groovy",
            "package p\n\ninterface NAME extends Runnable {}\n",
        ),
        (
            "k/src/main/scala/p/Any.scala",
            "package p\n\ntrait NAME extends Runnable\n",
        ),
    ];
    // when: a second file declares `Quiet`, or a type of another name
    let mut wrong = Vec::new();
    for (what, java) in &cases {
        for (path, text) in seconds {
            let says =
                ["Quiet", "Loud"].map(|name| complete(java, (path, &text.replace("NAME", name))));
            if says != [false, true] {
                wrong.push((what, path, says));
            }
        }
    }
    // then
    assert!(wrong.is_empty(), "with a second, and with none: {wrong:?}");
}

#[test]
fn should_not_take_two_methods_for_one_when_a_type_of_the_package_may_shadow_their_parameter_s() {
    // given: `Base` is compiled with `java.util.Date`, and `Sub` among the tests, where a `Date` of the package or of
    // an import on demand is meant: then `Sub.accept` is an overload, and `forEach(new X())` calls `Base.accept`
    // (compiled with javac 21, `q.Date` with Kotlin 2.0.21 and with Groovy 3.0.24, and run)
    const DATES: &str = "import java.util.*;\nimport a.*;\n";
    const BASE: &str = "m/src/main/java/q/Base.java";
    let view = |base: &str, tests: &str, path: &str, text: &[u8]| {
        let java = [
            (
                base.to_owned(),
                format!(
                    "package q;\n{DATES}public class Base {{ public void accept(Date d) {{}} }}\n"
                ),
            ),
            (
                "m/src/main/java/a/A.java".to_owned(),
                "package a;\npublic class A {}\n".to_owned(),
            ),
            // `Sub` reaches `Base` by imports from other packages alone: any unread file refuses one from its own
            (
                "m/src/main/java/r/Mid.java".to_owned(),
                "package r;\nimport q.Base;\npublic class Mid extends Base {}\n".to_owned(),
            ),
            (
                format!("{tests}/q/Sub.java"),
                format!(
                    "package q;\n{DATES}import r.Mid;\npublic class Sub extends Mid {{ public void accept(Date d) {{}} }}\n"
                ),
            ),
            (
                format!("{tests}/q/X.java"),
                "package q;\npublic class X extends Sub implements java.util.function.Consumer<java.util.Date> {}\n"
                    .to_owned(),
            ),
        ];
        let mut files: Vec<_> = java
            .into_iter()
            .map(|(path, text)| (path, text.into_bytes()))
            .collect();
        files.push((path.to_owned(), text.to_vec()));
        World::new(files)
    };
    let (main, test) = ("m/src/main/java", "m/src/test/java");
    // where `Sub` is, what the last file is, whether `Sub.accept` overrides for certain beside it, and whether the
    // references are all
    let cases: [(&str, &str, &[u8], bool, bool); 12] = [
        (
            test,
            "m/src/test/kotlin/q/D.kt",
            b"package q\nclass Date\n",
            false,
            false,
        ),
        (
            test,
            "m/src/test/groovy/q/D.groovy",
            b"package q\nclass Date {}\n",
            false,
            false,
        ),
        (
            test,
            "m/src/test/kotlin/a/D.kt",
            b"package a\nclass Date\n",
            false,
            false,
        ),
        (
            test,
            "m/src/test/java/q/Date.java",
            UNREADABLE,
            false,
            false,
        ),
        (test, "m/src/test/java/q/D.java", UNREADABLE, false, false),
        (
            test,
            "m/src/test/kotlin/q/D.kt",
            b"package q\nclass Data\n",
            true,
            true,
        ),
        (
            test,
            "m/src/test/kotlin/b/D.kt",
            b"package b\nclass Date\n",
            true,
            true,
        ),
        (
            test,
            "m/src/test/java/q/D.java",
            b"package q;\nclass D {}\n",
            true,
            true,
        ),
        // only the build's own scripts see what `buildSrc` declares
        (
            test,
            "buildSrc/src/main/groovy/q/D.groovy",
            b"package q\nclass Date {}\n",
            true,
            true,
        ),
        (
            "buildSrc/src/test/java",
            "buildSrc/src/main/groovy/q/D.groovy",
            b"package q\nclass Date {}\n",
            false,
            false,
        ),
        // the files of one directory are compiled together
        (
            main,
            "m/src/test/kotlin/q/D.kt",
            b"package q\nclass Date\n",
            true,
            true,
        ),
        (main, "m/src/test/java/q/D.java", UNREADABLE, true, false),
    ];
    for (tests, path, text, overrides, all) in cases {
        let mut world = view(BASE, tests, path, text);
        let at = last(&world, BASE, "void accept");
        // when
        let implementations = world.impls(BASE, at, &cache());
        let references = world.refs(BASE, at, &cache());
        // then
        let says = (!implementations.exact().is_empty(), references.complete());
        let text = String::from_utf8_lossy(text);
        assert_eq!(says, (overrides, all), "below in {tests}, {path}: {text}");
    }
    // when: only the overridden method's file is one that sees the other `Date`, inside one build: `k` has no settings file, so
    // its `buildSrc` is no build of its own, and is still build logic. Then the same with a file of a plain module, which sees
    // no more than the class below it
    let date = "buildSrc/src/main/groovy/q/D.groovy";
    for (base, want) in [
        ("k/buildSrc/src/main/java/q/Base.java", [false, true]),
        ("k/src/main/java/q/Base.java", [true, true]),
    ] {
        let overrides =
            [b"package q\nclass Date {}\n", b"package q\nclass Data {}\n"].map(|text| {
                let mut world = view(base, test, date, text);
                let at = last(&world, base, "void accept");
                !world.impls(base, at, &cache()).exact().is_empty()
            });
        // then
        assert_eq!(overrides, want, "{base}");
    }
}
