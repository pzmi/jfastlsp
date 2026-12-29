//! Implementations over this crate's indexer (LSP-03; plan §2.2): its summaries for the closure,
//! its parse for the proofs of each supertype clause. A subtype is `exact` only when each edge of
//! its chain is proved (a simple name bound by the allowlist's `TypeInHeader`); one bound through
//! its package in another directory, which nothing proves before the project model, stays `possible`.

use jfl_application::QueryCache;
use jfl_domain::Envelope;

use super::given::World;

/// `(file, line)` of each location, 0-based.
fn places(locations: impl Iterator<Item = jfl_domain::Location>) -> Vec<(String, u32)> {
    let mut out: Vec<(String, u32)> = locations
        .map(|l| {
            let path = l.uri.path();
            let file = path.split_once("/m/").map_or(path, |(_, rest)| rest);
            (file.to_owned(), l.range.start().line())
        })
        .collect();
    out.sort();
    out
}

fn exact(envelope: &Envelope) -> Vec<(String, u32)> {
    places(envelope.exact().iter().cloned())
}

fn possible(envelope: &Envelope) -> Vec<(String, u32)> {
    places(envelope.possible().iter().map(|p| p.location.clone()))
}

fn file(path: &str, text: &str) -> (String, Vec<u8>) {
    (path.to_owned(), text.as_bytes().to_vec())
}

/// An interface implemented through imports and beside the file (proved), through the package in another
/// directory (not proved), by a subclass of an implementation and by an anonymous class.
fn shapes() -> World {
    World::new(vec![
        file(
            "a/Shape.java",
            "package a;\n\npublic interface Shape {\n    double area();\n}\n",
        ),
        file(
            "b/Circle.java",
            "package b;\n\nimport a.Shape;\n\npublic class Circle implements Shape {\n    public double area() { return 1; }\n}\n",
        ),
        file(
            "b/Big.java",
            "package b;\n\nclass Big extends Circle {\n    public double area() { return 2; }\n}\n",
        ),
        file(
            "test/b/Far.java",
            "package b;\n\nclass Far extends Circle {\n    public double area() { return 5; }\n}\n",
        ),
        file(
            "c/Square.java",
            "package c;\n\nimport a.Shape;\n\nclass Square implements Shape {\n    public double area() { return 0; }\n\n    static double area(int side) { return side; }\n}\n",
        ),
        file(
            "d/Ring.java",
            "package d;\n\nimport b.Circle;\n\nclass Ring extends Circle {\n    public double area() { return 3; }\n}\n",
        ),
        file(
            "c/Use.java",
            "package c;\n\nimport a.Shape;\nimport b.Circle;\n\nclass Use {\n    Shape one = new Shape() {\n        public double area() { return 4; }\n    };\n    Circle two = new Circle();\n}\n",
        ),
    ])
}

#[test]
fn should_prove_each_subtype_whose_chain_is_imported_or_beside_it_when_a_type_s_implementations_are_asked()
 {
    // given
    let mut world = shapes();
    let offset = u32::try_from(world.text("a/Shape.java").find("Shape {").unwrap()).unwrap();

    // when
    let envelope = world.impls(
        "a/Shape.java",
        offset,
        &QueryCache::new(jfl_composition::languages::resolvers()),
    );

    // then: Far extends Circle through its package from another directory, which nothing proves; the
    // anonymous class is a candidate; `new Circle()` opens no body
    assert_eq!(
        exact(&envelope),
        [
            ("b/Big.java".to_owned(), 2),
            ("b/Circle.java".to_owned(), 4),
            ("c/Square.java".to_owned(), 4),
            ("d/Ring.java".to_owned(), 4),
        ]
    );
    assert_eq!(
        possible(&envelope),
        [
            ("c/Use.java".to_owned(), 6),
            ("test/b/Far.java".to_owned(), 2)
        ]
    );
}

#[test]
fn should_prove_each_override_of_a_proved_subtype_when_a_method_s_implementations_are_asked() {
    // given
    let mut world = shapes();
    let offset = u32::try_from(world.text("a/Shape.java").find("area").unwrap()).unwrap();

    // when
    let envelope = world.impls(
        "a/Shape.java",
        offset,
        &QueryCache::new(jfl_composition::languages::resolvers()),
    );

    // then: the static `area(int)` takes another parameter count and is not listed
    assert_eq!(
        exact(&envelope),
        [
            ("b/Big.java".to_owned(), 3),
            ("b/Circle.java".to_owned(), 5),
            ("c/Square.java".to_owned(), 5),
            ("d/Ring.java".to_owned(), 5),
        ]
    );
    assert_eq!(
        possible(&envelope),
        [
            ("c/Use.java".to_owned(), 6),
            ("test/b/Far.java".to_owned(), 3)
        ]
    );
}

#[test]
fn should_prove_a_subtype_when_its_header_names_the_type_beside_it_and_not_its_own_member() {
    // given: shop's HSub extends the top-level HBase of its package and declares a member HBase
    let mut world = World::shop();
    let path = "src/main/java/com/acme/probe2/HBase.java";
    let offset = u32::try_from(world.text(path).find("HBase {").unwrap()).unwrap();

    // when
    let envelope = world.impls(
        path,
        offset,
        &QueryCache::new(jfl_composition::languages::resolvers()),
    );

    // then: a header's scope is outside the body
    assert!(envelope.possible().is_empty());
    assert_eq!(
        exact(&envelope),
        [("src/main/java/com/acme/probe2/HSub.java".to_owned(), 3)]
    );
}

#[test]
fn should_list_the_override_when_a_method_overrides_another_by_its_erasure() {
    // given: a call of either may be of the one above (PREC-15), and what runs is the one below all the same
    let mut world = World::new(vec![
        file(
            "a/B.java",
            "package a;\n\npublic class B<T> {\n    public void f(T v) {}\n}\n",
        ),
        file(
            "a/S.java",
            "package a;\n\npublic class S<T> extends B<T> {\n    public void f(Object v) {}\n}\n",
        ),
    ]);

    for (path, implemented) in [("a/B.java", true), ("a/S.java", false)] {
        // when
        let offset = u32::try_from(world.text(path).find("f(").unwrap()).unwrap();
        let envelope = world.impls(
            path,
            offset,
            &QueryCache::new(jfl_composition::languages::resolvers()),
        );

        // then
        let below = [("a/S.java".to_owned(), 3)];
        assert_eq!(
            exact(&envelope),
            if implemented { &below[..] } else { &[] },
            "{path}"
        );
        assert_eq!(possible(&envelope), [], "{path}");
        assert!(envelope.complete(), "{path}");
    }
}

/// `Shape`, implemented only by classes the summary leaves out: a local class, a local record and
/// a local class extending the first, in a method body.
fn locals() -> World {
    World::new(vec![
        file(
            "a/Shape.java",
            "package a;\n\npublic interface Shape {\n    double area();\n}\n",
        ),
        file(
            "a/Host.java",
            "package a;\n\nclass Host {\n    void m(Shape given) {\n        class Local implements Shape {\n            public double area() { return 1; }\n        }\n        record Unit(int s) implements Shape {\n            public double area() { return s; }\n        }\n        class Deeper extends Local {}\n    }\n}\n",
        ),
    ])
}

#[test]
fn should_list_each_local_class_when_a_type_s_implementations_are_asked() {
    // given
    let mut world = locals();
    let offset = u32::try_from(world.text("a/Shape.java").find("Shape {").unwrap()).unwrap();

    // when
    let envelope = world.impls(
        "a/Shape.java",
        offset,
        &QueryCache::new(jfl_composition::languages::resolvers()),
    );

    // then: the local class, the local record and the local class below the first, by name;
    // the parameter's type is no class
    assert!(envelope.exact().is_empty());
    assert_eq!(
        possible(&envelope),
        [
            ("a/Host.java".to_owned(), 4),
            ("a/Host.java".to_owned(), 7),
            ("a/Host.java".to_owned(), 10),
        ]
    );
}

#[test]
fn should_list_each_local_class_when_a_method_s_implementations_are_asked() {
    // given
    let mut world = locals();
    let offset = u32::try_from(world.text("a/Shape.java").find("area").unwrap()).unwrap();

    // when
    let envelope = world.impls(
        "a/Shape.java",
        offset,
        &QueryCache::new(jfl_composition::languages::resolvers()),
    );

    // then: the classes stand for their members, which the summary does not hold
    assert!(envelope.exact().is_empty());
    assert_eq!(
        possible(&envelope),
        [
            ("a/Host.java".to_owned(), 4),
            ("a/Host.java".to_owned(), 7),
            ("a/Host.java".to_owned(), 10),
        ]
    );
}

/// `Shape`, implemented by local classes the summary leaves out, in a method and in a lambda
/// body, each written in a shape a plain reading of the text misses.
fn locals_written(host: &str) -> World {
    World::new(vec![
        file(
            "a/Shape.java",
            "package a;\n\npublic interface Shape {\n    double area();\n}\n",
        ),
        file("a/Base.java", "package a;\n\nclass Base {}\n"),
        file("a/Ann.java", "package a;\n\n@interface Ann {}\n"),
        file("a/Host.java", host),
    ])
}

/// Asks `world` for the implementations of `Shape` and of `Shape#area`.
fn shape_and_area(world: &mut World) -> [Envelope; 2] {
    let text = world.text("a/Shape.java");
    let at_type = u32::try_from(text.find("Shape {").unwrap()).unwrap();
    let at_method = u32::try_from(text.find("area").unwrap()).unwrap();
    [
        world.impls(
            "a/Shape.java",
            at_type,
            &QueryCache::new(jfl_composition::languages::resolvers()),
        ),
        world.impls(
            "a/Shape.java",
            at_method,
            &QueryCache::new(jfl_composition::languages::resolvers()),
        ),
    ]
}

#[test]
fn should_list_each_local_class_when_its_clause_has_an_extends_a_comment_or_an_annotation() {
    // given: `extends … implements` in a method and in a lambda, a line comment before and
    // after `implements`, a qualified type annotation
    let mut world = locals_written(
        "package a;\n\nclass Host {\n    void m() {\n        class L1 extends Base implements Shape {\n            public double area() { return 1; }\n        }\n        Runnable r = () -> {\n            class L2 extends Base implements Shape { public double area() { return 2; } }\n        };\n        class L3 // a local shape\n            implements Shape { public double area() { return 3; } }\n        class L4 implements\n            // the one\n            Shape { public double area() { return 4; } }\n        class L5 implements @a.Ann Shape { public double area() { return 5; } }\n    }\n}\n",
    );

    // when
    let answers = shape_and_area(&mut world);

    // then: each local class by its name, for the type and for its method, and complete
    for envelope in &answers {
        assert!(envelope.exact().is_empty());
        assert_eq!(
            possible(envelope),
            [4, 8, 10, 12, 15].map(|line| ("a/Host.java".to_owned(), line))
        );
        assert!(envelope.complete(), "{:?}", envelope.incomplete_because());
    }
}

#[test]
fn should_follow_every_local_class_of_the_file_when_a_clause_is_not_plain() {
    // given: the review's probe (a comment in the clause, then a class below it), and a clause
    // the reader does not follow (an annotated `extends` type) with a class below it
    let mut world = locals_written(
        "package a;\n\nclass Host {\n    void m() {\n        class Local implements /* c */ Shape {\n            public double area() { return 1; }\n        }\n        class Deeper extends Local {\n            public double area() { return 2; }\n        }\n        class Odd extends @Ann Object implements Shape { public double area() { return 3; } }\n        class Odder extends Odd { public double area() { return 4; } }\n        class Other {}\n        class OtherBelow extends Other {}\n    }\n}\n",
    );

    // when
    let answers = shape_and_area(&mut world);

    // then: `Local` and `Deeper` by name; `Odd`'s use, and every local class below a local
    // class of the file, since that use may be any one's (`OtherBelow` too: a superset)
    for envelope in &answers {
        assert!(envelope.exact().is_empty());
        assert_eq!(
            possible(envelope),
            [4, 7, 10, 11, 13].map(|line| ("a/Host.java".to_owned(), line))
        );
        assert!(envelope.complete(), "{:?}", envelope.incomplete_because());
    }
}

#[test]
fn should_list_a_type_the_summary_holds_once_when_its_clause_is_not_plain() {
    // given: a top-level class whose clause the reader does not follow (an annotated `extends`)
    let mut world = locals_written(
        "package a;\n\nclass Odd extends @Ann Object implements Shape {\n    public double area() { return 1; }\n}\n",
    );

    // when
    let [types, _] = shape_and_area(&mut world);

    // then: once, by its name from the summary, not again at the use in its header
    assert_eq!(exact(&types), [("a/Host.java".to_owned(), 2)]);
    assert!(types.possible().is_empty());
}

#[test]
fn should_withdraw_completeness_when_a_unicode_escape_hides_the_local_classes() {
    // given: a clause the reader does not follow, in a file with a Unicode escape in its code
    let mut world = locals_written(
        "package a;\n\nclass Host {\n    void m() {\n        class Odd extends @Ann Object implements Shape { public double area() { return 3; } }\n        String s = \"\\u0041\";\n        int \\u0061b = 1;\n    }\n}\n",
    );

    // when
    let answers = shape_and_area(&mut world);

    // then: the use is listed, and the answer says its local classes were not followed
    for envelope in &answers {
        assert_eq!(possible(envelope), [("a/Host.java".to_owned(), 4)]);
        assert!(
            envelope
                .incomplete_because()
                .contains(&jfl_domain::IncompleteReason::LocalClassesUnfollowed { files: 1 }),
            "{:?}",
            envelope.incomplete_because()
        );
    }
}

#[test]
fn should_follow_a_local_class_when_a_unicode_escape_opens_the_block_it_is_in() {
    // given: `Host`'s body and an initializer block opened by escapes, a local class in it
    let mut world = locals_written(
        "package a;\n\nclass Host implements Shape \\u007b\n    \\u007b class L extends Shape { public double area() { return 1; } } \\u007d\n    public double area() { return 2; }\n}\n",
    );

    // when
    let answers = shape_and_area(&mut world);

    // then: the use in the block is not taken for one of `Host`'s header, and the file's local
    // classes are said to be unfollowed
    for envelope in &answers {
        assert!(
            envelope
                .incomplete_because()
                .contains(&jfl_domain::IncompleteReason::LocalClassesUnfollowed { files: 1 }),
            "{:?}",
            envelope.incomplete_because()
        );
        assert!(
            possible(envelope).contains(&("a/Host.java".to_owned(), 3)),
            "{:?}",
            possible(envelope)
        );
    }
}

#[test]
fn should_list_an_enum_constant_body_when_the_enum_is_found_below_the_interface() {
    // given: `Op#apply`, implemented by the body of `Ops.PLUS` and by `Ops` itself
    let mut world = World::new(vec![
        file(
            "a/Op.java",
            "package a;\n\npublic interface Op {\n    int apply(int x);\n}\n",
        ),
        file(
            "a/Ops.java",
            "package a;\n\nenum Ops implements Op {\n    PLUS {\n        public int apply(int x) { return x; }\n    },\n    ZERO;\n\n    public int apply(int x) { return 0; }\n}\n",
        ),
    ]);
    let offset = u32::try_from(world.text("a/Op.java").find("apply").unwrap()).unwrap();

    // when
    let envelope = world.impls(
        "a/Op.java",
        offset,
        &QueryCache::new(jfl_composition::languages::resolvers()),
    );

    // then: `PLUS` (a body) and the proved `Ops.apply`; `ZERO` has no body
    assert_eq!(exact(&envelope), [("a/Ops.java".to_owned(), 8)]);
    assert_eq!(possible(&envelope), [("a/Ops.java".to_owned(), 3)]);
}

/// `a.Base` with a `run()` of `access` and `b.Sub`, which imports it, with its own `run()`.
fn across_packages(access: &str) -> World {
    World::new(vec![
        file(
            "a/Base.java",
            &format!("package a;\n\npublic class Base {{\n    {access}void run() {{}}\n}}\n"),
        ),
        file(
            "b/Sub.java",
            &format!(
                "package b;\n\nimport a.Base;\n\npublic class Sub extends Base {{\n    {access}void run() {{}}\n}}\n"
            ),
        ),
    ])
}

#[test]
fn should_never_prove_an_override_of_a_package_private_method_when_the_subtype_is_in_another_package()
 {
    // given: the same pair with `run()` package-private, then protected
    let mut hidden = across_packages("");
    let mut open = across_packages("protected ");
    let at = |world: &World| u32::try_from(world.text("a/Base.java").find("run").unwrap()).unwrap();

    // when
    let at_hidden = at(&hidden);
    let not_inherited = hidden.impls(
        "a/Base.java",
        at_hidden,
        &QueryCache::new(jfl_composition::languages::resolvers()),
    );
    let at_open = at(&open);
    let inherited = open.impls(
        "a/Base.java",
        at_open,
        &QueryCache::new(jfl_composition::languages::resolvers()),
    );

    // then: JLS 8.4.8.1: `b.Sub.run()` does not override a package-private `a.Base.run()`
    assert!(not_inherited.exact().is_empty());
    assert_eq!(possible(&not_inherited), [("b/Sub.java".to_owned(), 5)]);
    assert_eq!(exact(&inherited), [("b/Sub.java".to_owned(), 5)]);
}

/// `shapes` with `extra` files added, and the implementations of `Shape` over it.
fn shape_with(extra: &[(&str, &str)]) -> Envelope {
    let mut world = shapes_plus(extra);
    let offset = u32::try_from(world.text("a/Shape.java").find("Shape {").unwrap()).unwrap();
    world.impls(
        "a/Shape.java",
        offset,
        &QueryCache::new(jfl_composition::languages::resolvers()),
    )
}

fn shapes_plus(extra: &[(&str, &str)]) -> World {
    let mut files: Vec<(String, Vec<u8>)> = shapes().files().to_vec();
    files.extend(extra.iter().map(|(p, t)| file(p, t)));
    files.sort();
    World::new(files)
}

#[test]
fn should_say_why_when_the_implementations_of_a_type_are_not_whole() {
    // given: the same view with, in turn, a second `a.Shape`, a Kotlin file, a file using an
    // annotation processor, and one that does so and implements it
    let shape = "package a;\n\npublic interface Shape {\n    double area();\n}\n";
    let plain = shape_with(&[]);

    // when
    let twice = shape_with(&[("copy/a/Shape.java", shape)]);
    let kotlin = shape_with(&[("k/Tri.kt", "package k\n\nclass Tri : a.Shape\n")]);
    let lombok = shape_with(&[(
        "b/Mapped.java",
        "package b;\n\nimport lombok.Getter;\n\n@Getter\nclass Mapped {\n    int weight;\n}\n",
    )]);
    let lombok_below = shape_with(&[(
        "b/Dot.java",
        "package b;\n\nimport a.Shape;\nimport lombok.Getter;\n\n@Getter\nclass Dot implements Shape {\n    double area;\n}\n",
    )]);

    let broken = shape_with(&[(
        "b/Broken.java",
        "package b;\n\nclass Broken {\n    void f(Shape s {\n    }\n}\n",
    )]);

    // then: each reason alone; a type declared twice proves no subtype
    assert!(plain.complete(), "{:?}", plain.incomplete_because());
    assert!(twice.exact().is_empty());
    assert_eq!(
        twice.incomplete_because(),
        [jfl_domain::IncompleteReason::TargetDeclaredTwice]
    );
    assert_eq!(
        kotlin.incomplete_because(),
        [jfl_domain::IncompleteReason::OtherLanguageSources { files: 1 }]
    );
    assert_eq!(
        broken.incomplete_because(),
        [jfl_domain::IncompleteReason::SyntaxErrors { files: 1 }]
    );
    assert!(lombok.complete(), "{:?}", lombok.incomplete_because());
    assert_eq!(
        lombok_below.incomplete_because(),
        [jfl_domain::IncompleteReason::GeneratedSourcesUnknown { files: 1 }]
    );
}

#[test]
fn should_say_a_file_is_stale_when_it_changed_after_the_pin() {
    // given
    let mut world = shapes();
    let offset = u32::try_from(world.text("a/Shape.java").find("Shape {").unwrap()).unwrap();
    let config = jfl_application::QueryConfig::default();
    let clock = jfl_testkit::fakes::clock::FakeWallClock::at(1_800_000_000);
    let deadline = jfl_application::ClockDeadline::new(&clock, config.references_budget);
    let moved = format!("// moved\n{}", world.text("d/Ring.java"));

    // when: Ring.java is rewritten after the request pinned its generation
    let envelope = world.impls_with(
        "a/Shape.java",
        offset,
        &config,
        &deadline,
        &QueryCache::new(jfl_composition::languages::resolvers()),
        |tree| tree.write("m/d/Ring.java", moved.as_bytes()).unwrap(),
    );

    // then: Ring is left out, and the answer says so
    assert!(!exact(&envelope).contains(&("d/Ring.java".to_owned(), 4)));
    assert_eq!(
        envelope.incomplete_because(),
        [jfl_domain::IncompleteReason::ModuleStale {
            module: jfl_domain::ModuleName::worktree(),
            stale: 1,
        }]
    );
}

#[test]
fn should_say_a_file_with_an_implementation_is_stale_when_it_changed_after_the_pin() {
    // given
    use jfl_application::queries::Missed;
    let mut world = World::new(vec![
        (
            "a/A.java".to_owned(),
            b"package a;\n\npublic interface A {}\n".to_vec(),
        ),
        (
            "a/B.java".to_owned(),
            b"package a;\n\nclass B implements A {}\n".to_vec(),
        ),
    ]);
    let offset = u32::try_from(world.text("a/A.java").find("A {").unwrap()).unwrap();
    let moved = b"// moved\npackage a;\n\nclass B implements A {}\n";

    // when: the file is rewritten after the request pinned its generation, with all the time there is
    let (_, _, below) = world.lists_after(
        "a/A.java",
        offset,
        || After::new(usize::MAX),
        |tree| tree.write("m/a/B.java", moved).unwrap(),
    );

    // then
    assert_eq!(below.missed, Missed::Stale(1));
    assert!(below.envelope.possible().is_empty());
}

#[test]
fn should_list_every_implementation_before_it_proves_one_when_the_deadline_is_near() {
    // given: more subtypes of `a.A` than are read at once, and a file of more local ones than are read
    // between two readings of the deadline
    use jfl_application::queries::Missed;
    let mut files = vec![file("a/A.java", "package a;\n\npublic interface A {}\n")];
    for n in 0..40 {
        let text = format!("package b;\n\nimport a.A;\n\nclass B{n} implements A {{}}\n");
        files.push((format!("b/B{n}.java"), text.into_bytes()));
    }
    let locals: String = (0..70)
        .map(|n| format!("        class L{n} implements A {{}}\n"))
        .collect();
    let host = format!(
        "package c;\n\nimport a.A;\n\nclass Host {{\n    void m() {{\n{locals}    }}\n}}\n"
    );
    files.push(("c/Host.java".to_owned(), host.into_bytes()));
    let mut world = World::new(files);
    let offset = u32::try_from(world.text("a/A.java").find("A {").unwrap()).unwrap();
    let mut listed = |n| {
        let (_, _, found) = world.lists("a/A.java", offset, || After::new(n));
        let envelope = found.envelope;
        let sizes = (envelope.exact().len(), envelope.possible().len());
        (found.missed, sizes)
    };
    let whole = listed(usize::MAX);

    // when: the deadline passes at each reading in turn, until nothing is missed
    let first = (1..10_000)
        .map(&mut listed)
        .find(|(missed, _)| *missed == Missed::Nothing);

    // then: every one is listed, and not one was proved yet
    assert_eq!(whole, (Missed::Nothing, (40, 70)));
    assert_eq!(first, Some((Missed::Nothing, (0, 110))));
}

#[test]
fn should_list_what_writes_its_name_as_possible_when_the_type_is_declared_outside_the_index() {
    // given: a type that names `Comparator`, one below it, an anonymous one; and `Closeable`, which nothing
    // implements
    use jfl_application::queries::Missed;
    let mut world = World::new(vec![
        file(
            "a/Task.java",
            "package a;\n\nimport java.io.Closeable;\nimport java.util.Comparator;\n\nabstract class Task implements Comparator<Task> {\n    Closeable open;\n    Comparator<Task> by = new Comparator<>() {};\n}\n",
        ),
        file("a/Sub.java", "package a;\n\nclass Sub extends Task {}\n"),
    ]);
    let at = |world: &World<_>, name: &str| {
        u32::try_from(world.text("a/Task.java").find(name).unwrap()).unwrap()
    };
    let (comparator, closeable) = (at(&world, "Comparator<"), at(&world, "Closeable open"));
    let unlimited = || After::new(usize::MAX);

    // when
    let (_, _, below) = world.lists("a/Task.java", comparator, unlimited);
    let (_, _, none) = world.lists("a/Task.java", closeable, unlimited);

    // then: possible ones and why the list may lack some; and never an empty list that looks whole
    let envelope = below.envelope;
    assert_eq!(below.missed, Missed::Nothing);
    assert_eq!((envelope.exact().len(), envelope.possible().len()), (0, 3));
    assert_eq!(
        envelope.incomplete_because(),
        [jfl_domain::IncompleteReason::TargetUnresolved]
    );
    assert_eq!(none.missed, Missed::NotDeclared);
}

#[test]
fn should_say_capped_when_more_subtypes_creations_or_local_classes_match_than_the_limit() {
    // given: four named subtypes of `Shape`; then three anonymous ones and no named one; then a
    // local class with two local classes below it
    let mut named = shapes();
    let mut anonymous = World::new(vec![
        file(
            "a/Shape.java",
            "package a;\n\npublic interface Shape {\n    double area();\n}\n",
        ),
        file(
            "a/Use.java",
            "package a;\n\nclass Use {\n    Object one = new Shape() { public double area() { return 1; } };\n    Object two = new Shape() { public double area() { return 2; } };\n    Object three = new Shape() { public double area() { return 3; } };\n}\n",
        ),
    ]);
    let config = jfl_application::QueryConfig {
        references_limit: 2,
        ..jfl_application::QueryConfig::default()
    };
    let clock = jfl_testkit::fakes::clock::FakeWallClock::at(1_800_000_000);
    let deadline = jfl_application::ClockDeadline::new(&clock, config.references_budget);
    let at =
        |world: &World| u32::try_from(world.text("a/Shape.java").find("Shape {").unwrap()).unwrap();

    // when
    let at_named = at(&named);
    let types = named.impls_with(
        "a/Shape.java",
        at_named,
        &config,
        &deadline,
        &QueryCache::new(jfl_composition::languages::resolvers()),
        |_| {},
    );
    let at_anonymous = at(&anonymous);
    let creations = anonymous.impls_with(
        "a/Shape.java",
        at_anonymous,
        &config,
        &deadline,
        &QueryCache::new(jfl_composition::languages::resolvers()),
        |_| {},
    );
    let mut local = locals_written(
        "package a;\n\nclass Host {\n    void m() {\n        class Local implements Shape {}\n        class D1 extends Local {}\n        class D2 extends Local {}\n    }\n}\n",
    );
    let at_local = at(&local);
    let locals = local.impls_with(
        "a/Shape.java",
        at_local,
        &config,
        &deadline,
        &QueryCache::new(jfl_composition::languages::resolvers()),
        |_| {},
    );

    // then: named subtypes, anonymous classes and local classes each stop at the limit
    let capped = [jfl_domain::IncompleteReason::ResultsCapped { limit: 2 }];
    assert_eq!(types.exact().len() + types.possible().len(), 2);
    assert_eq!(types.incomplete_because(), capped);
    assert_eq!(creations.possible().len(), 2);
    assert_eq!(creations.incomplete_because(), capped);
    assert_eq!(locals.possible().len(), 2);
    assert_eq!(locals.incomplete_because(), capped);
}

/// A deadline that passes at its `n`th reading and after, and remembers whether it did.
pub(crate) struct After {
    left: std::sync::atomic::AtomicUsize,
    passed: std::sync::atomic::AtomicBool,
}

impl After {
    pub(crate) fn new(n: usize) -> Self {
        Self {
            left: std::sync::atomic::AtomicUsize::new(n),
            passed: std::sync::atomic::AtomicBool::new(false),
        }
    }

    pub(crate) fn ever_passed(&self) -> bool {
        self.passed.load(std::sync::atomic::Ordering::Relaxed)
    }
}

impl jfl_application::Deadline for After {
    fn passed(&self) -> bool {
        let passed = self
            .left
            .try_update(
                std::sync::atomic::Ordering::Relaxed,
                std::sync::atomic::Ordering::Relaxed,
                |left| Some(left.saturating_sub(1)),
            )
            .is_ok_and(|left| left == 0);
        if passed {
            self.passed
                .store(true, std::sync::atomic::Ordering::Relaxed);
        }
        passed
    }
}

/// The detail an implementation keeps when the deadline cut its proof short.
pub(crate) const CUT_PROOF: &str = "the deadline cut its proof short";

/// Asks for `Shape`'s implementations over `shapes` and `extra` with the deadline passing at each
/// reading in turn, until one run never reaches it, checking each answer against the whole one:
/// the runs that said `deadline`, and the implementations kept `possible` for a cut proof.
fn sweep(extra: &[(&str, &str)]) -> (usize, usize) {
    let mut world = shapes_plus(extra);
    world.settle("a/Shape.java");
    let offset = u32::try_from(world.text("a/Shape.java").find("Shape {").unwrap()).unwrap();
    let config = jfl_application::QueryConfig::default();
    let ask = |world: &mut World, deadline: &After| {
        world.impls_with(
            "a/Shape.java",
            offset,
            &config,
            deadline,
            &QueryCache::new(jfl_composition::languages::resolvers()),
            |_| {},
        )
    };
    let whole = ask(&mut world, &After::new(usize::MAX));
    assert!(whole.complete(), "{:?}", whole.incomplete_because());
    let mut everything: Vec<(String, u32)> =
        exact(&whole).into_iter().chain(possible(&whole)).collect();
    everything.sort();
    let (mut cuts, mut kept) = (0_usize, 0_usize);
    for n in 1..100_000 {
        let deadline = After::new(n);
        let cut = ask(&mut world, &deadline);
        if !deadline.ever_passed() {
            // A run the deadline never reached is the whole answer.
            assert_eq!(exact(&cut), exact(&whole), "at reading {n}");
            assert_eq!(possible(&cut), possible(&whole), "at reading {n}");
            break;
        }
        let mut listed: Vec<(String, u32)> =
            exact(&cut).into_iter().chain(possible(&cut)).collect();
        listed.sort();
        assert!(
            exact(&cut).iter().all(|l| exact(&whole).contains(l)),
            "at reading {n}"
        );
        if cut
            .incomplete_because()
            .contains(&jfl_domain::IncompleteReason::Deadline)
        {
            // An answer the deadline cut says so and lists nothing the whole one does not.
            cuts = cuts.saturating_add(1);
            assert!(
                listed.iter().all(|l| everything.contains(l)),
                "at reading {n}: {listed:?}"
            );
            continue;
        }
        // A proof the deadline cut costs precision only: every implementation is kept, one that
        // lost its proof is `possible` saying why, and the completeness is the whole's.
        assert_eq!(listed, everything, "at reading {n}");
        assert!(
            cut.complete(),
            "at reading {n}: {:?}",
            cut.incomplete_because()
        );
        for hit in cut.possible() {
            let place = places(std::iter::once(hit.location.clone()));
            if exact(&whole).contains(&place[0]) {
                kept = kept.saturating_add(1);
                assert_eq!(hit.why.detail(), Some(CUT_PROOF), "at reading {n}");
            }
        }
    }
    (cuts, kept)
}

#[test]
fn should_keep_every_implementation_and_say_why_when_any_reading_of_the_deadline_passes_it() {
    // given: 300 other files, so both scans read the deadline as well as the reads and the
    // proofs; then also 70 local classes in one file, so the local pass reads it too
    let fillers: Vec<(String, String)> = (0..300)
        .map(|i| {
            (
                format!("f/F{i}.java"),
                format!("package f;\n\nclass F{i} {{}}\n"),
            )
        })
        .collect();
    let mut extra: Vec<(&str, &str)> = fillers
        .iter()
        .map(|(p, t)| (p.as_str(), t.as_str()))
        .collect();
    let locals: String = (0..70)
        .map(|i| format!("        class L{i} implements Shape {{}}\n"))
        .collect();
    let many = format!(
        "package e;\n\nimport a.Shape;\n\nclass Many {{\n    void m() {{\n{locals}    }}\n}}\n"
    );

    // when: the deadline passes at each reading in turn (in `sweep`)
    let (cuts, kept) = sweep(&extra);
    extra.push(("e/Many.java", many.as_str()));
    let (cuts_with_locals, _) = sweep(&extra);

    // then: some runs said `deadline`, and some kept a proved implementation `possible` only
    assert!(cuts >= 3, "{cuts}");
    assert!(kept >= 1, "{kept}");
    assert!(cuts_with_locals > cuts, "{cuts_with_locals} {cuts}");
}

/// An annotation's type is an interface (JLS 9.6), so a class may implement its elements (IDX-81).
#[test]
fn should_list_what_implements_an_element_when_an_annotation_s_is_asked() {
    // given: a written method, one that a class above lends, a local and an anonymous class, and an accessor of Lombok's in another package
    let mut world = super::lent::view(
        "=== p/T.java
package p;
public @interface T { int getArea(); }
=== p/Between.java
package p;
public interface Between extends T { }
=== p/Written.java
package p;
abstract class Written implements Between { public int getArea() { return 1; } }
=== p/Base.java
package p;
class Base { public int getArea() { return 2; } }
=== p/Sub.java
package p;
abstract class Sub extends Base implements T { }
=== p/Uses.java
package p;
class Uses {
    void m() {
        abstract class Local implements T { public int getArea() { return 3; } }
        new T() { public int getArea() { return 4; } public Class<T> annotationType() { return T.class; } };
    }
}
=== q/Made.java
package q;
import lombok.*;
abstract class Made implements p.T { @Getter int area; }
",
    );
    let at = |world: &World, path: &str, needle: &str| {
        u32::try_from(world.text(path).find(needle).unwrap()).unwrap()
    };
    let element = at(&world, "p/T.java", "getArea");
    let cache = QueryCache::new(jfl_composition::languages::resolvers());
    // when
    let answer = world.impls("p/T.java", element, &cache);
    // then
    let place = |path: &str, line| (path.to_owned(), line);
    assert_eq!(exact(&answer), [place("p/Written.java", 1)]);
    let mut others = possible(&answer);
    others.sort();
    assert_eq!(
        others,
        [
            place("p/Base.java", 1),
            place("p/Uses.java", 3),
            place("p/Uses.java", 4),
            place("q/Made.java", 2),
        ]
    );
}

/// Nothing implements these, so "none" is the whole answer; a kind that the query does not know has no answer to give, and the compiler
/// asks for one (`implementations::collect`).
#[test]
fn should_be_complete_with_nothing_when_the_target_is_of_a_kind_that_nothing_implements() {
    let mut world = super::lent::view(
        "=== p/A.java
package p;
class A { int field; A(int one) { } }
=== p/E.java
package p;
enum E { CONSTANT { } }
=== p/R.java
package p;
record R(int part) { }
",
    );
    let cache = QueryCache::new(jfl_composition::languages::resolvers());
    for (path, target) in [
        ("p/A.java", "field"),
        ("p/A.java", "A(int"),
        ("p/E.java", "CONSTANT"),
        ("p/R.java", "part"),
    ] {
        // given
        let at = u32::try_from(world.text(path).find(target).unwrap()).unwrap();
        // when
        let answer = world.impls(path, at, &cache);
        // then
        assert!(
            answer.exact().is_empty() && answer.possible().is_empty(),
            "{target}"
        );
        assert!(
            answer.complete(),
            "{target}: {:?}",
            answer.incomplete_because()
        );
    }
}
