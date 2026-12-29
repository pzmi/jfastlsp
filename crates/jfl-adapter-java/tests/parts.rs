//! The part of a file that is parsed for the scope facts of a name (PREC-14, `jfl_application::part`): what is cut,
//! and that the part gives the facts of the whole. Over the fixtures and over drawn layouts here; over the recorded
//! programs in `jfl-composition`'s `tests/definitions/parts.rs`, and over the corpus in `just precision`.

#[cfg(test)]
mod parts {
    use std::sync::OnceLock;

    use jfl_adapter_java::{Grammar, GrammarSpec, JavaIndexer};
    use jfl_application::Part;
    use jfl_application::part::MAX_CUTS;
    use jfl_application::syntax_indexer::source_text;
    use jfl_domain::{ByteOffset, ByteRange, FileSummary};
    use jfl_testkit::golden;
    use jfl_testkit::parts::Compared;

    fn indexer() -> &'static JavaIndexer<()> {
        static INDEXER: OnceLock<JavaIndexer<()>> = OnceLock::new();
        INDEXER.get_or_init(|| JavaIndexer::new(Grammar::new(&GrammarSpec::orchard()).unwrap(), ()))
    }

    /// The summary of `text`, marked for the parser's errors alone: what a part gives is held against the whole in every
    /// text that the parser reads, also where Java has no place for something in it (`strict.rs`).
    fn summary(text: &str) -> FileSummary {
        let indexed = indexer().index_blocking(text.as_bytes()).unwrap();
        let broken = !indexed.diagnostics.is_empty();
        indexed.summary.with_syntax_errors(broken)
    }

    /// Where `needle` first is in `text`.
    fn first(text: &str, needle: &str) -> ByteRange {
        let start = text.find(needle).unwrap();
        let end = start.saturating_add(needle.len());
        let [start, end] = [start, end].map(|at| ByteOffset::try_from_usize(at).unwrap());
        ByteRange::new(start, end).unwrap()
    }

    /// `text` with `|` for each cut of `part`.
    fn shown(text: &str, part: &Part) -> String {
        let mut out = String::new();
        let mut at = 0;
        for cut in part.cuts() {
            let start = usize::try_from(cut.start().get()).unwrap();
            out.push_str(&text[at..start]);
            out.push('|');
            at = usize::try_from(cut.end().get()).unwrap();
        }
        out + &text[at..]
    }

    /// What is left of `text` for the names at the first of each of `needles`.
    fn left(text: &str, needles: &[&str]) -> String {
        let summary = summary(text);
        assert!(!summary.syntax_errors(), "{text}");
        let names: Vec<ByteRange> = needles.iter().map(|needle| first(text, needle)).collect();
        shown(text, &Part::least(&summary, text, &names).unwrap())
    }

    fn compare(compared: &mut Compared, path: &str, text: &str) {
        let indexer = indexer();
        let summary = summary(text);
        compared.file(path, text, &summary, |names, part| {
            indexer.sites_syntax_blocking(text, names, part)
        });
    }

    const FILE: &str = "\
package p;
import a.Beta;
import a.Gamma;

class A extends Beta {
  int x;
  /** Of f. */
  void f() { g(); }
  void g() { x1 = 1; }
  // Of In.
  class In { int y; void h() { y1 = 2; } }
}

/** Of D. */
class D { }
";

    #[test]
    fn should_cut_the_members_types_and_imports_when_they_hold_no_name_asked() {
        // given
        let head = "package p;\n|\n\nclass A extends Beta {\n  |\n  ";
        // when
        let one = left(FILE, &["x1"]);
        let inner = left(FILE, &["y1"]);
        let two = left(FILE, &["x1", "y1"]);
        let header = left(FILE, &["Beta {"]);
        let import = left(FILE, &["Gamma"]);
        // then: a type is followed to the member, and what is beside it goes, with its Javadoc
        let comment = "// Of In.\n  ";
        assert_eq!(
            one,
            format!("{head}void g() {{ x1 = 1; }}\n  {comment}|\n}}\n\n|\n")
        );
        let nested = "class In { | void h() { y1 = 2; } }\n}\n\n|\n";
        assert_eq!(inner, format!("{head}{comment}{nested}"));
        assert_eq!(
            two,
            format!("{head}void g() {{ x1 = 1; }}\n  {comment}{nested}")
        );
        assert_eq!(header, format!("{head}{comment}|\n}}\n\n|\n"));
        assert_eq!(import, "package p;\n|\nimport a.Gamma;\n\n|\n");
    }

    #[test]
    fn should_keep_constants_and_components_when_they_hold_no_name_asked() {
        // given: an enum whose constant has a body, and a record
        let constants =
            "enum E { A, B { int f() { return 1; } }, C { }; int x; int g() { return x1; } }";
        let components = "record R(int a, String b) { R { } int g() { return x1; } }";
        // when
        let left = [constants, components].map(|text| left(text, &["x1"]));
        // then
        assert_eq!(
            left,
            [
                "enum E { A, B { int f() { return 1; } }, C { }; | int g() { return x1; } }",
                "record R(int a, String b) { | int g() { return x1; } }",
            ]
        );
    }

    #[test]
    fn should_keep_a_member_when_its_neighbours_could_grow_together() {
        // given: members that touch each other, comments, braces and a semicolon by itself
        let cases = [
            ("class A{int a;int b;void f(){x1();}}", None),
            (
                "class A{int a; int b;void f(){x1();}}",
                Some("class A{| int b;void f(){x1();}}"),
            ),
            (
                "class A{/* a */int a;/* b */int b;// c\nvoid f(){x1();}void g(){}}",
                Some("class A{/* a */|/* b */|// c\nvoid f(){x1();}|}"),
            ),
            (
                "class A { void g() {}; int b; void f() { x1(); } }",
                Some("class A { |; | void f() { x1(); } }"),
            ),
            (
                "class A { @B int a; void f() { x1(); }@B int b;@B int c; }",
                Some("class A { | void f() { x1(); }@B int b;| }"),
            ),
            // A member behind an open line comment is none.
            (
                "class A { // int a;\n int b; // int c;\n void f() { x1(); } }",
                Some("class A { // int a;\n | // int c;\n void f() { x1(); } }"),
            ),
            ("class B{}class A{int a(){return x1;}}", None),
            (
                "class A{int a(){return x1;}}class B{}",
                Some("class A{int a(){return x1;}}|"),
            ),
        ];
        for (text, expected) in cases {
            // when
            let left = left(text, &["x1"]);
            // then
            assert_eq!(left, expected.unwrap_or(text));
        }
    }

    #[test]
    fn should_parse_the_whole_when_the_summary_does_not_tell_the_part() {
        // given: a name in the package's annotation, and a file of methods without a class
        let package = "@Deprecated package p; class A { int a; } class B { }";
        let methods = "int a() { return 1; } int b() { return a(); } class C { }";
        // when
        let left = [
            left(package, &["Deprecated"]),
            left(methods, &["a(); } class"]),
        ];
        // then
        assert_eq!(left, [package, methods]);
    }

    #[test]
    fn should_parse_the_whole_when_less_than_half_would_be_left_out() {
        // given: the same name beside a short member and beside a long one
        let text = |other: &str| format!("class A {{ {other} void f() {{ x1(); }} }}");
        let [short, long] = [text("int a;"), text(&"int a; ".repeat(9))];
        for (text, cut) in [(short, false), (long, true)] {
            // when
            let summary = summary(&text);
            let part = Part::of(&summary, &text, &[first(&text, "x1")]).unwrap();
            // then
            assert_eq!(!part.cuts().is_empty(), cut, "{text}");
            assert!(!cut || part.kept(text.len()) * 2 <= text.len());
        }
    }

    #[test]
    fn should_cut_the_largest_when_the_cuts_would_be_too_many() {
        // given: members that comments part, as many as the bound and three more
        let text = |members: usize| {
            let short = "int a;/**/".repeat(members.saturating_sub(MAX_CUTS));
            let long = "int longer;/**/".repeat(MAX_CUTS);
            format!("class A {{ {short}{long} void f() {{ x1(); }} }}")
        };
        for (members, left) in [(MAX_CUTS, 0), (MAX_CUTS.saturating_add(3), 3)] {
            let text = text(members);
            // when
            let part = Part::of(&summary(&text), &text, &[first(&text, "x1")]).unwrap();
            // then: the most, and the largest of them
            assert_eq!(part.cuts().len(), MAX_CUTS);
            assert_eq!(shown(&text, &part).matches("int a;").count(), left);
        }
    }

    #[test]
    fn should_give_no_part_when_the_file_has_a_syntax_error() {
        // given: an error in a member that would be cut
        let text = "class A { void g( { } void f() { x1(); } }";
        // when
        let part = Part::of(&summary(text), text, &[first(text, "x1")]);
        // then
        assert_eq!(part, None);
    }

    /// A switch whose label the grammar reads past its arrow, with no error (IDX-75).
    const MISREAD: &str =
        "void s(E e, F y) { f = switch (e) { case A + B -> y -> y; default -> z -> y1; }; }";

    #[test]
    fn should_give_the_whole_s_facts_when_the_grammar_misreads_a_member() {
        // given: such a member cut and kept, first, between others and last, on lines and on one line
        let other = "int f; void g(int y) { y = f; h(); }";
        let texts = [
            format!("class A {{\n  {MISREAD}\n  {other}\n  {other}\n}}\n"),
            format!("class A {{\n  {other}\n  {MISREAD}\n  {other}\n}}\n"),
            format!("class A {{\n  {other}\n  {other}\n  {MISREAD}\n}}\n"),
            format!("class A{{{MISREAD}{other}}}"),
            format!("class A{{{other}{MISREAD}}}"),
            format!("class A {{ class B {{ {MISREAD} }} {other} }} class C {{ {MISREAD} }}"),
        ];
        let mut compared = Compared::default();
        for text in &texts {
            // when
            assert!(!summary(text).syntax_errors(), "{text}");
            compare(&mut compared, text, text);
        }
        // then
        assert_eq!(compared.differ, Vec::<String>::new());
        assert_eq!(compared.refused, Vec::<String>::new());
        assert!(compared.cut > 40, "{compared:?}");
    }

    #[test]
    fn should_give_the_whole_s_facts_when_a_part_of_a_fixture_is_parsed() {
        // given
        let mut compared = Compared::default();
        for file in golden::corpus("").unwrap() {
            let text = source_text(&file.bytes).unwrap();
            // when
            compare(&mut compared, &file.path, text);
        }
        // then
        assert_eq!(compared.differ, Vec::<String>::new());
        // A string template, which Java has no more, is marked as an error and gives facts from the whole.
        let elsewhere = |line: &&String| !line.starts_with("broken/StringTemplate.java");
        assert_eq!(compared.refused.iter().find(elsewhere), None);
        assert_eq!(compared.refused.len(), 3);
        assert!(compared.cut > 500, "{compared:?}");
    }

    /// Draws by a fixed seed (splitmix64).
    struct Draw(u64);

    impl Draw {
        fn below(&mut self, n: usize) -> usize {
            self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            let n = u64::try_from(n).unwrap();
            usize::try_from((z ^ (z >> 31)).checked_rem(n).unwrap()).unwrap()
        }

        fn of<'a>(&mut self, all: &[&'a str]) -> &'a str {
            all[self.below(all.len())]
        }

        /// What stands between two elements of a list.
        fn between(&mut self) -> &'static str {
            self.of(&[
                "",
                "",
                " ",
                "\n",
                "\n\n",
                "\r\n\t",
                "/* } */",
                "/** Doc {@code ;} */",
                "\n/** Doc. */\n",
                " // int a;\n",
                "//\n",
                ";",
                " ; ",
            ])
        }

        /// Some of `all`, with what stands between them.
        fn list(&mut self, all: &[&str], most: usize) -> String {
            let n = self.below(most.saturating_add(1));
            (0..n)
                .map(|_| format!("{}{}", self.between(), self.of(all)))
                .collect()
        }

        fn body(&mut self, members: &[&str], depth: usize) -> String {
            let mut out = self.list(members, 5);
            if depth > 0 {
                for _ in 0..self.below(3) {
                    let inner = self.declared(depth.saturating_sub(1));
                    let after = self.list(members, 3);
                    out = format!("{out}{}{inner}{after}", self.between());
                }
            }
            out + self.between()
        }

        /// A type, with others inside.
        fn declared(&mut self, depth: usize) -> String {
            let modifiers =
                self.of(&["", "@A ", "@A({1, 2}) ", "@A(v = \"{;\") static ", "final "]);
            match self.below(5) {
                0 => format!(
                    "{modifiers}enum E {{ X, Y(1) {{ int a; void f() {{ a = 1; }} }}, @A({{1}}) Z;{}}}",
                    self.body(&MEMBERS, depth)
                ),
                1 => format!(
                    "{modifiers}record R<T>(int a, @A({{1}}) T b) implements I {{{}}}",
                    self.body(&MEMBERS, depth)
                ),
                2 => format!(
                    "{modifiers}interface I<a> extends J {{{}}}",
                    self.body(&OF_INTERFACE, depth)
                ),
                3 => format!(
                    "{modifiers}@interface A {{{}}}",
                    self.body(&OF_ANNOTATION, 0)
                ),
                _ => format!(
                    "{modifiers}class C<T extends a> extends B implements I {{{}}}",
                    self.body(&MEMBERS, depth)
                ),
            }
        }

        fn file(&mut self) -> String {
            let mut out = self
                .of(&["", "package p;", "@A({1}) package p;"])
                .to_owned();
            out += &self.list(&IMPORTS, 4);
            for _ in 0..=self.below(3) {
                let declared = self.declared(2);
                out = format!("{out}{}{declared}", self.between());
            }
            out + self.between()
        }
    }

    const IMPORTS: [&str; 5] = [
        "import a.B;",
        "import a.b.*;",
        "import static a.C.f;",
        "import static a.C.*;",
        "import /* ; */ a.D;",
    ];

    const MEMBERS: [&str; 22] = [
        "int a;",
        "int a = 1, b[] = {2, a}, c = a;",
        "@A({1, 2}) int a = f();",
        "@A(v = {\"}\", \"{\"}) void f(int a) { b(a); }",
        "void f(int[] b) throws a { b[0] = a; }",
        "void g() { class L { int a; } new L().a = b; }",
        "T h() { return new T() { int a; void f() { a = 1; g(); } }; }",
        "{ a = 1; }",
        "static { int a; b(a); }",
        "abstract void f(T a);",
        "<a extends T> a f(a u) { return u; }",
        "Runnable r = () -> { b(a); };",
        "Runnable r = this::f, s = a -> a;",
        "String s = \"\"\"\n  } ; { \"; int a;\n  \"\"\" + a;",
        "char q = '}', p = '\\'';",
        "int /* } */ a // ;\n = b;",
        "void s(E e, F y) { f = switch (e) { case A + B -> y -> y; default -> z -> y; }; }",
        "void s(Object o) { if (o instanceof T a && a.f()) { a.g(); } }",
        "void s(int a) { switch (a) { case 1: int b; b = a; default: b = 2; } }",
        "void s() { for (int a = 0; a < b; a++) { f(a); } for (T a : b) f(a); }",
        "void s() { try (T a = f()) { a.g(); } catch (E | F b) { b.g(); } }",
        "C() { this(a); }",
    ];

    const OF_INTERFACE: [&str; 6] = [
        "int a = 1;",
        "void f();",
        "@A({}) T f(a b);",
        "default void g() { a(); }",
        "static <T> void h(T a) { a.f(); }",
        "int a = 1, b = a;",
    ];

    const OF_ANNOTATION: [&str; 4] = [
        "int v() default 1;",
        "int[] w() default {1, a};",
        "int a = 1;",
        "class N { int a = b; }",
    ];

    #[test]
    fn should_give_the_whole_s_facts_when_a_part_of_a_drawn_layout_is_parsed() {
        // given: files of members in every order, apart, touching, with comments and semicolons between
        let mut draw = Draw(0x5EED_0014);
        let mut compared = Compared::default();
        let (mut read, mut broken) = (0, 0);
        for n in 0..500 {
            let text = draw.file();
            match summary(&text).syntax_errors() {
                true => broken += 1,
                false => read += 1,
            }
            // when
            compare(&mut compared, &format!("{n}: {text}"), &text);
        }
        // then
        assert_eq!(compared.differ.first(), None);
        assert_eq!(compared.refused.first(), None);
        assert!(
            read > 400 && compared.cut > 4_000,
            "{read} {broken} {}",
            compared.cut
        );
    }
}
