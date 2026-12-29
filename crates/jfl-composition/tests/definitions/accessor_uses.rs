//! The calls of a field's accessors among its references (PROJ-06): each that a definition leads to the field from, and no other.

use std::collections::BTreeSet;

use jfl_application::QueryCache;
use jfl_application::queries::{ListName, QueryConfig};
use jfl_domain::{AccessorUses, DeclKind, Envelope, IncompleteReason, Position, Reason};

use super::accessors::CASES;
use super::given::World;
use super::implementations::After;
use super::lent::view;
use super::lombok_builders;

fn cache() -> QueryCache {
    QueryCache::new(jfl_composition::languages::resolvers())
}

fn at(world: &World, path: &str, needle: &str) -> u32 {
    u32::try_from(world.text(path).find(needle).unwrap()).unwrap()
}

/// A place: a file's path and the byte offset there. The files here are ASCII.
type Place = (String, u32);

fn place(world: &World, uri: &str, start: Position) -> Place {
    let (path, _) = world
        .files()
        .iter()
        .find(|(path, _)| uri.ends_with(&format!("/m/{path}")))
        .unwrap();
    let lines = world.text(path).split_inclusive('\n');
    let before = lines.take(start.line() as usize).map(str::len);
    let offset: usize = before.chain([start.column() as usize]).sum();
    let offset = u32::try_from(offset).unwrap();
    (path.clone(), offset)
}

/// What `answer` says is there by generated code alone.
fn generated(world: &World, answer: &Envelope) -> BTreeSet<Place> {
    let hits = answer.possible().iter();
    hits.filter(|hit| hit.why.reason() == Reason::GeneratedMember)
        .map(|hit| {
            let location = &hit.location;
            place(world, &location.uri.to_string(), location.range.start())
        })
        .collect()
}

fn missing(answer: &Envelope) -> Vec<(Vec<String>, AccessorUses)> {
    let reasons = answer.incomplete_because().iter();
    reasons
        .filter_map(|reason| match reason {
            IncompleteReason::AccessorUses { members, missing } => {
                Some((members.clone(), *missing))
            }
            _ => None,
        })
        .collect()
}

/// The calls of `asked` that a definition leads to a field or a record's component from, each with that, and what is not alike when the references of every field
/// are asked.
fn compare(world: &mut World, asked: &[Place]) -> (usize, Vec<String>) {
    let cache = cache();
    let mut unlike = Vec::new();
    let led = |world: &mut World, call: &Place| {
        let answer = world.def(&call.0, call.1, &cache);
        generated(world, &answer).pop_first()
    };
    let mut fields = BTreeSet::new();
    let mut by_references = BTreeSet::new();
    let paths: Vec<String> = world.files().iter().map(|(path, _)| path.clone()).collect();
    for path in paths.iter().filter(|path| path.ends_with(".java")) {
        let summary = world.summary(path);
        for (_, field) in summary.declarations() {
            if !matches!(field.kind, DeclKind::Field | DeclKind::RecordComponent) {
                continue;
            }
            let field = (path.clone(), field.name_range.start().get());
            fields.insert(field.clone());
            let answer = world.refs(&field.0, field.1, &self::cache());
            let calls = generated(world, &answer);
            if !calls.is_empty() && (answer.complete() || missing(&answer).len() != 1) {
                unlike.push(format!("{field:?} does not say what it lacks"));
            }
            for call in calls {
                if led(world, &call).as_ref() != Some(&field) {
                    unlike.push(format!(
                        "{call:?} is listed at {field:?} and leads elsewhere"
                    ));
                }
                by_references.insert((field.clone(), call));
            }
        }
    }
    // A builder's calls may lead to a class or to a written method.
    let by_definition: BTreeSet<(Place, Place)> = asked
        .iter()
        .filter_map(|call| Some((led(world, call)?, call.clone())))
        .filter(|(field, _)| fields.contains(field))
        .collect();
    for (field, call) in by_definition.difference(&by_references) {
        unlike.push(format!(
            "{call:?} leads to {field:?} and is not listed there"
        ));
    }
    (by_definition.len(), unlike)
}

#[test]
fn should_list_the_calls_that_lead_to_a_field_and_no_other_when_its_references_are_asked() {
    let (mut led, mut unlike) = (0, Vec::new());
    for (shows, files, asked) in CASES {
        // given
        let mut world = view(files);
        let asked = asked
            .iter()
            .map(|(path, call, ..)| ((*path).to_owned(), at(&world, path, call)));
        let asked: Vec<Place> = asked.collect();
        // when
        let (calls, not_alike) = compare(&mut world, &asked);
        // then
        led += calls;
        unlike.extend(
            not_alike
                .into_iter()
                .map(|words| format!("{shows}: {words}")),
        );
    }
    assert!(unlike.is_empty(), "{}", unlike.join("\n"));
    assert_eq!(led, 72, "the calls that lead to a field");
}

#[test]
fn should_list_the_calls_that_set_a_field_and_no_other_when_a_builder_has_a_method_for_it() {
    let (mut led, mut unlike) = (0, Vec::new());
    for (shows, files, asked) in lombok_builders::CASES {
        // given
        let mut world = view(files);
        let asked = asked.iter().map(|&(call, _)| {
            let (path, text) = lombok_builders::place(call).unwrap();
            let at = at(&world, &path, text);
            (path, at)
        });
        let asked: Vec<Place> = asked.collect();
        // when
        let (calls, not_alike) = compare(&mut world, &asked);
        // then
        led += calls;
        unlike.extend(
            not_alike
                .into_iter()
                .map(|words| format!("{shows}: {words}")),
        );
    }
    assert!(unlike.is_empty(), "{}", unlike.join("\n"));
    assert_eq!(led, 68, "the calls that lead to a field");
}

/// How many of the calls in the programs of `recorded` lead to a field, and what is not alike.
fn compare_programs(recorded: &str) -> (usize, Vec<String>) {
    let (mut led, mut unlike) = (0_usize, Vec::new());
    for program in recorded.split("##### ").skip(1) {
        let (name, rest) = program.split_once('\n').unwrap();
        let (files, says) = rest.split_once("=== javac\n").unwrap();
        let mut world = view(files);
        let asked = says.lines().map(|line| {
            let (path, at) = line.split_once(' ').unwrap().0.rsplit_once(':').unwrap();
            (path.to_owned(), at.parse().unwrap())
        });
        let asked: Vec<Place> = asked.collect();
        let (calls, not_alike) = compare(&mut world, &asked);
        led = led.saturating_add(calls);
        unlike.extend(
            not_alike
                .into_iter()
                .map(|words| format!("{name}: {words}")),
        );
    }
    (led, unlike)
}

#[test]
fn should_list_no_other_call_when_a_random_program_has_rivals_of_an_accessor() {
    for (recorded, calls) in [
        // given: the programs of `accessors.rs` and of `lombok_builders.rs`, held against javac with Lombok there
        (include_str!("../fixtures/javac/accessors.txt"), 238),
        (include_str!("../fixtures/javac/builders.txt"), 552),
    ] {
        // when
        let (led, unlike) = compare_programs(recorded);
        // then
        assert!(unlike.is_empty(), "{}", unlike.join("\n"));
        assert_eq!(led, calls, "the calls that lead to a field");
    }
}

const ORDER: &str = "=== p/Order.java
package p;
import lombok.*;
@Getter
public class Order {
    @Setter private int total;
    int twice() { return total + this.total; }
}
";

#[test]
fn should_name_the_accessors_and_list_their_calls_when_a_field_is_asked() {
    // given: two uses of the field in its class, one on a value of no known type in a file before it, three calls that lead to the
    // field, and three that do not: of another class, on a call and a method reference
    let order = ORDER.replace("private int total", "int total");
    let mut world = view(&format!(
        "{order}=== p/Other.java
package p;
class Other {{
    int getTotal() {{ return 1; }}
}}
=== q/User.java
package q;
import java.util.function.*;
import p.Order;
class User {{
    Order held;
    int one(Order order, Object o) {{
        order.setTotal(order.getTotal());
        ToIntFunction<Order> read = Order::getTotal;
        return held.getTotal() + make().getTotal();
    }}
    Order make() {{ return held; }}
}}
=== p/Beside.java
package p;
class Beside {{
    int two() {{ return other().total; }}
    int one(Other other, Order order) {{ return other.getTotal(); }}
}}
"
    ));
    let field = at(&world, "p/Order.java", "total;");
    // when
    let answer = world.refs("p/Order.java", field, &cache());
    let hover = world.hover_config("p/Order.java", field, &QueryConfig::default());
    // then: the calls are listed beside the use that only has the name, each saying what it is of
    let user = |call: &str| ("q/User.java".to_owned(), at(&world, "q/User.java", call));
    let calls = ["setTotal(", "getTotal())", "getTotal() +"].map(user);
    assert_eq!(generated(&world, &answer), calls.into_iter().collect());
    assert_eq!(answer.exact().len(), 2);
    let words: Vec<String> = answer
        .possible()
        .iter()
        .map(|hit| hit.why.to_string())
        .collect();
    let of = |what: &str, by: &str| {
        format!("member may be generated (Lombok's {what} of `total`, from `@{by}`)")
    };
    let (getter, setter) = (of("getter", "Getter"), of("setter", "Setter"));
    let named = "receiver type unknown".to_owned();
    assert_eq!(words, [named, setter, getter.clone(), getter]);
    // and the answer names the accessors, for the calls that are not listed; hover counts none
    let names = ["getTotal", "setTotal"].map(ToOwned::to_owned).to_vec();
    let unclear = AccessorUses::Unclear { unread: 0 };
    assert_eq!(missing(&answer), [(names.clone(), unclear)]);
    let counts = hover.references.unwrap();
    assert_eq!((counts.exact, counts.possible), (2, 1));
    let reasons: Vec<_> = counts.reasons.into_iter().map(|r| r.reason).collect();
    let all = IncompleteReason::AccessorUses {
        members: names,
        missing: AccessorUses::All,
    };
    assert!(reasons.contains(&all), "{reasons:?}");
}

#[test]
fn should_miss_a_call_when_its_file_names_no_type_with_the_accessor() {
    // given: a value whose type is written in another file, and a file that names a class below the field's
    let mut world = view(&format!(
        "{ORDER}=== p/Base.java
package p;
class Base {{ Order order; }}
=== p/Below.java
package p;
class Below extends Base {{
    int one() {{ return order.getTotal(); }}
}}
=== p/Rush.java
package p;
class Rush extends Order {{ }}
=== p/User.java
package p;
class User {{
    int one(Rush rush) {{ return rush.getTotal(); }}
}}
"
    ));
    let cache = cache();
    let missed = at(&world, "p/Below.java", "getTotal");
    let field = at(&world, "p/Order.java", "total;");
    // when
    let led = world.def("p/Below.java", missed, &cache);
    let answer = world.refs("p/Order.java", field, &cache);
    // then
    let order = ("p/Order.java".to_owned(), field);
    assert_eq!(generated(&world, &led), BTreeSet::from([order]));
    let listed = (
        "p/User.java".to_owned(),
        at(&world, "p/User.java", "getTotal"),
    );
    assert_eq!(generated(&world, &answer), BTreeSet::from([listed]));
}

/// Files of `p` that each call `getTotal()` once, on an [`ORDER`].
fn users(names: impl Iterator<Item = String>) -> String {
    let user = |name: String| {
        format!(
            "=== p/{name}.java\npackage p;\nclass {name} {{\n    int one(Order order) {{ return order.getTotal(); }}\n}}\n"
        )
    };
    names.map(user).collect()
}

#[test]
fn should_list_the_calls_of_the_nearest_files_and_count_the_rest_when_the_allowance_ends() {
    // given: a call in the field's package and one in another, and the field's own uses, which are paid for first
    let near = users(["Near".to_owned()].into_iter());
    let far = "=== a/Far.java
package a;
import p.Order;
class Far {
    int one(Order order) { return order.getTotal(); }
}
";
    let mut world = view(&format!("{ORDER}{near}{far}"));
    let field = at(&world, "p/Order.java", "total;");
    let mut asked = |proofs_allowance| {
        let config = QueryConfig {
            proofs_allowance,
            ..QueryConfig::default()
        };
        let answer = world.refs_config("p/Order.java", field, &config, |_| {});
        let files = generated(&world, &answer).into_iter().map(|(path, _)| path);
        let [(_, missing)] = missing(&answer)[..] else {
            panic!("{answer:?}")
        };
        (answer.exact().len(), files.collect::<Vec<_>>(), missing)
    };
    // when: an allowance for one file, two, and all
    let answers = [1, 4_500, usize::MAX].map(&mut asked);
    // then
    let (near, far) = ("p/Near.java".to_owned(), "a/Far.java".to_owned());
    let unclear = |unread| AccessorUses::Unclear { unread };
    assert_eq!(
        answers,
        [
            (2, vec![], unclear(2)),
            (2, vec![near.clone()], unclear(1)),
            (2, vec![far, near], unclear(0)),
        ]
    );
}

#[test]
fn should_send_the_field_s_own_uses_and_say_so_when_the_deadline_ends_the_calls() {
    // given: more files with calls than are read at once
    let mut world = view(&format!(
        "{ORDER}{}",
        users((0..40).map(|n| format!("U{n}")))
    ));
    let field = at(&world, "p/Order.java", "total;");
    let (_, whole, _) = world.lists("p/Order.java", field, || After::new(usize::MAX));
    // when: the deadline passes at each reading in turn, until every call is listed
    let mut cut = 0;
    for n in 1..10_000 {
        let (_, uses, _) = world.lists("p/Order.java", field, || After::new(n));
        let answer = &uses.envelope;
        let calls = generated(&world, answer).len();
        if calls == 40 {
            assert_eq!(uses, whole, "at reading {n}");
            break;
        }
        // then: a list without some of them says how many files it did not look at, and is sent where it has the field's uses
        let late = answer
            .incomplete_because()
            .contains(&IncompleteReason::Deadline);
        assert!(late, "at reading {n}");
        let own = answer.exact().len() + answer.possible().len() - calls;
        if let [(_, AccessorUses::Unclear { unread })] = missing(answer)[..]
            && own == 2
            && unread > 0
        {
            assert_eq!(calls + unread as usize, 40, "at reading {n}");
            assert_eq!(
                uses.missed,
                jfl_application::queries::Missed::Nothing,
                "at reading {n}"
            );
            cut += 1;
        }
    }
    assert_eq!(generated(&world, &whole.envelope).len(), 40);
    assert!(cut > 0);
}

#[test]
fn should_look_for_the_accessors_that_other_files_may_call_when_a_private_field_is_asked() {
    // given: private fields whose accessors differ in who may call them
    let mut world = view(
        "=== p/A.java
package p;
import lombok.*;
class A {
    @Getter @Setter private int both;
    @Getter(AccessLevel.PRIVATE) private int hidden;
    @Getter int open;
    private int none;
    @Getter @lombok.experimental.Accessors(fluent = true) private int same;
}
@Getter
class B {
    private int all;
}
class C extends gone.Top {
    @Setter private int unsure;
}
",
    );
    // when
    let asked = [
        "both;", "hidden;", "open;", "none;", "same;", "all;", "unsure;",
    ]
    .map(|field| {
        let field = at(&world, "p/A.java", field);
        world.lists("p/A.java", field, || After::new(usize::MAX)).0
    });
    // then
    let names = |field: Option<&str>, accessors: &[&str]| ListName::Accessed {
        field: field.map(ToOwned::to_owned),
        accessors: accessors.iter().map(|n| (*n).to_owned()).collect(),
    };
    assert_eq!(
        asked,
        [
            names(None, &["getBoth", "setBoth"]),
            // looked for in no other file, but what the class inherits is written in one
            names(None, &[]),
            names(Some("open"), &["getOpen"]),
            ListName::FileOnly,
            names(None, &["same"]),
            names(None, &["getAll"]),
            // whether its class has a setter is not known, for the class above is not there: no name to look for, and no list to send early
            names(None, &[]),
        ]
    );
}

#[test]
fn should_list_the_calls_that_lead_here_when_more_than_the_limit_only_have_the_name() {
    // given: 90 calls of the name on another class, in files before, between and after two that lead here
    let rivals = |file: &str| {
        let calls = "        other.getTotal();\n".repeat(30);
        format!(
            "=== {file}\npackage a;\nimport p.*;\nclass Rival {{\n    Order order;\n    void all(Other other) {{\n{calls}    }}\n}}\n"
        )
    };
    let other = "=== p/Other.java\npackage p;\npublic class Other {\n    public int getTotal() { return 1; }\n}\n";
    let lead = |file: &str, package: &str| {
        format!(
            "=== {file}\npackage {package};\nimport p.Order;\nclass User {{\n    int one(Order order) {{ return order.getTotal(); }}\n}}\n"
        )
    };
    let (a, b, c) = (rivals("a/A.java"), rivals("c/A.java"), rivals("z/A.java"));
    let (near, far) = (lead("p/User.java", "p"), lead("b/User.java", "b"));
    let mut world = view(&format!("{ORDER}{other}{a}{far}{b}{near}{c}"));
    let field = at(&world, "p/Order.java", "total;");
    let mut asked = |references_limit| {
        let config = QueryConfig {
            references_limit,
            ..QueryConfig::default()
        };
        let answer = world.refs_config("p/Order.java", field, &config, |_| {});
        let files = generated(&world, &answer).into_iter().map(|(path, _)| path);
        let capped = IncompleteReason::ResultsCapped {
            limit: u32::try_from(references_limit).unwrap(),
        };
        let capped = answer.incomplete_because().contains(&capped);
        (answer.exact().len(), files.collect::<Vec<_>>(), capped)
    };
    // when: with room for all that is worked out, and with room for one beside the field's own two uses
    let answers = [20, 3].map(&mut asked);
    // then: only what may lead here takes room, the nearest first
    let (near, far) = ("p/User.java".to_owned(), "b/User.java".to_owned());
    assert_eq!(
        answers,
        [(2, vec![far, near.clone()], false), (2, vec![near], true)]
    );
}

#[test]
fn should_count_a_file_as_not_looked_at_when_it_gives_no_facts_of_its_calls() {
    // given: two files with two calls each that lead to the field, one of them with an escape, so that its tree says nothing
    let user = |file: &str, second: &str| {
        format!(
            "=== p/{file}.java\npackage p;\nclass {file} {{\n    int one(Order order) {{ return order.getTotal(); }}\n    \
             int two(Order order) {{ return order.{second}(); }}\n}}\n"
        )
    };
    let (plain, escaped) = (user("Plain", "getTotal"), user("Escaped", "get\\u0054otal"));
    let mut world = view(&format!("{ORDER}{plain}{escaped}"));
    let field = at(&world, "p/Order.java", "total;");
    // when
    let answer = world.refs("p/Order.java", field, &cache());
    // then: no definition leads from a call in it, so none is listed, and the file is said not to be checked
    let files = generated(&world, &answer).into_iter().map(|(path, _)| path);
    let files = files.collect::<Vec<_>>();
    let [(_, missing)] = missing(&answer)[..] else {
        panic!("{answer:?}")
    };
    assert_eq!(
        (files, missing),
        (
            ["p/Plain.java"; 2].map(ToOwned::to_owned).to_vec(),
            AccessorUses::Unclear { unread: 1 }
        )
    );
}

#[test]
fn should_count_the_files_of_other_languages_when_they_may_call_an_accessor() {
    // given: a private field that others read by its accessor, one that only its class does, and a Kotlin file that names both
    let mut world = view(
        "=== p/A.java
package p;
import lombok.*;
public class A {
    @Getter private int shown;
    @Getter(AccessLevel.PRIVATE) private int hidden;
}
=== k/Use.kt
package k
fun use(a: p.A) = a.shown + a.hidden
=== k/Not.kt
package k
fun not(a: Int) = a + 1
",
    );
    // when
    let asked = ["shown;", "hidden;"].map(|field| {
        let field = at(&world, "p/A.java", field);
        let answer = world.refs("p/A.java", field, &cache());
        let because = answer.incomplete_because().iter();
        because
            .filter_map(|reason| match reason {
                IncompleteReason::OtherLanguageSources { files } => Some(*files),
                _ => None,
            })
            .collect::<Vec<_>>()
    });
    // then
    assert_eq!(asked, [vec![1], vec![]]);
}

/// A private field's list waits for the calls in other files wherever an annotation asks for an accessor, though it is not worked out
/// which one Lombok writes.
#[test]
fn should_look_in_other_files_when_an_annotation_asks_for_accessors_that_are_not_worked_out() {
    for (on_class, on_field, looks) in [
        ("@Getter", "", true),
        ("@Value", "", true),
        ("@With", "", true),
        ("@Builder", "", true),
        ("", "@With", true),
        ("@ToString", "", false),
        ("@ToString", "@other.Value", false),
    ] {
        // given
        let mut world = view(&format!(
            "=== lombok.config
import other.config
=== p/A.java
package p;
import lombok.*;
{on_class}
class A {{
    {on_field} private int total;
}}
"
        ));
        let field = at(&world, "p/A.java", "total;");
        // when
        let (list, ..) = world.lists("p/A.java", field, || After::new(usize::MAX));
        // then
        let expected = if looks {
            ListName::Accessed {
                field: None,
                accessors: Vec::new(),
            }
        } else {
            ListName::FileOnly
        };
        assert_eq!(list, expected, "{on_class} {on_field}");
    }
}
