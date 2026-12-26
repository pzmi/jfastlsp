//! What the resolver proves of the constructs of lane PREC, and what it refuses, each case against
//! javac (PREC-03, PREC-04).
//!
//! The project `tests/fixtures/javac/proofs` compiles, and its lines say what must become of the names
//! on them: `// proves: NAME` has the last `NAME` of the line answered `exact`, `// refuses: NAME (why)`
//! has it not. Every `exact` answer is held to javac's binding of the site, whatever its line says.
//! What no one compilation shows (a type declared twice, what Lombok adds) is a view of its own here.

use jfl_application::QueryCache;

use super::given::{World, assert_fresh, differential, fixtures, recording};
use super::lent::view;
use super::references::{assert_clean, differential as references_differential};
use jfl_testkit::golden;

fn project() -> World {
    World::new(golden::files_under(&fixtures().join("proofs"), ".java").unwrap())
}

/// Whether the definition at the last `name` of `line` in `path` is `exact`.
pub(super) fn proved(world: &mut World, path: &str, line: &str, name: &str) -> bool {
    let text = world.text(path);
    let from = text.find(line).unwrap();
    let words = line.match_indices(name).filter(|(at, _)| {
        let word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
        let after = at.saturating_add(name.len());
        !word(line[..*at].chars().next_back()) && !word(line[after..].chars().next())
    });
    let (at, _) = words.last().unwrap();
    let at = u32::try_from(from.saturating_add(at)).unwrap();
    let sites = world.summary(path);
    let mut sites = sites.references().iter();
    if !sites.any(|site| site.range.start().get() == at) {
        // A variable's name is no reference of the summary.
        return false;
    }
    let cache = QueryCache::new(jfl_composition::languages::resolvers());
    !world.def(path, at, &cache).exact().is_empty()
}

/// The lines of `world` that say what becomes of a name: the file, the line's code, the name, whether it
/// is proved, and the whole line.
fn marked(world: &World) -> Vec<(String, String, String, bool, String)> {
    let mut out = Vec::new();
    for (path, text) in world.files() {
        for line in core::str::from_utf8(text).unwrap().lines() {
            for (marker, proves) in [("// proves: ", true), ("// refuses: ", false)] {
                let Some((code, says)) = line.split_once(marker) else {
                    continue;
                };
                let name = says.split(' ').next().unwrap();
                out.push((
                    path.clone(),
                    code.to_owned(),
                    name.to_owned(),
                    proves,
                    line.to_owned(),
                ));
            }
        }
    }
    out
}

#[test]
fn should_prove_or_refuse_each_name_as_its_line_says_when_the_project_is_asked() {
    // given
    let mut world = project();
    let marked = marked(&world);
    // when
    let mut wrong = Vec::new();
    for (path, code, name, proves, line) in &marked {
        assert_eq!(
            world.text(path).matches(code.as_str()).count(),
            1,
            "{path}: `{code}` is twice in the file"
        );
        if proved(&mut world, path, code, name) != *proves {
            wrong.push(format!("{path}: {line}"));
        }
    }
    // then
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    let proofs = marked.iter().filter(|m| m.3).count();
    assert!(proofs > 1 && marked.len() > proofs, "{marked:?}");
}

#[test]
fn should_match_javac_when_any_name_or_declaration_of_the_project_is_asked() {
    // given
    let mut world = project();
    let recorded = recording("proofs");
    assert_fresh(&world, &recorded, "proofs");
    // when
    let definitions = differential(&mut world, &recorded);
    let references = references_differential(&mut world, &recorded);
    // then
    assert!(
        definitions.wrong.is_empty(),
        "{}",
        definitions.wrong.join("\n")
    );
    assert_clean(&references);
}

/// Views that no one compilation shows: what each shows, its files (a line `=== <path>` before each),
/// the file, line and name asked, and whether it is proved.
const VIEWS: &[(&str, &str, [&str; 3], bool)] = &[
    (
        "a type that an import names",
        "=== m/a/T.java\npackage a;\npublic class T {}\n\
         === n/U.java\npackage n;\nimport a.T;\nclass U { T t; }\n",
        ["n/U.java", "import a.T;", "T"],
        true,
    ),
    (
        "a type that an import names, declared twice",
        "=== m/a/T.java\npackage a;\npublic class T {}\n\
         === k/a/T.java\npackage a;\npublic class T {}\n\
         === n/U.java\npackage n;\nimport a.T;\nclass U { T t; }\n",
        ["n/U.java", "import a.T;", "T"],
        false,
    ),
    (
        "a member behind a type",
        "=== m/a/T.java\npackage a;\npublic class T { public static int f() { return 1; } }\n\
         === n/U.java\npackage n;\nimport a.T;\nclass U { int u() { return T.f(); } }\n",
        ["n/U.java", "return T.f();", "f"],
        true,
    ),
    (
        "a member behind a type, declared twice",
        "=== m/a/T.java\npackage a;\npublic class T { public static int f() { return 1; } }\n\
         === k/a/T.java\npackage a;\npublic class T { public static int f() { return 2; } }\n\
         === n/U.java\npackage n;\nimport a.T;\nclass U { int u() { return T.f(); } }\n",
        ["n/U.java", "return T.f();", "f"],
        false,
    ),
    (
        "a single static import",
        "=== m/a/T.java\npackage a;\npublic class T { public static int f() { return 1; } }\n\
         === n/U.java\npackage n;\nimport static a.T.f;\nclass U { int u() { return f(); } }\n",
        ["n/U.java", "return f();", "f"],
        true,
    ),
    (
        "a single static import of a type declared twice",
        "=== m/a/T.java\npackage a;\npublic class T { public static int f() { return 1; } }\n\
         === k/a/T.java\npackage a;\npublic class T { public static int f() { return 2; } }\n\
         === n/U.java\npackage n;\nimport static a.T.f;\nclass U { int u() { return f(); } }\n",
        ["n/U.java", "return f();", "f"],
        false,
    ),
    (
        "a member behind a type that Lombok changes",
        "=== m/a/T.java\npackage a;\nimport lombok.Builder;\n@Builder\npublic class T { public static int f() { return 1; } }\n\
         === n/U.java\npackage n;\nimport a.T;\nclass U { int u() { return T.f(); } }\n",
        ["n/U.java", "return T.f();", "f"],
        false,
    ),
    (
        "a single static import of a type that Lombok changes",
        "=== m/a/T.java\npackage a;\nimport lombok.Builder;\n@Builder\npublic class T { public static int f() { return 1; } }\n\
         === n/U.java\npackage n;\nimport static a.T.f;\nclass U { int u() { return f(); } }\n",
        ["n/U.java", "return f();", "f"],
        false,
    ),
    (
        "a member behind a type, in a class that Lombok gives a logger",
        "=== m/a/T.java\npackage a;\npublic class T { public static int f() { return 1; } }\n\
         === n/U.java\npackage n;\nimport a.T;\nimport lombok.extern.slf4j.Slf4j;\n@Slf4j\nclass U { int u() { return T.f(); } }\n",
        ["n/U.java", "return T.f();", "f"],
        true,
    ),
    (
        "a member behind a type, in a class that Lombok may give any field",
        "=== m/a/T.java\npackage a;\npublic class T { public static int f() { return 1; } }\n\
         === n/U.java\npackage n;\nimport a.T;\nimport lombok.Builder;\n@Builder\nclass U { int u() { return T.f(); } }\n",
        ["n/U.java", "return T.f();", "f"],
        false,
    ),
    (
        "a member behind a type below one of its package in another directory",
        "=== t/a/M.java\npackage a;\npublic class M {}\n\
         === m/a/T.java\npackage a;\npublic class T extends M { public static int f() { return 1; } }\n\
         === n/U.java\npackage n;\nimport a.T;\nclass U { int u() { return T.f(); } }\n",
        ["n/U.java", "return T.f();", "f"],
        false,
    ),
    (
        "a type of the package beside the file",
        "=== m/a/T.java\npackage a;\nclass T {}\n\
         === m/a/U.java\npackage a;\nclass U { T t; }\n",
        ["m/a/U.java", "class U { T t; }", "T"],
        true,
    ),
    (
        "a type of the package in another directory",
        "=== t/a/T.java\npackage a;\nclass T {}\n\
         === m/a/U.java\npackage a;\nclass U { T t; }\n",
        ["m/a/U.java", "class U { T t; }", "T"],
        false,
    ),
    (
        "a type of the package beside the file, declared in another directory too",
        "=== m/a/T.java\npackage a;\nclass T {}\n\
         === t/a/T.java\npackage a;\nclass T {}\n\
         === m/a/U.java\npackage a;\nclass U { T t; }\n",
        ["m/a/U.java", "class U { T t; }", "T"],
        false,
    ),
    (
        "a type of the package beside the file, declared there twice",
        "=== m/a/S.java\npackage a;\nclass T {}\n\
         === m/a/T.java\npackage a;\nclass T {}\n\
         === m/a/U.java\npackage a;\nclass U { T t; }\n",
        ["m/a/U.java", "class U { T t; }", "T"],
        false,
    ),
    (
        "a type of the package beside the file, in a directory that is not the package's",
        "=== m/b/T.java\npackage a;\nclass T {}\n\
         === m/b/U.java\npackage a;\nclass U { T t; }\n",
        ["m/b/U.java", "class U { T t; }", "T"],
        false,
    ),
    (
        "a type of the package beside the file, in a directory of the last segment alone",
        "=== m/c/T.java\npackage a.b.c;\nclass T {}\n\
         === m/c/U.java\npackage a.b.c;\nclass U { T t; }\n",
        ["m/c/U.java", "class U { T t; }", "T"],
        false,
    ),
    (
        "a type beside the file, of another package",
        "=== m/a/T.java\npackage b;\nclass T {}\n\
         === m/a/U.java\npackage a;\nclass U { T t; }\n",
        ["m/a/U.java", "class U { T t; }", "T"],
        false,
    ),
    (
        "a type beside the file, in no package",
        "=== m/T.java\nclass T {}\n\
         === m/U.java\nclass U { T t; }\n",
        ["m/U.java", "class U { T t; }", "T"],
        false,
    ),
    (
        "a type of the package beside a Kotlin file that declares it",
        "=== m/a/K.kt\npackage a\nclass T\n\
         === m/a/T.java\npackage a;\nclass T {}\n\
         === m/a/U.java\npackage a;\nclass U { T t; }\n",
        ["m/a/U.java", "class U { T t; }", "T"],
        false,
    ),
    (
        "a type of the package beside a Groovy script of its name",
        "=== m/a/T.groovy\npackage a\nprintln 1\n\
         === m/a/T.java\npackage a;\nclass T {}\n\
         === m/a/U.java\npackage a;\nclass U { T t; }\n",
        ["m/a/U.java", "class U { T t; }", "T"],
        false,
    ),
    (
        "a type of the package beside a Kotlin file that uses it",
        "=== m/a/K.kt\npackage a\nfun f(): Any { return T() }\n\
         === m/a/T.java\npackage a;\nclass T {}\n\
         === m/a/U.java\npackage a;\nclass U { T t; }\n",
        ["m/a/U.java", "class U { T t; }", "T"],
        true,
    ),
    (
        "a type of the package, a Kotlin file elsewhere declaring it",
        "=== k/a/K.kt\npackage a\nclass T\n\
         === m/a/T.java\npackage a;\nclass T {}\n\
         === m/a/U.java\npackage a;\nclass U { T t; }\n",
        ["m/a/U.java", "class U { T t; }", "T"],
        true,
    ),
    (
        "a type of the package beside a class that Lombok may give a member type",
        "=== m/a/T.java\npackage a;\nclass T {}\n\
         === m/a/U.java\npackage a;\nimport lombok.Builder;\n@Builder\nclass U { T t; }\n",
        ["m/a/U.java", "class U { T t; }", "T"],
        false,
    ),
    (
        "a type of the package beside a class below one that Lombok changes",
        "=== m/a/S.java\npackage a;\nimport lombok.Builder;\n@Builder\nclass S {}\n\
         === m/a/T.java\npackage a;\nclass T {}\n\
         === m/a/U.java\npackage a;\nclass U extends S { T t; }\n",
        ["m/a/U.java", "class U extends S { T t; }", "T"],
        false,
    ),
    (
        "a type of the package in a class below one that the view lacks",
        "=== m/a/T.java\npackage a;\nclass T {}\n\
         === m/a/U.java\npackage a;\nclass U extends S { T t; }\n",
        ["m/a/U.java", "class U extends S { T t; }", "T"],
        false,
    ),
    (
        "a type of the package in a class below one of the package in another directory",
        "=== t/a/S.java\npackage a;\nclass S {}\n\
         === m/a/T.java\npackage a;\nclass T {}\n\
         === m/a/U.java\npackage a;\nclass U extends S { T t; }\n",
        ["m/a/U.java", "class U extends S { T t; }", "T"],
        false,
    ),
    (
        "a type of the package in a class below another beside it",
        "=== m/a/S.java\npackage a;\nclass S {}\n\
         === m/a/T.java\npackage a;\nclass T {}\n\
         === m/a/U.java\npackage a;\nclass U extends S { T t; }\n",
        ["m/a/U.java", "class U extends S { T t; }", "T"],
        true,
    ),
    (
        "a type of the package, an import of its name from outside the view",
        "=== m/a/T.java\npackage a;\nclass T {}\n\
         === m/a/U.java\npackage a;\nimport g.T;\nclass U { T t; }\n",
        ["m/a/U.java", "class U { T t; }", "T"],
        false,
    ),
    (
        "a type of the package, a static import of its name from outside the view",
        "=== m/a/T.java\npackage a;\nclass T {}\n\
         === m/a/U.java\npackage a;\nimport static g.G.T;\nclass U { T t; }\n",
        ["m/a/U.java", "class U { T t; }", "T"],
        false,
    ),
    (
        "a type of the package, an on-demand import from outside the view",
        "=== m/a/T.java\npackage a;\nclass T {}\n\
         === m/a/U.java\npackage a;\nimport g.*;\nclass U { T t; }\n",
        ["m/a/U.java", "class U { T t; }", "T"],
        true,
    ),
    (
        "a type before a dot",
        "=== m/a/T.java\npackage a;\npublic class T { public static int f() { return 1; } }\n\
         === n/U.java\npackage n;\nimport a.T;\nclass U { int u() { return T.f(); } }\n",
        ["n/U.java", "return T.f();", "T"],
        true,
    ),
    (
        "a type before a dot, declared twice",
        "=== m/a/T.java\npackage a;\npublic class T { public static int f() { return 1; } }\n\
         === k/a/T.java\npackage a;\npublic class T { public static int f() { return 1; } }\n\
         === n/U.java\npackage n;\nimport a.T;\nclass U { int u() { return T.f(); } }\n",
        ["n/U.java", "return T.f();", "T"],
        false,
    ),
    (
        "a type before a dot, in a class below one that the view lacks",
        "=== m/a/T.java\npackage a;\npublic class T { public static int f() { return 1; } }\n\
         === n/U.java\npackage n;\nimport a.T;\nclass U extends S { int u() { return T.f(); } }\n",
        ["n/U.java", "return T.f();", "T"],
        false,
    ),
    (
        "a type before a dot, a static import of its name from outside the view",
        "=== m/a/T.java\npackage a;\npublic class T { public static int f() { return 1; } }\n\
         === n/U.java\npackage n;\nimport a.T;\nimport static g.G.T;\nclass U { int u() { return T.f(); } }\n",
        ["n/U.java", "return T.f();", "T"],
        false,
    ),
    (
        "a type before a dot, in a class that Lombok may give any field",
        "=== m/a/T.java\npackage a;\npublic class T { public static int f() { return 1; } }\n\
         === n/U.java\npackage n;\nimport a.T;\nimport lombok.Builder;\n@Builder\nclass U { int u() { return T.f(); } }\n",
        ["n/U.java", "return T.f();", "T"],
        false,
    ),
    (
        "a type by the name of a logger before a dot",
        "=== m/a/log.java\npackage a;\nclass log { static int f() { return 1; } }\n\
         === m/a/U.java\npackage a;\nclass U { int u() { return log.f(); } }\n",
        ["m/a/U.java", "return log.f();", "log"],
        true,
    ),
    (
        "a type by the name of a logger before a dot, in a class that Lombok gives one",
        "=== m/a/log.java\npackage a;\nclass log { static int f() { return 1; } }\n\
         === m/a/U.java\npackage a;\nimport lombok.extern.slf4j.Slf4j;\n@Slf4j\nclass U { int u() { return log.f(); } }\n",
        ["m/a/U.java", "return log.f();", "log"],
        false,
    ),
    (
        "a type before a dot, by the name that a lombok.config gives a logger",
        "=== lombok.config\nlombok.log.fieldName = T\n\
         === m/a/T.java\npackage a;\npublic class T { public static int f() { return 1; } }\n\
         === n/U.java\npackage n;\nimport a.T;\nimport lombok.extern.slf4j.Slf4j;\n@Slf4j\nclass U { int u() { return T.f(); } }\n",
        ["n/U.java", "return T.f();", "T"],
        false,
    ),
    (
        "a field of an interface reached twice",
        "=== m/a/I.java\npackage a;\ninterface I { int F = 1; int m(); static int s() { return 1; } }\n\
         === m/a/J.java\npackage a;\ninterface J extends I {}\n\
         === m/a/K.java\npackage a;\ninterface K extends I {}\n\
         === m/a/U.java\npackage a;\nabstract class U implements J, K { int u() { return F; } }\n",
        ["m/a/U.java", "return F;", "F"],
        true,
    ),
    (
        "a field of two interfaces, one of them reached twice",
        "=== m/a/I.java\npackage a;\ninterface I { int F = 1; int m(); static int s() { return 1; } }\n\
         === m/a/J.java\npackage a;\ninterface J extends I {}\n\
         === m/a/K.java\npackage a;\ninterface K extends I { int F = 2; }\n\
         === m/a/U.java\npackage a;\nabstract class U implements J, K { int u() { return F; } }\n",
        ["m/a/U.java", "return F;", "F"],
        false,
    ),
    (
        "a static method of an interface reached twice",
        "=== m/a/I.java\npackage a;\ninterface I { int F = 1; int m(); static int s() { return 1; } }\n\
         === m/a/J.java\npackage a;\ninterface J extends I {}\n\
         === m/a/K.java\npackage a;\ninterface K extends I {}\n\
         === m/a/U.java\npackage a;\nabstract class U implements J, K { int u() { return s(); } }\n",
        ["m/a/U.java", "return s();", "s"],
        false,
    ),
    (
        "a method of an interface reached twice, one path through one that the view lacks",
        "=== m/a/I.java\npackage a;\ninterface I { int F = 1; int m(); static int s() { return 1; } }\n\
         === m/a/J.java\npackage a;\ninterface J extends I, X {}\n\
         === m/a/K.java\npackage a;\ninterface K extends I {}\n\
         === m/a/U.java\npackage a;\nabstract class U implements J, K { int u() { return m(); } }\n",
        ["m/a/U.java", "return m();", "m"],
        false,
    ),
    (
        "a method of interfaces below each other",
        "=== m/a/I.java\npackage a;\ninterface I extends J { int m(); }\n\
         === m/a/J.java\npackage a;\ninterface J extends I {}\n\
         === m/a/U.java\npackage a;\nabstract class U implements I, J { int u() { return m(); } }\n",
        ["m/a/U.java", "return m();", "m"],
        false,
    ),
    (
        "a method of a class below itself, reached twice",
        "=== m/a/A.java\npackage a;\nclass A extends B { int m() { return 1; } }\n\
         === m/a/B.java\npackage a;\nclass B extends A { int u() { return m(); } }\n",
        ["m/a/B.java", "return m();", "m"],
        false,
    ),
    (
        "a field of a class that two interfaces extend, which is no Java",
        "=== m/a/I.java\npackage a;\nclass I { static int F = 1; }\n\
         === m/a/J.java\npackage a;\ninterface J extends I {}\n\
         === m/a/K.java\npackage a;\ninterface K extends I {}\n\
         === m/a/U.java\npackage a;\nabstract class U implements J, K { int u() { return F; } }\n",
        ["m/a/U.java", "return F;", "F"],
        false,
    ),
];

#[test]
fn should_prove_only_what_one_declaration_of_the_view_can_be_when_no_compilation_shows_it() {
    for &(shows, text, [path, line, name], proves) in VIEWS {
        // given
        let mut world = view(text);
        // when
        let proved = proved(&mut world, path, line, name);
        // then
        assert_eq!(proved, proves, "{shows}");
    }
}
