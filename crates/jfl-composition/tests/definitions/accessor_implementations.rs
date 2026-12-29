//! The implementations of a method that Lombok writes (PROJ-06): the field whose accessor takes the method's place is among them, as a
//! member that may be generated. The field is no method.
//!
//! Each case was compiled with Lombok 1.18.38: javac has the accessor of each field here for the method that is asked, in a class of the
//! files, and where none is listed it has none for it but where the case says so: it then refuses the class, or the accessor is not worked out.

use std::collections::BTreeSet;

use jfl_application::QueryCache;
use jfl_application::queries::QueryConfig;
use jfl_domain::{Envelope, IncompleteReason, Reason};

use super::implementations::After;
use super::lent::view;

/// What a case shows, its files (`p/T.java` has the method that is asked), the text there from that method's name on, and each field listed: a
/// file and its text from the field's name on.
type Case = (
    &'static str,
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str)],
);

const LISTED: [Case; 13] = [
    (
        "a getter on the field and one on the class, each once though a class below inherits it",
        "=== p/T.java
package p;
public interface T { int getArea(); }
=== p/A.java
package p;
import lombok.*;
class A implements T { @Getter private int area; }
class Below extends A {}
=== p/B.java
package p;
import lombok.*;
@Data class B implements T { int area; int other; }
",
        "getArea",
        &[("p/A.java", "area;"), ("p/B.java", "area;")],
    ),
    (
        "an abstract class between, which declares the method again",
        "=== p/T.java
package p;
public interface T { int getArea(); }
=== p/A.java
package p;
import lombok.*;
abstract class Between implements T { public abstract int getArea(); }
class A extends Between { @Getter int area; }
",
        "getArea",
        &[("p/A.java", "area;")],
    ),
    (
        "a method of an abstract class",
        "=== p/T.java
package p;
public abstract class T { public abstract int getArea(); }
=== p/A.java
package p;
import lombok.*;
class A extends T { @Getter int area; }
",
        "getArea",
        &[("p/A.java", "area;")],
    ),
    (
        "a written method of a class, overridden",
        "=== p/T.java
package p;
public class T { public int getArea() { return 0; } }
=== p/A.java
package p;
import lombok.*;
class A extends T { @Getter int area; }
",
        "getArea",
        &[("p/A.java", "area;")],
    ),
    (
        "a default method",
        "=== p/T.java
package p;
public interface T { default int getArea() { return 0; } }
=== p/A.java
package p;
import lombok.*;
@Getter class A implements T { int area; }
",
        "getArea",
        &[("p/A.java", "area;")],
    ),
    (
        "a written default method of a second interface beside the accessor",
        "=== p/T.java
package p;
public interface T { int getArea(); }
=== p/A.java
package p;
import lombok.*;
interface Named { default int getArea() { return 1; } }
@Getter class A implements Named, T { int area; }
",
        "getArea",
        &[("p/A.java", "area;")],
    ),
    (
        "an enum",
        "=== p/T.java
package p;
public interface T { String getCode(); }
=== p/A.java
package p;
import lombok.*;
@Getter @RequiredArgsConstructor enum A implements T { ONE(\"1\"); private final String code; }
",
        "getCode",
        &[("p/A.java", "code;")],
    ),
    (
        "a field of a class above that has nothing to do with the interface",
        "=== p/T.java
package p;
public interface T { int getArea(); }
=== q/Lends.java
package q;
import lombok.*;
@Getter public class Lends { private int area; }
=== p/A.java
package p;
import q.Lends;
class A extends Lends implements T {}
",
        "getArea",
        &[("q/Lends.java", "area;")],
    ),
    (
        "a fluent accessor",
        "=== p/T.java
package p;
public interface T { int area(); }
=== p/A.java
package p;
import lombok.*;
import lombok.experimental.*;
@Getter @Accessors(fluent = true) class A implements T { int area; }
",
        "area",
        &[("p/A.java", "area;")],
    ),
    (
        "a boolean",
        "=== p/T.java
package p;
public interface T { boolean isOpen(); }
=== p/A.java
package p;
import lombok.*;
@Getter class A implements T { boolean open; }
",
        "isOpen",
        &[("p/A.java", "open;")],
    ),
    (
        "a setter of the same type, though a class above has one of another",
        "=== p/T.java
package p;
import java.util.List;
public interface T { void setNames(List<String> names); }
=== p/A.java
package p;
import java.util.List;
import lombok.*;
class Above { public void setNames(String all) {} }
class A extends Above implements T { @Setter List<String> names; }
",
        "setNames",
        &[("p/A.java", "names;")],
    ),
    (
        "a generic interface: its getter, whose type is not looked at",
        "=== p/T.java
package p;
public interface T<I> { I getId(); }
=== p/A.java
package p;
import lombok.*;
@Getter class A implements T<Long> { Long id; }
",
        "getId",
        &[("p/A.java", "id;")],
    ),
    (
        "a generic interface: its setter",
        "=== p/T.java
package p;
public interface T<I> { void setId(I id); }
=== p/A.java
package p;
import lombok.*;
@Setter class A implements T<Long> { Long id; }
",
        "setId",
        &[("p/A.java", "id;")],
    ),
];

const LEVELS: [Case; 8] = [
    (
        "a protected method, from another package, by a protected accessor",
        "=== p/T.java
package p;
public abstract class T { protected abstract int getArea(); }
=== q/A.java
package q;
import lombok.*;
class A extends p.T { @Getter(AccessLevel.PROTECTED) int area; }
",
        "getArea",
        &[("q/A.java", "area;")],
    ),
    (
        "a protected method, by a weaker accessor: javac refuses the class",
        "=== p/T.java
package p;
public abstract class T { protected int getArea() { return 0; } }
=== p/A.java
package p;
import lombok.*;
class A extends T { @Getter(AccessLevel.PACKAGE) int area; }
",
        "getArea",
        &[],
    ),
    (
        "a package's method, in the package",
        "=== p/T.java
package p;
public abstract class T { abstract int getArea(); }
=== p/A.java
package p;
import lombok.*;
class A extends T { @Getter(AccessLevel.PACKAGE) int area; }
",
        "getArea",
        &[("p/A.java", "area;")],
    ),
    (
        "a package's method, from another package: the accessor is another method",
        "=== p/T.java
package p;
public class T { int getArea() { return 0; } }
=== q/A.java
package q;
import lombok.*;
class A extends p.T { @Getter int area; }
",
        "getArea",
        &[],
    ),
    (
        "an interface's method, by an accessor that is not public: javac refuses the class",
        "=== p/T.java
package p;
public interface T { int getArea(); }
=== p/A.java
package p;
import lombok.*;
class A implements T { @Getter(AccessLevel.PROTECTED) int area; }
",
        "getArea",
        &[],
    ),
    (
        "a private method: the accessor is another method",
        "=== p/T.java
package p;
public class T { private int getArea() { return 0; } }
=== p/A.java
package p;
import lombok.*;
class A extends T { @Getter int area; }
",
        "getArea",
        &[],
    ),
    (
        "a static method of an interface, which no class inherits",
        "=== p/T.java
package p;
public interface T { static int getArea() { return 0; } }
=== p/A.java
package p;
import lombok.*;
class A implements T { @Getter int area; }
",
        "getArea",
        &[],
    ),
    (
        "a final method: javac refuses the class",
        "=== p/T.java
package p;
public class T { public final int getArea() { return 0; } }
=== p/A.java
package p;
import lombok.*;
class A extends T { @Getter int area; }
",
        "getArea",
        &[],
    ),
];

const REFUSED: [Case; 13] = [
    (
        "the class writes the method",
        "=== p/T.java
package p;
public interface T { int getArea(); }
=== p/A.java
package p;
import lombok.*;
@Getter class A implements T { int area; public int getArea() { return 1; } }
",
        "getArea",
        &[],
    ),
    (
        "a nearer class writes it",
        "=== p/T.java
package p;
public interface T { int getArea(); }
=== p/A.java
package p;
import lombok.*;
@Getter class Lends { int area; }
class A extends Lends { public int getArea() { return 1; } }
class Below extends A implements T {}
",
        "getArea",
        &[],
    ),
    (
        "the class above whose own method is asked has the field: nothing overrides it there",
        "=== p/T.java
package p;
import lombok.*;
@Getter class Above { int area; }
public class T extends Above { public int getArea() { return 1; } }
class Below extends T {}
",
        "getArea() { return 1",
        &[],
    ),
    (
        "two fields that may have the accessor, which is not worked out: javac has the first one's",
        "=== p/T.java
package p;
public interface T { boolean isOpen(); }
=== p/A.java
package p;
import lombok.*;
@Getter class A implements T { boolean open; boolean isOpen; }
",
        "isOpen",
        &[],
    ),
    (
        "no accessor is asked for: the default method stays",
        "=== p/T.java
package p;
public interface T { default int getArea() { return 0; } }
=== p/A.java
package p;
import lombok.*;
@Getter class A implements T { @Getter(AccessLevel.NONE) int area; }
",
        "getArea",
        &[],
    ),
    (
        "a static field: its accessor is static, and javac refuses the class",
        "=== p/T.java
package p;
public interface T { default int getArea() { return 0; } }
=== p/A.java
package p;
import lombok.*;
class A implements T { @Getter static int area; }
",
        "getArea",
        &[],
    ),
    (
        "a final field has no setter",
        "=== p/T.java
package p;
public interface T { default void setArea(int area) {} }
=== p/A.java
package p;
import lombok.*;
@Setter class A implements T { final int area = 1; }
",
        "setArea",
        &[],
    ),
    (
        "a setter of another type: an overload",
        "=== p/T.java
package p;
public interface T { default void setArea(long area) {} }
=== p/A.java
package p;
import lombok.*;
@Setter class A implements T { int area; }
",
        "setArea",
        &[],
    ),
    (
        "a setter of a primitive, where the type is the interface's own variable",
        "=== p/T.java
package p;
public interface T<I> { default void setId(I id) {} }
=== p/A.java
package p;
import lombok.*;
@Setter class A implements T<Long> { long id; }
",
        "setId",
        &[],
    ),
    (
        "a setter of a type with the same name in another package",
        "=== p/T.java
package p;
public interface T { default void setKind(Kind kind) {} }
=== p/Kind.java
package p;
public class Kind {}
=== q/Kind.java
package q;
public class Kind {}
=== q/A.java
package q;
import lombok.*;
@Setter class A implements p.T { Kind kind; }
",
        "setKind",
        &[],
    ),
    (
        "an annotation that may be the view's own, which is not worked out: Lombok takes it for its own",
        "=== p/T.java
package p;
public interface T { default int getArea() { return 0; } }
=== p/Getter.java
package p;
@interface Getter {}
=== p/A.java
package p;
import lombok.*;
@Setter class A implements T { @Getter int area; }
",
        "getArea",
        &[],
    ),
    (
        "names with a prefix, which are not worked out: javac has the accessor",
        "=== p/T.java
package p;
public interface T { int getArea(); }
=== p/A.java
package p;
import lombok.*;
import lombok.experimental.*;
@Getter @Accessors(prefix = \"m\") class A implements T { int mArea; }
",
        "getArea",
        &[],
    ),
    (
        "a configuration that names accessors, which is not worked out: javac has the accessor",
        "=== p/T.java
package p;
public interface T { int getArea(); }
=== p/A.java
package p;
import lombok.*;
@Getter class A implements T { int area; }
=== lombok.config
lombok.accessors.capitalization = beanspec
",
        "getArea",
        &[],
    ),
];

#[test]
fn should_list_the_field_when_its_accessor_takes_the_place_of_the_method() {
    let mut unlike = Vec::new();
    for (shows, files, method, fields) in LISTED.iter().chain(&LEVELS).chain(&REFUSED) {
        // given
        let mut world = view(files);
        let place = |path: &str, needle: &str| {
            let text = world.text(path);
            let before = &text[..text.find(needle).unwrap()];
            let line = before.matches('\n').count();
            let column = before.len() - before.rfind('\n').map_or(0, |end| end + 1);
            format!("{path}:{line}:{column}")
        };
        let expected: BTreeSet<String> = fields.iter().map(|(path, at)| place(path, at)).collect();
        let at = u32::try_from(world.text("p/T.java").find(method).unwrap()).unwrap();
        let whole = ["a private method", "a static method", "a final method"]
            .iter()
            .any(|kind| shows.starts_with(kind));
        // when
        let cache = QueryCache::new(jfl_composition::languages::resolvers());
        let answer = world.impls("p/T.java", at, &cache);
        // then: what may be generated is only ever possible, once, and an answer that has it, or may lack it, is not whole. Nothing can take
        // the place of a private, static or final method, so that list is
        let hits = answer.possible().iter();
        let hits = hits.filter(|hit| hit.why.reason() == Reason::GeneratedMember);
        let hits = hits.map(|hit| {
            let start = hit.location.range.start();
            let uri = hit.location.uri.to_string();
            let path = files.lines().filter_map(|line| line.strip_prefix("=== "));
            let path = path.max_by_key(|path| usize::from(uri.ends_with(path)));
            format!("{}:{}:{}", path.unwrap(), start.line(), start.column())
        });
        let hits: Vec<String> = hits.collect();
        let found: BTreeSet<String> = hits.iter().cloned().collect();
        if found != expected || found.len() != hits.len() || answer.complete() != whole {
            unlike.push(format!("{shows}: {hits:?}, not {expected:?}; {answer:?}"));
        }
    }
    assert!(unlike.is_empty(), "{}", unlike.join("\n"));
}

#[test]
fn should_say_whose_accessor_it_is_when_a_field_is_listed_as_an_implementation() {
    // given: a written implementation beside an accessor
    let mut world = view(
        "=== p/T.java
package p;
public interface T { int getArea(); }
=== p/A.java
package p;
import lombok.*;
@Getter class A implements T { int area; }
class Written implements T { public int getArea() { return 1; } }
",
    );
    let at = u32::try_from(world.text("p/T.java").find("getArea").unwrap()).unwrap();
    // when
    let cache = QueryCache::new(jfl_composition::languages::resolvers());
    let answer = world.impls("p/T.java", at, &cache);
    // then
    let words: Vec<String> = answer
        .possible()
        .iter()
        .map(|hit| hit.why.to_string())
        .collect();
    assert_eq!(answer.exact().len(), 1);
    assert_eq!(
        words,
        ["member may be generated (Lombok's getter of `area`, from `@Getter`)"]
    );
}

/// The programs of `accessors.rs`. `tests/fixtures/javac/accessor-implementations.txt` has every method that they write, each with the
/// fields whose accessors javac with Lombok 1.18.38 has for it in a class of the program, by `tools/javac-bindings/CorpusBindings.java`.
#[test]
fn should_list_no_other_field_when_a_random_program_has_rivals_of_an_accessor() {
    // given
    let programs = include_str!("../fixtures/javac/accessors.txt").split("##### ");
    let recorded = include_str!("../fixtures/javac/accessor-implementations.txt").split("##### ");
    let (mut listed, mut missed, mut wrong) = (0, 0, Vec::new());
    for (program, says) in programs.zip(recorded).skip(1) {
        let (name, rest) = program.split_once('\n').unwrap();
        let (files, _) = rest.split_once("=== javac\n").unwrap();
        let (of, says) = says.split_once('\n').unwrap();
        assert_eq!(name, of);
        let mut world = view(files);
        for line in says.lines() {
            let (method, fields) = line.split_once(' ').unwrap();
            let (path, at) = method.rsplit_once(':').unwrap();
            let fields = fields.split(' ').filter(|field| *field != "-");
            let place = |field: &str| {
                let (path, offset) = field.rsplit_once(':').unwrap();
                let before = &world.text(path)[..offset.parse().unwrap()];
                let column = before.len() - before.rfind('\n').map_or(0, |end| end + 1);
                format!("{path}:{}:{column}", before.matches('\n').count())
            };
            let expected: BTreeSet<String> = fields.map(place).collect();
            // when
            let cache = QueryCache::new(jfl_composition::languages::resolvers());
            let answer = world.impls(path, at.parse().unwrap(), &cache);
            // then
            let hits = answer.possible().iter();
            let hits = hits.filter(|hit| hit.why.reason() == Reason::GeneratedMember);
            let found: BTreeSet<String> = hits
                .map(|hit| {
                    let (uri, start) = (&hit.location.uri, hit.location.range.start());
                    let uri = uri.to_string();
                    let (_, path) = uri.split_once("/m/").unwrap();
                    format!("{path}:{}:{}", start.line(), start.column())
                })
                .collect();
            listed += found.intersection(&expected).count();
            missed += expected.difference(&found).count();
            let others = found.difference(&expected);
            wrong.extend(others.map(|field| format!("{name} {method}: {field}")));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    // Not listed: a getter of `@Value`'s, one that a class before it may have been given too, one under a configuration that is not worked
    // out, and a private one, for which javac refuses the class
    assert_eq!((listed, missed), (10, 4));
}

/// What the answer for `method` of `p/T.java` in `files` says of each field listed.
fn words(files: &str, method: &str) -> Vec<String> {
    let mut world = view(files);
    let at = u32::try_from(world.text("p/T.java").find(method).unwrap()).unwrap();
    let cache = QueryCache::new(jfl_composition::languages::resolvers());
    let answer = world.impls("p/T.java", at, &cache);
    assert!(answer.exact().is_empty() && !answer.complete());
    let hits = answer.possible().iter();
    let hits = hits.filter(|hit| hit.why.reason() == Reason::GeneratedMember);
    hits.map(|hit| hit.why.to_string()).collect()
}

/// A call of this setter leads nowhere, for the class above may have another one that the call means
/// (`accessors.rs`). Here one method is asked, and the nearest class with a method that takes its place decides. But a type that is no
/// primitive may be a nested one of the class above, and then the two are not known to be the same.
#[test]
fn should_list_a_setter_of_a_primitive_alone_when_a_class_above_is_not_in_the_view() {
    for (of, says) in [
        (
            "int",
            &[
                "member may be generated (Lombok's setter of `area`, from `@Setter`, a type above not read)",
            ][..],
        ),
        ("String", &[]),
    ] {
        // given
        let files = format!(
            "=== p/T.java
package p;
public interface T {{ void setArea({of} area); }}
=== p/A.java
package p;
import lombok.*;
class A extends java.util.ArrayList<String> implements T {{ @Setter {of} area; }}
"
        );
        // when
        let words = words(&files, "setArea");
        // then
        assert_eq!(words, says, "{of}");
    }
}

/// `Other` is below another `T`, and `setId(String)` is an overload of `T<Long>`'s: neither field implements the method. As for a written
/// method of the name, that is not told apart, and is said.
#[test]
fn should_say_that_the_override_is_not_proved_when_the_type_or_the_argument_is_not() {
    // given
    let other = "=== p/T.java
package p;
public interface T { int getArea(); }
=== q/T.java
package q;
public interface T { int getArea(); }
=== r/Other.java
package r;
import lombok.*;
import q.T;
class Other implements T { @Getter int area; }
";
    let argument = "=== p/T.java
package p;
public interface T<I> { default void setId(I id) { } }
=== p/A.java
package p;
import lombok.*;
class A implements T<Long> { @Setter String id; }
";
    for (files, method, says) in [
        (other, "getArea", "getter of `area`, from `@Getter`"),
        (argument, "setId", "setter of `id`, from `@Setter`"),
    ] {
        // when
        let words = words(files, method);
        // then
        let says = format!("member may be generated (Lombok's {says}; the override is not proved)");
        assert_eq!(words, [says]);
    }
}

#[test]
fn should_say_deadline_when_it_passes_while_the_accessors_are_looked_for() {
    // given: all in the asked file, so no file is left to read that would say it too, and the class with the accessor is the last
    let written: String = (0..40)
        .map(|n| format!("class C{n} implements T {{ public int getArea() {{ return {n}; }} }}\n"))
        .collect();
    let files = format!(
        "=== p/T.java
package p;
import lombok.*;
public interface T {{ int getArea(); }}
{written}class Z implements T {{ @Getter int area; }}
"
    );
    let mut world = view(&files);
    let at = u32::try_from(world.text("p/T.java").find("getArea").unwrap()).unwrap();
    let listed = |answer: &Envelope| {
        let hits = answer.possible().iter();
        hits.filter(|hit| hit.why.reason() == Reason::GeneratedMember)
            .count()
    };
    // when: the deadline passes at each reading in turn, until none is left
    let mut cut = 0;
    for n in 1.. {
        let cache = QueryCache::new(jfl_composition::languages::resolvers());
        let deadline = After::new(n);
        let answer = world.impls_with(
            "p/T.java",
            at,
            &QueryConfig::default(),
            &deadline,
            &cache,
            |_| {},
        );
        // then: a list without the field says that time ran out
        let late = answer
            .incomplete_because()
            .contains(&IncompleteReason::Deadline);
        if listed(&answer) == 0 {
            assert!(late, "at reading {n}");
            cut += usize::from(answer.exact().len() + answer.possible().len() == 40);
        } else if !late {
            break;
        }
    }
    // Some of these have every written method
    assert!(cut > 0);
}
