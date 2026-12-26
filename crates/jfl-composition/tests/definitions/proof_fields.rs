//! Random Java programs for what is proved of a member behind a field (PREC-05): a class with fields, one below it
//! in another package with fields of its own, and classes inside both, by few names. A type's name may mean another type
//! where the field is declared than where it is used, so that a type read in the wrong file or class has a wrong
//! declaration and not none. As in `proof_generator.rs`, what javac refuses is left out by its line.

use std::fmt::Write as _;

use super::generator::Rng;
use super::proof_generator::Program;
use super::proof_receivers::{member, used};

/// The names of fields, and of parameters beside them; the last is a type's too.
const VALUES: [&str; 4] = ["a", "b", "c", "A"];
const KINDS: [&str; 7] = ["A", "A", "B", "B", "C", "A.In", "G<String>"];
/// `A` and `B` are of both packages.
const TYPES: [(&str, &str); 6] = [
    ("p", "A"),
    ("q", "A"),
    ("p", "B"),
    ("q", "B"),
    ("p", "C"),
    ("p", "G"),
];

/// Type variables by the types' names, with annotations before and between them.
const ANNOTATED: &str = "<@p.N A extends p.@p.N(\"<\") C, @p.N(\">\") B extends p.C>";

/// A field on a line, some with an annotation, an array's dimensions or a second name.
fn field(rng: &mut Rng, value: &str) -> String {
    let access = rng.pick(&["public ", "public ", "protected ", "", "private "]);
    let kind = rng.pick(&KINDS);
    match rng.below(10) {
        0 => format!("{access}static {kind} {value} = null;"),
        1 => format!("{access}{kind} first{value} = null, {value} = null;"),
        2 => format!("{access}{kind} {value}[] = null;"),
        3 => format!("@SuppressWarnings(\") B {value}\") {access}transient {kind} {value} = null;"),
        _ => format!("{access}{kind} {value} = null;"),
    }
}

/// A method with a use behind a field.
fn probe(rng: &mut Rng, number: usize) -> String {
    let value = *rng.pick(&VALUES);
    let (kind, used) = (*rng.pick(&KINDS), used(rng));
    let head = format!("Object probe{number}");
    let supplier = "java.util.function.Supplier<Object>";
    match rng.below(15) {
        0..=3 => format!("{head}() {{ return {value}.{used}; }}"),
        4..=6 => format!("{head}() {{ return this.{value}.{used}; }}"),
        7 => format!("{head}({kind} {value}) {{ return this.{value}.{used}; }}"),
        8 => format!("{head}() {{ {{ {kind} {value} = null; }} return {value}.{used}; }}"),
        9 => format!("{head}() {{ {supplier} s = () -> {value}.{used}; return s; }}"),
        10 => format!(
            "{head}() {{ {supplier} s = () -> {{ return this.{value}.{used}; }}; return s; }}"
        ),
        11 => format!(
            "{head}(int n) {{ switch (n) {{ case 1: return {value}.{used}; default: {kind} {value} = null; return this.{value}.{used}; }} }}"
        ),
        12 => format!("Object probe{number} = {value}.{used};"),
        13 => format!("{{ Object o = this.{value}.{used}; }}"),
        _ => format!("<A> {head}() {{ return {value}.{used}; }}"),
    }
}

/// The fields and the probes of a class, and those of the classes inside it.
fn body(rng: &mut Rng, out: &mut String, probes: &mut usize, depth: usize) {
    let indent = "  ".repeat(depth.saturating_add(1));
    for value in VALUES {
        if rng.chance(40) {
            let _ = writeln!(out, "{indent}{}", field(rng, value));
        }
    }
    if rng.chance(25) {
        let kind = rng.pick(&["A", "B"]);
        let _ = writeln!(
            out,
            "{indent}public static class {kind} {{ public int x; public int f(int a) {{ return 3; }} }}"
        );
    }
    for _ in 0..6 {
        *probes = probes.saturating_add(1);
        let _ = writeln!(out, "{indent}{}", probe(rng, *probes));
    }
    if depth < 1 {
        let of = rng.pick(&["", "", "<A>", "<T extends B>", ANNOTATED]);
        let is_static = rng.pick(&["", "static "]);
        let extends = rng.pick(&["", "", " extends q.B", " extends java.util.Observable"]);
        let _ = writeln!(out, "{indent}{is_static}class N{depth}{of}{extends} {{");
        body(rng, out, probes, depth.saturating_add(1));
        let _ = writeln!(out, "{indent}}}");
    }
}

/// The program of `seed`.
pub(crate) fn fields(seed: u64) -> Program {
    let mut rng = Rng(seed);
    let mut out = Program::new();
    for (package, name) in TYPES {
        let interface = rng.chance(20);
        let kind = if interface { "interface" } else { "class" };
        let of = if name == "G" { "<T>" } else { "" };
        let mut text = format!("package {package};\npublic {kind} {name}{of} {{\n");
        for _ in 0..rng.below(4).saturating_add(1) {
            let _ = writeln!(text, "  {}", member(&mut rng, interface));
        }
        if rng.chance(60) {
            let member = member(&mut rng, false);
            let _ = writeln!(text, "  public static class In {{\n    {member}\n  }}");
        }
        out.push((format!("main/{package}/{name}.java"), text + "}\n"));
    }
    let targets = "{java.lang.annotation.ElementType.TYPE_PARAMETER, java.lang.annotation.ElementType.TYPE_USE}";
    out.push((
        "main/p/N.java".to_owned(),
        format!("package p;\n@java.lang.annotation.Target({targets})\npublic @interface N {{ String value() default \"\"; }}\n"),
    ));
    let mut probes = 0;
    for (package, name, above) in [
        ("p", "H", ""),
        ("q", "K", " extends p.H"),
        ("p", "L", " extends p.H"),
    ] {
        let of = rng.pick(&["", "", "", "<A>", "<T extends A>", ANNOTATED]);
        let mut text = format!("package {package};\n");
        for kind in ["A", "B", "C", "G"] {
            let of_both = matches!(kind, "A" | "B");
            let from = if of_both { *rng.pick(&["p", "q"]) } else { "p" };
            // A type of its own package may be known by the source layout alone.
            if from != package || rng.chance(40) {
                let _ = writeln!(text, "import {from}.{kind};");
            }
        }
        if name != "H" && rng.chance(30) {
            let _ = writeln!(text, "import static p.H.{};", rng.pick(&VALUES));
        }
        let above = if rng.chance(75) { above } else { "" };
        let _ = writeln!(text, "public class {name}{of}{above} {{");
        body(&mut rng, &mut text, &mut probes, 0);
        out.push((format!("main/{package}/{name}.java"), text + "}\n"));
    }
    out
}
