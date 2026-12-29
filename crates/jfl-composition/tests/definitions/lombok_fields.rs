//! The fields whose access Lombok changes (PROJ-10): `@Value` and `@FieldDefaults` make a field that is written with none `private`,
//! `protected` or `public`. Whether a type below has it is then not known by the text, and its name may bind to a field further out.
//!
//! Each program was compiled with Lombok 1.18.38 and without it. Where the two bind a use apart, it is proved in neither, and beside each is
//! what stays proved.

use jfl_application::QueryCache;
use jfl_domain::Location;

use super::lent::view;
use super::lombok_config::{Use, on_line};
use super::lombok_members::{Case, wrong_in};

/// `Sub` is below `P`, and inside `O`, which has fields of the same names.
macro_rules! below {
    ($on:literal) => {
        concat!(
            "=== p/P.java
package p;
import lombok.*;
import lombok.experimental.*;
",
            $on,
            "
class P {
    int x;
    static int s;
    protected int q;
    P() { x = 1; q = 1; }
    int own() { return x; }
    static class In { int z; }
}
=== p/O.java
package p;
class O {
    int x = 2;
    static int s = 2;
    int q = 2;
    int z = 2;
    class Sub extends P {
        int f() { return x; }
        int g() { return s; }
        int h() { return q; }
    }
    class Far extends Sub {
        int f() { return x ; }
    }
    class Of extends P.In {
        int j() { return z; }
    }
}
"
        )
    };
}

/// The same with `P` in another package, where the text gives `x` to `O`.
macro_rules! apart {
    ($on:literal) => {
        concat!(
            "=== q/P.java
package q;
import lombok.*;
import lombok.experimental.*;
",
            $on,
            "
public class P {
    int x;
    protected int q;
    public P() { x = 1; q = 1; }
}
=== p/O.java
package p;
import q.P;
class O {
    int x = 2;
    int q = 2;
    class Sub extends P {
        int f() { return x; }
        int h() { return q; }
    }
    int own() { return x ; }
}
"
        )
    };
}

/// What is asked of [`below`]: the field with no access written, in `Sub` and further down, and what no feature changes.
macro_rules! asked {
    ($proves:literal) => {
        &[
            ("p/O.java", "f() { return x; }", "x", $proves),
            ("p/O.java", "f() { return x ; }", "x", $proves),
            ("p/O.java", "return s; }", "s", true),
            ("p/O.java", "return q; }", "q", true),
            ("p/O.java", "return z; }", "z", true),
            ("p/P.java", "return x; }", "x", true),
        ]
    };
}

macro_rules! asked_apart {
    ($proves:literal) => {
        &[
            ("p/O.java", "f() { return x; }", "x", $proves),
            ("p/O.java", "return q; }", "q", true),
            ("p/O.java", "return x ; }", "x", true),
        ]
    };
}

#[test]
fn should_neither_prove_nor_pass_over_an_inherited_field_when_its_access_may_change() {
    // given
    let cases: [Case; 13] = [
        ("nothing on it", below!(""), asked!(true)),
        (
            "`@Value`: private",
            below!("@Value @NonFinal"),
            asked!(false),
        ),
        (
            "a level: private",
            below!("@FieldDefaults(level = AccessLevel.PRIVATE)"),
            asked!(false),
        ),
        (
            "no level, which is not read",
            below!("@FieldDefaults(makeFinal = true)"),
            asked!(false),
        ),
        (
            "what changes no field",
            below!("@Getter @Setter @ToString"),
            asked!(true),
        ),
        (
            "nor does `@With`",
            below!("@With @AllArgsConstructor"),
            asked!(true),
        ),
        (
            "in another package: nothing on it",
            apart!(""),
            asked_apart!(true),
        ),
        (
            "in another package: public",
            apart!("@FieldDefaults(level = AccessLevel.PUBLIC)"),
            asked_apart!(false),
        ),
        (
            "in another package: protected",
            apart!("@FieldDefaults(level = AccessLevel.PROTECTED)"),
            asked_apart!(false),
        ),
        (
            "in another package: `@Value` with a level",
            apart!("@Value @NonFinal @FieldDefaults(level = AccessLevel.PROTECTED)"),
            asked_apart!(false),
        ),
        (
            "in another package: what changes no field",
            apart!("@Getter"),
            asked_apart!(true),
        ),
        // what is not known, or not worked out, refuses by itself: javac has no `Fresh`
        (
            "in another package: a feature that no version here has",
            apart!("@lombok.experimental.Fresh"),
            &[
                ("p/O.java", "f() { return x; }", "x", false),
                ("p/O.java", "return x ; }", "x", true),
            ],
        ),
        (
            "in another package: one that is not worked out",
            apart!("@Builder @AllArgsConstructor"),
            &[
                ("p/O.java", "f() { return x; }", "x", false),
                ("p/O.java", "return x ; }", "x", true),
            ],
        ),
    ];
    // when
    let wrong = wrong_in(&cases);
    // then
    assert_eq!(wrong, Vec::<String>::new());
}

/// Written without an access, a field is looked for in its own package alone. Made `public`, it is used in others.
#[test]
fn should_list_a_use_in_another_package_when_the_field_s_access_may_be_wider() {
    // given: what is on the class and on the field, a statement before it, and another file. What is not worked out, not known, or may be
    // another's under a package of the name counts as wider too
    let public = "@FieldDefaults(level = AccessLevel.PUBLIC)";
    let own = "=== lombok/Own.java\npackage lombok;\npublic @interface Own {}\n";
    let unplaced = "void f() { @lombok.experimental.Fresh int x = 1; }";
    for (on, on_field, member, other, listed) in [
        ("", "", "", "", false),
        (public, "", "", "", true),
        (public, "@Getter", "", "", true),
        ("@Getter", "", "", "", false),
        ("@Builder", "", "", "", true),
        ("@lombok.experimental.Fresh", "", "", "", true),
        ("", "", unplaced, "", true),
        ("@Getter", "", "", own, true),
    ] {
        let field = format!(
            "package q;\nimport lombok.*;\nimport lombok.experimental.*;\n{on}\npublic class P {{\n    {member}\n    {on_field} int plate;\n}}\n"
        );
        let user = "package p;\nclass U {\n    int u(q.P of) { return of.plate; }\n}\n";
        let mut world = view(&format!("=== q/P.java\n{field}=== p/U.java\n{user}{other}"));
        let at = u32::try_from(world.text("q/P.java").find("plate").unwrap()).unwrap();
        // when
        let cache = QueryCache::new(jfl_composition::languages::resolvers());
        let answer = world.refs("q/P.java", at, &cache);
        // then
        assert_eq!(
            on_line(&answer, "p/U.java", 2) != Use::Missing,
            listed,
            "{on} {on_field} {member} {other}"
        );
    }
}

/// What stands on the field that a use is bound to, or on its class, and whether it is used from another package.
const FEATURES: [&str; 10] = [
    "nothing",
    "@Value",
    "PRIVATE",
    "PROTECTED",
    "PUBLIC",
    "PACKAGE",
    "makeFinal",
    "@NonFinal",
    "@PackagePrivate",
    "another package",
];

/// Which of [`FEATURES`] the field at `at` of `text` has. In the recording each annotation of a class is on the line before it, and
/// those of a field are on its own.
fn features_of(text: &str, at: usize, apart: bool) -> [bool; 10] {
    let before = &text[..at];
    let field = before.rsplit('\n').next().unwrap();
    let mut lines = before.lines().rev();
    lines.find(|line| line.contains("class ")).unwrap();
    let class = lines.next().unwrap();
    let mut has = FEATURES.map(|feature| match feature {
        "nothing" => false,
        "another package" => apart,
        "@NonFinal" | "@PackagePrivate" => field.contains(feature),
        _ => class.contains(feature),
    });
    has[0] = !class.trim().starts_with('@') && !has[7] && !has[8];
    has
}

/// Random programs whose inherited fields have rivals further out: `@Value`, `@FieldDefaults` at each level, `@NonFinal` and
/// `@PackagePrivate`, over up to four classes in two packages. `tests/fixtures/javac/lombok-fields.txt` holds them with the fields that
/// javac binds each use to, with Lombok 1.18.38 and without it (`tools/javac-bindings/CorpusBindings.java`). A use that it cannot bind
/// with Lombok is left out. What is proved has to be both.
#[test]
fn should_prove_the_field_that_javac_binds_with_lombok_and_without_when_a_program_is_random() {
    // given
    let recorded = include_str!("../fixtures/javac/lombok-fields.txt");
    let (mut judged, mut proved) = ([0; 10], [0; 10]);
    let mut wrong = Vec::new();
    for program in recorded.split("##### ").skip(1) {
        let (name, rest) = program.split_once('\n').unwrap();
        let (files, says) = rest.split_once("=== javac\n").unwrap();
        let mut world = view(files);
        let cache = QueryCache::new(jfl_composition::languages::resolvers());
        for line in says.lines() {
            let mut of_line = line.split(' ');
            let [site, with, without] = [(); 3].map(|()| of_line.next().unwrap());
            let (path, at) = site.rsplit_once(':').unwrap();
            let (target, offset) = with.rsplit_once(':').unwrap();
            let offset = offset.parse().unwrap();
            // when
            let answer = world.def(path, at.parse().unwrap(), &cache);
            // then
            let text = world.text(target);
            let before = &text[..offset];
            let row = before.matches('\n').count();
            let column = before.len() - before.rfind('\n').map_or(0, |end| end + 1);
            let is_it = |found: &Location| {
                let start = found.range.start();
                found.uri.path().ends_with(target)
                    && (start.line() as usize, start.column() as usize) == (row, column)
            };
            let exact = answer.exact();
            let known =
                exact.iter().any(is_it) || answer.possible().iter().any(|hit| is_it(&hit.location));
            if (!exact.is_empty() && (with != without || !exact.iter().all(is_it)))
                || (answer.complete() && !known)
            {
                wrong.push(format!("{name} {line}: {answer:?}"));
            }
            let apart = path.split('/').next() != target.split('/').next();
            for (i, has) in features_of(text, offset, apart).into_iter().enumerate() {
                judged[i] += usize::from(has);
                proved[i] += usize::from(has && !exact.is_empty());
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    let table: Vec<_> = (0..10)
        .map(|i| (FEATURES[i], judged[i], proved[i]))
        .collect();
    let expected = [
        ("nothing", 350, 238),
        ("@Value", 203, 118),
        ("PRIVATE", 62, 54),
        ("PROTECTED", 259, 135),
        ("PUBLIC", 126, 75),
        ("PACKAGE", 82, 61),
        ("makeFinal", 239, 159),
        ("@NonFinal", 116, 72),
        ("@PackagePrivate", 101, 73),
        ("another package", 144, 47),
    ];
    assert_eq!(
        table, expected,
        "each feature, the uses judged and those proved"
    );
}
