//! Random Java programs of a method that is written again below in other types (PREC-15): up to four types, each below
//! the one before, whose method takes a type variable of its class or of its own, a type with arguments or neither, and
//! is written again as it is seen from below or by its erasure, which overrides it too (JLS 8.4.2); some are static. Its
//! uses are behind values of each type, with every sort of type arguments, behind a type variable or a type's name, and
//! in a class below. As in
//! `proof_generator.rs`, what javac refuses is left out by its line.

use std::fmt::Write as _;

use super::generator::Rng;
use super::proof_generator::Program;

const VARIABLES: [&str; 3] = ["T", "V", "X"];
/// The same in a form ([`replaced`]).
const PLACES: [&str; 3] = ["#0", "#1", "#2"];
const ARGUMENTS: [&str; 8] = [
    "1",
    "(Integer) null",
    "null",
    "\"s\"",
    "(java.util.List<String>) null",
    "(java.util.List) null",
    "new Integer[0]",
    "(Runnable) null",
];

/// A parameter's type: as written, `#0` for the first type variable around it, and its erasure.
type Parameter = (String, String);

/// A type of the program.
struct Level {
    name: &'static str,
    interface: bool,
    variables: usize,
    /// The method's parameters as this type has them, by its own variables.
    parameters: Vec<Parameter>,
    /// The method's own type parameter `Y`, the same way.
    own: String,
}

/// `form` with `with` for the variables.
fn replaced(form: &str, with: &[String]) -> String {
    let each = with.iter().zip(0_usize..);
    each.fold(form.to_owned(), |text, (by, n)| {
        text.replace(&format!("#{n}"), by)
    })
}

/// What a parameter of the first type's method may be, with `variables` in scope.
fn parameter(rng: &mut Rng, variables: usize, bound: &str, own: &str) -> Parameter {
    if rng.chance(30) {
        return ("Y".to_owned(), own.to_owned());
    }
    if variables > 0 && rng.chance(65) {
        let of = *rng.pick(PLACES.get(..variables).unwrap_or_default());
        return match rng.below(6) {
            0..=3 => (of.to_owned(), bound.to_owned()),
            4 => (format!("{of}[]"), format!("{bound}[]")),
            _ => (format!("java.util.List<{of}>"), "java.util.List".to_owned()),
        };
    }
    let (written, erased) = *rng.pick(&[
        ("java.util.List<String>", "java.util.List"),
        ("java.util.List<?>", "java.util.List"),
        ("Object", "Object"),
        ("int", "int"),
    ]);
    (written.to_owned(), erased.to_owned())
}

/// The arguments that a supertype clause or a value's type gives to `count` variables, some of them of `own`.
fn arguments(rng: &mut Rng, count: usize, own: usize, bound: &str) -> Vec<String> {
    let given: &[&str] = if bound == "Number" {
        &["Number", "Integer", "Integer"]
    } else {
        &["Object", "String", "Integer", "java.util.List<String>"]
    };
    let mut out = Vec::new();
    for _ in 0..count {
        out.push(if own > 0 && rng.chance(65) {
            (*rng.pick(PLACES.get(..own).unwrap_or_default())).to_owned()
        } else {
            (*rng.pick(given)).to_owned()
        });
    }
    out
}

fn clause(arguments: &[String]) -> String {
    match arguments {
        [] => String::new(),
        some => format!("<{}>", some.join(", ")),
    }
}

/// The method on a line.
fn method(
    rng: &mut Rng,
    interface: bool,
    is_static: bool,
    own: &str,
    parameters: &[String],
) -> String {
    let each = parameters.iter().zip(0_usize..);
    let list: Vec<String> = each.map(|(of, n)| format!("{of} a{n}")).collect();
    let list = list.join(", ");
    let own = if parameters.iter().any(|of| of == "Y") {
        format!("<{own}> ")
    } else {
        String::new()
    };
    if is_static {
        return format!("public static {own}int f({list}) {{ return 1; }}");
    }
    match (interface, rng.chance(if interface { 70 } else { 30 })) {
        (true, true) => format!("{own}int f({list});"),
        (true, false) => format!("default {own}int f({list}) {{ return 1; }}"),
        (false, true) => format!("public abstract {own}int f({list});"),
        (false, false) => format!("public {own}int f({list}) {{ return 1; }}"),
    }
}

/// The program of `seed`.
pub(crate) fn erased(seed: u64) -> Program {
    let mut rng = Rng(seed);
    let bound = if rng.chance(25) { "Number" } else { "Object" };
    let extends = if bound == "Number" {
        " extends Number"
    } else {
        ""
    };
    let own = |count: usize| -> Vec<String> {
        let names = VARIABLES.iter().take(count);
        names.map(|name| (*name).to_owned()).collect()
    };
    let mut out = Program::new();
    let mut levels: Vec<Level> = Vec::new();
    let only_classes = rng.chance(35);
    // The upper two without type parameters, below which a type may be raw all the same.
    let bare = rng.chance(30);
    let mut is_static = false;
    let count = *rng.pick(&[2, 3, 4]);
    for name in ["A", "B", "C", "D"].into_iter().take(count) {
        let variables = match name {
            "A" | "B" if bare => 0,
            _ => *rng.pick(&[0, 1, 1, 1, 2]),
        };
        let above = levels.last();
        let interface =
            !only_classes && rng.chance(50) && above.is_none_or(|above| above.interface);
        let (up, seen) = match above {
            None => (String::new(), None),
            Some(above) => {
                let word = if above.interface == interface {
                    "extends"
                } else {
                    "implements"
                };
                let raw = rng.chance(20);
                let given = arguments(&mut rng, above.variables, variables, bound);
                let forms = given.clone();
                let seen = above.parameters.iter().map(|(written, erased)| {
                    let written = if raw {
                        erased.clone()
                    } else {
                        replaced(written, &given)
                    };
                    (written, erased.clone())
                });
                let given = if raw { String::new() } else { clause(&given) };
                let given = replaced(&given, &own(variables));
                (
                    format!(" {word} {}{given}", above.name),
                    Some((seen.collect(), replaced(&above.own, &forms))),
                )
            }
        };
        let first = seen.is_none();
        let (mut parameters, own_variable): (Vec<Parameter>, String) = seen.unwrap_or_else(|| {
            let (own, erased) = *rng.pick(&[
                ("Y", "Object"),
                ("Y extends Number", "Number"),
                ("Y extends Comparable<Y>", "Comparable"),
                ("Y extends Number & Comparable<Y>", "Number"),
                ("Y extends java.util.List<String>", "java.util.List"),
                ("Y extends Object & Runnable", "Object"),
                ("Y extends #0", bound),
            ]);
            let (own, erased) = match variables {
                0 if own.contains('#') => ("Y", "Object"),
                _ => (own, erased),
            };
            let count = rng.below(2).saturating_add(1);
            let parameters: Vec<Parameter> = (0..count)
                .map(|_| parameter(&mut rng, variables, bound, erased))
                .collect();
            let open = |(written, _): &Parameter| written.contains('#');
            is_static = only_classes && !own.contains('#') && !parameters.iter().any(open);
            (parameters, own.to_owned())
        });
        let kind = if interface {
            "interface"
        } else {
            "abstract class"
        };
        let declared: Vec<String> = own(variables)
            .iter()
            .map(|name| format!("{name}{extends}"))
            .collect();
        let mut text = format!(
            "package p;\npublic {kind} {name}{}{up} {{\n",
            clause(&declared)
        );
        if first || rng.chance(75) {
            if !first && rng.chance(65) {
                for (written, erased) in &mut parameters {
                    written.clone_from(erased);
                }
            }
            let written: Vec<String> = parameters
                .iter()
                .map(|(written, _)| replaced(written, &own(variables)))
                .collect();
            let _ = writeln!(
                text,
                "  {}",
                method(
                    &mut rng,
                    interface,
                    is_static,
                    &replaced(&own_variable, &own(variables)),
                    &written
                )
            );
        }
        out.push((format!("main/p/{name}.java"), text + "}\n"));
        levels.push(Level {
            name,
            interface,
            variables,
            parameters,
            own: own_variable,
        });
    }
    let mut text = "package p;\npublic class U {\n".to_owned();
    let mut number = 0_usize;
    for level in &levels {
        for _ in 0..6 {
            number = number.saturating_add(1);
            let raw = rng.chance(25);
            let given = arguments(&mut rng, if raw { 0 } else { level.variables }, 0, bound);
            let of = format!("{}{}", level.name, clause(&given));
            let passed: Vec<&str> = level
                .parameters
                .iter()
                .map(|_| *rng.pick(&ARGUMENTS))
                .collect();
            let used = format!("f({})", passed.join(", "));
            let word = if level.interface {
                "implements"
            } else {
                "extends"
            };
            let _ = match rng.below(6) {
                1 if is_static => writeln!(
                    text,
                    "  int use{number}() {{ return {}.{used}; }}",
                    level.name
                ),
                0..=2 => writeln!(text, "  int use{number}({of} a) {{ return a.{used}; }}"),
                3 => writeln!(
                    text,
                    "  <Z extends {of}> int use{number}(Z a) {{ return a.{used}; }}"
                ),
                4 => writeln!(
                    text,
                    "  abstract static class W{number} {word} {of} {{ int use() {{ return {used}; }} }}"
                ),
                _ => writeln!(
                    text,
                    "  abstract static class W{number} {word} {of} {{ int use() {{ return this.{used}; }} }}"
                ),
            };
        }
    }
    out.push(("main/p/U.java".to_owned(), text + "}\n"));
    out
}
