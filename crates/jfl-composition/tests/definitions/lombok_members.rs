//! The members that Lombok may have added to a type (PROJ-06, step 1): what is proved in a file that uses it, and what
//! is not, since a member may be there that no file shows.
//!
//! **A proof holds whether Lombok runs or not,** so a name that the one program binds to a generated member and the other
//! to a written one is proved in neither. The programs of a logger, a constructor annotation, `@Builder`,
//! `@SuperBuilder`, `@FieldNameConstants` and `@Helper` were compiled with Lombok 1.18.38 and without it, and bind apart.
//! Beside each is what stays proved, so that no case passes for proving nothing.

use jfl_application::QueryCache;

use super::generated::refs;
use super::given::World;
use super::lent::view;
use super::lombok_config::{Use, on_line};
use super::proofs::proved;

/// A line of a file, the name asked at its last place there, and whether it is proved.
type Asked = (&'static str, &'static str, &'static str, bool);

/// What a case shows, its files (a line `=== <path>` before each), and what is asked.
type Case = (&'static str, &'static str, &'static [Asked]);

/// The names of `asked` that `files` proves and should not, or the other way round.
fn wrong(files: &str, asked: &[Asked]) -> Vec<String> {
    let mut world = view(files);
    let wrong = asked
        .iter()
        .filter(|(path, line, name, proves)| proved(&mut world, path, line, name) != *proves);
    wrong
        .map(|(path, line, name, proves)| format!("{path}: `{name}` of `{line}`, not {proves}"))
        .collect()
}

/// The same of each of `cases`, with what it shows.
fn wrong_in(cases: &[Case]) -> Vec<String> {
    let each = cases.iter().flat_map(|(shows, files, asked)| {
        let wrong = wrong(files, asked).into_iter();
        wrong.map(move |wrong| format!("{shows}: {wrong}"))
    });
    each.collect()
}

/// `S.f` returns the generated field, and `O.log` where Lombok does not run. `N` beside it has none.
const LOGGED: &str = "=== p/O.java
package p;
import lombok.extern.slf4j.Slf4j;
class O {
    static int log = 5;
    static int LOG = 6;
    static int size() { return 7; }
    @Slf4j
    static class S {
        Object f() { return log; }
        Object g() { return LOG; }
        Object h() { return size(); }
        Object made() { return new S(); }
        static class In {
            Object i() { return log ; }
        }
    }
    static class N {
        Object n() { return log  ; }
    }
}
";

#[test]
fn should_refuse_a_logger_s_name_alone_when_a_type_has_one() {
    // given
    let cases: [Case; 3] = [
        (
            "a nested type's logger, and a field of the type around it",
            LOGGED,
            &[
                ("p/O.java", "f() { return log; }", "log", false),
                ("p/O.java", "return log ; }", "log", false),
                ("p/O.java", "g() { return LOG; }", "LOG", true),
                ("p/O.java", "h() { return size(); }", "size", true),
                ("p/O.java", "return new S(); }", "S", true),
                ("p/O.java", "return log  ; }", "log", true),
            ],
        ),
        (
            "a logger beside an inherited field",
            "=== p/B.java\npackage p;\nclass B { protected int log; protected int rest; }\n\
             === p/A.java\npackage p;\nimport lombok.extern.slf4j.Slf4j;\n@Slf4j\nclass A extends B {\n\
             Object f() { return log; }\nObject g() { return rest; }\n}\n",
            &[
                ("p/A.java", "return log; }", "log", false),
                ("p/A.java", "return rest; }", "rest", true),
            ],
        ),
        (
            "a logger's own field, written: Lombok adds no second",
            "=== p/A.java\npackage p;\nimport lombok.extern.slf4j.Slf4j;\n@Slf4j\nclass A {\nint log;\n\
             Object f() { return log; }\n}\n",
            &[("p/A.java", "return log; }", "log", true)],
        ),
    ];
    // when
    let wrong = wrong_in(&cases);
    // then
    assert_eq!(wrong, Vec::<String>::new());
}

/// The name of the field is one of the view's, whichever file says it.
#[test]
fn should_refuse_the_name_that_a_config_gives_a_logger_when_it_has_the_key() {
    let asked = |log, upper, size| {
        [
            ("p/O.java", "f() { return log; }", "log", log),
            ("p/O.java", "g() { return LOG; }", "LOG", upper),
            ("p/O.java", "h() { return size(); }", "size", size),
        ]
    };
    let cases = [
        ("", asked(false, true, true)),
        ("lombok.log.fieldName = LOG\n", asked(false, false, true)),
        ("LOMBOK.LOG.FIELDNAME=LOG\n", asked(false, false, true)),
        ("lombok.log.fieldName = other\n", asked(false, true, true)),
        // not known: as before the rule
        ("import other.config\n", asked(false, false, false)),
        ("# lombok.log.fieldName = LOG\n", asked(false, false, false)),
    ];
    for (config, asked) in cases {
        // given
        let files = format!("{LOGGED}=== lombok.config\n{config}");
        // when
        let wrong = wrong(&files, &asked);
        // then
        assert_eq!(wrong, Vec::<String>::new(), "{config:?}");
    }
}

#[test]
fn should_change_the_next_answer_when_a_config_changes() {
    // given: one cache for all the questions, as the daemon has
    let mut world = view(&format!("{LOGGED}=== lombok.config\n"));
    let cache = QueryCache::new(jfl_composition::languages::resolvers());
    let line = "g() { return LOG";
    let at = world.text("p/O.java").find(line).unwrap();
    let at = at.saturating_add(line.len()).saturating_sub("LOG".len());
    let at = u32::try_from(at).unwrap();
    let proves = |world: &mut World| !world.def("p/O.java", at, &cache).exact().is_empty();
    // when
    let mut said = vec![proves(&mut world)];
    for config in ["lombok.log.fieldName = LOG", "", "import other.config", ""] {
        world
            .tree
            .write("m/lombok.config", config.as_bytes())
            .unwrap();
        said.push(proves(&mut world));
    }
    // then
    assert_eq!(said, [true, false, true, false, true]);
}

/// The use of `log` in `S` is neither a use of `O.log` nor known to be another's.
#[test]
fn should_list_a_use_as_possible_when_a_logger_may_have_taken_its_name() {
    // given
    let mut world = view(LOGGED);
    // when
    let answer = refs(&mut world, "p/O.java", "log = 5");
    // then
    let on = |line| on_line(&answer, "p/O.java", line);
    assert_eq!([on(8), on(17)], [Use::Possible, Use::Exact]);
}

#[test]
fn should_refuse_every_constructor_when_an_annotation_adds_one() {
    // given
    let cases: [Case; 2] = [
        (
            "a written constructor of the same number of parameters",
            "=== p/A.java\npackage p;\nimport lombok.RequiredArgsConstructor;\n@RequiredArgsConstructor\nclass A {\n\
             final Integer v;\nA(Object o) { v = null; }\nstatic int size() { return 1; }\n\
             static Object x() { return new A(5); }\nstatic Object y() { return new A((Object) \"x\"); }\n\
             static Object z() { return size(); }\n}\n\
             === p/B.java\npackage p;\nclass B {\nB(Object o) {}\nstatic Object b() { return new B(5); }\n\
             static Object a() { return new A(5); }\n}\n",
            &[
                ("p/A.java", "return new A(5);", "A", false),
                ("p/A.java", "return new A((Object)", "A", false),
                ("p/A.java", "return size();", "size", true),
                ("p/B.java", "return new A(5);", "A", false),
                ("p/B.java", "return new B(5);", "B", true),
            ],
        ),
        (
            "no written constructor, and a type in the annotated one",
            "=== p/A.java\npackage p;\nimport lombok.NoArgsConstructor;\n@NoArgsConstructor\nclass A {\n\
             static class In {}\nstatic Object a() { return new A(); }\nstatic Object i() { return new In(); }\n}\n",
            &[
                ("p/A.java", "return new A();", "A", false),
                ("p/A.java", "return new In();", "In", true),
            ],
        ),
    ];
    // when
    let wrong = wrong_in(&cases);
    // then
    assert_eq!(wrong, Vec::<String>::new());
}

#[test]
fn should_refuse_every_method_when_a_constructor_annotation_names_one() {
    // given: `of()` is the generated one in `N` and below it, and `O`'s where Lombok does not run
    const PROGRAM: &str = "=== p/O.java\npackage p;\nimport lombok.NoArgsConstructor;\nclass O {\n\
        static Object of() { return null; }\nNAMING\nstatic class N {\nObject n() { return of(); }\n}\n\
        static class D extends N {\nObject d() { return of() ; }\n}\n\
        static class Beside {\nObject b() { return of()  ; }\n}\n}\n";
    let asked = |proves| {
        [
            ("p/O.java", "return of();", "of", proves),
            ("p/O.java", "return of() ;", "of", proves),
            ("p/O.java", "return of()  ;", "of", true),
        ]
    };
    let cases = [
        ("@NoArgsConstructor", asked(true)),
        ("@NoArgsConstructor(staticName = \"of\")", asked(false)),
        (
            "@NoArgsConstructor(staticName = \"o\" + \"f\")",
            asked(false),
        ),
        (
            "@lombok.NoArgsConstructor(staticName = \"of\")",
            asked(false),
        ),
    ];
    for (naming, asked) in cases {
        // when
        let wrong = wrong(&PROGRAM.replace("NAMING", naming), &asked);
        // then
        assert_eq!(wrong, Vec::<String>::new(), "{naming}");
    }
}

/// `A` with a nested type that has no annotation and is below `Base`, whose `nick` the generated field of the name
/// hides; a type nested in that one, one of another file below it, and one beside `A`.
fn builder(import: &str, on_class: &str, member: &str, nested: &str) -> String {
    let (_, name) = nested.split_once("class ").unwrap();
    let name = name.split('<').next().unwrap();
    format!(
        "=== p/Base.java\npackage p;\npublic class Base {{ public static String nick; }}\n\
         === p/A.java\npackage p;\nimport lombok.{import};\n{on_class}\npublic class A {{\nString nick;\n{member}\n\
         public static {nested} extends Base {{\nObject in() {{ return nick; }}\n\
         static class Deep extends Base {{\nObject deep() {{ return nick ; }}\n}}\n}}\n}}\n\
         class Beside extends Base {{\nObject beside() {{ return nick  ; }}\n}}\n\
         === p/Far.java\npackage p;\nclass Far extends A.{name} {{\nObject far() {{ return nick; }}\n}}\n\
         === q/User.java\npackage q;\nimport p.A.{name};\nclass User {{\nObject user() {{ return {name}.nick; }}\n}}\n"
    )
}

/// Nested types with no parent, whose name would be looked up through `A` and so refused by it: here only what each of
/// them was given refuses. With Lombok `in` returns the `nick` it writes into `ABuilder`.
const NESTED: &str = "=== p/A.java
package p;
import lombok.Builder;
public class A {
    static String nick;
    @Builder static A make(String nick) { return null; }
    public static class ABuilder {
        Object in() { return nick; }
        public static class Deep {
            static Object made() { return new ABuilder(); }
        }
    }
}
=== q/User.java
package q;
import p.A.ABuilder.Deep;
class User {
    Object deep() { return new Deep(); }
}
";

/// The names of [`builder`], all proved but for the type beside when `A` is not known.
const fn builder_asked(proves: bool) -> [Asked; 5] {
    [
        ("p/A.java", "in() { return nick; }", "nick", proves),
        ("p/A.java", "return nick ; }", "nick", proves),
        ("p/Far.java", "return nick; }", "nick", proves),
        ("q/User.java", ".nick; }", "nick", proves),
        ("p/A.java", "return nick  ; }", "nick", true),
    ]
}

#[test]
fn should_refuse_what_is_nested_at_any_depth_when_a_feature_may_write_into_it() {
    // given: the feature, on the class or on a member, and the nested type that it writes into
    let made = "@Builder static A make(String nick) { return null; }";
    let constructor = "A() {}\n@Builder A(String nick) {}";
    let cases = [
        ("Builder", "@Builder", "", "class ABuilder"),
        (
            "Builder",
            "@Builder(builderClassName = \"Kit\")",
            "",
            "class Kit",
        ),
        ("Builder", "", constructor, "class ABuilder"),
        ("Builder", "", made, "class ABuilder"),
        (
            "experimental.SuperBuilder",
            "@SuperBuilder",
            "",
            "abstract class ABuilder<C extends A, B extends A.ABuilder<C, B>>",
        ),
        (
            "experimental.FieldNameConstants",
            "@FieldNameConstants",
            "",
            "class Fields",
        ),
    ];
    for (import, on_class, member, nested) in cases {
        let files = builder(import, on_class, member, nested);
        // when
        let refused = wrong(&files, &builder_asked(false));
        // then: the same without the annotation proves each
        let plain = files.replace("@Builder ", "").replace(on_class, "");
        let proved = wrong(&plain, &builder_asked(true));
        let none = Vec::<String>::new();
        assert_eq!(
            (refused, proved),
            (none.clone(), none),
            "{on_class}{member}"
        );
    }
    let asked = |proves| {
        [
            ("p/A.java", "return nick; }", "nick", proves),
            ("p/A.java", "return new ABuilder();", "ABuilder", proves),
            ("q/User.java", "return new Deep();", "Deep", proves),
        ]
    };
    let mut said = wrong(NESTED, &asked(false));
    said.extend(wrong(&NESTED.replace("@Builder ", ""), &asked(true)));
    assert_eq!(said, Vec::<String>::new());
}

/// A file of a class with `code` in one method, and a class beside it.
fn whole_file(import: &str, on_class: &str, code: &str) -> String {
    format!(
        "=== p/A.java\npackage p;\n{import}\n{on_class}\nclass A {{\nstatic int say() {{ return 1; }}\n\
         int f(String name) {{\n{code}\nreturn say();\n}}\n}}\n\
         class Beside {{\nstatic int size() {{ return 1; }}\nint b() {{ return size(); }}\n}}\n"
    )
}

#[test]
fn should_refuse_the_whole_file_when_a_feature_changes_calls_or_cannot_be_placed() {
    // given: with `@Helper`, `say()` after the class is `H`'s
    let helper = "class H { int say() { return 2; } }";
    let cases = [
        (
            "import lombok.experimental.Helper;",
            "",
            format!("@Helper {helper}"),
            false,
        ),
        (
            "import lombok.experimental.Helper;",
            "",
            helper.to_owned(),
            true,
        ),
        (
            "import lombok.experimental.ExtensionMethod;",
            "@ExtensionMethod(String.class)",
            String::new(),
            false,
        ),
        (
            "import lombok.extern.slf4j.Slf4j;",
            "",
            format!("@Slf4j {helper}"),
            false,
        ),
        (
            "",
            "",
            format!("@lombok.extern.slf4j.Slf4j {helper}"),
            false,
        ),
        (
            "import lombok.NonNull;",
            "",
            format!("@lombok . extern.slf4j.Slf4j {helper}"),
            false,
        ),
        (
            "import lombok.*;",
            "",
            "@Cleanup var in = new java.io.StringReader(name);".to_owned(),
            true,
        ),
        (
            "import lombok.*;",
            "@Deprecated",
            "@NonNull String s = name;".to_owned(),
            true,
        ),
        // on demand, an annotation that no table has
        ("import lombok.*;", "@Fresh", String::new(), false),
        (
            "import lombok.*;\nimport x.Fresh;",
            "@Fresh",
            String::new(),
            true,
        ),
    ];
    for (import, on_class, code, proves) in cases {
        let files = whole_file(import, on_class, &code);
        // when
        let wrong = wrong(&files, &[("p/A.java", "return size(); }", "size", proves)]);
        // then
        assert_eq!(wrong, Vec::<String>::new(), "{import} {on_class} {code}");
    }
}

#[test]
fn should_refuse_a_plain_call_when_a_helper_class_has_a_method_of_its_name() {
    // given
    let code = "@Helper class H { int say() { return 2; } }";
    let files = whole_file("import lombok.experimental.Helper;", "", code);
    // when
    let wrong = wrong(&files, &[("p/A.java", "\nreturn say();", "say", false)]);
    // then
    assert_eq!(wrong, Vec::<String>::new());
}

#[test]
fn should_say_no_more_than_before_when_the_view_has_a_lombok_of_its_own() {
    // given: a file of the package, and one that uses it
    let own = "=== lombok/extern/slf4j/Slf4j.java\npackage lombok.extern.slf4j;\n@Deprecated\n\
               public @interface Slf4j { class In { static int size() { return 1; } int i() { return size(); } } }\n";
    let files = format!("{LOGGED}{own}");
    // when
    let wrong = wrong(
        &files,
        &[
            ("p/O.java", "h() { return size(); }", "size", false),
            (
                "lombok/extern/slf4j/Slf4j.java",
                "i() { return size(); }",
                "size",
                false,
            ),
        ],
    );
    // then
    assert_eq!(wrong, Vec::<String>::new());
}
