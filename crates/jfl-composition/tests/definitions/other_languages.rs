//! Files of other JVM languages beside Java (IDX-34): for each language of the allowlist, every way of
//! naming a Java declaration that was run with the language's own compiler or container, and files that
//! name none. The expected answers are written here: no such compiler enters the gate.
//!
//! What is asked is one thing, whether an answer that says `complete` could leave out a file that uses
//! the target. A use that is missed fails `should_never_claim_complete_…`; a file counted for nothing
//! fails `should_stay_complete_…`.

use jfl_application::QueryCache;
use jfl_domain::{Envelope, IncompleteReason};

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

fn cache() -> QueryCache {
    QueryCache::new(jfl_composition::languages::resolvers())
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
            // then
            if answer.complete() || counted(&answer) != 1 {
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
    let mut world = beside(&others);
    // when
    let foo = world.refs("j/Bean.java", at(FOO), &cache());
    let size = world.refs("j/Bean.java", at("size"), &cache());
    let url = world.refs("j/Bean.java", at(URL), &cache());
    // then
    assert!(foo.complete(), "{:?}", foo.incomplete_because());
    assert!(size.complete(), "{:?}", size.incomplete_because());
    // and every file that does use one is counted: all but the Groovy one and the build script
    assert_eq!(counted(&url), 9);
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
    let reached = beside(&reached).refs("j/Bean.java", at(HID), &cache());
    // then
    assert!(refused.complete(), "{:?}", refused.incomplete_because());
    assert_eq!(counted(&reached), 1);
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
    // then: no Kotlin file names `ping`, so the answer is complete, and both calls are in it, unproved
    assert!(calls.complete(), "{:?}", calls.incomplete_because());
    assert_eq!((calls.exact().len(), calls.possible().len()), (0, 2));
    // and the Java `Base` that Kotlin's shadows is only possible
    assert_eq!(counted(&types), 1);
    assert_eq!((types.exact().len(), types.possible().len()), (0, 1));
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
