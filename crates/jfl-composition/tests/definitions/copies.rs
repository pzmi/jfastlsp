//! What makes an import likely inside one build (PREC-26): a JAR in a cache of this machine that has a class of the name, or
//! may have; Gradle's own API; a declaring file below `resources`. And what rests on the lists of `Enum`'s and `Record`'s
//! members. No build is asked, and no answer is better for a JAR.

use std::sync::Arc;

use jfl_application::QueryCache;
use jfl_application::library_names::{LibraryNames, LibraryReader, Names, RunCaps, Wanted};
use jfl_domain::{Envelope, FileUri, IncompleteReason, Premise};
use jfl_testkit::contracts::library_indexer::ClassFile;
use jfl_testkit::exec::{InlinePool, block_on};
use jfl_testkit::fakes::library_files::MemoryLibraryFiles;
use jfl_testkit::fakes::library_indexer::{TextIndexer, text};

use super::given::World;
use super::layout::{Known, known, last};

/// The repository's own type, and what uses it in another module of the same build.
const T: &str = "package p;\npublic class T {\n  public static int f() { return 1; }\n  public static final int K = 1;\n  public void m() {}\n  public static class In {}\n}\n";
const LIB: &str = "lib/src/main/java/p/T.java";
const USER: &str = "s/src/main/java/q/U.java";
const IMPORTS: &str = "package q;\nimport p.T;\nclass U { T t; }\n";

const fn class(entry: &'static str, name: &'static str) -> ClassFile {
    ClassFile {
        entry,
        name,
        supertypes: &["java/lang/Object"],
        fields: &[],
        methods: &[],
        types: &[],
    }
}

const SAME: ClassFile = class("p/T.class", "p/T");
const MEMBER: ClassFile = class("p/T$In.class", "p/T$In");
const BESIDE: ClassFile = class("p/Other.class", "p/Other");
const ELSEWHERE: ClassFile = class("x/T.class", "x/T");

fn world(files: &[(&str, &str)]) -> World {
    let files = files.iter();
    World::new(
        files
            .map(|(path, text)| ((*path).to_owned(), text.as_bytes().to_vec()))
            .collect(),
    )
}

/// What a cache with a JAR of each of `jars` says to a view that has the package `p`.
fn jars(jars: &[&[ClassFile]]) -> LibraryNames {
    let texts: Vec<String> = jars.iter().map(|classes| text(classes)).collect();
    let texts: Vec<&[u8]> = texts.iter().map(String::as_bytes).collect();
    read(&texts, RunCaps::default())
}

fn read(jars: &[&[u8]], caps: RunCaps) -> LibraryNames {
    let root = FileUri::from_path("/cache").unwrap();
    let files = MemoryLibraryFiles::default();
    for (n, jar) in jars.iter().enumerate() {
        files.write(&root, &format!("{n}/a.jar"), jar);
    }
    let mut reader = LibraryReader::new(files, TextIndexer, vec![root]).with_caps(caps);
    let packages: Names = ["p", "q"].map(Box::from).into();
    let wanted = Wanted {
        packages,
        ..Wanted::default()
    };
    block_on(reader.read(&InlinePool, wanted)).unwrap()
}

fn cache() -> QueryCache {
    QueryCache::new(jfl_composition::languages::resolvers())
}

fn knowing(names: LibraryNames) -> QueryCache {
    let cache = cache();
    cache.set_libraries(Arc::new(names));
    cache
}

fn def(world: &mut World, path: &str, at: &str, cache: &QueryCache) -> Envelope {
    let at = last(world, path, at);
    world.def(path, at, cache)
}

/// Whether `answer` says that it waits for `premise`.
fn waits(answer: &Envelope, premise: Premise) -> bool {
    let why = IncompleteReason::TargetUnconfirmed(premise);
    answer.incomplete_because().contains(&why)
}

#[test]
fn should_know_a_type_as_likely_when_a_cached_jar_has_a_class_of_its_name() {
    // given: each way in that proves something with no JAR
    let cases = [
        ("an import", IMPORTS, "{ T"),
        ("the import itself", IMPORTS, "import p.T"),
        (
            "a static import of a method",
            "package q;\nimport static p.T.f;\nclass U { int x = f(); }\n",
            "= f",
        ),
        (
            "a static import of a field",
            "package q;\nimport static p.T.K;\nclass U { int x = K; }\n",
            "= K",
        ),
        (
            "what a supertype has",
            "package q;\nimport p.T;\nclass U extends T { void h() { m(); } }\n",
            "{ m",
        ),
        (
            "what a value's type has",
            "package q;\nimport p.T;\nclass U { void h(T t) { t.m(); } }\n",
            "t.m",
        ),
    ];
    for (what, text, at) in cases {
        let mut world = world(&[(LIB, T), (USER, text), ("settings.gradle", "")]);
        // when
        let none = def(&mut world, USER, at, &cache());
        let lacks = jars(&[&[BESIDE], &[ELSEWHERE]]);
        let lacks = def(&mut world, USER, at, &knowing(lacks));
        let has = def(&mut world, USER, at, &knowing(jars(&[&[BESIDE], &[SAME]])));
        // then: the same place, and the answer says what it waits for
        assert_eq!(known(&none), Known::Proved, "{what}: {none:?}");
        assert_eq!(known(&lacks), Known::Proved, "{what}: {lacks:?}");
        assert_eq!(known(&has), Known::Likely, "{what}: {has:?}");
        assert!(waits(&has, Premise::NoCopy), "{what}: {has:?}");
        assert!(none.complete() && !has.complete(), "{what}");
        assert_eq!(
            none.exact()[0].range,
            has.possible()[0].location.range,
            "{what}"
        );
    }
}

#[test]
fn should_prove_nothing_more_when_a_cached_jar_has_a_class_of_the_name() {
    // given: ways in that prove nothing with no JAR
    for (text, at) in [
        ("package q;\nclass U { p.T t; }\n", "p.T"),
        ("package q;\nimport p.*;\nclass U { T t; }\n", "{ T"),
        (
            "package q;\nimport static p.T.*;\nclass U { int x = f(); }\n",
            "= f",
        ),
        ("package q;\nimport p.T;\nclass U { T.In t; }\n", "T.In"),
    ] {
        let mut world = world(&[(LIB, T), (USER, text), ("settings.gradle", "")]);
        // when
        let has = def(&mut world, USER, at, &knowing(jars(&[&[SAME, MEMBER]])));
        // then
        assert_ne!(known(&has), Known::Proved, "{text}: {has:?}");
        assert!(!has.complete(), "{text}");
    }
}

#[test]
fn should_know_what_a_class_file_name_stands_for_when_it_has_a_sign_in_it() {
    // given: a JAR with the member type's file alone
    let mut world = world(&[(LIB, T), (USER, IMPORTS)]);
    // when
    let answer = def(&mut world, USER, "{ T", &knowing(jars(&[&[MEMBER]])));
    // then: the class it is in was there
    assert_eq!(known(&answer), Known::Likely, "{answer:?}");
}

#[test]
fn should_keep_a_proof_when_the_two_files_are_compiled_together() {
    // given: a JAR with the name, and a use in the same source root; then in another, and in a root that is not named so
    let cases = [
        ("lib/src/main/java/q/U.java", LIB, Known::Proved),
        ("lib/src/it/java/q/U.java", LIB, Known::Likely),
        ("q/U.java", "p/T.java", Known::Proved),
        ("a/b/U.java", "a/c/T.java", Known::Likely),
    ];
    for (user, lib, want) in cases {
        let mut world = world(&[(lib, T), (user, IMPORTS)]);
        // when
        let answer = def(&mut world, user, "{ T", &knowing(jars(&[&[SAME]])));
        // then
        assert_eq!(known(&answer), want, "{user}: {answer:?}");
    }
}

#[test]
fn should_know_a_type_as_likely_when_a_jar_may_have_it_that_is_not_read() {
    // given: no run yet; a JAR that is none; one over its share once its packages are known
    let own = text(&[SAME]);
    let short = RunCaps {
        names_of_jar: 100,
        ..RunCaps::default()
    };
    let (yet, not) = (Premise::AwaitedJars, Premise::UnreadJars);
    for (what, names, premise) in [
        ("no run ended", LibraryNames::awaited(), yet),
        ("no JAR", read(&[b"none"], RunCaps::default()), not),
        ("over its share", read(&[own.as_bytes()], short), not),
    ] {
        let mut world = world(&[(LIB, T), (USER, IMPORTS)]);
        // when
        let answer = def(&mut world, USER, "{ T", &knowing(names));
        // then
        assert_eq!(known(&answer), Known::Likely, "{what}: {answer:?}");
        assert!(waits(&answer, premise), "{what}: {answer:?}");
        assert!(
            !waits(&answer, if premise == yet { not } else { yet }),
            "{what}"
        );
    }
}

#[test]
fn should_follow_a_later_look_when_the_view_stays_the_same() {
    // given: one view and one cache of queries, with no file changed between the answers
    let mut world = world(&[(LIB, T), (USER, IMPORTS)]);
    let cache = knowing(LibraryNames::awaited());
    let mut got = Vec::new();
    // when
    got.push(known(&def(&mut world, USER, "{ T", &cache)));
    for found in [&[BESIDE][..], &[SAME], &[BESIDE]] {
        cache.set_libraries(Arc::new(jars(&[found])));
        got.push(known(&def(&mut world, USER, "{ T", &cache)));
    }
    // then
    let want = [Known::Likely, Known::Proved, Known::Likely, Known::Proved];
    assert_eq!(got, want);
}

#[test]
fn should_know_a_type_as_likely_when_its_file_is_below_resources() {
    // given: where the file is, its package, and where it is used from
    let below = "lib/src/test/resources/x/p/T.java";
    let inside = "lib/src/test/resources/a/src/main/java/p/T.java";
    let cases = [
        (below, "p", USER, Known::Likely),
        (
            below,
            "p",
            "lib/src/test/resources/x/q/U.java",
            Known::Likely,
        ),
        (below, "resources.x.p", USER, Known::Likely),
        ("resources/p/T.java", "p", USER, Known::Likely),
        (
            "src/src/test/resources/T.java",
            "resources",
            USER,
            Known::Likely,
        ),
        (inside, "p", USER, Known::Likely),
        // a package of the name, below a directory of sources and below one that is not known to be
        (
            "lib/src/main/java/p/resources/T.java",
            "p.resources",
            USER,
            Known::Proved,
        ),
        (
            "src/main/java/resources/T.java",
            "resources",
            USER,
            Known::Proved,
        ),
        (
            "lib/main/resources/T.java",
            "resources",
            USER,
            Known::Likely,
        ),
        // the directories are not the package's
        (
            "lib/src/main/java/resources/p/T.java",
            "p",
            USER,
            Known::Likely,
        ),
        (
            "lib/src/main/java/resourcesx/p/T.java",
            "p",
            USER,
            Known::Proved,
        ),
    ];
    for (lib, package, user, want) in cases {
        let text = T.replace("package p", &format!("package {package}"));
        let imports = IMPORTS.replace("p.T", &format!("{package}.T"));
        let mut one = world(&[(lib, text.as_str()), (user, imports.as_str())]);
        // when
        let answer = def(&mut one, user, "{ T", &cache());
        // then
        assert_eq!(known(&answer), want, "{lib}: {answer:?}");
        let says = waits(&answer, Premise::Resources);
        assert_eq!(says, want == Known::Likely, "{lib}: {answer:?}");
    }
    // and a file beside it, which is compiled with it or not at all, has no import
    let beside = "lib/src/test/resources/x/p/U.java";
    let mut one = world(&[(below, T), (beside, "package p;\nclass U { T t; }\n")]);
    let answer = def(&mut one, beside, "{ T", &cache());
    assert_eq!(known(&answer), Known::Proved, "{answer:?}");
}

#[test]
fn should_know_a_type_as_likely_when_gradle_s_own_api_may_have_it() {
    // given: a name space of Gradle's, a package that it brings along, and one that only begins as one does
    for (package, want) in [
        ("org.gradle.api.later", Known::Likely),
        ("groovy.lang", Known::Likely),
        ("org.slf4j", Known::Likely),
        ("org.gradlex", Known::Proved),
        ("org.slf4j.later", Known::Proved),
    ] {
        let lib = format!("lib/src/main/java/{}/T.java", package.replace('.', "/"));
        let text = T.replace("package p", &format!("package {package}"));
        let user = IMPORTS.replace("p.T", &format!("{package}.T"));
        let mut world = world(&[(lib.as_str(), text.as_str()), (USER, user.as_str())]);
        // when
        let answer = def(&mut world, USER, "{ T", &cache());
        // then
        assert_eq!(known(&answer), want, "{package}: {answer:?}");
        let says = waits(&answer, Premise::GradleApi);
        assert_eq!(says, want == Known::Likely, "{package}: {answer:?}");
    }
}

#[test]
fn should_know_a_name_as_likely_when_a_later_enum_or_record_may_have_it() {
    // given: a name that the enclosing type has, used in an `enum`, a `record` and a class
    let user = "p/U.java";
    let around = |inner: &str| {
        format!(
            "package p;\nclass U {{\n  static int own() {{ return 1; }}\n  static int k;\n  static class In {{}}\n  {inner}\n}}\n"
        )
    };
    let bodies = [
        ("int x() { return own(); }", "return own"),
        ("int x() { return k; }", "return k"),
        ("In x() { return null; }", " In"),
    ];
    for (body, at) in bodies {
        for (header, want) in [
            ("enum E { A; ", Known::Likely),
            ("record R(int a) { ", Known::Likely),
            ("static class C { ", Known::Proved),
        ] {
            let text = around(&format!("{header}{body} }}"));
            let mut world = world(&[(user, text.as_str())]);
            // when
            let answer = def(&mut world, user, at, &cache());
            // then
            assert_eq!(known(&answer), want, "{text}: {answer:?}");
            let says = waits(&answer, Premise::JdkMembers);
            assert_eq!(says, want == Known::Likely, "{text}: {answer:?}");
        }
    }
}

#[test]
fn should_keep_a_proof_when_an_enum_or_a_record_declares_the_field_or_the_type_itself() {
    // given: what hides whatever the supertype has, by javac as well, and a method, which does not
    let cases = [
        (
            "enum E { A; int k; int x() { return k; } }",
            "return k",
            Known::Proved,
        ),
        (
            "enum E { A, B; E x() { return A; } }",
            "return A",
            Known::Proved,
        ),
        (
            "enum E { A; class In {} In x() { return null; } }",
            " In",
            Known::Proved,
        ),
        (
            "record R(int k) { int x() { return k; } }",
            "return k",
            Known::Proved,
        ),
        (
            "enum E { A; int o() { return 1; } int x() { return o(); } }",
            "return o",
            Known::Likely,
        ),
        (
            "record R(int a) { int o() { return 1; } int x() { return o(); } }",
            "return o",
            Known::Likely,
        ),
    ];
    for (body, at, want) in cases {
        let path = if body.starts_with("enum") {
            "p/E.java"
        } else {
            "p/R.java"
        };
        let text = format!("package p;\n{body}\n");
        let mut world = world(&[(path, text.as_str())]);
        // when
        let answer = def(&mut world, path, at, &cache());
        // then
        assert_eq!(known(&answer), want, "{text}: {answer:?}");
    }
}

/// A later `Enum` that has the method too changes no list: whoever calls it writes its name, and each place in the view that
/// writes the name with that many arguments is in the list, whatever it is called on.
#[test]
fn should_keep_a_list_complete_when_a_later_enum_or_record_may_have_the_method() {
    // given: a method of each, called on the type itself and on what every type of its kind extends
    let user = "package p;\nclass U {\n  void a(E e, R r) { e.size(); r.size(); }\n  void b(Enum<?> e, Record r) { e.size(); r.size(); }\n}\n";
    let files = [
        (
            "p/E.java",
            "package p;\nenum E { A; int size() { return 1; } }\n",
        ),
        (
            "p/R.java",
            "package p;\nrecord R(int a) { int size() { return 1; } }\n",
        ),
        ("p/U.java", user),
    ];
    for path in ["p/E.java", "p/R.java"] {
        let mut world = world(&files);
        let at = last(&world, path, "int size");
        // when
        let list = world.refs(path, at, &cache());
        // then
        assert!(list.complete(), "{path}: {list:?}");
        let places = list.exact().len() + list.possible().len();
        assert_eq!(places, 4, "{path}: {list:?}");
    }
}

#[test]
fn should_list_a_use_as_possible_when_it_may_mean_a_jar_s_class() {
    // given
    let mut world = world(&[(LIB, T), (USER, IMPORTS)]);
    let at = last(&world, LIB, "class T");
    // when
    let none = world.refs(LIB, at, &cache());
    let has = world.refs(LIB, at, &knowing(jars(&[&[SAME]])));
    // then: the same places, none of them proved
    assert_eq!(
        (none.exact().len(), none.possible().len()),
        (2, 0),
        "{none:?}"
    );
    assert_eq!((has.exact().len(), has.possible().len()), (0, 2), "{has:?}");
}

#[test]
fn should_lead_to_the_field_when_the_class_of_a_generated_accessor_is_likely() {
    // given: a getter and a builder that Lombok writes, called from another source root, and a JAR with the class
    let class = "package p;\nimport lombok.Builder;\nimport lombok.Getter;\n@Builder\npublic class T { @Getter private int n; }\n";
    let user = "package q;\nimport p.T;\nclass U {\n  int get(T t) { return t.getN(); }\n  T make() { return T.builder().n(1).build(); }\n}\n";
    let mut world = world(&[(LIB, class), (USER, user)]);
    let field = last(&world, LIB, "n;");
    let copy = knowing(jars(&[&[SAME]]));
    for call in ["getN", "().n"] {
        let at = last(&world, USER, call);
        // when
        let [without, with] = [&cache(), &copy].map(|cache| world.def(USER, at, cache));
        // then: the same field, and what its class waits for
        let places = |of: &Envelope| -> Vec<_> {
            let led = of.possible().iter();
            led.map(|hit| (hit.location.clone(), hit.why.reason()))
                .collect()
        };
        assert_eq!(places(&with), places(&without), "{call}: {with:?}");
        assert_eq!(places(&with).len(), 1, "{call}: {with:?}");
        let says = |of: &Envelope| {
            of.possible()
                .iter()
                .any(|hit| hit.why.to_string().contains(Premise::NoCopy.text()))
        };
        assert_eq!([says(&without), says(&with)], [false, true], "{call}");
    }
    let listed = [&cache(), &copy].map(|cache| {
        let list = world.refs(LIB, field, cache);
        let calls = list.possible().iter();
        calls
            .filter(|hit| hit.location.uri.path().ends_with(USER))
            .count()
    });
    assert_eq!(listed, [2, 2]);
}

#[test]
fn should_name_the_premise_when_a_field_is_among_the_implementations_of_a_method() {
    // given: a class inherits from another source root the getter that takes the place of a method, and a JAR has that class above it
    let above = "package p;\nimport lombok.Getter;\npublic class T { @Getter private int n; }\n";
    let user =
        "package q;\nimport p.T;\ninterface Q { int getN(); }\nclass U extends T implements Q {}\n";
    let mut world = world(&[(LIB, above), (USER, user)]);
    let at = last(&world, USER, "getN");
    let copy = knowing(jars(&[&[SAME]]));
    // when
    let [without, with] = [&cache(), &copy].map(|cache| world.impls(USER, at, cache));
    // then: the same field, and what it waits for
    let said = |of: &Envelope| -> Vec<_> {
        let fields = of.possible().iter();
        let fields = fields.filter(|hit| hit.location.uri.path().ends_with(LIB));
        fields
            .map(|hit| hit.why.to_string().contains(Premise::NoCopy.text()))
            .collect()
    };
    assert_eq!([said(&without), said(&with)], [[false], [true]], "{with:?}");
}
