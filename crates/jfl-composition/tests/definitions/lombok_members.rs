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
use super::layout::last;
use super::lent::view;
use super::lombok_config::{Use, on_line};
use super::proofs::proved;

/// A line of a file, the name asked at its last place there, and whether it is proved.
pub(super) type Asked = (&'static str, &'static str, &'static str, bool);

/// What a case shows, its files (a line `=== <path>` before each), and what is asked.
pub(super) type Case = (&'static str, &'static str, &'static [Asked]);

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
pub(super) fn wrong_in(cases: &[Case]) -> Vec<String> {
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
fn should_refuse_a_call_behind_this_when_the_file_has_extension_methods() {
    // given: Lombok 1.18.38 makes `user.go()` a call of `Ext.go` and leaves `this.go()`,
    // so that refusing the second costs a right answer and prevents no wrong one: the calls of such a file are not
    // told apart
    let user = |import: &str, on_class: &str| {
        format!(
            "=== p/User.java\npackage p;\n{import}\n{on_class}\nclass User {{\nint go;\nint go() {{ return 1; }}\n\
             int f(int go) {{ return this.go(); }}\nint g(int go) {{ return this.go; }}\n}}\n\
             class Ext {{\npublic static int go(User user) {{ return 2; }}\n}}\n"
        )
    };
    let extended = user(
        "import lombok.experimental.ExtensionMethod;",
        "@ExtensionMethod(Ext.class)",
    );
    let asked = |proves: bool| {
        [
            ("p/User.java", "return this.go(); }", "go", proves),
            ("p/User.java", "return this.go; }", "go", true),
        ]
    };
    // when
    let extended = wrong(&extended, &asked(false));
    let plain = wrong(&user("", ""), &asked(true));
    // then: a field that the class declares is its own, whatever Lombok adds
    assert_eq!(extended, Vec::<String>::new());
    assert_eq!(plain, Vec::<String>::new());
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

#[test]
fn should_refuse_a_name_when_a_lazy_getter_s_local_has_it() {
    // given: Lombok 1.18.38 moves the initializer below `Object $value = this.f.get();` and into
    // `final Object actualValue = …;`, and javac binds the two names to those
    let files = "=== p/L.java
package p;
class L {
    static Object $value = 1;
    static Object actualValue = 3;
    static Object other = 2;
    @lombok.Getter(lazy = true) private final Object k = false ? actualValue : 1;
    @lombok.Getter(lazy = true) private final Object l = this.actualValue;
    @lombok.Getter(lazy = true) private final Object f = $value;
    @lombok.Getter(lazy = true) private final Object g = String.valueOf($value.hashCode());
    @lombok.Getter(lazy = true) private final java.util.function.Supplier<Object> h = () -> $value ;
    @lombok.Getter(lazy = true) private final Object i = other;
    @lombok.Getter(lazy = true) private final Object j = this.$value;
    Object m() { return $value  ; }
}
";
    // when
    let wrong = wrong(
        files,
        &[
            ("p/L.java", "f = $value;", "$value", false),
            ("p/L.java", "$value.hashCode()", "$value", false),
            ("p/L.java", "() -> $value ;", "$value", false),
            ("p/L.java", "false ? actualValue", "actualValue", false),
            ("p/L.java", "l = this.actualValue;", "actualValue", true),
            ("p/L.java", "i = other;", "other", true),
            ("p/L.java", "j = this.$value;", "$value", true),
            ("p/L.java", "return $value  ;", "$value", true),
        ],
    );
    // then
    assert_eq!(wrong, Vec::<String>::new());
}

#[test]
fn should_offer_the_class_beside_its_constructor_when_another_may_have_been_added() {
    // given: a class and records with a constructor that Lombok or the record adds beside a written one of the same
    // number of arguments, a class with six written ones, and types to which nothing is added: a class, and records
    // that write their canonical constructor, compact or in full
    const USER: &str = "k/src/main/java/q/U.java";
    let a = "package p;\n@lombok.AllArgsConstructor public class A {\n  int a; String b;\n  public A(String b, int a) {}\n}\n";
    let r = "package p;\npublic record R(int a, String b) {\n  public R(String b, int a) { this(a, b); }\n  public R(int a) { this(a, null); }\n}\n";
    let v = "package p;\npublic record V(int a, String... b) {\n  public V(String a) { this(1, a); }\n}\n";
    let c = "package p;\npublic record C(int a, String b) {\n  public C {}\n}\n";
    let d = "package p;\npublic record D(int a, String b) {\n  public D(int a, String b) { this.a = a; this.b = b; }\n}\n";
    let six: String = ["int", "long", "char", "byte", "short", "float"]
        .iter()
        .map(|of| format!("  public S({of} a) {{}}\n"))
        .collect();
    let s =
        format!("package p;\n@lombok.AllArgsConstructor public class S {{\n  double a;\n{six}}}\n");
    let w = "package p;\npublic class W {\n  public W(int a) {}\n}\n";
    let single = "import p.A;\nimport p.C;\nimport p.D;\nimport p.R;\nimport p.S;\nimport p.V;\nimport p.W;\n";
    // when: the class is proved by an import of its own, and only likely by one on demand
    let cache = QueryCache::new(jfl_composition::languages::resolvers());
    for import in [single, "import p.*;\n"] {
        let u = format!(
            "package q;\n{import}class U {{\n  Object a = new A(1, null);\n  Object b = new A(1);\n  Object c = new R(1, null);\n  Object d = new R(1);\n  Object e = new S(1);\n  Object f = new W(1);\n  Object g = new V(1);\n  Object h = new C(1, null);\n  Object i = new D(1, null);\n}}\n"
        );
        let mut world = World::new(vec![
            (USER.to_owned(), u.into()),
            ("m/src/main/java/p/A.java".to_owned(), a.into()),
            ("m/src/main/java/p/R.java".to_owned(), r.into()),
            ("m/src/main/java/p/V.java".to_owned(), v.into()),
            ("m/src/main/java/p/C.java".to_owned(), c.into()),
            ("m/src/main/java/p/D.java".to_owned(), d.into()),
            ("m/src/main/java/p/S.java".to_owned(), s.clone().into()),
            ("m/src/main/java/p/W.java".to_owned(), w.into()),
        ]);
        let mut places = |asked: &str| {
            let at = last(&world, USER, asked);
            let envelope = world.def(USER, at, &cache);
            let likely = envelope.likely_definition().iter();
            let likely: Vec<u32> = likely
                .map(|hit| hit.location.range.start().line())
                .collect();
            let proved = envelope.exact().iter();
            let proved: Vec<u32> = proved.map(|l| l.range.start().line()).collect();
            (proved, likely)
        };
        // then: the lines of the class and of the constructor that the number leaves
        for (asked, want) in [
            ("a = new A", vec![1, 3]),
            ("b = new A", vec![1]),
            ("c = new R", vec![1, 2]),
            ("g = new V", vec![1, 2]),
            // six and the class would be too many to be likely
            ("e = new S", vec![1]),
        ] {
            assert_eq!(places(asked), (vec![], want), "{asked}, {import}");
        }
        // and the constructor alone where nothing is added, or nothing of that number of arguments: proved for a
        // class that is, never for a record
        for (asked, line, class) in [
            ("f = new W", 2, true),
            ("d = new R", 3, false),
            ("h = new C", 2, false),
            ("i = new D", 2, false),
        ] {
            let want = if class && import == single {
                (vec![line], vec![])
            } else {
                (vec![], vec![line])
            };
            assert_eq!(places(asked), want, "{asked}, {import}");
        }
    }
}

/// A field made lazily is an `AtomicReference`, whose `get` it then is (run with Lombok 1.18.38, each form). Any other
/// `@Getter` leaves the field its type, and is no reason to refuse.
#[test]
fn should_refuse_a_member_behind_a_field_when_lombok_may_change_the_field_s_type() {
    // given
    let cases = [
        ("@Deprecated", true),
        ("@Getter", true),
        ("@Getter(AccessLevel.PACKAGE)", true),
        ("@Getter(lazy = true)", false),
        ("@lombok.Getter(lazy=true)", false),
        ("@Getter(value = AccessLevel.PACKAGE, lazy = true)", false),
        ("@Deprecated @Getter(lazy = true)", false),
        ("@Getter(l\\u0061zy = true)", false),
        ("@G\\u0065tter(lazy = true)", false),
        ("@G\\u0065tter(l\\u0061zy = true)", false),
    ];
    for (annotation, proves) in cases {
        let files = format!(
            "=== p/Holder.java\npackage p;\nclass Holder {{ Object get() {{ return null; }} }}\n\
             === p/A.java\npackage p;\nimport lombok.AccessLevel;\nimport lombok.Getter;\nclass A {{\n\
             {annotation} private final Holder x = new Holder();\n\
             Object f() {{ return x.get(); }}\nObject g() {{ return this.x.get(); }}\n}}\n"
        );
        // when
        let asked = [
            ("p/A.java", "return x.get();", "get", proves),
            ("p/A.java", "return this.x.get();", "get", proves),
        ];
        let wrong = wrong(&files, &asked);
        // then
        assert_eq!(wrong, Vec::<String>::new(), "{annotation}");
    }
}

/// `p/A.java` with `member` in a class `A` that has `on_class` on it, and `above`, the file that it takes a method from.
fn accessor(above: &str, on_class: &str, class: &str, code: &str) -> String {
    format!(
        "=== p/Above.java\npackage p;\n{above}\n=== p/A.java\npackage p;\nimport lombok.*;\nimport lombok.experimental.*;\n\
         {on_class}\n{class} {{\n{code}\n}}\n"
    )
}

/// **The trap:** the text binds `getCode()` to the method above, and Lombok writes one into `A` that takes its place, for a
/// method above stops no accessor. Found on the lombok corpus, in an enum.
#[test]
fn should_refuse_a_call_when_lombok_may_write_its_method_nearer_than_the_written_one() {
    const CALLS: &str = "Object f() { return getCode(); }\nObject g() { return this.getCode() ; }\n\
                         Object h() { return other(); }";
    // given: what is above, how `A` is below it, and what it holds
    let one = "interface Coded { String getCode(); String other(); }";
    let generic = "interface Coded<T> { T getCode(); T other(); }";
    let parent = "abstract class Coded { String getCode() { return null; } String other() { return null; } }";
    let two = "interface Coded { String getCode(); }\ninterface Named { String other(); }";
    let diamond = "interface Root { String getCode(); String other(); }\ninterface L extends Root {}\n\
                   interface R extends Root {}";
    let far = "abstract class Root { String getCode() { return null; } String other() { return null; } }\n\
               abstract class Coded extends Root {}";
    let field = "private String code;";
    let cases = [
        (
            "an interface of an enum",
            one,
            "enum A implements Coded",
            "X;\nprivate String code;",
        ),
        (
            "an interface",
            one,
            "abstract class A implements Coded",
            field,
        ),
        (
            "a generic one",
            generic,
            "abstract class A implements Coded<String>",
            field,
        ),
        ("a class", parent, "class A extends Coded", field),
        (
            "two interfaces",
            two,
            "abstract class A implements Coded, Named",
            field,
        ),
        (
            "a diamond",
            diamond,
            "abstract class A implements L, R",
            field,
        ),
        ("a class further up", far, "class A extends Coded", field),
    ];
    let mut said = Vec::new();
    for (shows, above, class, member) in cases {
        for on_class in ["@Getter", "@Data", "@lombok.Getter @ToString", ""] {
            let code = format!("{member}\n{CALLS}");
            // A later `Enum` may have any of these names, so none is proved in an enum (PREC-26).
            let known = !class.starts_with("enum");
            // when
            let wrong = wrong(
                &accessor(above, on_class, class, &code),
                &[
                    (
                        "p/A.java",
                        "return getCode();",
                        "getCode",
                        known && on_class.is_empty(),
                    ),
                    (
                        "p/A.java",
                        "return this.getCode() ;",
                        "getCode",
                        known && on_class.is_empty(),
                    ),
                    ("p/A.java", "return other();", "other", known),
                ],
            );
            said.extend(
                wrong
                    .iter()
                    .map(|wrong| format!("{shows}, {on_class}: {wrong}")),
            );
        }
    }
    // then
    assert_eq!(said, Vec::<String>::new());
}

/// The same where the written method is of a type around, and where `A` itself is above, in another file.
#[test]
fn should_refuse_a_call_when_the_accessor_is_of_a_type_on_the_way_out_or_up() {
    // given
    let nested = |on_class: &str| {
        format!(
            "=== p/O.java\npackage p;\nimport lombok.*;\nclass O {{\nint getCode() {{ return 1; }}\nint size() {{ return 1; }}\n\
             {on_class} class A {{\nint code;\nObject f() {{ return getCode(); }}\nObject g() {{ return size(); }}\n\
             class Deep {{ Object d() {{ return getCode() ; }} }}\n}}\nclass Beside {{ Object b() {{ return getCode()  ; }} }}\n}}\n\
             === p/Far.java\npackage p;\nclass Far {{\nint getCode() {{ return 1; }}\nint size() {{ return 1; }}\n\
             class B extends O.A {{\nB() {{ new O().super(); }}\nObject f() {{ return getCode(); }}\n}}\n}}\n"
        )
    };
    let asked = |proves| {
        [
            ("p/O.java", "return getCode();", "getCode", proves),
            ("p/O.java", "return getCode() ;", "getCode", proves),
            ("p/O.java", "return getCode()  ;", "getCode", true),
            ("p/O.java", "return size();", "size", true),
            ("p/Far.java", "return getCode();", "getCode", proves),
        ]
    };
    // when
    let refused = wrong(&nested("@Getter"), &asked(false));
    let proved = wrong(&nested(""), &asked(true));
    // then
    assert_eq!((refused, proved), (Vec::new(), Vec::<String>::new()));
}

/// Each name was seen with Lombok 1.18.38, but for `hasTip()`, `getTip()` and `isTip()` of a field of that name, which it
/// wrote before 0.10 (its changelog).
#[test]
fn should_refuse_the_names_that_a_feature_may_write_and_no_other_when_it_is_on_the_type() {
    // given: what is on `A`, its field, a `lombok.config`; a name that may be written, and one that may not
    let cases = [
        ("@Getter", "int code;", "", "getCode", "code"),
        ("@Getter", "int code;", "", "getcode", "getCod"),
        ("@Setter", "int code;", "", "setCode", "putCode"),
        ("@Getter", "boolean on;", "", "isOn", "hasOn"),
        ("@Getter", "boolean on;", "", "getOn", "isOnly"),
        ("@Getter", "boolean isOn;", "", "isOn", "on"),
        ("@Getter", "Boolean isOn;", "", "getIsOn", "isIsO"),
        ("@Setter", "boolean isOn;", "", "setOn", "setO"),
        ("@Setter", "boolean isOn;", "", "setIsOn", "setIs"),
        ("@Getter", "int uShape;", "", "getuShape", "getShape"),
        ("@Getter", "int uShape;", "", "getUShape", "uShape"),
        ("@Getter", "int \u{131}d;", "", "getId", "getIde"),
        ("@Getter", "int \u{1c6}x;", "", "get\u{1c5}x", "getx"),
        ("@Getter", "boolean hasTip;", "", "hasTip", "tip"),
        ("@Getter", "boolean getTip;", "", "getTip", "tip"),
        ("", "@Getter int code;", "", "getCode", "code"),
        ("", "@Setter int code;", "", "setCode", "code"),
        ("@Data", "int code;", "", "canEqual", "sameAs"),
        ("@Value", "int code;", "", "getCode", "code"),
        ("@Value", "int code;", "", "canEqual", "sameAs"),
        ("@Value", "int code;", "", "", "withCode"),
        ("@With", "int code;", "", "withCode", "getOther"),
        ("@With", "boolean isOn;", "", "withOn", "getOther"),
        (
            "@FieldDefaults(makeFinal = true)",
            "int code;",
            "",
            "",
            "getCode",
        ),
        ("@EqualsAndHashCode", "int code;", "", "canEqual", "getCode"),
        ("@ToString", "int code;", "", "", "getCode"),
        (
            "@Data(staticConstructor = \"of\")",
            "int code;",
            "",
            "of",
            "",
        ),
        // the style, wherever it is said
        (
            "@Getter @Accessors(chain = true)",
            "int code;",
            "",
            "getCode",
            "code",
        ),
        (
            "@Getter @Accessors(fluent = true)",
            "int code;",
            "",
            "code",
            "cod",
        ),
        (
            "@Getter @Accessors(prefix = \"m\")",
            "int mCode;",
            "",
            "getCode",
            "getOther",
        ),
        (
            "@Getter @Accessors(prefix = \"m\", fluent = true)",
            "int mCode;",
            "",
            "code",
            "other",
        ),
        (
            "@Getter",
            "@Accessors(fluent = true) int code;",
            "",
            "code",
            "cod",
        ),
        (
            "@Getter",
            "int code;",
            "lombok.accessors.fluent = true",
            "code",
            "cod",
        ),
        (
            "@Getter",
            "int code;",
            "LOMBOK.accessors.fluent = true",
            "code",
            "cod",
        ),
        (
            "@Getter",
            "int code;",
            "lombok.accessors.fluent = false",
            "getCode",
            "code",
        ),
        (
            "@Getter",
            "int mCode;",
            "lombok.accessors.prefix += m",
            "getCode",
            "getOther",
        ),
        (
            "@Getter",
            "int uShape;",
            "lombok.accessors.capitalization = beanspec",
            "getuShape",
            "uShape",
        ),
        // a logger's field that is not static has an accessor like any other
        (
            "@Slf4j @Getter",
            "int code;",
            "lombok.log.fieldIsStatic = false",
            "getLog",
            "getLogger",
        ),
        (
            "@Slf4j @Getter",
            "int code;",
            "lombok.log.fieldName = myLog",
            "getMyLog",
            "getLogger",
        ),
    ];
    let mut said = Vec::new();
    for (on_class, field, config, written, other) in cases {
        for (name, proves) in [(written, false), (other, true)] {
            // `toString` is the `Object`'s too, and so never proved.
            if name.is_empty() {
                continue;
            }
            let above = format!("class Above {{ Object {name}() {{ return null; }} }}");
            let on = on_class.replace("@Slf4j", "@lombok.extern.slf4j.Slf4j");
            let files = accessor(
                &above,
                &on,
                "class A extends Above",
                &format!("{field}\nObject f() {{ return {name}(); }}"),
            );
            // when: with what is on it, and with nothing
            let plain = files
                .replace(&on, "")
                .replace("@Getter ", "")
                .replace("@Setter ", "")
                .replace("@Accessors(fluent = true) ", "");
            for (files, proves) in [
                (format!("{files}=== lombok.config\n{config}\n"), proves),
                (plain, true),
            ] {
                let mut world = view(&files);
                let line = format!("return {name}();");
                if proved(&mut world, "p/A.java", &line, name) != proves {
                    said.push(format!("{on_class} {field} {config}: {name}, not {proves}"));
                }
            }
        }
    }
    // then
    assert_eq!(said, Vec::<String>::new());
}

/// A method that `A` writes stops the accessor in every version when it takes as many arguments (before 0.11 any of the name did);
/// one of another number leaves both there.
#[test]
fn should_prove_a_written_accessor_when_it_takes_what_the_generated_one_would() {
    let cases = [
        (
            "@Data",
            "int getCode() { return 1; }",
            "getCode()",
            "getCode",
            true,
        ),
        (
            "@Data",
            "int getCode(int x) { return 1; }",
            "getCode(1)",
            "getCode",
            false,
        ),
        (
            "@Data",
            "int getCode(int... x) { return 1; }",
            "getCode()",
            "getCode",
            false,
        ),
        (
            "@Data",
            "int setCode(int x) { return x; }",
            "setCode(1)",
            "setCode",
            true,
        ),
        (
            "@Data",
            "int setCode() { return 1; }",
            "setCode()",
            "setCode",
            false,
        ),
        (
            "@Data",
            "protected boolean canEqual(Object o) { return true; }",
            "canEqual(1)",
            "canEqual",
            true,
        ),
        (
            "@Data",
            "protected boolean canEqual() { return true; }",
            "canEqual()",
            "canEqual",
            false,
        ),
        // the one that sets is written beside a fluent one that gets
        (
            "@Data @Accessors(fluent = true)",
            "int code() { return 1; }",
            "code()",
            "code",
            false,
        ),
        (
            "@Data @Builder",
            "int getCode() { return 1; }",
            "getCode()",
            "getCode",
            false,
        ),
        (
            "@Data",
            "@Tolerate int getCode() { return 1; }",
            "getCode()",
            "getCode",
            false,
        ),
        (
            "",
            "int getCode(int x) { return 1; }",
            "getCode(1)",
            "getCode",
            true,
        ),
    ];
    let mut said = Vec::new();
    for (on_class, member, call, name, proves) in cases {
        // given
        let code = format!("int code;\n{member}\nObject f() {{ return {call}; }}");
        let files = accessor("class Above {}", on_class, "class A", &code);
        let mut world = view(&files);
        // when
        if proved(&mut world, "p/A.java", &format!("return {call};"), name) != proves {
            said.push(format!("{on_class} {member}: not {proves}"));
        }
    }
    // then
    assert_eq!(said, Vec::<String>::new());
}

/// What is no method stays what the text says; `@Data` may write a constructor, and a cached hash code is a field.
#[test]
fn should_prove_fields_and_types_and_refuse_constructors_when_a_type_has_accessors() {
    let code = "static class In {}\nint code;\nObject a() { return code; }\nObject b() { return new In(); }\n\
                Object c() { return new A(); }\nObject d() { return $hashCodeCache; }";
    let above = "class Above { int $hashCodeCache; }";
    let mut said = Vec::new();
    for (on_class, made, cached) in [
        ("@Getter @Setter", true, true),
        ("@Data", false, false),
        (
            "@EqualsAndHashCode(cacheStrategy = EqualsAndHashCode.CacheStrategy.LAZY)",
            true,
            false,
        ),
        ("@Value", false, false),
    ] {
        // given
        let files = accessor(above, on_class, "class A extends Above", code);
        // when
        let wrong = wrong(
            &files,
            &[
                ("p/A.java", "return code;", "code", true),
                ("p/A.java", "return new In();", "In", true),
                ("p/A.java", "return new A();", "A", made),
                (
                    "p/A.java",
                    "return $hashCodeCache;",
                    "$hashCodeCache",
                    cached,
                ),
            ],
        );
        said.extend(wrong.iter().map(|wrong| format!("{on_class}: {wrong}")));
    }
    // then
    assert_eq!(said, Vec::<String>::new());
}

/// Behind a value the lookup starts at the type written for it, which may be in a file that names no Lombok.
#[test]
fn should_refuse_an_accessor_behind_a_value_when_lombok_may_have_written_it() {
    // given: a value of the type with the field, and of one below it
    let above = "abstract class Coded { String getCode() { return null; } String other() { return null; } }";
    let user = "=== p/User.java\npackage p;\nclass User {\nObject f(A a) { return a.getCode(); }\n\
                Object g(Below b) { return b.getCode(); }\nObject h(Coded c) { return c.getCode(); }\n\
                Object i(A a) { return a.other(); }\nObject j(A a) { return a.setCode(1); }\n}\n\
                class Below extends A {}\n";
    let code = "private String code;\nint setCode(int own) { return own; }";
    let mut said = Vec::new();
    for on_class in ["@Getter", "@Data", ""] {
        let files = accessor(above, on_class, "class A extends Coded", code) + user;
        let plain = on_class.is_empty();
        // when
        let wrong = wrong(
            &files,
            &[
                ("p/User.java", "return a.getCode();", "getCode", plain),
                ("p/User.java", "return b.getCode();", "getCode", plain),
                ("p/User.java", "return c.getCode();", "getCode", true),
                ("p/User.java", "return a.other();", "other", true),
                ("p/User.java", "return a.setCode(1);", "setCode", true),
            ],
        );
        said.extend(wrong.iter().map(|wrong| format!("{on_class}: {wrong}")));
    }
    // then
    assert_eq!(said, Vec::<String>::new());
}
