//! Where the calls of a chain on a builder of Lombok's lead: to the field that is set, to the class for `builder()`, `toBuilder()` and
//! `build()`, and to a method that the builder's class writes; as likely, never `exact` (PROJ-10).
//!
//! Each case was compiled with Lombok 1.18.38: javac binds every name that leads to a field or a class here to a method that Lombok
//! added, and one that leads to a written method to that one. Those that lead nowhere are bound to another method, or to none, or are not
//! worked out.

use jfl_application::QueryCache;
use jfl_application::queries::QueryConfig;
use jfl_domain::Reason;

use super::accessors::unlike;
use super::lent::view;

/// Of a call: its file and its text from the called name on; and of what it leads to, its file and its text from the name on, or nothing.
type Asked = (&'static str, &'static str);

/// What a case shows, its files (a line `=== <path>` before each), and what is asked. A file `U` is `p/U.java`.
pub(super) type Case = (&'static str, &'static str, &'static [Asked]);

/// `U name(1)` in two.
pub(super) fn place(written: &'static str) -> Option<(String, &'static str)> {
    let (file, text) = written.split_once(' ')?;
    Some((format!("p/{file}.java"), text))
}

pub(super) const CASES: [Case; 26] = [
    (
        "every call of a chain, however it is written",
        "=== p/A.java
package p;
import lombok.Builder;
@Builder
public class A {
    private int total;
    private boolean isOpen;
    B inner;
    Runnable work;
}
=== p/B.java
package p;
import lombok.*;
@Builder @Getter
public class B { int total; int size; }
=== p/U.java
package p;
class U {
    A u() {
        return A.builder() // the start (
            /* one ) */
            .total(3)
            .isOpen(true) // .build()
            .inner(B.builder().total(1)
                .size(B.builder().size(7).build().getSize()).build())
            .work(() -> { B.builder().size(8).build(); })
            .work(new Runnable() { public void run() { B.builder().size(9); } })
            . work ( null )
            .build();
    }
}
",
        &[
            ("U builder() //", "A A {"),
            ("U total(3)", "A total;"),
            ("U isOpen(", "A isOpen;"),
            ("U inner(", "A inner;"),
            ("U builder().total(1)", "B B {"),
            ("U total(1)", "B total;"),
            ("U size(B", "B size;"),
            ("U size(7)", "B size;"),
            ("U build().getSize", "B B {"),
            ("U getSize()", "B size;"),
            ("U build())\n", "B B {"),
            ("U work(() ->", "A work;"),
            ("U size(8)", "B size;"),
            ("U work(new", "A work;"),
            // in the body of an anonymous class nothing is worked out
            ("U size(9)", ""),
            ("U work ( null", "A work;"),
            ("U build();\n    }", "A A {"),
        ],
    ),
    (
        "a record, and `toBuilder` on a value, `this` and nothing",
        "=== p/A.java
package p;
import lombok.*;
@Builder(toBuilder = true)
record A(int total, String name) {
    static int count;
    A more() { return this.toBuilder().total(1).build(); }
    A less() { return toBuilder().total(2).build(); }
    static A none() { return builder().total(3).build(); }
    class In { A of() { return toBuilder().total(4).build(); } }
}
=== p/U.java
package p;
class U {
    A held;
    void u(A a) {
        a.toBuilder().total(5).name(null);
        held.toBuilder().total(6);
        a.toBuilder().build().toBuilder().total(7);
        this.held.toBuilder().total(8);
        ((A) a).toBuilder().total(9);
    }
}
",
        &[
            ("A toBuilder().total(1)", "A A("),
            ("A total(1)", "A total,"),
            ("A total(2)", "A total,"),
            ("A builder().total(3)", "A A("),
            ("A total(3)", "A total,"),
            // what `@Builder` may add to the type inside is not worked out
            ("A total(4)", ""),
            ("U toBuilder().total(5)", "A A("),
            ("U total(5)", "A total,"),
            ("U name(null)", "A name)"),
            ("U total(6)", "A total,"),
            ("U total(7)", "A total,"),
            ("U total(8)", "A total,"),
            ("U total(9)", "A total,"),
        ],
    ),
    (
        "which fields are set beside `@Value`",
        "=== p/A.java
package p;
import lombok.*;
@Value @Builder
class A {
    int total;
    @Builder.Default int size = 2;
    @lombok.Builder.Default int rest = 2;
}
=== p/B.java
package p;
import lombok.*;
@Builder
class B {
    final int total;
    int size = 1;
    @Builder.Default final int rest = 2;
    transient int more;
}
=== p/U.java
package p;
class U {
    void u() {
        A.builder().total(1).size(2).rest(3).build().getTotal();
        B.builder().total(4).size(5).rest(6).more(7);
    }
}
",
        &[
            ("U total(1)", "A total;"),
            ("U size(2)", "A size ="),
            ("U rest(3)", "A rest ="),
            ("U getTotal(", "A total;"),
            ("U total(4)", "B total;"),
            ("U size(5)", "B size ="),
            ("U rest(6)", "B rest ="),
            ("U more(7)", "B more;"),
        ],
    ),
    (
        "a method that the builder's class writes",
        "=== p/A.java
package p;
import lombok.*;
@Builder
class A {
    int total;
    int size;
    int rest;
    static class ABuilder {
        private int size;
        ABuilder total(String text) { return this; }
        A.ABuilder both(int one, int two) { return total(\"\"); }
        ABuilder rest(int one, int two) { return this; }
        int count() { return size; }
        ABuilder SIZE(int size) { return this; }
        ABuilder over(int one) { return this; }
        ABuilder over(String one) { return this; }
        ABuilder odd(int one) { return this; }
        Object odd(String one) { return this; }
    }
}
=== p/U.java
package p;
class U {
    void u() {
        A.builder().total(\"1\").size(1);
        A.builder().both(1, 2).size(2).build();
        A.builder().rest(3, 3).size(3);
        A.builder().size(4).count();
        A.builder().SIZE(5).size(5);
        A.builder().over(6).size(6);
        A.builder().odd(7).size(7);
    }
}
",
        &[
            ("U total(\"1\")", "A total(String"),
            ("U size(1)", "A size;"),
            ("U both(", "A both("),
            ("U size(2)", "A size;"),
            ("U build()", "A A {"),
            ("U rest(3, 3)", "A rest(int"),
            ("U size(3)", "A size;"),
            ("U count()", "A count()"),
            ("U SIZE(5)", "A SIZE(int"),
            ("U size(5)", "A size;"),
            // which of the two is not worked out, but both give the builder
            ("U over(6)", ""),
            ("U size(6)", "A size;"),
            ("U odd(7)", ""),
            ("U size(7)", ""),
        ],
    ),
    (
        "`builder()` and `build()` that are written",
        "=== p/A.java
package p;
import lombok.*;
@Builder
class A {
    int total;
    static ABuilder builder() { return new ABuilder().total(0); }
    static class ABuilder { A build() { return new A(total); } }
}
=== p/B.java
package p;
import lombok.*;
@Builder
class B {
    int total;
    static BBuilder builder(int total) { return new BBuilder(); }
}
=== p/C.java
package p;
import lombok.*;
@Builder
class C {
    int total;
    static A.ABuilder builder() { return A.builder(); }
}
=== p/U.java
package p;
class U {
    void u() {
        A.builder().total(1).build();
        B.builder(2).total(2).build();
        C.builder().total(3).build();
    }
}
",
        &[
            ("U builder().total(1)", ""),
            ("U total(1)", "A total;"),
            ("U build();\n        B", "A build()"),
            ("U builder(2)", ""),
            ("U total(2)", "B total;"),
            ("U total(3)", ""),
        ],
    ),
    (
        "a builder's class with methods of another",
        "=== p/A.java
package p;
import lombok.*;
@Builder
class A {
    int total;
    static class ABuilder extends Base { }
}
=== p/Base.java
package p;
class Base { Base total(String text) { return this; } }
=== p/U.java
package p;
class U {
    void u() { A.builder().total(\"1\"); }
}
",
        &[("U total(\"1\")", "")],
    ),
    (
        "a builder of the class above",
        "=== p/Pa.java
package p;
import lombok.*;
@Builder(toBuilder = true) @AllArgsConstructor
class Pa { int total; }
=== p/Kid.java
package p;
class Kid extends Pa { int size; Kid() { super(1); } }
=== p/U.java
package p;
class U {
    void u() {
        Kid.builder().total(1).build();
        new Kid().toBuilder().total(2);
    }
}
",
        &[
            ("U builder()", "Pa Pa {"),
            ("U total(1)", "Pa total;"),
            ("U build()", "Pa Pa {"),
            ("U toBuilder()", "Pa Pa {"),
            ("U total(2)", "Pa total;"),
        ],
    ),
    (
        "another annotation of the name",
        "=== p/A.java
package p;
@Builder
class A { int total; static X builder() { return null; } }
class X { X total(int one) { return this; } }
=== p/Builder.java
package p;
@interface Builder { }
=== p/U.java
package p;
class U { void u() { A.builder().total(1); } }
",
        &[("U builder()", ""), ("U total(1)", "")],
    ),
    (
        "another annotation of the name, in a file that uses Lombok",
        "=== p/A.java
package p;
import lombok.Getter;
@Builder @Getter
class A {
    int total;
    static ABuilder builder() { return new ABuilder(); }
    static class ABuilder { ABuilder size(int one) { return this; } }
}
=== p/Builder.java
package p;
@interface Builder { }
=== p/U.java
package p;
class U { void u(A a) { A.builder().size(1); a.getTotal(); } }
",
        &[("U size(1)", ""), ("U getTotal()", "A total;")],
    ),
    (
        "calls of methods that are not there, where the code does not compile",
        "=== p/A.java
package p;
import lombok.*;
import lombok.experimental.*;
@Builder @AllArgsConstructor
class A {
    static int one;
    int $two;
    @Accessors(prefix = \"m\") int mThree;
    int four;
}
=== p/U.java
package p;
class U {
    void u(A a) {
        A.builder().one(1);
        A.builder().$two(2);
        A.builder().mThree(3);
        a.toBuilder().four(4);
        A.builder(5).four(5);
        A.builder().four(6, 6);
        A.builder().build(7);
    }
}
",
        &[
            ("U one(1)", ""),
            ("U $two(2)", ""),
            ("U mThree(3)", ""),
            ("U toBuilder()", ""),
            ("U four(4)", ""),
            ("U builder(5)", ""),
            ("U four(5)", ""),
            ("U four(6", ""),
            ("U build(7)", ""),
        ],
    ),
    (
        "arguments that change a name or an access",
        "=== p/A.java
package p;
import lombok.*;
@Builder(setterPrefix = \"with\") class A { int total; }
@Builder(access = AccessLevel.PACKAGE) class B { int total; }
@Builder(builderMethodName = \"make\") class C { int total; static B.BBuilder builder() { return B.builder(); } }
@Builder(buildMethodName = \"done\") class D { int total; }
=== p/U.java
package p;
class U {
    void u() {
        A.builder().withTotal(1);
        B.builder().total(2);
        C.builder().total(3);
        D.builder().total(4).done();
    }
}
",
        &[
            ("U builder().with", ""),
            ("U withTotal(1)", ""),
            ("U total(2)", ""),
            ("U total(3)", ""),
            ("U total(4)", ""),
            ("U done()", ""),
        ],
    ),
    (
        "a name for the builder's class",
        "=== p/A.java
package p;
import lombok.*;
@Builder(builderClassName = \"Maker\", toBuilder = false)
class A {
    int total;
    static class Maker { Maker twice() { return this; } }
    static class ABuilder { ABuilder total(int total) { return this; } }
}
=== p/U.java
package p;
class U { void u() { A.builder().twice().total(1).build(); } }
",
        &[
            ("U twice()", "A twice()"),
            ("U total(1)", "A total;"),
            ("U build()", "A A {"),
        ],
    ),
    (
        "two builders of one class",
        "=== p/A.java
package p;
import lombok.*;
@Builder
class A {
    int total;
    @Builder(builderMethodName = \"other\")
    static A make(int total, int size) { return null; }
}
=== p/U.java
package p;
class U { void u() { A.builder().total(1).size(2); } }
",
        &[("U total(1)", ""), ("U size(2)", "")],
    ),
    (
        "a builder of a method and of a constructor",
        "=== p/A.java
package p;
import lombok.*;
class A {
    int total;
    @Builder A(String total) { }
}
class B {
    int total;
    @Builder static B make(String total) { return null; }
}
=== p/U.java
package p;
class U {
    void u() {
        A.builder().total(\"1\");
        B.builder().total(\"2\");
    }
}
",
        &[
            ("U builder().total(\"1\")", ""),
            ("U total(\"1\")", ""),
            ("U total(\"2\")", ""),
        ],
    ),
    (
        "a call that is not known ends the chain",
        "=== p/A.java
package p;
import lombok.*;
@Builder @Getter
class A { int total; B b; int size() { return 1; } }
=== p/B.java
package p;
import lombok.*;
@Builder(toBuilder = true)
class B { int total; }
=== p/U.java
package p;
class U {
    void u() {
        A.builder().build().getB().toBuilder().total(1);
        A.builder().toString().trim();
        make().total(2);
        A.builder().build().size();
        var b = A.builder();
        b.total(4).build();
        A.ABuilder c = A.builder();
        c.total(5).total(6);
    }
    B.BBuilder make() { return B.builder(); }
}
",
        &[
            ("U getB()", "A b;"),
            ("U toBuilder()", ""),
            ("U total(1)", ""),
            ("U trim()", ""),
            ("U total(2)", ""),
            ("U size()", ""),
            ("U total(4)", ""),
            ("U build();\n        A.AB", ""),
            ("U total(5)", ""),
            ("U total(6)", ""),
        ],
    ),
    (
        "a style of accessors",
        "=== p/A.java
package p;
import lombok.*;
import lombok.experimental.*;
@Builder @Getter @Setter @Accessors(fluent = true)
class A { int total; }
@Builder @Accessors(prefix = \"m\")
class B { int mTotal; int other; }
@Builder
class C { @Accessors(prefix = \"m\") int mSize; }
=== p/U.java
package p;
class U {
    void u() {
        A.builder().total(1).build().total();
        A.builder().build().total(2);
        B.builder().total(3);
        C.builder().size(4);
    }
}
",
        &[
            ("U total(1)", "A total; }"),
            ("U total();", "A total; }"),
            ("U total(2)", "A total; }"),
            ("U total(3)", ""),
            ("U size(4)", ""),
        ],
    ),
    (
        "`@Singular`",
        "=== p/A.java
package p;
import java.util.List;
import lombok.*;
@Builder
class A {
    int total;
    int index;
    @Singular List<String> items;
    @Singular(\"leg\") List<String> feet;
}
=== p/U.java
package p;
class U {
    void u() {
        A.builder().total(1).item(\"\").total(2);
        A.builder().items(null);
        A.builder().index(3);
        A.builder().leg(\"\");
        A.builder().clearFeet();
    }
}
",
        &[
            ("U total(1)", "A total;"),
            ("U item(\"\")", ""),
            ("U total(2)", ""),
            ("U items(", ""),
            // it might be one of `items`
            ("U index(3)", ""),
            ("U leg(", ""),
            ("U clearFeet(", ""),
        ],
    ),
    (
        "fields that have no method, and two of one declaration",
        "=== p/A.java
package p;
import lombok.*;
@Builder
class A {
    static int total;
    int $size;
    final int rest = 1;
    int one, two;
    static class ABuilder { ABuilder rest(String s) { return this; } }
}
=== p/B.java
package p;
import lombok.*;
@Value @Builder
class B {
    int one, two;
    int rest = 1;
    static class BBuilder { BBuilder rest(String s) { return this; } }
}
=== p/U.java
package p;
class U {
    void u() {
        A.builder().one(1).two(2).rest(\"3\");
        B.builder().two(4).rest(\"5\");
        B.builder().one(6);
    }
}
",
        &[
            ("U one(1)", "A one,"),
            ("U two(2)", "A two;"),
            ("U rest(\"3\")", "A rest(String"),
            ("U two(4)", "B two;"),
            ("U rest(\"5\")", "B rest(String"),
            // left out: the first of two that are made `final` is read as one with a value
            ("U one(6)", ""),
        ],
    ),
    (
        "the class of the builder around, and one below it",
        "=== p/A.java
package p;
import lombok.*;
@Builder
class A {
    int total;
    static class B {
        int total;
        static A one() { return builder().total(1).build(); }
    }
    @Builder
    static class C {
        int total;
        static C two() { return builder().total(2).build(); }
        static A three() { return A.builder().total(3).build(); }
    }
    static class D {
        static C.CBuilder builder() { return C.builder(); }
        static C four() { return builder().total(4).build(); }
    }
}
",
        &[
            // what `@Builder` of the type around may add here is not worked out
            ("A total(1)", ""),
            ("A total(2)", "A total;\n        static C two"),
            ("A total(3)", "A total;\n    static class B"),
            ("A total(4)", ""),
        ],
    ),
    (
        "a generic class, and one with type arguments before the call",
        "=== p/A.java
package p;
import java.util.function.*;
import lombok.*;
@Builder
class A<T extends Comparable<T>> { T total; Function<T, int[]> how; }
=== p/U.java
package p;
class U {
    void u() {
        A.<String>builder().total(\"1\").how(s -> new int[] {(1), 2}).build();
    }
}
",
        &[
            // no name behind type arguments is asked for
            ("U builder()", ""),
            ("U total(\"1\")", "A total;"),
            ("U how(", "A how;"),
            ("U build()", "A A<T"),
        ],
    ),
    (
        "`@Jacksonized`, and annotations of others",
        "=== p/A.java
package p;
import lombok.*;
import lombok.extern.jackson.Jacksonized;
@Deprecated @Jacksonized @Builder @AllArgsConstructor(access = AccessLevel.PRIVATE)
class A { @Deprecated int total; }
=== p/U.java
package p;
class U { void u() { A.builder().total(1).build(); } }
=== com/fasterxml/jackson/databind/annotation/JsonDeserialize.java
package com.fasterxml.jackson.databind.annotation;
public @interface JsonDeserialize { Class<?> builder() default Void.class; }
=== com/fasterxml/jackson/databind/annotation/JsonPOJOBuilder.java
package com.fasterxml.jackson.databind.annotation;
public @interface JsonPOJOBuilder { String withPrefix() default \"with\"; String buildMethodName() default \"build\"; }
=== com/fasterxml/jackson/annotation/JsonIgnoreProperties.java
package com.fasterxml.jackson.annotation;
public @interface JsonIgnoreProperties { boolean ignoreUnknown() default false; }
",
        &[
            ("U builder()", "A A {"),
            ("U total(1)", "A total;"),
            ("U build()", "A A {"),
        ],
    ),
    (
        "in a class with a builder, below a type that is not read, and beside a static import of one",
        "=== p/A.java
package p;
import lombok.*;
@Builder
class A {
    int total;
    static A one() { return A.builder().total(1).build(); }
}
=== p/B.java
package p;
class B extends java.util.ArrayList<String> {
    A two() { return A.builder().total(2).build(); }
}
=== p/C.java
package p;
import static java.lang.Math.*;
class C {
    A three() { return A.builder().total(3).build(); }
}
=== p/D.java
package p;
class D<T extends D<T>> {
    T A;
    D builder() { return this; }
    D four() { return A.builder().total(4); }
    D total(int total) { return this; }
}
",
        &[
            ("A builder()", "A A {"),
            ("A total(1)", "A total;"),
            ("B builder()", "A A {"),
            ("B total(2)", "A total;"),
            ("C builder()", "A A {"),
            ("C total(3)", "A total;"),
            ("D total(4)", ""),
        ],
    ),
    (
        "a field that is called as the methods are",
        "=== p/A.java
package p;
import lombok.*;
@Builder
class A { int build; int toBuilder; int builder; }
=== p/U.java
package p;
class U { void u() { A.builder().build(1).toBuilder(2).builder(3).build(); } }
",
        &[
            ("U build(1)", "A build;"),
            ("U toBuilder(2)", "A toBuilder;"),
            ("U builder(3)", "A builder;"),
            ("U build();", "A A {"),
        ],
    ),
    (
        "a written `build()` that gives another class of the built one's name",
        "=== p/A.java
package p;
import lombok.*;
@Builder @Getter
public class A {
    int total;
    static class ABuilder { q.A build() { return null; } }
}
=== p/B.java
package p;
import lombok.*;
class B {
    @Builder @Getter
    static class In {
        int total;
        static class InBuilder { B.In build() { return null; } }
    }
    @Builder @Getter
    static class Of {
        int total;
        static class OfBuilder { C.Of build() { return null; } }
    }
}
=== p/C.java
package p;
class C { static class Of { int getTotal() { return 1; } } }
=== q/A.java
package q;
public class A { public int getTotal() { return 1; } }
=== p/U.java
package p;
class U {
    void u() { A.builder().total(1).build().getTotal(); }
}
=== p/V.java
package p;
import p.B.In;
import p.B.Of;
class V {
    void in() { In.builder().total(2).build().getTotal(); }
    void of() { Of.builder().total(3).build().getTotal(); }
}
",
        &[
            ("U total(1)", "A total;"),
            ("U build()", "A build()"),
            ("U getTotal()", ""),
            ("V total(2)", "B total;\n        static class In"),
            ("V getTotal(); }\n    void of", "B total;\n        static class In"),
            ("V total(3)", "B total;\n        static class Of"),
            ("V getTotal(); }\n}", ""),
        ],
    ),
    (
        "a comment behind the dot",
        "=== p/A.java
package p;
import lombok.*;
@Builder @Getter
class A { int total; int size; }
=== p/U.java
package p;
class U {
    void u() {
        A./* the start */builder(). // the total
            total(1)./* and */size(2)./* a.b */ build(). // the end
            /* of it */ getSize();
    }
}
",
        &[
            ("U builder()", "A A {"),
            ("U total(1)", "A total;"),
            ("U size(2)", "A size;"),
            ("U build()", "A A {"),
            ("U getSize()", "A size;"),
        ],
    ),
    (
        "a static accessor on a class where a field of the class's name may not be seen",
        "=== p/A.java
package p;
import lombok.*;
@Getter @Setter
class A { @Getter @Setter static int total; int size; }
=== p/B.java
package p;
class B extends java.util.ArrayList<String> { int b() { return A.getTotal(); } }
=== p/C.java
package p;
import static java.lang.Math.*;
class C { int c() { A.setTotal(1); return A.getTotal(); } }
=== p/D.java
package p;
class D { E A; int d() { return A.getTotal(); } }
class E { int getTotal() { return 1; } }
",
        &[
            ("B getTotal()", "A total;"),
            ("C setTotal(", "A total;"),
            ("C getTotal()", "A total;"),
            // proved: the field is seen
            ("D getTotal(); } }\nclass", ""),
        ],
    ),
];

#[test]
fn should_lead_to_what_is_set_or_built_as_likely_when_a_call_is_on_a_builder_of_lombok_s() {
    let mut all = Vec::new();
    for (shows, files, asked) in CASES {
        // given
        let mut world = view(files);
        for &(call, target) in asked {
            let (path, text) = place(call).unwrap();
            let mut names = text.split(|c: char| !(c.is_alphanumeric() || c == '$'));
            let name = names.next().unwrap();
            let target = place(target);
            let target = target.as_ref().map(|(path, text)| (path.as_str(), *text));
            // when: the first call of the name that the text starts at
            let found = unlike(&mut world, files, (&path, text, name, target));
            // then
            all.extend(found.map(|words| format!("{shows}: {words}")));
        }
    }
    assert!(all.is_empty(), "{}", all.join("\n"));
}

#[test]
fn should_say_what_lombok_writes_and_what_it_does_not_when_a_call_on_a_builder_is_hovered() {
    let (_, files, _) = CASES[3];
    for (call, signature, says) in [
        (
            "builder().total",
            "class A",
            "Lombok's method for a builder of `A`, from `@Builder`",
        ),
        (
            "size(1)",
            "int size",
            "Lombok's builder method of `size`, from `@Builder`",
        ),
        (
            "build()",
            "class A",
            "Lombok's `build()` of `A`, from `@Builder`",
        ),
        (
            "both(",
            "A.ABuilder both(int one, int two)",
            "written in `ABuilder`, which Lombok completes for `@Builder`",
        ),
    ] {
        // given
        let mut world = view(files);
        let at = u32::try_from(world.text("p/U.java").find(call).unwrap()).unwrap();
        // when
        let hover = world.hover_config("p/U.java", at, &QueryConfig::default());
        // then
        let described = hover.declarations.iter().map(|d| d.signature.as_str());
        let described: Vec<&str> = described.collect();
        assert!(
            described.len() == 1 && described[0].ends_with(signature),
            "{call}: {described:?}"
        );
        assert_eq!(
            hover.status_line(),
            format!("likely, not proved: member may be generated ({says})"),
            "{call}"
        );
    }
}

#[test]
fn should_lead_nowhere_when_a_config_names_the_class_of_a_builder() {
    let files = "=== p/A.java
package p;
import lombok.*;
@Builder
class A { int total; }
=== p/U.java
package p;
class U { void u() { A.builder().total(1); } }
";
    for (setting, leads) in [
        ("lombok.builder.flagUsage = warning", true),
        ("lombok.builder.className = Maker", false),
        ("lombok.accessors.prefix += m", false),
    ] {
        // given
        let mut world = view(&format!("{files}=== lombok.config\n{setting}\n"));
        let at = u32::try_from(world.text("p/U.java").find("total(1)").unwrap()).unwrap();
        // when
        let cache = QueryCache::new(jfl_composition::languages::resolvers());
        let answer = world.def("p/U.java", at, &cache);
        // then
        assert_eq!(answer.likely_definition().len() == 1, leads, "{setting}");
    }
}

/// Random programs of chains on builders, with rivals everywhere: written methods, other arities, a class above the builder's, fields of
/// one name in each class, arguments that change names. `tests/fixtures/javac/builders.txt` holds them with what javac with Lombok 1.18.38
/// binds each call to, by `tools/javac-bindings/CorpusBindings.java`: the field that a generated method sets or reads, the class of
/// a builder's start and end, the written method, or `-` for a method made from another one's parameters or under another name.
#[test]
fn should_lead_to_nothing_else_when_a_random_program_chains_calls_on_builders() {
    // given
    let recorded = include_str!("../fixtures/javac/builders.txt");
    let (mut right, mut nowhere, mut wrong) = (0, 0, Vec::new());
    for program in recorded.split("##### ").skip(1) {
        let (name, rest) = program.split_once('\n').unwrap();
        let (files, says) = rest.split_once("=== javac\n").unwrap();
        let mut world = view(files);
        let cache = QueryCache::new(jfl_composition::languages::resolvers());
        for line in says.lines() {
            let (site, target) = line.split_once(' ').unwrap();
            let (path, at) = site.rsplit_once(':').unwrap();
            // when
            let answer = world.def(path, at.parse().unwrap(), &cache);
            // then
            let led = answer.likely_definition().iter();
            let mut led = led.filter(|hit| hit.why.reason() == Reason::GeneratedMember);
            let Some(hit) = led.next() else {
                nowhere += 1;
                continue;
            };
            let start = hit.location.range.start();
            let (of, offset) = target.rsplit_once(':').unwrap_or((path, "0"));
            let before = world.text(of).get(..offset.parse().unwrap()).unwrap();
            let line = before.matches('\n').count();
            let column = before.rsplit('\n').next().unwrap().len();
            let found = (start.line() as usize, start.column() as usize);
            if hit.location.uri.to_string().ends_with(of) && found == (line, column) {
                right += 1;
            } else {
                wrong.push(format!(
                    "{name} {site}: {found:?} of {}, not {target}",
                    hit.location.uri
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert_eq!(
        (right, nowhere),
        (1222, 459),
        "the calls that lead somewhere, and the others"
    );
}
