//! Files of other JVM languages beside Java (IDX-34): for each language of the allowlist, every way of
//! naming a Java declaration that was run with the language's own compiler or container, and files that
//! name none. The expected answers are written here: no such compiler enters the gate.
//!
//! What is asked first is whether an answer that says `complete` could leave out a file that uses the
//! target. A use that is missed fails `should_never_claim_complete_…`; a file counted for nothing fails
//! `should_stay_complete_…`. The other tests say which places are listed, and when a listed file is
//! counted too.

use jfl_application::queries::Missed;
use jfl_application::{QueryCache, QueryConfig, ReferencesQuery};
use jfl_domain::{Envelope, IncompleteReason, LineIndex, PositionEncoding, Proximity};

use super::given::World;

/// The Java the other languages use.
const BEAN: &str = "package j;

public class Bean {
    public int size;
    private int secret;
    public Bean() {}
    public String getURL() { return null; }
    public String getaway() { return null; }
    public boolean isActive() { return true; }
    public void setActive(boolean on) {}
    public void setDim(Dim d) {}
    public void foo() {}
    public void foo_bar() {}
    public boolean empty_QMARK_() { return true; }
    public Bean plus(Bean other) { return this; }
    public Object get(String name) { return null; }
    public Object call() { return null; }
    public int component1() { return 1; }
    public Object apply(int at) { return null; }
    public Object operator_plus(Bean other) { return null; }
    public void addActionListener(Object listener) {}
    public void we$ird() {}
    public void caf\u{e9}() {}
    public Bean plusAssign(Bean other) { return this; }
    public Bean orAssign(Bean other) { return this; }
    public Object doCall(Object x) { return x; }
    protected String _foo(Number n) { return null; }
    public void close() {}
    public void firePropertyChange(String name, Object from, Object to) {}
    public void fireVetoableChange(String name, Object from, Object to) {}
    protected void cloneOrCopyMembers(Bean other) {}
    private String hid() { return null; }
    static class Dim {
        Dim(int w, int h) {}
    }
}
";

/// A target by the text its name starts in [`BEAN`].
fn at(target: &str) -> u32 {
    u32::try_from(BEAN.find(target).unwrap()).unwrap()
}

const TYPE: &str = "Bean {";
const CONSTRUCTOR: &str = "Dim(int w";
const URL: &str = "getURL";
const SET_ACTIVE: &str = "setActive";
const FOO: &str = "foo()";
const HID: &str = "hid()";
const SECRET: &str = "secret";

/// The view of [`BEAN`] and of `files`.
fn beside(files: &[(&str, &[u8])]) -> World {
    let mut all = vec![("j/Bean.java".to_owned(), BEAN.as_bytes().to_vec())];
    all.extend(files.iter().map(|(p, b)| ((*p).to_owned(), b.to_vec())));
    all.sort();
    World::new(all)
}

/// What makes a class one that no file of another language can extend.
const FINAL: &str = "final ";

/// [`beside`], with the bean a `final` class: a file that names it cannot lend its methods to another
/// type (IDX-55), so what is asked is only whether it uses them.
fn beside_final(files: &[(&str, &[u8])]) -> World {
    let bean = BEAN.replacen("public class", &format!("public {FINAL}class"), 1);
    let mut all = vec![("j/Bean.java".to_owned(), bean.into_bytes())];
    all.extend(files.iter().map(|(p, b)| ((*p).to_owned(), b.to_vec())));
    all.sort();
    World::new(all)
}

/// [`at`], in [`beside_final`]'s bean: every target is after the word.
fn at_final(target: &str) -> u32 {
    at(target).saturating_add(u32::try_from(FINAL.len()).unwrap())
}

fn cache() -> QueryCache {
    QueryCache::new(jfl_composition::languages::resolvers())
}

/// The text at each of the answer's places outside Java, with its file, in the answer's order.
fn listed(world: &World, answer: &Envelope) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for hit in answer.possible() {
        let path = hit.location.uri.path().strip_prefix("/w/m/").unwrap();
        if path.ends_with(".java") {
            continue;
        }
        let text = world.text(path);
        let lines = LineIndex::new(text).unwrap();
        let byte = |at| {
            let at = lines.offset(at, PositionEncoding::Utf16).unwrap();
            usize::try_from(at.get()).unwrap()
        };
        let range = byte(hit.location.range.start())..byte(hit.location.range.end());
        out.push((path.to_owned(), text[range].to_owned()));
    }
    out
}

/// [`listed`], as borrowed text.
fn named(listed: &[(String, String)]) -> Vec<(&str, &str)> {
    listed
        .iter()
        .map(|(path, text)| (path.as_str(), text.as_str()))
        .collect()
}

/// How many files of other languages `answer` counts, 0 when it does not say.
fn counted(answer: &Envelope) -> u32 {
    let mut others = answer.incomplete_because().iter().filter_map(|r| match r {
        IncompleteReason::OtherLanguageSources { files } => Some(*files),
        _ => None,
    });
    others.next().unwrap_or(0)
}

/// Uses of the bean: the file, its text, and what it uses. Each way of naming was run (`doc/tasks.md`,
/// IDX-34) but these: a comment inside a name of a JSP document (Jasper refuses it), the reference to
/// a soft hyphen (Jasper's own compiler refuses it, javac would not), Groovy's `@Delegate` and the
/// Kotlin script plugin (Gradle's source read).
const USES: &[(&str, &[u8], &[&str])] = &[
    // Kotlin
    ("k/A.kt", b"fun f(b: j.Bean) = b.url", &[URL, TYPE]),
    (
        "k/A.kt",
        b"fun f(b: j.Bean) { b.isActive = false }",
        &[SET_ACTIVE, "isActive"],
    ),
    ("k/A.kt", b"fun f(b: j.Bean) = b.`foo`()", &[FOO]),
    ("k/A.kt", b"fun f(b: j.Bean) = b + b", &["plus("]),
    ("k/A.kt", b"fun f(b: j.Bean) = b[\"x\"]", &["get("]),
    (
        "k/A.kt",
        b"fun f(b: j.Bean) { val (x) = b }",
        &["component1"],
    ),
    (
        "k/A.kt",
        b"import j.Bean.Dim as D\nfun f() = D(3, 4)",
        &[CONSTRUCTOR],
    ),
    // The file that calls `D(3, 4)` may be another, and has no name of ours
    ("k/D.kt", b"typealias D = j.Bean.Dim", &[CONSTRUCTOR, "Dim {"]),
    ("k/T.kts", b"println(j.Bean().size)", &["size", "Bean()"]),
    // Groovy
    ("g/A.groovy", b"def f(b) { b.URL }", &[URL]),
    ("g/A.groovy", b"def f(b) { b.uRL }", &[URL]),
    ("g/A.groovy", b"def f(b) { b.away }", &["getaway"]),
    ("g/A.groovy", b"def f(b) { b.\"foo\"() }", &[FOO]),
    ("g/A.groovy", b"def f(b) { b./foo/() }", &[FOO]),
    ("g/A.groovy", b"def f(b) { b.f\\u006fo() }", &[FOO, TYPE]),
    ("g/A.groovy", b"def f(b) { b.\"\\146oo\"() }", &[FOO]),
    ("g/A.groovy", b"def f(b) { b.\"fo\\\no\"() }", &[FOO]),
    ("g/A.groovy", b"def f(b) { b.nothing }", &["get("]),
    ("g/A.groovy", b"def f(b) { b() }", &["call()"]),
    ("g/A.groovy", b"def f(b) { b + b }", &["plus("]),
    (
        "g/A.groovy",
        b"def f(b) { b.dim = [1, 2] }",
        &[CONSTRUCTOR, "setDim"],
    ),
    (
        "g/A.groovy",
        b"def f(b) { b.actionPerformed = { } }",
        &["addActionListener"],
    ),
    (
        "g/A.groovy",
        b"def f(b) { b.hid() + b.secret }",
        &[HID, SECRET],
    ),
    (
        "g/A.groovy",
        b"def f(b) { b.\"fo\\\n\\\no\"() }",
        &[FOO, TYPE],
    ),
    (
        "g/A.groovy",
        b"def f(x, y) { x += y; x |= y }",
        &["plusAssign", "orAssign"],
    ),
    ("g/A.groovy", b"def f(b) { b(3) }", &["doCall"]),
    (
        "g/A.groovy",
        b"@groovy.transform.Immutable class S extends j.Bean { int a }",
        &[URL, "isActive"],
    ),
    (
        "g/A.groovy",
        b"@groovy.transform.ToString class S extends j.Bean {}",
        &[URL, "isActive"],
    ),
    (
        "g/A.groovy",
        b"@groovy.transform.EqualsAndHashCode(allProperties=true) class S extends j.Bean {}",
        &[URL, "isActive"],
    ),
    (
        "g/A.groovy",
        b"@groovy.transform.TupleConstructor(allProperties=true) class S extends j.Bean { int a }",
        &[SET_ACTIVE],
    ),
    (
        "g/A.groovy",
        b"@groovy.transform.builder.Builder class S extends j.Bean { int a }",
        &[SET_ACTIVE],
    ),
    (
        "g/A.groovy",
        b"@groovy.transform.ToString(includeSuperProperties=true) class S extends j.Bean {}",
        &[URL, "isActive"],
    ),
    (
        "g/A.groovy",
        b"@groovy.transform.Canonical(includeSuperProperties=true) class S extends j.Bean {}",
        &[URL],
    ),
    (
        "g/A.groovy",
        b"@groovy.transform.Sortable(includeSuperProperties=true) class S extends j.Bean {}",
        &[URL],
    ),
    (
        "g/A.groovy",
        b"import groovy.transform.builder.*\n@Builder(builderStrategy=ExternalStrategy, forClass=j.Bean) class B {}",
        &[SET_ACTIVE, "setDim"],
    ),
    (
        "g/A.groovy",
        b"@groovy.util.logging.Log4j2(staticLocation=true) class A { def f(x) { log.info('x' + x) } }",
        &[FOO],
    ),
    (
        "g/A.groovy",
        b"@groovy.transform.OperatorRename(plus=k.K.ADD) def f(a, b) { a + b }",
        &[FOO],
    ),
    (
        "g/A.groovy",
        b"@groovy.transform.CompileStatic(extensions='x.Ext') class S extends j.Bean { def f() { 1 } }",
        &[FOO],
    ),
    (
        "g/A.groovy",
        b"class S { @Delegate j.Bean b }\nclass U { def f(S s) { s } }",
        &[FOO, URL],
    ),
    (
        "g/A.groovy",
        b"class E { @groovy.beans.ListenerList List<j.Bean> beans = [] }",
        &[FOO],
    ),
    (
        "g/A.groovy",
        b"@groovy.beans.Bindable class S extends j.Bean { String name }",
        &["firePropertyChange"],
    ),
    (
        "g/A.groovy",
        b"@groovy.beans.Vetoable class S extends j.Bean { String name }",
        &["fireVetoableChange"],
    ),
    (
        "g/A.groovy",
        b"import groovy.transform.*\n@AutoClone(style=AutoCloneStyle.SIMPLE) class S extends j.Bean { String q }",
        &["cloneOrCopyMembers"],
    ),
    // A build script below a source root is a source; so is a file of a package called `buildSrc`
    (
        "plug/src/main/groovy/conv.gradle",
        b"new j.Bean().foo()",
        &[FOO, "Bean()", TYPE],
    ),
    (
        "plug/src/main/kotlin/conv.gradle.kts",
        b"j.Bean().foo()",
        &[FOO, "Bean()"],
    ),
    ("kotlin/buildSrc/A.kt", b"fun f(b: j.Bean) = b.foo()", &[FOO]),
    (
        "groovy/buildSrc/A.groovy",
        b"def f(b) { b.foo() }",
        &[FOO],
    ),
    ("src/buildSrc/A.kt", b"fun f(b: j.Bean) = b.foo()", &[FOO]),
    ("g/A.gsh", b"new j.Bean(active: true)", &[SET_ACTIVE]),
    ("g/A.gvy", b"b.foo()", &[FOO]),
    ("g/A.gy", b"b.foo()", &[FOO]),
    // Groovy Server Pages
    ("w/a.gsp", b"<p>${b.URL}</p>", &[URL]),
    ("w/a.gsp", b"${b.hid()}${b.secret}", &[HID, SECRET]),
    ("w/a.gsp", b"${b.\"fo\\\n\\\no\"()}", &[FOO]),
    ("w/a.gsp", b"<% b.dim = [1, 2] %>", &[CONSTRUCTOR]),
    // Scala
    (
        "s/A.scala",
        b"object A { def f(b: j.Bean) = b.foo }",
        &[FOO],
    ),
    (
        "s/A.scala",
        b"object A { def f(b: j.Bean) = b(1) }",
        &["apply("],
    ),
    (
        "s/A.scala",
        b"class W(b: j.Bean):\n  export b.*",
        &[FOO, URL, "size"],
    ),
    ("s/A.sc", b"val b = new j.Bean", &["Bean()", TYPE]),
    // Clojure
    ("c/a.clj", b"(defn f [b] (.foo-bar b))", &["foo_bar"]),
    ("c/a.clj", b"(defn f [b] (.empty? b))", &["empty_QMARK_"]),
    ("c/a.clj", b"(with-open [b (j.Bean.)] 1)", &["close"]),
    ("c/a.clj", b"(proxy [j.Bean] [])", &[FOO]),
    ("c/a.cljc", b"(:URL (bean b))", &[URL]),
    // Xtend
    (
        "x/A.xtend",
        b"class A { def f(j.Bean b) { b.URL } }",
        &[URL],
    ),
    (
        "x/A.xtend",
        b"class A { def f(j.Bean b) { b + b } }",
        &["operator_plus"],
    ),
    (
        "x/A.xtend",
        b"class A { def f(j.Bean b) { b.f\\u006fo } }",
        &[FOO],
    ),
    (
        "x/A.xtend",
        b"class A extends j.Bean { def dispatch String foo(String s) { s } }",
        &["_foo"],
    ),
    (
        "x/A.xtend",
        b"class A { def f(j.Bean b) { b.\xC5\xBFize } }",
        &["size", URL],
    ),
    // JSP
    ("w/a.jsp", b"${b['URL']}", &[URL]),
    (
        "w/a.jsp",
        b"<jsp:setProperty name=\"b\" property=\"*\"/>",
        &[SET_ACTIVE, "setDim"],
    ),
    ("w/a.jspf", b"<% b.f\\u006fo(); %>", &[FOO]),
    (
        "w/a.jspx",
        b"<jsp:scriptlet>b.f&#111;o();</jsp:scriptlet>",
        &[FOO],
    ),
    (
        "w/a.jspx",
        b"<jsp:scriptlet>b.f&#x6F;o();</jsp:scriptlet>",
        &[FOO],
    ),
    (
        "w/a.jspx",
        b"<jsp:scriptlet>b.fo<![CDATA[o]]>();</jsp:scriptlet>",
        &[FOO],
    ),
    (
        "w/a.jspx",
        b"<jsp:scriptlet>b.fo<?x y?>o();</jsp:scriptlet>",
        &[FOO],
    ),
    ("w/a.jspx", b"<p>${b.fo<?x y?>o()}</p>", &[FOO]),
    ("w/a.jspx", b"<p>${b.fo<!-- x -->o()}</p>", &[FOO]),
    (
        "w/a.jspx",
        b"<jsp:scriptlet>b.fo&#xAD;o();</jsp:scriptlet>",
        &[FOO],
    ),
    ("w/a.tag", b"${b.active}", &["isActive"]),
    (
        "w/a.tagx",
        b"<jsp:expression>b.size</jsp:expression>",
        &["size"],
    ),
    ("w/a.jsp", b"<% b.fo\xC2\xADo(); %>", &[FOO]),
    (
        "w/a.jsp",
        b"<%@ page pageEncoding=\"ISO-8859-1\" %>caf\xE9 ${x}",
        &[FOO, TYPE],
    ),
    // AspectJ
    (
        "a/W.aj",
        b"aspect W { before(): execution(* *.f*(..)) {} }",
        &[FOO, TYPE, HID, CONSTRUCTOR],
    ),
    // BeanShell
    ("b/a.bsh", b"b{\"active\"};", &["isActive"]),
    ("b/a.bsh", b"b{\"\\141ctive\"};", &["isActive"]),
    ("b/a.bsh", b"b.\xC5\xBFize;", &["size"]),
    ("b/a.bsh", b"b.\\u0020\xC5\xBFize;", &["size"]),
    ("b/a.bsh", b"b.hid(); b.secret;", &[HID, SECRET]),
    // jte
    ("t/a.jte", b"${b.getURL()}", &[URL]),
    ("t/a.jte", b"${b.f\\u006fo()}", &[FOO]),
    ("t/a.kte", b"${b.url}", &[URL]),
    // Names no ASCII word can hold
    ("k/A.kt", b"fun f(b: j.Bean) = b.`we\\$ird`()", &["we$ird"]),
    (
        "k/A.kt",
        b"fun f(b: j.Bean) = b.caf\xC3\xA9()",
        &["caf\u{e9}"],
    ),
    // Not text
    ("k/A.kt", b"\xFF\xFEf\0o\0o\0", &[FOO, TYPE]),
    ("k/A.KT", b"fun f(b: j.Bean) = b.foo()", &[FOO]),
];

#[test]
fn should_never_claim_complete_when_a_file_of_another_language_uses_the_target() {
    // given
    let mut wrong = Vec::new();
    for (path, text, targets) in USES {
        let mut world = beside(&[(path, text)]);
        for target in *targets {
            // when
            let answer = world.refs("j/Bean.java", at(target), &cache());
            // then: its place is listed, or the file is counted
            let uri = format!("/w/m/{path}");
            let mut places = answer.possible().iter();
            let listed = places.any(|hit| hit.location.uri.path() == uri);
            if counted(&answer) != 1 && !listed {
                let text = String::from_utf8_lossy(text);
                wrong.push(format!("{target} of {path}: {text}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn should_stay_complete_when_no_file_of_another_language_could_use_the_target() {
    // given: a file of each extension that uses the bean, and no `foo`, private member or `size`
    let others: [(&str, &[u8]); 11] = [
        (
            "k/A.kt",
            b"fun f(b: j.Bean) = b.url + foobar() // \"\\u006f\"",
        ),
        ("g/A.groovy", b"def f(j.Bean b) { b.food().unfoo('\\n') }"),
        ("w/a.gsp", b"${b.URL} it&#39;s"),
        ("s/A.scala", b"object A { def f(b: j.Bean) = b.getURL }"),
        ("c/a.clj", b"(defn f [b] (.getURL b))"),
        ("x/A.xtend", b"class A { def f(j.Bean b) { b.URL } }"),
        (
            "w/a.jsp",
            b"<%-- * --%>${b.URL}&nbsp;&#233;<p><![CDATA[ x ]]></p>",
        ),
        ("b/a.bsh", b"b.getURL();"),
        ("t/a.jte", b"${b.getURL()}"),
        ("t/a.kte", b"${b.url}"),
        ("build.gradle", b"foo(); new j.Bean().size"),
    ];
    let mut world = beside_final(&others);
    // when
    let foo = world.refs("j/Bean.java", at_final(FOO), &cache());
    let size = world.refs("j/Bean.java", at_final("size"), &cache());
    let url = world.refs("j/Bean.java", at_final(URL), &cache());
    let open = beside(&others).refs("j/Bean.java", at(FOO), &cache());
    // then
    assert!(foo.complete(), "{:?}", foo.incomplete_because());
    assert!(size.complete(), "{:?}", size.incomplete_because());
    // but where a class of theirs may extend the bean, a file that names it is counted, unless what is before
    // the name shows that none does: so the Scala and the Xtend one, not the Kotlin and the Groovy one
    assert_eq!(counted(&open), 2);
    // and every file that does use one is listed: all but the Groovy one and the build script
    assert!(url.complete(), "{:?}", url.incomplete_because());
    assert_eq!(
        named(&listed(&world, &url)),
        [
            ("b/a.bsh", "getURL"),
            ("c/a.clj", "getURL"),
            ("k/A.kt", "url"),
            ("s/A.scala", "getURL"),
            ("t/a.jte", "getURL"),
            ("t/a.kte", "url"),
            ("w/a.gsp", "URL"),
            ("w/a.jsp", "URL"),
            ("x/A.xtend", "URL"),
        ]
    );
}

#[test]
fn should_leave_a_private_member_to_the_languages_that_reach_it_when_files_spell_its_name() {
    // given: files that spell `hid` in languages that refuse it
    let refuse: [(&str, &[u8]); 7] = [
        ("k/A.kt", b"hid()"),
        ("s/A.scala", b"hid()"),
        ("c/a.clj", b"(hid)"),
        ("x/A.xtend", b"hid()"),
        ("w/a.jsp", b"${b.hid()}"),
        ("t/a.jte", b"${hid()}"),
        ("t/a.kte", b"${hid()}"),
    ];
    let mut reached = refuse.to_vec();
    reached.push(("b/a.bsh", b"b.hid();"));
    // when
    let refused = beside(&refuse).refs("j/Bean.java", at(HID), &cache());
    let mut world = beside(&reached);
    let reached = world.refs("j/Bean.java", at(HID), &cache());
    // then
    assert!(refused.complete(), "{:?}", refused.incomplete_because());
    assert!(refused.possible().is_empty());
    assert_eq!(named(&listed(&world, &reached)), [("b/a.bsh", "hid")]);
}

#[test]
fn should_keep_the_java_uses_when_java_reaches_the_target_through_a_kotlin_type() {
    // given: a Kotlin class between two Java ones, and a Kotlin type of the name a star import brings in
    let mut files = vec![
        (
            "a/Base.java".to_owned(),
            b"package a;\npublic class Base {\n    public void ping() {}\n}\n".to_vec(),
        ),
        (
            "k/Mid.kt".to_owned(),
            b"package k\nopen class Mid : a.Base()\nclass Base\n".to_vec(),
        ),
        (
            "k/User.java".to_owned(),
            b"package k;\nimport a.*;\nclass User extends Mid {\n    void run(Mid m, Base b) {\n        m.ping();\n        ping();\n    }\n}\n"
                .to_vec(),
        ),
    ];
    files.sort();
    let mut world = World::new(files);
    let ping = u32::try_from(world.text("a/Base.java").find("ping").unwrap()).unwrap();
    let base = u32::try_from(world.text("a/Base.java").find("Base").unwrap()).unwrap();
    // when
    let calls = world.refs("a/Base.java", ping, &cache());
    let types = world.refs("a/Base.java", base, &cache());
    // then: both calls are in the answer, unproved, and the Kotlin file is counted, since a class below its
    // `Mid` may lend `ping`
    assert_eq!(counted(&calls), 1);
    assert_eq!((calls.exact().len(), calls.possible().len()), (0, 2));
    // and the Java `Base` that Kotlin's shadows is only possible
    assert_eq!((types.exact().len(), types.possible().len()), (0, 3));
    assert_eq!(
        named(&listed(&world, &types)),
        [("k/Mid.kt", "Base"), ("k/Mid.kt", "Base")]
    );
}

#[test]
fn should_count_a_file_for_implementations_only_when_it_names_the_type_or_one_below_it() {
    // given: a Java type with a Java subtype, and Kotlin files that extend neither, the first, the second
    let java = |name: &str, text: &str| (name.to_owned(), text.as_bytes().to_vec());
    let world = |kotlin: &str| {
        World::new(vec![
            java(
                "a/Base.java",
                "package a;\npublic class Base {\n    public void ping() {}\n}\n",
            ),
            java(
                "a/Sub.java",
                "package a;\npublic class Sub extends Base {}\n",
            ),
            java("k/K.kt", kotlin),
        ])
    };
    let mut counts = Vec::new();
    for kotlin in [
        "class K { fun ping() {} }",
        "class K : a.Base() { override fun ping() {} }",
        "class K : a.Sub() { override fun ping() {} }",
    ] {
        let mut world = world(kotlin);
        for target in ["Base {", "ping"] {
            let at = u32::try_from(world.text("a/Base.java").find(target).unwrap()).unwrap();
            // when
            let answer = world.impls("a/Base.java", at, &cache());
            counts.push((counted(&answer), answer.complete()));
        }
    }
    // then
    let (none, one) = ((0, true), (1, false));
    assert_eq!(counts, [none, none, one, one, one, one]);
}
/// A type and one below it.
const BASE: &str = "package a;\npublic class Base {\n    public void ping() {}\n}\n";
const SUB: &str = "package a;\npublic class Sub extends Base {}\n";

/// Of the declaration at `target` in [`BASE`]: how many implementations are listed, what the list is known to miss,
/// and whether it is complete.
fn implementations_of(world: &mut World, target: &str) -> (usize, Missed, bool) {
    let at = u32::try_from(BASE.find(target).unwrap()).unwrap();
    let unlimited = || super::implementations::After::new(usize::MAX);
    let (_, _, listed) = world.lists("a/Base.java", at, unlimited);
    let hits = listed
        .envelope
        .exact()
        .len()
        .saturating_add(listed.envelope.possible().len());
    (hits, listed.missed, listed.envelope.complete())
}

/// The view of `files`.
fn view_of(files: &[(&str, &str)]) -> World {
    let mut all: Vec<_> = files
        .iter()
        .map(|(path, text)| ((*path).to_owned(), text.as_bytes().to_vec()))
        .collect();
    all.sort();
    World::new(all)
}

#[test]
fn should_keep_hover_s_counts_complete_when_only_a_subtype_of_a_subtype_is_in_another_language() {
    // given: a Kotlin class below `Sub`, which never writes `Base`
    let mut world = view_of(&[
        ("a/Base.java", BASE),
        ("a/Sub.java", SUB),
        ("k/K.kt", "class K : a.Sub()"),
    ]);
    // when
    let at = u32::try_from(BASE.find("Base {").unwrap()).unwrap();
    let hover = world.hover_config("a/Base.java", at, &QueryConfig::default());
    let below = implementations_of(&mut world, "Base {");
    // then: every reference of `Base` is counted, and that says nothing of its implementations, which lack `K`
    let counts = hover.references.unwrap();
    assert_eq!(
        (counts.exact + counts.possible, counts.complete),
        (1, true),
        "{:?}",
        counts.reasons
    );
    assert_eq!(below, (1, Missed::Nothing, false));
}

#[test]
fn should_miss_an_implementation_only_when_a_file_is_seen_to_extend_the_type() {
    // given: a file of another language beside `Base`; how many implementations of it and of `ping` a file seems to have
    let extended = "class K : a.Base() { override fun ping() {} }";
    let cases = [
        ("k/K.kt", extended, [1, 1]),
        (
            "k/K.groovy",
            "class K extends a.Base { void ping() {} }",
            [1, 1],
        ),
        // a subtype that is not seen to override the method
        ("k/K.kt", "class K : a.Base()", [1, 0]),
        // nor one that calls it, as a test class does the assertions it inherits
        (
            "k/K.kt",
            "class K : a.Base() { fun pong() = ping() }",
            [1, 0],
        ),
        // uses, and a class of the same name
        (
            "k/K.kt",
            "import a.Base\nfun f(b: Base): Base = b.also { it.ping() }",
            [0, 0],
        ),
        ("k/K.kt", "class Base { fun ping() {} }", [0, 0]),
        // files that only could: they withhold `complete`, and refuse no list
        (
            "k/K.aj",
            "aspect K { void f(a.Base b) { b.ping(); } }",
            [0, 0],
        ),
        (
            "k/K.scala",
            "class K extends a.Base { override def ping() = () }",
            [0, 0],
        ),
        // a build script sees no source of the view
        ("k/build.gradle.kts", extended, [0, 0]),
    ];
    for (path, text, want) in cases {
        let mut world = view_of(&[("a/Base.java", BASE), (path, text)]);
        // when
        let missed = ["Base {", "ping"].map(|target| implementations_of(&mut world, target));
        // then
        let said = want.map(|files| match files {
            0 => (0, Missed::Nothing),
            files => (0, Missed::OtherLanguages(files)),
        });
        let missed = missed.map(|(hits, missed, _)| (hits, missed));
        assert_eq!(missed, said, "{path}: {text}");
    }
}

#[test]
fn should_send_the_list_when_it_has_one_implementation_or_nothing_can_extend_the_type() {
    // given: a Java subtype beside the Kotlin one, that has the method or not; and types no class extends
    let kotlin = "class K : a.Base() { override fun ping() {} }";
    let sub = "class K : a.Sub() { override fun ping() {} }";
    let mut beside = view_of(&[
        ("a/Base.java", BASE),
        ("a/Sub.java", SUB),
        ("k/K.kt", kotlin),
    ]);
    let mut below = view_of(&[("a/Base.java", BASE), ("a/Sub.java", SUB), ("k/K.kt", sub)]);
    let closed = [
        ("final class", "Shut"),
        ("@interface", "Shut"),
        ("@interface", "size"),
    ]
    .map(|(kind, target)| {
        let text = format!("package a;\npublic {kind} Shut {{ int size(); }}\n");
        let kotlin = "class K : a.Shut() { override fun size() = 1 }";
        let mut world = view_of(&[("a/Shut.java", &text), ("k/K.kt", kotlin)]);
        let at = u32::try_from(text.find(target).unwrap()).unwrap();
        let unlimited = || super::implementations::After::new(usize::MAX);
        world.lists("a/Shut.java", at, unlimited).2.missed
    });
    // when
    let of_the_type = [&mut beside, &mut below].map(|w| implementations_of(w, "Base {"));
    let of_the_method = [&mut beside, &mut below].map(|w| implementations_of(w, "ping"));
    // then: a list with a hit is sent; the method has none in Java, and a class below `Sub` seems to
    assert_eq!(of_the_type, [(1, Missed::Nothing, false); 2]);
    assert_eq!(of_the_method, [(0, Missed::OtherLanguages(1), false); 2]);
    assert_eq!(closed, [Missed::Nothing; 3]);
}

#[test]
fn should_keep_the_reason_beside_the_places_when_a_file_gives_the_target_another_name() {
    // given: files whose uses, or another file's, are under a name of their own
    let files: [(&str, &[u8], &str, &[&str]); 6] = [
        (
            "k/A.kt",
            b"import j.Bean.Dim as D\nfun f() = D(3, 4)",
            CONSTRUCTOR,
            &["Dim"],
        ),
        (
            "k/A.kt",
            b"import j.Bean as B\nfun f(b: B) = b",
            TYPE,
            &["Bean"],
        ),
        ("k/D.kt", b"typealias D = j.Bean.Dim", "Dim {", &["Dim"]),
        (
            "k/D.kt",
            b"class D : j.Bean.Dim { constructor() : super(3, 4) }",
            CONSTRUCTOR,
            &["Dim"],
        ),
        (
            "s/A.scala",
            b"import j.{Bean => B}\nobject A { def f(b: B) = b }",
            TYPE,
            &["Bean"],
        ),
        (
            "g/A.groovy",
            b"import j.Bean as B\ndef f(B b) { new B() }",
            TYPE,
            &["Bean"],
        ),
    ];
    for (path, text, target, want) in files {
        let mut world = beside(&[(path, text)]);
        // when
        let answer = world.refs("j/Bean.java", at(target), &cache());
        // then
        let listed = listed(&world, &answer);
        let texts: Vec<&str> = listed.iter().map(|(_, text)| text.as_str()).collect();
        assert_eq!((texts.as_slice(), counted(&answer)), (want, 1), "{path}");
    }
}

#[test]
fn should_rank_after_java_and_cap_the_places_when_other_languages_name_a_property() {
    // given: a property's name in Kotlin files of the target's package and of others, and a Java
    // use in a file that is neither in that package nor imports the type
    let far = "package z;\nclass Far {\n    String f(java.util.List<? extends j.Bean> l) { return l.get(0).getURL(); }\n}\n";
    let mut world = beside_final(&[
        ("src/a/Far.kt", b"val url = 1; val u = url"),
        ("src/a/Near.kt", b"fun f(b: j.Bean) = b.url"),
        ("src/j/Same.kt", b"val url = 1"),
        ("z/Far.java", far.as_bytes()),
    ]);
    let asked = ReferencesQuery {
        proximity: true,
        ..ReferencesQuery::default()
    };
    // when
    let answer = world.refs_asked("j/Bean.java", at_final(URL), asked, &cache());
    let capped = [4, 5].map(|limit| {
        let config = QueryConfig {
            references_limit: limit,
            ..QueryConfig::default()
        };
        let list = world.refs_config("j/Bean.java", at_final(URL), &config, |_| {});
        let hover = world.hover_config("j/Bean.java", at_final(URL), &config);
        let counts = hover.references.unwrap();
        assert_eq!(counts.complete, list.complete(), "{limit}");
        let reasons = list.incomplete_because().to_vec();
        (list.possible().len(), counts.possible, reasons)
    });
    // then: the Java candidate first, wherever its file is
    let mut ranks: Vec<(Option<Proximity>, bool)> = answer
        .possible()
        .iter()
        .map(|hit| (hit.proximity, hit.location.uri.path().ends_with(".java")))
        .collect();
    ranks.sort_unstable();
    let other = (Some(Proximity::OtherLanguage), false);
    let java = (Some(Proximity::Elsewhere), true);
    assert_eq!(ranks, [java, other, other, other, other]);
    assert!(answer.complete(), "{:?}", answer.incomplete_because());
    // and hover's counts are cut, and say so, where the list is
    let limit = IncompleteReason::ResultsCapped { limit: 4 };
    assert_eq!(capped, [(4, 4, vec![limit]), (5, 5, vec![])]);
}

#[test]
fn should_say_capped_when_one_file_has_more_places_than_there_is_room_for() {
    // given
    let mut world = beside_final(&[("k/A.kt", b"fun f(b: j.Bean) { b.foo(); b.foo(); b.foo() }")]);
    // when
    let [cut, whole] = [2, 3].map(|limit| {
        let config = QueryConfig {
            references_limit: limit,
            ..QueryConfig::default()
        };
        let answer = world.refs_config("j/Bean.java", at_final(FOO), &config, |_| {});
        (
            answer.possible().len(),
            answer.incomplete_because().to_vec(),
        )
    });
    // then
    assert_eq!(cut, (2, vec![IncompleteReason::ResultsCapped { limit: 2 }]));
    assert_eq!(whole, (3, vec![]));
}

#[test]
fn should_list_places_in_the_order_of_the_file_when_its_language_has_two_forms_of_a_name() {
    // given: Clojure's own form of the name before and after Java's
    let text = b"(.foo-bar b) (.foo_bar b) (.foo-bar b)";
    let mut world = beside(&[("c/a.clj", text)]);
    // when
    let answer = world.refs("j/Bean.java", at("foo_bar"), &cache());
    // then
    let columns: Vec<u32> = answer
        .possible()
        .iter()
        .map(|hit| hit.location.range.start().column())
        .collect();
    assert_eq!(columns, [2, 15, 28]);
}

#[test]
fn should_leave_a_file_out_and_say_so_when_it_changed_after_the_pin() {
    // given
    let mut world = beside_final(&[("k/A.kt", b"fun f(b: j.Bean) = b.foo()")]);
    // when: the file is written again once the request is pinned
    let answer = world.refs_config(
        "j/Bean.java",
        at_final(FOO),
        &QueryConfig::default(),
        |tree| {
            tree.write("m/k/A.kt", b"fun f(b: j.Bean) = 1 + b.foo()")
                .unwrap();
        },
    );
    // then
    assert!(answer.possible().is_empty());
    assert!(
        matches!(
            answer.incomplete_because(),
            [IncompleteReason::ModuleStale { stale: 1, .. }]
        ),
        "{:?}",
        answer.incomplete_because()
    );
}

#[test]
fn should_say_deadline_when_it_passes_before_a_named_file_is_read() {
    // given: a use in a Kotlin file, and the deadline passing at each of its readings in turn
    use super::implementations::After;
    let mut world = beside(&[("k/A.kt", b"fun f(b: j.Bean) = b.foo()")]);
    let mut cut = 0_u32;
    for reading in 0..64 {
        // when
        let answer = world.refs_with("j/Bean.java", at(FOO), &After::new(reading), &cache());
        // then
        let whole = listed(&world, &answer).len() == 1;
        assert!(whole || !answer.complete(), "reading {reading}");
        cut = cut.saturating_add(u32::from(!whole));
    }
    assert!((1..64).contains(&cut), "{cut}");
}

#[test]
fn should_stop_inside_a_file_when_the_deadline_passes_among_its_places() {
    // given: one line of another language that names the target 400 times, between characters whose
    // widths a position has to count
    use super::implementations::After;
    let line = "\u{e9} foo ".repeat(400);
    let mut world = beside(&[("k/A.kt", line.as_bytes())]);
    let listed = |world: &mut World, readings| {
        let answer = world.refs_with("j/Bean.java", at(FOO), &After::new(readings), &cache());
        let hits = answer.possible();
        // Counted from the place before it or from the line's start, a column is the same.
        for (n, hit) in (0_u32..).zip(hits) {
            assert_eq!(hit.location.range.start().column(), n * 6 + 2);
        }
        let deadline = answer
            .incomplete_because()
            .contains(&IncompleteReason::Deadline);
        assert!(deadline || hits.len() == 400, "{readings}");
        (hits.len(), deadline)
    };
    // when
    let before = (0..100).find(|n| listed(&mut world, *n).0 > 0).unwrap();
    // then: each reading more lets one place more in
    for more in [1, 50, 398] {
        assert_eq!(listed(&mut world, before + more), (more + 1, true));
    }
    // and one more is for whether the file may use it in a place without the name
    assert_eq!(listed(&mut world, before + 400), (400, true));
    assert_eq!(listed(&mut world, before + 401), (400, false));
}
