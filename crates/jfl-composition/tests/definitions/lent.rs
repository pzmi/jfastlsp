//! A method a type below its own lends to another supertype (IDX-53): `class Sub extends Base
//! implements AutoCloseable {}` has `try` call `Base.close()` without its name. Each case is a view,
//! a method of it, and whether something outside the view may call it so. javac 21
//! compiled the first lent case: its `try` calls `Sub.close()`, which only `Base` declares.

use jfl_application::queries::{Listed, Missed};
use jfl_application::{ClockDeadline, QueryCache, QueryConfig};
use jfl_domain::IncompleteReason;
use jfl_testkit::fakes::clock::FakeWallClock;

use super::given::World;
use super::implementations::After;

/// A view: its files, one string, each after a line `=== <path>`.
fn view(text: &str) -> World {
    let mut files: Vec<(String, Vec<u8>)> = text
        .split("=== ")
        .filter(|part| !part.trim().is_empty())
        .map(|part| {
            let (path, body) = part.split_once('\n').unwrap();
            (path.trim().to_owned(), body.as_bytes().to_vec())
        })
        .collect();
    files.sort();
    World::new(files)
}

fn at(world: &World, path: &str, needle: &str) -> u32 {
    u32::try_from(world.text(path).find(needle).unwrap()).unwrap()
}

fn cache() -> QueryCache {
    QueryCache::new(jfl_composition::languages::resolvers())
}

/// A public class with a public `close()`, and nothing above it.
const BASE: &str =
    "=== a/Base.java\npackage a;\npublic class Base<T> {\n    public void close() {}\n}\n";

/// Each case: what it shows, the files beside [`BASE`], and whether `Base.close()` is lent.
const CASES: &[(&str, &str, bool)] = &[
    ("no type below", "", false),
    (
        "a library interface",
        "=== b/Sub.java\npackage b;\nimport a.Base;\nclass Sub extends Base<String> implements AutoCloseable {}\n\
         === b/Main.java\npackage b;\nclass Main { void f() throws Exception { try (Sub s = new Sub()) {} } }\n",
        true,
    ),
    (
        "one supertype only",
        "=== b/Sub.java\npackage b;\nimport a.Base;\nclass Sub extends Base<String> {}\n",
        false,
    ),
    (
        "two levels down",
        "=== b/Mid.java\npackage b;\nimport a.Base;\npublic class Mid<T> extends Base<T> { void other() {} }\n\
         === c/Low.java\npackage c;\nimport b.Mid;\nclass Low extends Mid<int[]> implements java.io.Closeable {}\n",
        true,
    ),
    (
        "an override between",
        "=== b/Mid.java\npackage b;\nimport a.Base;\npublic class Mid extends Base<String> { @Override public void close() {} }\n\
         === c/Low.java\npackage c;\nimport b.Mid;\nclass Low extends Mid implements AutoCloseable {}\n",
        false,
    ),
    (
        "an override in the type itself",
        "=== b/Sub.java\npackage b;\nimport a.Base;\nclass Sub extends Base<String> implements AutoCloseable { public void close() {} }\n",
        false,
    ),
    (
        "an overload is no override",
        "=== b/Sub.java\npackage b;\nimport a.Base;\nclass Sub extends Base<String> implements AutoCloseable { public void close(int how) {} }\n",
        true,
    ),
    (
        "an interface of the view that a library one is above",
        "=== b/Res.java\npackage b;\npublic interface Res extends AutoCloseable {}\n\
         === b/Sub.java\npackage b;\nimport a.Base;\nclass Sub extends Base<String> implements Res {}\n",
        true,
    ),
    (
        "an interface of the view that declares the method",
        "=== b/Res.java\npackage b;\npublic interface Res { void close(); }\n\
         === b/Sub.java\npackage b;\nimport a.Base;\nclass Sub extends Base<String> implements Res {}\n",
        true,
    ),
    (
        "interfaces of the view that say nothing of it",
        "=== r/Res.java\npackage r;\npublic interface Res { void open(); }\n=== b/Near.java\npackage b;\ninterface Near {}\n\
         === b/Sub.java\npackage b;\nimport a.Base;\nimport r.Res;\nclass Sub extends Base<String> implements Res, Near {}\n",
        false,
    ),
    (
        "a type of the same name below nothing of ours",
        "=== b/Base.java\npackage b;\npublic class Base {}\n\
         === b/Sub.java\npackage b;\nclass Sub extends Base implements AutoCloseable {}\n",
        false,
    ),
    (
        "a type of the same name, imported",
        "=== c/Base.java\npackage c;\npublic class Base {}\n\
         === b/Sub.java\npackage b;\nimport c.Base;\nclass Sub extends Base implements AutoCloseable {}\n",
        false,
    ),
    (
        "an on-demand import, which proves no binding",
        "=== b/Sub.java\npackage b;\nimport a.*;\nclass Sub extends Base<String> {}\n",
        false,
    ),
    (
        "an on-demand import and a library interface",
        "=== b/Sub.java\npackage b;\nimport a.*;\nclass Sub extends Base<String> implements AutoCloseable {}\n",
        true,
    ),
    (
        "a local class of another type of the name",
        "=== b/M.java\npackage b;\nimport c.Base;\nclass M { void f() { class L extends Base implements AutoCloseable {} } }\n\
         === c/Base.java\npackage c;\npublic class Base {}\n",
        false,
    ),
    (
        "a nested type, its supertype qualified",
        "=== b/Outer.java\npackage b;\nclass Outer { static class In extends a.Base<String> implements AutoCloseable {} }\n",
        true,
    ),
    (
        "a local class",
        "=== b/M.java\npackage b;\nimport a.Base;\nclass M { void f() { class L extends Base<String> implements AutoCloseable {} } }\n",
        true,
    ),
    (
        "a local class below a local class",
        "=== b/M.java\npackage b;\nimport a.Base;\nclass M { void f() { class L extends Base<String> {}\n class K extends L implements AutoCloseable {} } }\n",
        true,
    ),
    (
        "a class in an anonymous class",
        "=== b/M.java\npackage b;\nimport a.Base;\nclass M { Object o = new Object() { class L extends Base<String> implements AutoCloseable {} }; }\n",
        true,
    ),
    (
        "an anonymous class of the type itself",
        "=== b/M.java\npackage b;\nimport a.Base;\nclass M { Object o = new Base<String>() {}; }\n",
        false,
    ),
    (
        "an anonymous class of a type that lends",
        "=== b/M.java\npackage b;\nimport a.Base;\nabstract class M extends Base<String> implements AutoCloseable { Object o = new M() {}; }\n",
        true,
    ),
    (
        "a bound of two types",
        "=== b/M.java\npackage b;\nimport a.Base;\nclass M { <T extends Base<String> & AutoCloseable> void f(T t) throws Exception { try (t) {} } }\n",
        true,
    ),
    (
        "a bound of two types in a class's header",
        "=== b/M.java\npackage b;\nimport a.Base;\nimport java.io.Flushable;\nclass M<T extends Base<String> & Flushable> { interface Flushable {} }\n",
        true,
    ),
    (
        "a cast to two types",
        "=== b/M.java\npackage b;\nimport a.Base;\nclass M { void f(Object o) throws Exception { try (var t = (Base<String> & AutoCloseable) o) {} } }\n",
        true,
    ),
];

/// Each case (javac 21 compiles each whose method is lent by the names in it, but a module import, which
/// it does not know): what it shows, the whole view, the method's file and text, and whether it is lent.
const OTHERS: &[(&str, &str, &str, &str, bool)] = &[
    (
        "a supertype the method's type has too",
        "=== r/Res.java\npackage r;\npublic interface Res { void close(); }\n\
         === a/Base.java\npackage a;\nimport r.Res;\npublic class Base implements Res { public void close() {} }\n\
         === b/Sub.java\npackage b;\nimport a.Base;\nimport r.Res;\nclass Sub extends Base implements Res {}\n",
        "a/Base.java",
        "close",
        false,
    ),
    (
        "an interface's default, an enum below",
        "=== a/Named.java\npackage a;\npublic interface Named { default void run() {} }\n\
         === b/E.java\npackage b;\nimport a.Named;\nenum E implements Named, Runnable { A }\n",
        "a/Named.java",
        "run",
        true,
    ),
    (
        "an interface's method, a record below that has a component of its name",
        "=== a/Named.java\npackage a;\npublic interface Named { String get(); }\n\
         === b/R.java\npackage b;\nimport a.Named;\nimport java.util.function.Supplier;\nrecord R(String get) implements Named, Supplier<String> {}\n",
        "a/Named.java",
        "get",
        false,
    ),
    (
        "an interface's method, a record below that has none",
        "=== a/Named.java\npackage a;\npublic interface Named { default String get() { return \"\"; } }\n\
         === b/R.java\npackage b;\nimport a.Named;\nimport java.util.function.Supplier;\nrecord R(int x) implements Named, Supplier<String> {}\n",
        "a/Named.java",
        "get",
        true,
    ),
    (
        "an interface below two",
        "=== a/Named.java\npackage a;\npublic interface Named { void run(); }\n\
         === b/Both.java\npackage b;\ninterface Both extends a.Named, Runnable {}\n",
        "a/Named.java",
        "run",
        true,
    ),
    (
        "a generic parameter given a type below: the override is not proved",
        "=== a/Base.java\npackage a;\npublic class Base<T> { public void accept(T t) {} }\n\
         === b/Sub.java\npackage b;\nimport a.Base;\nimport java.util.function.Consumer;\nclass Sub extends Base<String> implements Consumer<String> { public void accept(String t) {} }\n",
        "a/Base.java",
        "accept",
        true,
    ),
    (
        "another module",
        "=== core/src/main/java/a/Base.java\npackage a;\npublic class Base { public void run() {} }\n\
         === app/src/main/java/b/Sub.java\npackage b;\nimport a.Base;\nclass Sub extends Base implements Runnable {}\n",
        "core/src/main/java/a/Base.java",
        "run",
        true,
    ),
    (
        "a method no interface may have: not public",
        "=== a/Base.java\npackage a;\npublic class Base { protected void run() {} }\n\
         === b/Sub.java\npackage b;\nimport a.Base;\nclass Sub extends Base implements java.io.Serializable {}\n",
        "a/Base.java",
        "run",
        false,
    ),
    (
        "a static method",
        "=== a/Base.java\npackage a;\npublic class Base { public static void run() {} }\n\
         === b/Sub.java\npackage b;\nimport a.Base;\nclass Sub extends Base implements java.io.Serializable {}\n",
        "a/Base.java",
        "run",
        false,
    ),
    (
        "a member type that an anonymous class inherits",
        "=== o/Outer.java\npackage o;\npublic class Outer { public static class Nest { public void close() {} } }\n\
         === m/Main.java\npackage m;\nimport o.Outer;\nclass Main { Object o = new Outer() { class L extends Nest implements AutoCloseable {} }; }\n",
        "o/Outer.java",
        "close",
        true,
    ),
    (
        "a member type that a local class inherits",
        "=== o/Outer.java\npackage o;\npublic class Outer { public static class Nest { public void close() {} } }\n\
         === m/Main.java\npackage m;\nimport o.Outer;\nclass Main { void f() { class Loc extends Outer { class L extends Nest implements AutoCloseable {} } } }\n",
        "o/Outer.java",
        "close",
        true,
    ),
    (
        "a member type that an anonymous class inherits, another of the name in scope outside",
        "=== o/Outer.java\npackage o;\npublic class Outer { public static class Nest { public void close() {} } }\n\
         === m/Main.java\npackage m;\nimport o.Outer;\nclass Main { static class Nest {} Object o = new Outer() { class L extends Nest implements AutoCloseable {} }; }\n",
        "o/Outer.java",
        "close",
        true,
    ),
    (
        "a local class whose other supertype may be an inherited member type",
        "=== a/Base2.java\npackage a;\npublic class Base2 { public void run() {} }\n\
         === m/Near.java\npackage m;\ninterface Near {}\n\
         === m/Main.java\npackage m;\nclass Main { Object o = new java.util.ArrayList<String>() { class L extends a.Base2 implements Near {} }; }\n",
        "a/Base2.java",
        "run",
        true,
    ),
    (
        "a library's interface of the same name, in a class that leaves the index",
        "=== a/Runnable.java\npackage a;\npublic class Runnable { public void run() {} }\n\
         === m/Main.java\npackage m;\nclass Main extends Thread { static class Sub extends a.Runnable implements java.lang.Runnable {} }\n",
        "a/Runnable.java",
        "run",
        true,
    ),
    (
        "the same, its name simple, in a class that leaves the index",
        "=== a/Runnable.java\npackage a;\npublic class Runnable { public void run() {} }\n\
         === m/Main.java\npackage m;\nclass Main extends Thread { static class Sub extends a.Runnable implements Runnable {} }\n",
        "a/Runnable.java",
        "run",
        true,
    ),
    (
        "the same, in a bound, in a class that leaves the index",
        "=== a/Runnable.java\npackage a;\npublic class Runnable { public void run() {} }\n\
         === m/Main.java\npackage m;\nclass Main extends Thread { <T extends a.Runnable & Runnable> void f(T t) {} }\n",
        "a/Runnable.java",
        "run",
        true,
    ),
    (
        "a library's interface of the same name",
        "=== a/Runnable.java\npackage a;\npublic class Runnable { public void run() {} }\n\
         === m/Sub.java\npackage m;\nclass Sub extends a.Runnable implements java.lang.Runnable {}\n",
        "a/Runnable.java",
        "run",
        true,
    ),
    (
        "a module import, which may name either",
        "=== a/Runnable.java\npackage a;\npublic class Runnable { public void run() {} }\n\
         === m/Sub.java\npackage m;\nimport module java.base;\nclass Sub extends a.Runnable implements Runnable {}\n",
        "a/Runnable.java",
        "run",
        true,
    ),
    (
        "an interface of the package that another source set has, java.lang's name",
        "=== a/Base2.java\npackage a;\npublic class Base2 { public void run() {} }\n\
         === core/src/test/java/m/Runnable.java\npackage m;\ninterface Runnable {}\n\
         === app/src/main/java/m/Main.java\npackage m;\nclass Main { static class Sub extends a.Base2 implements Runnable {} }\n",
        "a/Base2.java",
        "run",
        true,
    ),
    (
        "a class of the package that another source set has, an on-demand import's name",
        "=== a/Base2.java\npackage a;\npublic class Base2 { public void run() {} }\n\
         === app/src/test/java/m/Base2.java\npackage m;\nclass Base2 {}\n\
         === app/src/main/java/m/Main.java\npackage m;\nimport a.*;\nclass Main { static class Sub extends Base2 implements java.lang.Runnable {} }\n",
        "a/Base2.java",
        "run",
        true,
    ),
    (
        "a class of the package that is beside the file, an on-demand import's name",
        "=== a/Base2.java\npackage a;\npublic class Base2 { public void run() {} }\n\
         === m/Base2.java\npackage m;\nclass Base2 {}\n\
         === m/Main.java\npackage m;\nimport a.*;\nclass Main { static class Sub extends Base2 implements java.lang.Runnable {} }\n",
        "a/Base2.java",
        "run",
        false,
    ),
    (
        "a member type by a type that inherits it",
        "=== o/Outer.java\npackage o;\npublic class Outer { public static class Nest { public void close() {} } }\n\
         === o/Sub.java\npackage o;\npublic class Sub extends Outer {}\n\
         === m/Main.java\npackage m;\nclass Main { static class L extends o.Sub.Nest implements AutoCloseable {} }\n",
        "o/Outer.java",
        "close",
        true,
    ),
    (
        "a member type by a static import of a type that inherits it",
        "=== o/Outer.java\npackage o;\npublic class Outer { public static class Nest { public void close() {} } }\n\
         === o/Sub.java\npackage o;\npublic class Sub extends Outer {}\n\
         === m/Main.java\npackage m;\nimport static o.Sub.*;\nclass Main { static class L extends Nest implements AutoCloseable {} }\n",
        "o/Outer.java",
        "close",
        true,
    ),
    (
        "a member type by a static import of a type that inherits it, named",
        "=== o/Outer.java\npackage o;\npublic class Outer { public static class Nest { public void close() {} } }\n\
         === o/Sub.java\npackage o;\npublic class Sub extends Outer {}\n\
         === m/Main.java\npackage m;\nimport static o.Sub.Nest;\nclass Main { static class L extends Nest implements AutoCloseable {} }\n",
        "o/Outer.java",
        "close",
        true,
    ),
    (
        "a member type of a library's type of the name",
        "=== o/Outer.java\npackage o;\npublic class Outer { public static class Entry { public void close() {} } }\n\
         === m/Main.java\npackage m;\nimport java.util.Map;\nabstract class Main implements Map.Entry<String, String>, AutoCloseable {}\n",
        "o/Outer.java",
        "close",
        false,
    ),
    (
        "a quiet interface, of the enclosing type",
        "=== a/Base2.java\npackage a;\npublic class Base2 { public void run() {} }\n\
         === m/Main.java\npackage m;\nclass Main { interface Near {} static class Sub extends a.Base2 implements Near {} }\n",
        "a/Base2.java",
        "run",
        false,
    ),
    (
        "a quiet interface, inherited by the enclosing type",
        "=== a/Base2.java\npackage a;\npublic class Base2 { public void run() {} }\n\
         === m/Up.java\npackage m;\nclass Up { interface Near {} }\n\
         === m/Main.java\npackage m;\nimport m.Up;\nclass Main extends Up { static class Sub extends a.Base2 implements Near {} }\n",
        "a/Base2.java",
        "run",
        false,
    ),
    (
        "a quiet interface, inherited from the package's class, which is not proved",
        "=== a/Base2.java\npackage a;\npublic class Base2 { public void run() {} }\n\
         === m/Up.java\npackage m;\nclass Up { interface Near {} }\n\
         === m/Main.java\npackage m;\nclass Main extends Up { static class Sub extends a.Base2 implements Near {} }\n",
        "a/Base2.java",
        "run",
        true,
    ),
    (
        "a quiet interface, of the file",
        "=== a/Base2.java\npackage a;\npublic class Base2 { public void run() {} }\n\
         === m/Main.java\npackage m;\ninterface Near {}\nclass Sub extends a.Base2 implements Near {}\n",
        "a/Base2.java",
        "run",
        false,
    ),
    (
        "a quiet interface, by a static import",
        "=== a/Base2.java\npackage a;\npublic class Base2 { public void run() {} }\n\
         === q/Up.java\npackage q;\npublic class Up { public interface Near {} }\n\
         === m/Main.java\npackage m;\nimport static q.Up.Near;\nclass Sub extends a.Base2 implements Near {}\n",
        "a/Base2.java",
        "run",
        false,
    ),
    (
        "a quiet interface, by an on-demand import",
        "=== a/Base2.java\npackage a;\npublic class Base2 { public void run() {} }\n\
         === q/Near.java\npackage q;\npublic interface Near {}\n\
         === m/Main.java\npackage m;\nimport q.*;\nclass Sub extends a.Base2 implements Near {}\n",
        "a/Base2.java",
        "run",
        true,
    ),
    (
        "a quiet interface, below another of the package",
        "=== a/Base2.java\npackage a;\npublic class Base2 { public void run() {} }\n\
         === m/Near.java\npackage m;\ninterface Near extends Far {}\n\
         === m/Far.java\npackage m;\ninterface Far {}\n\
         === m/Main.java\npackage m;\nclass Sub extends a.Base2 implements Near {}\n",
        "a/Base2.java",
        "run",
        false,
    ),
    (
        "a quiet interface, below one that leaves the index",
        "=== a/Base2.java\npackage a;\npublic class Base2 { public void run() {} }\n\
         === m/Near.java\npackage m;\ninterface Near extends Far {}\n\
         === m/Far.java\npackage m;\ninterface Far extends Runnable {}\n\
         === m/Main.java\npackage m;\nclass Sub extends a.Base2 implements Near {}\n",
        "a/Base2.java",
        "run",
        true,
    ),
    (
        "a quiet interface, above itself, as in a file being edited",
        "=== a/Base2.java\npackage a;\npublic class Base2 { public void run() {} }\n\
         === m/Near.java\npackage m;\ninterface Near extends Near {}\n\
         === m/Main.java\npackage m;\nclass Sub extends a.Base2 implements Near {}\n",
        "a/Base2.java",
        "run",
        true,
    ),
    (
        "a class of the hierarchy and an interface of it",
        "=== a/Named.java\npackage a;\npublic interface Named { default void run() {} }\n\
         === a/Some.java\npackage a;\npublic abstract class Some implements Named {}\n\
         === a/Sub.java\npackage a;\nclass Sub extends Some implements Named {}\n",
        "a/Named.java",
        "run",
        false,
    ),
    (
        "an override whose parameter is another library's type of the name",
        "=== a/Base2.java\npackage a;\nimport java.util.Map;\npublic class Base2 { public void accept(Map.Entry e) {} }\n\
         === b/Mid.java\npackage b;\nimport a.Base2;\nimport x.Map;\nclass Mid extends Base2 { public void accept(Map.Entry e) {} }\n\
         === b/Sub.java\npackage b;\nimport java.util.function.Consumer;\nclass Sub extends Mid implements Consumer<java.util.Map.Entry> {}\n",
        "a/Base2.java",
        "accept",
        true,
    ),
    (
        "an override whose parameter is the same library's type",
        "=== a/Base2.java\npackage a;\nimport java.util.Map;\npublic class Base2 { public void accept(Map.Entry e) {} }\n\
         === b/Mid.java\npackage b;\nimport a.Base2;\nimport java.util.Map;\nclass Mid extends Base2 { public void accept(Map.Entry e) {} }\n\
         === b/Sub.java\npackage b;\nimport java.util.function.Consumer;\nclass Sub extends Mid implements Consumer<java.util.Map.Entry> {}\n",
        "a/Base2.java",
        "accept",
        false,
    ),
    (
        "two names that may be the type above",
        "=== o/Outer.java\npackage o;\npublic class Outer { public static class Runnable { public void run() {} } }\n\
         === m/Main.java\npackage m;\nclass Main extends Thread { static class Sub extends o.Outer.Runnable implements Runnable {} }\n",
        "o/Outer.java",
        "run",
        true,
    ),
    (
        "a member type that a class outside the view may hand down",
        "=== o/Outer.java\npackage o;\npublic class Outer { public static class Nest { public void close() {} } }\n\
         === m/Main.java\npackage m;\nclass Main extends g.Generated { static class L extends Nest implements AutoCloseable {} }\n",
        "o/Outer.java",
        "close",
        true,
    ),
    (
        "a method by a static import of the type's name",
        "=== q/Up.java\npackage q;\npublic class Up { public static void Base2() {} }\n\
         === m/Base2.java\npackage m;\npublic class Base2 { public void run() {} }\n\
         === m/Sub.java\npackage m;\nimport static q.Up.Base2;\nclass Sub extends Base2 implements Runnable {}\n",
        "m/Base2.java",
        "run",
        true,
    ),
    (
        "a module import of the view's own",
        "=== a/Base2.java\npackage a;\npublic class Base2 { public void run() {} }\n\
         === m/Sub.java\npackage m;\nimport module our.types;\nclass Sub extends Base2 implements Runnable {}\n",
        "a/Base2.java",
        "run",
        true,
    ),
    (
        "a class that may be of the hierarchy",
        "=== a/Named.java\npackage a;\npublic interface Named { default void run() {} }\n\
         === z/Some.java\npackage z;\nimport a.*;\npublic abstract class Some implements Named {}\n\
         === z/Sub.java\npackage z;\nimport a.Named;\nclass Sub extends Some implements Named {}\n",
        "a/Named.java",
        "run",
        true,
    ),
    (
        "a type reached by two of the hierarchy, the second time by one that proves nothing of the first",
        "=== a/Named.java\npackage a;\npublic interface Named { default void run() {} }\n\
         === z/Base2.java\npackage z;\nimport a.Named;\npublic abstract class Base2 implements Named {}\n\
         === b/Near.java\npackage b;\nimport a.Named;\npublic interface Near extends Named {}\n\
         === m/Sub.java\npackage m;\nimport z.*;\nimport b.Near;\nclass Sub extends Base2 implements Near {}\n",
        "a/Named.java",
        "run",
        true,
    ),
    (
        "a quiet interface, of the package, in a class that leaves the index",
        "=== a/Base2.java\npackage a;\npublic class Base2 { public void run() {} }\n\
         === m/Near.java\npackage m;\ninterface Near {}\n\
         === m/Main.java\npackage m;\nclass Main extends Thread { static class Sub extends a.Base2 implements Near {} }\n",
        "a/Base2.java",
        "run",
        true,
    ),
    (
        "a quiet interface, of a file whose types may have more members",
        "=== a/Base2.java\npackage a;\npublic class Base2 { public void run() {} }\n\
         === m/Near.java\npackage m;\nimport lombok.Getter;\ninterface Near {}\n\
         === m/Main.java\npackage m;\nclass Sub extends a.Base2 implements Near {}\n",
        "a/Base2.java",
        "run",
        true,
    ),
    (
        "an override whose parameter is the JDK's, qualified, in another package",
        "=== a/Base2.java\npackage a;\npublic class Base2 { public void accept(java.util.Map.Entry e) {} }\n\
         === b/Mid.java\npackage b;\nimport a.Base2;\nclass Mid extends Base2 { public void accept(java.util.Map.Entry e) {} }\n\
         === b/Sub.java\npackage b;\nimport java.util.function.Consumer;\nclass Sub extends Mid implements Consumer<java.util.Map.Entry> {}\n",
        "a/Base2.java",
        "accept",
        false,
    ),
    (
        "a class of a package named as the JDK's, by its qualified name",
        "=== javax/mine/Nest.java\npackage javax.mine;\npublic class Nest { public void run() {} }\n\
         === m/Main.java\npackage m;\nclass Main { static class Sub extends javax.mine.Nest implements Runnable {} }\n",
        "javax/mine/Nest.java",
        "run",
        true,
    ),
    (
        "a member type of a class of such a package",
        "=== javax/mine/O.java\npackage javax.mine;\npublic class O { public static class Nest { public void run() {} } }\n\
         === m/Main.java\npackage m;\nclass Main { static class Sub extends javax.mine.O.Nest implements Runnable {} }\n",
        "javax/mine/O.java",
        "run",
        true,
    ),
    (
        "a member type that a class of such a package inherits",
        "=== o/O.java\npackage o;\npublic class O { public static class Nest { public void run() {} } }\n\
         === javax/mine/S.java\npackage javax.mine;\npublic class S extends o.O {}\n\
         === m/Main.java\npackage m;\nclass Main { static class Sub extends javax.mine.S.Nest implements Runnable {} }\n",
        "o/O.java",
        "run",
        true,
    ),
    (
        "the same, the class imported",
        "=== o/O.java\npackage o;\npublic class O { public static class Nest { public void run() {} } }\n\
         === javax/mine/S.java\npackage javax.mine;\npublic class S extends o.O {}\n\
         === m/Main.java\npackage m;\nimport javax.mine.S;\nclass Main { static class Sub extends S.Nest implements Runnable {} }\n",
        "o/O.java",
        "run",
        true,
    ),
    (
        "a member type that a class outside the view may inherit, its package named as the JDK's",
        "=== o/O.java\npackage o;\npublic class O { public static class Nest { public void run() {} } }\n\
         === m/Main.java\npackage m;\nimport javax.mine.S;\nclass Main { static class Sub extends S.Nest implements Runnable {} }\n",
        "o/O.java",
        "run",
        true,
    ),
    (
        "the same, by a static import",
        "=== o/O.java\npackage o;\npublic class O { public static class Nest { public void run() {} } }\n\
         === m/Main.java\npackage m;\nimport static javax.mine.S.*;\nclass Main { static class Sub extends Nest implements Runnable {} }\n",
        "o/O.java",
        "run",
        true,
    ),
    (
        "a member type that a class of java.lang may inherit, in a view that has some of it",
        "=== o/O.java\npackage o;\npublic class O { public static class Nest { public void run() {} } }\n\
         === java/lang/Foo.java\npackage java.lang;\npublic class Foo {}\n\
         === m/Main.java\npackage m;\nclass Main { static class Sub extends java.lang.S.Nest implements Runnable {} }\n",
        "o/O.java",
        "run",
        true,
    ),
    (
        "a module import, its module named as the JDK's",
        "=== api/Nest.java\npackage api;\npublic class Nest { public void run() {} }\n\
         === m/Main.java\npackage m;\nimport module java.inject;\nclass Main { static class Sub extends Nest implements Runnable {} }\n",
        "api/Nest.java",
        "run",
        true,
    ),
    (
        "a class of java.lang, which every file imports",
        "=== java/lang/Foo.java\npackage java.lang;\npublic class Foo { public void run() {} }\n\
         === m/Main.java\npackage m;\nclass Main { static class Sub extends Foo implements Runnable {} }\n",
        "java/lang/Foo.java",
        "run",
        true,
    ),
    (
        "a class of the JDK's module, imported with it, in a view that has it",
        "=== java/util/Foo.java\npackage java.util;\npublic class Foo { public void run() {} }\n\
         === m/Main.java\npackage m;\nimport module java.base;\nclass Main { static class Sub extends Foo implements Runnable {} }\n",
        "java/util/Foo.java",
        "run",
        true,
    ),
    (
        "a method by a static import, a private type of its name beside it",
        "=== a/Base2.java\npackage a;\npublic class Base2 { public void run() {} }\n\
         === o/A.java\npackage o;\npublic class A { private static interface Runnable {} public static void Runnable() {} }\n\
         === m/Main.java\npackage m;\nimport static o.A.Runnable;\nclass Main { static class Sub extends a.Base2 implements Runnable {} }\n",
        "a/Base2.java",
        "run",
        true,
    ),
    (
        "the same, the type of its package alone",
        "=== a/Base2.java\npackage a;\npublic class Base2 { public void run() {} }\n\
         === o/A.java\npackage o;\npublic class A { static interface Runnable {} public static void Runnable() {} }\n\
         === m/Main.java\npackage m;\nimport static o.A.Runnable;\nclass Main { static class Sub extends a.Base2 implements Runnable {} }\n",
        "a/Base2.java",
        "run",
        true,
    ),
    (
        "the same, the type protected",
        "=== a/Base2.java\npackage a;\npublic class Base2 { public void run() {} }\n\
         === o/A.java\npackage o;\npublic class A { protected static interface Runnable {} public static void Runnable() {} }\n\
         === m/Main.java\npackage m;\nimport static o.A.Runnable;\nclass Main { static class Sub extends a.Base2 implements Runnable {} }\n",
        "a/Base2.java",
        "run",
        true,
    ),
    (
        "the same, the type public: the import names both",
        "=== a/Base2.java\npackage a;\npublic class Base2 { public void run() {} }\n\
         === o/A.java\npackage o;\npublic class A { public static interface Runnable {} public static void Runnable() {} }\n\
         === m/Main.java\npackage m;\nimport static o.A.Runnable;\nclass Main { static class Sub extends a.Base2 implements Runnable {} }\n",
        "a/Base2.java",
        "run",
        false,
    ),
    (
        "the same, the type an interface's, which is public",
        "=== a/Base2.java\npackage a;\npublic class Base2 { public void run() {} }\n\
         === o/A.java\npackage o;\npublic interface A { interface Runnable {} static void Runnable() {} }\n\
         === m/Main.java\npackage m;\nimport static o.A.Runnable;\nclass Main { static class Sub extends a.Base2 implements Runnable {} }\n",
        "a/Base2.java",
        "run",
        false,
    ),
    (
        "the same, the type of the file's package",
        "=== a/Base2.java\npackage a;\npublic class Base2 { public void run() {} }\n\
         === o/A.java\npackage o;\npublic class A { static interface Runnable {} public static void Runnable() {} }\n\
         === o/Main.java\npackage o;\nimport static o.A.Runnable;\nclass Main { static class Sub extends a.Base2 implements Runnable {} }\n",
        "a/Base2.java",
        "run",
        false,
    ),
    (
        "a method by a static import, an inner class of its name beside it",
        "=== o/A.java\npackage o;\npublic class A { public class Base2 {} public static void Base2() {} }\n\
         === m/Base2.java\npackage m;\npublic class Base2 { public void run() {} }\n\
         === m/Sub.java\npackage m;\nimport static o.A.Base2;\nclass Sub extends Base2 implements Runnable {}\n",
        "m/Base2.java",
        "run",
        true,
    ),
    (
        "a static import of a class outside the view, a quiet interface of the name beside the file",
        "=== a/Base2.java\npackage a;\npublic class Base2 { public void run() {} }\n\
         === m/Near.java\npackage m;\ninterface Near {}\n\
         === m/Main.java\npackage m;\nimport static g.Up.Near;\nclass Sub extends a.Base2 implements Near {}\n",
        "a/Base2.java",
        "run",
        true,
    ),
    (
        "a member type by a static import of a class that may inherit it",
        "=== o/O.java\npackage o;\npublic class O { public static class Nest { public void run() {} } }\n\
         === o/S.java\npackage o;\npublic class S extends g.Generated {}\n\
         === m/Main.java\npackage m;\nimport static o.S.*;\nclass Main { static class Sub extends Nest implements Runnable {} }\n",
        "o/O.java",
        "run",
        true,
    ),
    (
        "an override whose parameter is named as a private type that a static import passes by",
        "=== o/A.java\npackage o;\npublic class A { private static class Key {} public static void Key() {} }\n\
         === a/Key.java\npackage a;\npublic class Key {}\n\
         === b/Key.java\npackage b;\npublic class Key {}\n\
         === a/Base2.java\npackage a;\nimport static o.A.Key;\npublic class Base2 { public void accept(Key e) {} }\n\
         === b/Mid.java\npackage b;\nimport static o.A.Key;\nimport a.Base2;\npublic class Mid extends Base2 { public void accept(Key e) {} }\n\
         === b/Sub.java\npackage b;\nimport java.util.function.Consumer;\nclass Sub extends Mid implements Consumer<a.Key> {}\n",
        "a/Base2.java",
        "accept",
        true,
    ),
    (
        "a member type that a class of java.util may inherit, in a view that has some of the JDK's own",
        "=== jdk/internal/O.java\npackage jdk.internal;\npublic class O { public static class Nest { public void run() {} } }\n\
         === m/Main.java\npackage m;\nclass Main { static class Sub extends java.util.S.Nest implements Runnable {} }\n",
        "jdk/internal/O.java",
        "run",
        true,
    ),
    (
        "a member type by a type named java, which a class outside the view may hand down",
        "=== o/O.java\npackage o;\npublic class O { public static class Nest { public void run() {} } }\n\
         === o/P.java\npackage o;\npublic class P { public static class java { public static class S extends O {} } }\n\
         === m/Main.java\npackage m;\nclass Main extends g.Generated { static class Sub extends java.S.Nest implements Runnable {} }\n",
        "o/O.java",
        "run",
        true,
    ),
    (
        "a quiet interface, beside the file in no package, where a file may be a class of its own",
        "=== a/Base2.java\npackage a;\npublic class Base2 { public void run() {} }\n\
         === Near.java\ninterface Near {}\n\
         === Main.java\nclass Main { static class Sub extends a.Base2 implements Near {} }\n",
        "a/Base2.java",
        "run",
        true,
    ),
    (
        "a quiet interface around the class, in a class that leaves the index",
        "=== a/Base2.java\npackage a;\npublic class Base2 { public void run() {} }\n\
         === m/Main.java\npackage m;\nclass Main extends Thread { interface Near { class Sub extends a.Base2 implements Near {} } }\n",
        "a/Base2.java",
        "run",
        false,
    ),
    (
        "a quiet interface, by the type that it is a member of",
        "=== a/Base2.java\npackage a;\npublic class Base2 { public void run() {} }\n\
         === q/Up.java\npackage q;\npublic class Up { public interface Near {} }\n\
         === m/Main.java\npackage m;\nimport q.Up;\nclass Sub extends a.Base2 implements Up.Near {}\n",
        "a/Base2.java",
        "run",
        false,
    ),
    (
        "a private type of the name, which the enclosing type does not inherit",
        "=== a/Base2.java\npackage a;\npublic class Base2 { public void run() {} }\n\
         === q/Up.java\npackage q;\npublic class Up { private interface Runnable {} }\n\
         === m/Main.java\npackage m;\nimport q.Up;\nclass Main extends Up { static class Sub extends a.Base2 implements Runnable {} }\n",
        "a/Base2.java",
        "run",
        true,
    ),
];

#[test]
fn should_say_implicit_uses_when_the_method_is_an_interface_s_or_of_another_module() {
    let mut wrong = Vec::new();
    for &(what, files, path, method, lent) in OTHERS {
        // given
        let mut world = view(files);
        let offset = at(&world, path, method);
        // when
        let answer = world.refs(path, offset, &cache());
        // then
        let said = answer
            .incomplete_because()
            .contains(&IncompleteReason::ImplicitUses);
        if (said, answer.complete()) != (lent, !lent) {
            wrong.push((what, answer.incomplete_because().to_vec()));
        }
    }
    assert_eq!(wrong, []);
}

#[test]
fn should_offer_the_type_of_java_lang_when_a_definition_is_asked_in_a_view_that_has_it() {
    // given: two types of the name, of which every file imports one
    let mut world = view(
        "=== java/lang/Foo.java\npackage java.lang;\npublic class Foo {}\n\
         === o/Foo.java\npackage o;\npublic class Foo {}\n\
         === m/Main.java\npackage m;\nclass Main { Foo foo; }\n",
    );
    let at = at(&world, "m/Main.java", "Foo");
    // when
    let answer = world.def("m/Main.java", at, &cache());
    // then
    let paths: Vec<&str> = answer
        .possible()
        .iter()
        .map(|hit| hit.location.uri.path())
        .collect();
    assert_eq!(paths, ["/w/m/java/lang/Foo.java"]);
    assert!(!answer.complete());
}

#[test]
fn should_say_implicit_uses_when_a_type_below_lends_the_method() {
    for &(what, files, lent) in CASES {
        // given
        let mut world = view(&format!("{BASE}{files}"));
        let close = at(&world, "a/Base.java", "close");
        // when
        let answer = world.refs("a/Base.java", close, &cache());
        let hover = world.hover_config("a/Base.java", close, &QueryConfig::default());
        // then: references and hover alike
        let want: &[IncompleteReason] = if lent {
            &[IncompleteReason::ImplicitUses]
        } else {
            &[]
        };
        assert_eq!(answer.incomplete_because(), want, "{what}");
        let counted = hover.references.unwrap();
        assert_eq!(counted.complete, !lent, "{what}");
    }
}

/// `BASE` and a file of `n` subtypes that lend nothing.
fn subtypes(n: usize) -> World {
    subtypes_and(n, "")
}

/// [`subtypes`], and more `files`.
fn subtypes_and(n: usize, files: &str) -> World {
    let types: String = (0..n)
        .map(|i| format!("static class S{i} extends Base<String> {{}}\n"))
        .collect();
    view(&format!(
        "{BASE}=== b/M.java\npackage b;\nimport a.Base;\nclass M {{\n{types}}}\n{files}"
    ))
}

#[test]
fn should_say_deadline_when_it_passes_while_the_types_below_are_searched() {
    let mut readings = Vec::new();
    for n in [0, 640] {
        // given
        let mut world = subtypes(n);
        let close = at(&world, "a/Base.java", "close");
        assert!(world.refs("a/Base.java", close, &cache()).complete());
        // when: the deadline passes at each reading in turn, until one run never reaches it
        let mut run = 1;
        loop {
            let deadline = After::new(run);
            let answer = world.refs_with("a/Base.java", close, &deadline, &cache());
            // then
            assert_eq!(answer.complete(), !deadline.ever_passed(), "{n}: {run}");
            if answer.complete() {
                break;
            }
            assert_eq!(answer.incomplete_because(), [IncompleteReason::Deadline]);
            run = run.saturating_add(1);
        }
        readings.push(run);
    }
    // the search reads it, every 64 lookups
    assert_eq!(
        readings.last().map(|last| last.saturating_sub(10)),
        readings.first().copied()
    );
}

/// The last step of a list is this search, so a deadline that passes in it finds every hit already read. LSP
/// sends a list of which nothing is missed (`views.rs`, `refused`), with the reason that it is not complete.
#[test]
fn should_miss_nothing_when_only_the_search_for_uses_without_a_name_runs_out_of_time() {
    // given: a use of `Base.close`, and types below it enough for the search to read the deadline often
    let user = "=== b/U.java\npackage b;\nclass U { void f(a.Base<String> b) throws Exception { b.close(); } }\n";
    let mut world = subtypes_and(640, user);
    let close = at(&world, "a/Base.java", "close");
    let list = |found: &Listed| {
        let envelope = &found.envelope;
        (envelope.exact().len(), envelope.possible().len())
    };
    let (_, whole, _) = world.lists("a/Base.java", close, || After::new(usize::MAX));
    assert!(whole.envelope.complete());
    assert_eq!(list(&whole), (0, 1));
    // when: the deadline passes at each reading in turn, until one run never reaches it
    let mut unknown = 0;
    for run in 1.. {
        let (_, found, _) = world.lists("a/Base.java", close, || After::new(run));
        // then: a list that misses nothing is the whole one; not complete, it says why
        if found.missed == Missed::Nothing {
            assert_eq!(list(&found), (0, 1), "{run}");
            if found.envelope.complete() {
                break;
            }
            assert_eq!(
                found.envelope.incomplete_because(),
                [IncompleteReason::Deadline],
                "{run}"
            );
            unknown += 1;
        } else {
            assert_eq!(found.missed, Missed::Deadline, "{run}");
        }
    }
    assert!(unknown >= 10, "{unknown}");
}

/// The file name and text of each `possible` place, and how many are `exact`.
fn implementations(files: &str, path: &str, needle: &str) -> (Vec<String>, usize, bool) {
    let mut world = view(files);
    let at = at(&world, path, needle);
    let answer = world.impls(path, at, &cache());
    let mut possible: Vec<String> = answer
        .possible()
        .iter()
        .map(|hit| {
            let path = hit.location.uri.path().strip_prefix("/w/m/").unwrap();
            format!("{path}:{}", hit.location.range.start().line())
        })
        .collect();
    possible.sort();
    (possible, answer.exact().len(), answer.complete())
}

/// Each case: what it shows, the files beside `Shape` and `Big`, and the places listed for
/// `Shape.area`.
const LOCAL: &[(&str, &str, &[&str])] = &[
    (
        "a local class",
        "=== b/S.java\npackage b;\nclass S {\n void f() {\n  class L extends a.Big implements a.Shape {}\n } }\n",
        &["a/Big.java:2", "b/S.java:3"],
    ),
    (
        "a class in an anonymous one",
        "=== b/S.java\npackage b;\nclass S {\n Object o = new Object() {\n  class L extends a.Big implements a.Shape {}\n }; }\n",
        &["a/Big.java:2", "b/S.java:3"],
    ),
    (
        "a local class below a local interface",
        "=== b/S.java\npackage b;\nclass S {\n void f() {\n  interface I extends a.Shape {}\n  class L extends a.Big implements I {}\n } }\n",
        &["a/Big.java:2", "b/S.java:3", "b/S.java:4"],
    ),
    (
        "a local class above, itself below one",
        "=== b/S.java\npackage b;\nclass S {\n void f() {\n  class G extends a.Big {}\n  class L extends G implements a.Shape {}\n } }\n",
        &["a/Big.java:2", "b/S.java:3", "b/S.java:4"],
    ),
    (
        "a local class above that declares the method",
        "=== b/S.java\npackage b;\nclass S {\n void f() {\n  class G { public double area() { return 2; } }\n  class L extends G implements a.Shape {}\n } }\n",
        &["b/S.java:3", "b/S.java:4"],
    ),
    (
        "a bound, which is no class",
        "=== b/S.java\npackage b;\nclass S { <T extends a.Big & a.Shape> void f(T t) {} }\n",
        &[],
    ),
    (
        "a record's component",
        "=== b/R.java\npackage b;\nrecord R(\n double area,\n double other) implements a.Shape {}\n",
        &["b/R.java:2"],
    ),
    (
        "a record's accessor, which stands for the component",
        "=== b/R.java\npackage b;\nrecord R(\n double area) implements a.Shape {\n public double area() { return 1; } }\n",
        &["b/R.java:3"],
    ),
];

const SHAPES: &str = "=== a/Shape.java\npackage a;\npublic interface Shape { double area(); }\n\
    === a/Big.java\npackage a;\npublic class Big {\n public double area() { return 1; }\n}\n";

#[test]
fn should_list_what_a_local_class_inherits_when_an_interface_s_method_is_asked() {
    for &(what, files, want) in LOCAL {
        // given
        let files = format!("{SHAPES}{files}");
        // when
        let (possible, exact, complete) = implementations(&files, "a/Shape.java", "area");
        // then
        assert_eq!(
            (possible, exact, complete),
            (want.iter().map(|l| (*l).to_owned()).collect(), 0, true),
            "{what}"
        );
    }
}

#[test]
fn should_say_capped_when_more_inherited_methods_match_than_the_limit() {
    // given: two classes that may lend to one subtype, and a limit of one of each kind found
    let files = format!(
        "{SHAPES}=== a/Tall.java\npackage a;\npublic class Tall extends Big {{ public double area() {{ return 1; }} }}\n\
         === b/One.java\npackage b;\nclass One extends a.Tall implements a.Shape {{}}\n"
    );
    let mut reasons = Vec::new();
    for references_limit in [2, 1] {
        let mut world = view(&files);
        let at = at(&world, "a/Shape.java", "area");
        let config = QueryConfig {
            references_limit,
            ..QueryConfig::default()
        };
        let clock = FakeWallClock::at(1_800_000_000);
        let deadline = ClockDeadline::new(&clock, config.references_budget);
        // when
        let answer = world.impls_with("a/Shape.java", at, &config, &deadline, &cache(), |_| {});
        reasons.push((
            answer.possible().len(),
            answer.incomplete_because().to_vec(),
        ));
    }
    // then
    assert_eq!(
        reasons,
        [
            (2, vec![]),
            (1, vec![IncompleteReason::ResultsCapped { limit: 1 }])
        ]
    );
}

#[test]
fn should_list_the_inherited_method_when_a_type_below_an_interface_declares_none() {
    // given: an interface, a class with nothing above it that a type below the interface extends,
    // through a second one; an overload, a method that is not public, a class nothing below the
    // interface extends, and one with the name of a class above
    let files = "=== a/Shape.java\npackage a;\npublic interface Shape {\n    double area(int unit);\n    default void draw() {}\n    static void of(int n) {}\n}\n\
                 === a/Base.java\npackage a;\npublic class Base {\n    public double area(int unit) { return 1; }\n    public double area() { return 1; }\n    void draw() {}\n    public void of(int n) {}\n}\n\
                 === a/Mid.java\npackage a;\npublic class Mid extends Base {\n    public double area(int unit) { return 2; }\n}\n\
                 === b/Square.java\npackage b;\nclass Square extends a.Mid implements a.Shape {}\n\
                 === c/Base.java\npackage c;\npublic class Base {\n    public double area(int unit) { return 4; }\n}\n\
                 === b/Other.java\npackage b;\nclass Other {\n    public double area(int unit) { return 3; }\n}\n";
    // when
    let area = implementations(files, "a/Shape.java", "area");
    let draw = implementations(files, "a/Shape.java", "draw");
    let of = implementations(files, "a/Shape.java", "of(");
    let class = implementations(files, "a/Base.java", "area");
    // then: both classes', since which one is inherited is not proved, and by name the third's; a
    // class's method is implemented only below it
    let listed = |lines: &[&str]| lines.iter().map(|l| (*l).to_owned()).collect::<Vec<_>>();
    assert_eq!(
        area,
        (
            listed(&["a/Base.java:2", "a/Mid.java:2", "c/Base.java:2"]),
            0,
            true
        )
    );
    assert_eq!(draw, (listed(&[]), 0, true));
    assert_eq!(of, (listed(&[]), 0, true));
    assert_eq!(class, (listed(&["a/Mid.java:2"]), 0, true));
}
