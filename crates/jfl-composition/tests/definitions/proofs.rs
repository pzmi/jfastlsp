//! What the resolver proves of the constructs of lane PREC, and what it refuses, each case against
//! javac (PREC-03, PREC-04, PREC-05).
//!
//! The project `tests/fixtures/javac/proofs` compiles, and its lines say what must become of the names
//! on them: `// proves: NAME` has the last `NAME` of the line answered `exact`, `// refuses: NAME (why)`
//! has it not. Every `exact` answer is held to javac's binding of the site, whatever its line says.
//! What no one compilation shows (a type declared twice, what Lombok adds) is a view of its own here.

use std::fmt::Write as _;

use jfl_application::QueryCache;

use super::generated::refs;
use super::given::{World, assert_fresh, differential, fixtures, recording};
use super::lent::view;
use super::lombok_config::{Use, on_line};
use super::references::{assert_clean, differential as references_differential};
use jfl_testkit::golden;

pub(super) fn project() -> World {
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
    (
        "a member behind a parameter",
        "=== m/a/T.java\npackage a;\npublic class T { public int f() { return 1; } public int x; }\n\
         === n/U.java\npackage n;\nimport a.T;\nclass U { int u(T t) { return t.f(); } }\n",
        ["n/U.java", "return t.f();", "f"],
        true,
    ),
    (
        "a member behind a local variable",
        "=== m/a/T.java\npackage a;\npublic class T { public int f() { return 1; } public int x; }\n\
         === n/U.java\npackage n;\nimport a.T;\nclass U { int u() { T t = new T(); return t.f(); } }\n",
        ["n/U.java", "return t.f();", "f"],
        true,
    ),
    (
        "a member behind a parameter of a type declared twice",
        "=== m/a/T.java\npackage a;\npublic class T { public int f() { return 1; } public int x; }\n\
         === k/a/T.java\npackage a;\npublic class T { public int f() { return 1; } public int x; }\n\
         === n/U.java\npackage n;\nimport a.T;\nclass U { int u(T t) { return t.f(); } }\n",
        ["n/U.java", "return t.f();", "f"],
        false,
    ),
    (
        "a member behind a parameter of a type that the view lacks",
        "=== n/U.java\npackage n;\nimport a.T;\nclass U { int u(T t) { return t.f(); } }\n",
        ["n/U.java", "return t.f();", "f"],
        false,
    ),
    (
        "a method behind a parameter of a type below one that the view lacks",
        "=== m/a/T.java\npackage a;\npublic class T extends g.G { public int f() { return 1; } public int x; }\n\
         === n/U.java\npackage n;\nimport a.T;\nclass U { int u(T t) { return t.f(); } }\n",
        ["n/U.java", "return t.f();", "f"],
        false,
    ),
    (
        "a field behind a parameter of a type below one that the view lacks",
        "=== m/a/T.java\npackage a;\npublic class T extends g.G { public int f() { return 1; } public int x; }\n\
         === n/U.java\npackage n;\nimport a.T;\nclass U { int u(T t) { return t.x; } }\n",
        ["n/U.java", "return t.x;", "x"],
        true,
    ),
    (
        "a member behind a parameter of a member type that is inherited",
        "=== m/a/A.java\npackage a;\npublic class A { public static class In { public int f() { return 1; } } }\n\
         === m/a/T.java\npackage a;\npublic class T extends A {}\n\
         === n/U.java\npackage n;\nimport a.T;\nclass U { int u(T.In t) { return t.f(); } }\n",
        ["n/U.java", "return t.f();", "f"],
        true,
    ),
    (
        "the same where a parent that the view lacks may have a member type of the name",
        "=== m/a/A.java\npackage a;\npublic class A { public static class In { public int f() { return 1; } } }\n\
         === m/a/T.java\npackage a;\npublic class T extends A implements g.H {}\n\
         === n/U.java\npackage n;\nimport a.T;\nclass U { int u(T.In t) { return t.f(); } }\n",
        ["n/U.java", "return t.f();", "f"],
        false,
    ),
    (
        "a member behind a parameter, in a class that may inherit another type of its name",
        "=== m/a/T.java\npackage a;\npublic class T { public int f() { return 1; } public int x; }\n\
         === n/U.java\npackage n;\nimport a.T;\nclass U extends g.G { int u(T t) { return t.f(); } }\n",
        ["n/U.java", "return t.f();", "f"],
        false,
    ),
    (
        "a method behind a parameter of a type to which Lombok may add any",
        "=== m/a/T.java\npackage a;\n@lombok.Builder\npublic class T { public int f() { return 1; } public int x; }\n\
         === n/U.java\npackage n;\nimport a.T;\nclass U { int u(T t) { return t.f(); } }\n",
        ["n/U.java", "return t.f();", "f"],
        false,
    ),
    (
        "a method behind a parameter of a type to which Lombok adds a logger",
        "=== m/a/T.java\npackage a;\n@lombok.extern.slf4j.Slf4j\npublic class T { public int f() { return 1; } public int x; }\n\
         === n/U.java\npackage n;\nimport a.T;\nclass U { int u(T t) { return t.f(); } }\n",
        ["n/U.java", "return t.f();", "f"],
        true,
    ),
    (
        "a call behind a parameter, where Lombok sends calls to another class",
        "=== m/a/T.java\npackage a;\npublic class T { public int f() { return 1; } public int x; }\n\
         === n/U.java\npackage n;\nimport a.T;\nimport lombok.experimental.ExtensionMethod;\n@ExtensionMethod(E.class)\nclass U { int u(T t) { return t.f(); } }\n",
        ["n/U.java", "return t.f();", "f"],
        false,
    ),
    (
        "a call behind a parameter in a class inside one where Lombok sends calls to another class",
        "=== m/a/T.java\npackage a;\npublic class T { public int f() { return 1; } public int x; }\n\
         === n/U.java\npackage n;\nimport a.T;\nimport lombok.experimental.ExtensionMethod;\n@ExtensionMethod(E.class)\nclass U { static class In { int u(T t) { return t.f(); } } }\n",
        ["n/U.java", "return t.f();", "f"],
        false,
    ),
    (
        "a call behind a field",
        "=== m/a/T.java\npackage a;\npublic class T { public int f() { return 1; } public int x; }\n\
         === n/U.java\npackage n;\nimport a.T;\nclass U { T t; int u() { return t.f(); } }\n",
        ["n/U.java", "return t.f();", "f"],
        true,
    ),
    (
        "a call behind a field, where Lombok sends calls to another class",
        "=== m/a/T.java\npackage a;\npublic class T { public int f() { return 1; } public int x; }\n\
         === n/U.java\npackage n;\nimport a.T;\nimport lombok.experimental.ExtensionMethod;\n@ExtensionMethod(E.class)\nclass U { T t; int u() { return t.f(); } }\n",
        ["n/U.java", "return t.f();", "f"],
        false,
    ),
    (
        "a call behind a field after `this`, where Lombok sends calls to another class",
        "=== m/a/T.java\npackage a;\npublic class T { public int f() { return 1; } public int x; }\n\
         === n/U.java\npackage n;\nimport a.T;\nimport lombok.experimental.ExtensionMethod;\n@ExtensionMethod(E.class)\nclass U { T t; int u() { return this.t.f(); } }\n",
        ["n/U.java", "return this.t.f();", "f"],
        false,
    ),
    (
        "a call behind an inherited field, where Lombok sends calls to another class",
        "=== m/a/T.java\npackage a;\npublic class T { public int f() { return 1; } public int x; }\n\
         === n/P.java\npackage n;\nimport a.T;\nclass P { T t; }\n\
         === n/U.java\npackage n;\nimport lombok.experimental.ExtensionMethod;\n@ExtensionMethod(E.class)\nclass U extends P { int u() { return t.f(); } }\n",
        ["n/U.java", "return t.f();", "f"],
        false,
    ),
    (
        "a call behind a field of a type outside the view",
        "=== m/a/T.java\npackage a;\npublic class T { public int f() { return 1; } public int x; }\n\
         === n/P.java\npackage n;\nclass P extends Library { T t; }\n\
         === n/U.java\npackage n;\nimport a.T;\nclass U extends P { int u() { return t.f(); } }\n",
        ["n/U.java", "return t.f();", "f"],
        false,
    ),
    (
        "a call behind a field whose type its own file imports, another imported here",
        "=== m/a/T.java\npackage a;\npublic class T { public int f() { return 1; } public int x; }\n\
         === c/T.java\npackage c;\npublic class T { public int f() { return 2; } }\n\
         === n/P.java\npackage n;\nimport a.T;\nclass P { T t; }\n\
         === n/U.java\npackage n;\nimport c.T;\nclass U extends P { int u() { return t.f(); } }\n",
        ["n/U.java", "return t.f();", "f"],
        true,
    ),
    (
        "a call behind `this` and a field that only the class around has, while the code is written",
        "=== m/a/T.java\npackage a;\npublic class T { public int f() { return 1; } public int x; }\n\
         === n/U.java\npackage n;\nimport a.T;\nclass U { T t; class In { int u() { return this.t.f(); } } }\n",
        ["n/U.java", "return this.t.f();", "f"],
        false,
    ),
    (
        "a call behind `this` and a field that a static import names, while the code is written",
        "=== m/a/T.java\npackage a;\npublic class T { public int f() { return 1; } public int x; public static T t; }\n\
         === n/U.java\npackage n;\nimport static a.T.t;\nclass U { int u() { return this.t.f(); } }\n",
        ["n/U.java", "return this.t.f();", "f"],
        false,
    ),
    (
        "a call behind a field that a static import names",
        "=== m/a/T.java\npackage a;\npublic class T { public int f() { return 1; } public int x; public static T t; }\n\
         === n/U.java\npackage n;\nimport static a.T.t;\nclass U { int u() { return t.f(); } }\n",
        ["n/U.java", "return t.f();", "f"],
        true,
    ),
    (
        "a call behind `this` and a type's name, while the code is written",
        "=== m/a/T.java\npackage a;\npublic class T { public static int f() { return 1; } public int x; }\n\
         === n/U.java\npackage n;\nimport a.T;\nclass U { int u() { return this.T.f(); } }\n",
        ["n/U.java", "return this.T.f();", "f"],
        false,
    ),
    (
        "a call behind a field of Lombok's `val`, a type of the name beside it",
        "=== m/a/T.java\npackage a;\npublic class T { public int f() { return 1; } public int x; }\n\
         === n/val.java\npackage n;\nclass val { int f() { return 2; } }\n\
         === n/U.java\npackage n;\nclass U { val t; int u() { return t.f(); } }\n",
        ["n/U.java", "return t.f();", "f"],
        false,
    ),
    (
        "a call behind Lombok's `val`, a type of the name beside it",
        "=== m/a/T.java\npackage a;\npublic class T { public int f() { return 1; } public int x; }\n\
         === n/val.java\npackage n;\nclass val { int f() { return 2; } }\n\
         === n/U.java\npackage n;\nimport a.T;\nimport lombok.*;\nclass U { int u() { val t = new T(); return t.f(); } }\n",
        ["n/U.java", "return t.f();", "f"],
        false,
    ),
    (
        "a call behind `new`",
        "=== m/a/T.java\npackage a;\npublic class T { public int f() { return 1; } public int x; }\n\
         === n/U.java\npackage n;\nimport a.T;\nclass U { int u(Object o) { return new T().f(); } }\n",
        ["n/U.java", "return new T().f();", "f"],
        true,
    ),
    (
        "a call behind `new`, where Lombok sends calls to another class",
        "=== m/a/T.java\npackage a;\npublic class T { public int f() { return 1; } public int x; }\n\
         === n/U.java\npackage n;\nimport a.T;\nimport lombok.experimental.ExtensionMethod;\n@ExtensionMethod(E.class)\nclass U { int u(Object o) { return new T().f(); } }\n",
        ["n/U.java", "return new T().f();", "f"],
        false,
    ),
    (
        "a call behind `new` of a type below one that the view lacks",
        "=== m/a/T.java\npackage a;\npublic class T extends g.G { public int f() { return 1; } public int x; }\n\
         === n/U.java\npackage n;\nimport a.T;\nclass U { int u(Object o) { return new T().f(); } }\n",
        ["n/U.java", "return new T().f();", "f"],
        false,
    ),
    (
        "a call behind `new` of a type to which Lombok may add any",
        "=== m/a/T.java\npackage a;\n@lombok.Builder\npublic class T { public int f() { return 1; } public int x; }\n\
         === n/U.java\npackage n;\nimport a.T;\nclass U { int u(Object o) { return new T().f(); } }\n",
        ["n/U.java", "return new T().f();", "f"],
        false,
    ),
    (
        "a call behind a cast",
        "=== m/a/T.java\npackage a;\npublic class T { public int f() { return 1; } public int x; }\n\
         === n/U.java\npackage n;\nimport a.T;\nclass U { int u(Object o) { return ((T) o).f(); } }\n",
        ["n/U.java", "return ((T) o).f();", "f"],
        true,
    ),
    (
        "a call behind a cast, where Lombok sends calls to another class",
        "=== m/a/T.java\npackage a;\npublic class T { public int f() { return 1; } public int x; }\n\
         === n/U.java\npackage n;\nimport a.T;\nimport lombok.experimental.ExtensionMethod;\n@ExtensionMethod(E.class)\nclass U { int u(Object o) { return ((T) o).f(); } }\n",
        ["n/U.java", "return ((T) o).f();", "f"],
        false,
    ),
    (
        "a call behind a cast of a type below one that the view lacks",
        "=== m/a/T.java\npackage a;\npublic class T extends g.G { public int f() { return 1; } public int x; }\n\
         === n/U.java\npackage n;\nimport a.T;\nclass U { int u(Object o) { return ((T) o).f(); } }\n",
        ["n/U.java", "return ((T) o).f();", "f"],
        false,
    ),
    (
        "a call behind a cast of a type to which Lombok may add any",
        "=== m/a/T.java\npackage a;\n@lombok.Builder\npublic class T { public int f() { return 1; } public int x; }\n\
         === n/U.java\npackage n;\nimport a.T;\nclass U { int u(Object o) { return ((T) o).f(); } }\n",
        ["n/U.java", "return ((T) o).f();", "f"],
        false,
    ),
    (
        "a call behind a `var` made by `new`",
        "=== m/a/T.java\npackage a;\npublic class T { public int f() { return 1; } public int x; }\n\
         === n/U.java\npackage n;\nimport a.T;\nclass U { int u(Object o) { var t = new T(); return t.f(); } }\n",
        ["n/U.java", "return t.f();", "f"],
        true,
    ),
    (
        "a call behind a `var` made by `new`, where Lombok sends calls to another class",
        "=== m/a/T.java\npackage a;\npublic class T { public int f() { return 1; } public int x; }\n\
         === n/U.java\npackage n;\nimport a.T;\nimport lombok.experimental.ExtensionMethod;\n@ExtensionMethod(E.class)\nclass U { int u(Object o) { var t = new T(); return t.f(); } }\n",
        ["n/U.java", "return t.f();", "f"],
        false,
    ),
    (
        "a call behind a `var` made by `new` of a type below one that the view lacks",
        "=== m/a/T.java\npackage a;\npublic class T extends g.G { public int f() { return 1; } public int x; }\n\
         === n/U.java\npackage n;\nimport a.T;\nclass U { int u(Object o) { var t = new T(); return t.f(); } }\n",
        ["n/U.java", "return t.f();", "f"],
        false,
    ),
    (
        "a call behind a `var` made by `new` of a type to which Lombok may add any",
        "=== m/a/T.java\npackage a;\n@lombok.Builder\npublic class T { public int f() { return 1; } public int x; }\n\
         === n/U.java\npackage n;\nimport a.T;\nclass U { int u(Object o) { var t = new T(); return t.f(); } }\n",
        ["n/U.java", "return t.f();", "f"],
        false,
    ),
    (
        "a call behind `new` of a type declared twice",
        "=== m/a/T.java\npackage a;\npublic class T { public int f() { return 1; } public int x; }\n\
         === k/a/T.java\npackage a;\npublic class T { public int f() { return 1; } }\n\
         === n/U.java\npackage n;\nimport a.T;\nclass U { int u(Object o) { return new T().f(); } }\n",
        ["n/U.java", "return new T().f();", "f"],
        false,
    ),
    (
        "a member behind a parameter whose type a Kotlin file beside it declares too",
        "=== m/a/T.java\npackage a;\npublic class T { public int f() { return 1; } public int x; }\n\
         === m/a/K.kt\npackage a\nclass T\n\
         === m/a/U.java\npackage a;\nclass U { int u(T t) { return t.f(); } }\n",
        ["m/a/U.java", "return t.f();", "f"],
        false,
    ),
    (
        "a member behind a parameter whose type a Groovy source may declare too",
        "=== m/src/main/java/p/T.java\npackage p;\npublic class T { public int f() { return 1; } }\n\
         === k/src/main/groovy/p/Any.groovy\npackage p\n\nclass T {}\n\
         === k/src/main/java/q/U.java\npackage q;\nimport p.T;\nclass U { int u(T t) { return t.f(); } }\n",
        ["k/src/main/java/q/U.java", "return t.f();", "f"],
        false,
    ),
    (
        "the same where the Groovy source is in `buildSrc`, which only the build's scripts see",
        "=== m/src/main/java/p/T.java\npackage p;\npublic class T { public int f() { return 1; } }\n\
         === buildSrc/src/main/groovy/p/Any.groovy\npackage p\n\nclass T {}\n\
         === k/src/main/java/q/U.java\npackage q;\nimport p.T;\nclass U { int u(T t) { return t.f(); } }\n",
        ["k/src/main/java/q/U.java", "return t.f();", "f"],
        true,
    ),
    (
        "a member behind a parameter, a Kotlin file beside it declaring another type",
        "=== m/a/T.java\npackage a;\npublic class T { public int f() { return 1; } public int x; }\n\
         === m/a/K.kt\npackage a\nclass K\n\
         === m/a/U.java\npackage a;\nclass U { int u(T t) { return t.f(); } }\n",
        ["m/a/U.java", "return t.f();", "f"],
        true,
    ),
    (
        "a method over one of the same type arguments",
        "=== m/a/K.java\npackage a;\npublic class K {}\n\
         === m/e/K.java\npackage e;\npublic class K {}\n\
         === m/n/Up.java\npackage n;\nimport a.K;\nimport java.util.List;\nclass Up { int f(List<K> a) { return 1; } }\n\
         === m/n/Down.java\npackage n;\nimport a.K;\nimport java.util.List;\nclass Down extends Up { int f(List<K> a) { return 2; } }\n\
         === m/n/U.java\npackage n;\nclass U { int u(Down d) { return d.f(null); } }\n",
        ["m/n/U.java", "return d.f(null);", "f"],
        true,
    ),
    (
        "a method over one whose type arguments have the same names by other imports",
        "=== m/a/K.java\npackage a;\npublic class K {}\n\
         === m/e/K.java\npackage e;\npublic class K {}\n\
         === m/n/Up.java\npackage n;\nimport a.K;\nimport java.util.List;\nclass Up { int f(List<K> a) { return 1; } }\n\
         === m/n/Down.java\npackage n;\nimport e.K;\nimport java.util.List;\nclass Down extends Up { int f(List<K> a) { return 2; } }\n\
         === m/n/U.java\npackage n;\nclass U { int u(Down d) { return d.f(null); } }\n",
        ["m/n/U.java", "return d.f(null);", "f"],
        false,
    ),
    (
        "a method with type arguments over one of a plain type",
        "=== m/a/K.java\npackage a;\npublic class K {}\n\
         === m/e/K.java\npackage e;\npublic class K {}\n\
         === m/n/Up.java\npackage n;\nimport java.util.List;\nclass Up { int f(List a) { return 1; } }\n\
         === m/n/Down.java\npackage n;\nimport java.util.List;\nclass Down extends Up { int f(List<String> a) { return 2; } }\n\
         === m/n/U.java\npackage n;\nclass U { int u(Down d) { return d.f(null); } }\n",
        ["m/n/U.java", "return d.f(null);", "f"],
        false,
    ),
    (
        "a method over one whose type parameter has another bound",
        "=== m/a/K.java\npackage a;\npublic class K {}\n\
         === m/e/K.java\npackage e;\npublic class K {}\n\
         === m/n/Up.java\npackage n;\nimport java.util.List;\nclass Up { <T extends Number> int f(List<T> a) { return 1; } }\n\
         === m/n/Down.java\npackage n;\nimport java.util.List;\nclass Down extends Up { <T> int f(List<T> a) { return 2; } }\n\
         === m/n/U.java\npackage n;\nclass U { int u(Down d) { return d.f(null); } }\n",
        ["m/n/U.java", "return d.f(null);", "f"],
        false,
    ),
    (
        "a method over one whose bound has the same name by another import",
        "=== m/a/K.java\npackage a;\npublic class K {}\n\
         === m/e/K.java\npackage e;\npublic class K {}\n\
         === m/n/Up.java\npackage n;\nimport java.util.List;\nimport a.K;\nclass Up { <T extends K> int f(List<T> a) { return 1; } }\n\
         === m/n/Down.java\npackage n;\nimport java.util.List;\nimport e.K;\nclass Down extends Up { <T extends K> int f(List<T> a) { return 2; } }\n\
         === m/n/U.java\npackage n;\nclass U { int u(Down d) { return d.f(null); } }\n",
        ["m/n/U.java", "return d.f(null);", "f"],
        false,
    ),
    (
        "a method over one whose type argument from outside has the same name by another import",
        "=== m/a/K.java\npackage a;\npublic class K {}\n\
         === m/e/K.java\npackage e;\npublic class K {}\n\
         === m/n/Up.java\npackage n;\nimport java.util.List;\nclass Up { int f(Class<List> a) { return 1; } }\n\
         === m/n/Down.java\npackage n;\nimport java.awt.List;\nclass Down extends Up { int f(Class<List> a) { return 2; } }\n\
         === m/n/U.java\npackage n;\nclass U { int u(Down d) { return d.f(null); } }\n",
        ["m/n/U.java", "return d.f(null);", "f"],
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

/// A method, a type that inherits it, one that overrides it, and one that has only its name: each used behind a
/// parameter in a file of its own, on its fourth line, where nothing else asks for a parse.
const BEHIND: &str = "=== a/T.java\npackage a;\npublic class T { public int f() { return 1; } }\n\
    === a/Heir.java\npackage a;\npublic class Heir extends T {}\n\
    === a/Over.java\npackage a;\npublic class Over extends T { @Override public int f() { return 2; } }\n\
    === a/Other.java\npackage a;\npublic class Other { public int f() { return 3; } }\n\
    === n/ByT.java\npackage n;\nimport a.T;\nclass ByT {\nint u(T t) { return t.f(); }\n}\n\
    === n/ByHeir.java\npackage n;\nimport a.Heir;\nclass ByHeir {\nint u(Heir t) { return t.f(); }\n}\n\
    === n/ByOver.java\npackage n;\nimport a.Over;\nclass ByOver {\nint u(Over t) { return t.f(); }\n}\n\
    === n/ByOther.java\npackage n;\nimport a.Other;\nclass ByOther {\nint u(Other t) { return t.f(); }\n}\n";

#[test]
fn should_prove_each_use_of_the_target_behind_a_value_when_its_references_are_asked() {
    // given
    let mut world = view(BEHIND);
    // when
    let answers = ["a/T.java", "a/Over.java", "a/Other.java"].map(|of| refs(&mut world, of, "f()"));
    // then: no use is left out, whether another's is said to be so or not
    let uses = ["ByT", "ByHeir", "ByOver", "ByOther"].map(|user| {
        let file = format!("n/{user}.java");
        answers.each_ref().map(|answer| on_line(answer, &file, 3))
    });
    let exact = uses.map(|each| each.map(|found| found == Use::Exact));
    let want = [
        [true, false, false],
        [true, false, false],
        [false, true, false],
        [false, false, true],
    ];
    assert_eq!(exact, want, "{uses:?}");
    assert!(!uses.concat().contains(&Use::Missing), "{uses:?}");
}

/// The filter before the parse reads the type that a value's own text says.
#[test]
fn should_prove_a_use_in_both_directions_when_new_or_a_cast_says_the_type_before_it() {
    // given: `new`, a cast and a `var` in files of their own, of the type, of another with a method of the name
    let uses = [
        "return new T().f();",
        "return ((T) o).f();",
        "var t = new T(); return t.f();",
    ];
    let mut text = String::from(
        "=== a/T.java\npackage a;\npublic class T { public int f() { return 1; } }\n\
         === b/T.java\npackage b;\npublic class T { public int f() { return 2; } }\n",
    );
    for (at, used) in uses.iter().enumerate() {
        for package in ["a", "b"] {
            let _ = write!(
                text,
                "=== n/{package}{at}.java\npackage n;\nimport {package}.T;\nclass {package}{at} {{\nint u(Object o) {{ {used} }}\n}}\n"
            );
        }
    }
    let mut world = view(&text);
    // when
    let answer = refs(&mut world, "a/T.java", "f()");
    // then
    for (at, used) in uses.iter().enumerate() {
        assert_eq!(
            on_line(&answer, &format!("n/a{at}.java"), 3),
            Use::Exact,
            "{used}"
        );
        assert_ne!(
            on_line(&answer, &format!("n/b{at}.java"), 3),
            Use::Exact,
            "{used}"
        );
        let last = used.rsplit("; ").next().unwrap_or(used);
        assert!(
            proved(&mut world, &format!("n/a{at}.java"), last, "f"),
            "{used}"
        );
    }
}

/// The filter before the parse knows the type of a field that another file declares.
#[test]
fn should_prove_a_use_in_both_directions_when_the_field_before_it_is_inherited() {
    // given: a field of the file, and one of the class above
    let mut world = view(
        "=== a/T.java\npackage a;\npublic class T { public int f() { return 1; } }\n\
         === n/Up.java\npackage n;\nimport a.T;\nclass Up { T t; }\n\
         === n/Own.java\npackage n;\nimport a.T;\nclass Own { T t;\nint u() { return t.f(); }\n}\n\
         === n/Heir.java\npackage n;\nclass Heir extends Up {\nint u() { return t.f(); }\n}\n",
    );
    // when
    let answer = refs(&mut world, "a/T.java", "f()");
    // then
    assert_eq!(on_line(&answer, "n/Own.java", 3), Use::Exact);
    assert_eq!(on_line(&answer, "n/Heir.java", 2), Use::Exact);
    assert!(proved(&mut world, "n/Heir.java", "return t.f();", "f"));
}
