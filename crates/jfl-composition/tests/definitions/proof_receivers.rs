//! Random Java programs for what is proved of a member behind a value (PREC-05): a few types that share the names of
//! their methods and fields, so that a value taken for one of another type has a wrong declaration and not
//! none, and variables, parameters and fields by few names, some of them types' names, in scopes that begin after a
//! use, end before it, or lie beside it; `new`, casts and `var` too. As in `proof_generator.rs`, what javac refuses is left out by its line.

use std::fmt::Write as _;

use super::generator::Rng;
use super::proof_generator::Program;

/// The names of variables and fields; the last two are types' too.
const VALUES: [&str; 4] = ["a", "b", "A", "B"];
/// The types that a value may have.
const KINDS: [&str; 9] = ["A", "B", "C", "D", "A", "B", "A.In", "B.In", "G<String>"];
const TYPES: [(&str, &str); 5] = [("p", "A"), ("p", "B"), ("p", "C"), ("q", "D"), ("p", "G")];

/// A member of a type, on a line.
pub(crate) fn member(rng: &mut Rng, interface: bool) -> String {
    let access = if interface {
        ""
    } else {
        *rng.pick(&["public ", "public ", "public ", "", "private "])
    };
    if rng.chance(30) {
        let kind = *rng.pick(&["int", "int", "A", "B", "C"]);
        let value = if kind == "int" { "1" } else { "null" };
        return format!("{access}{kind} {} = {value};", rng.pick(&["x", "y"]));
    }
    let name = rng.pick(&["f", "g"]);
    let parameters = rng.pick(&[
        "",
        "int a",
        "int a",
        "int a",
        "String a",
        "int a, int b",
        "int... a",
        "int[] a",
    ]);
    let body = if interface { "default " } else { access };
    format!("{body}int {name}({parameters}) {{ return 1; }}")
}

/// What is used behind a value.
pub(crate) fn used(rng: &mut Rng) -> &'static str {
    rng.pick(&[
        "f(1)", "f(1)", "f(1)", "g(1)", "g()", "f(\"s\")", "f(1, 2)", "x", "x", "y",
    ])
}

/// A method with a use behind a value of a written type, or of one that is not.
fn probe(rng: &mut Rng, number: usize) -> String {
    let value = *rng.pick(&VALUES);
    let (kind, other) = (*rng.pick(&KINDS), *rng.pick(&KINDS));
    let used = format!("{value}.{}", used(rng));
    let head = format!("Object probe{number}");
    match rng.below(26) {
        0..=2 => format!("{head}({kind} {value}) {{ return {used}; }}"),
        3 | 4 => format!("{head}() {{ {kind} {value} = null; return {used}; }}"),
        5 => {
            format!(
                "{head}() {{ {other} c = null, d = c; {kind} e = null, {value} = null; return {used}; }}"
            )
        }
        6 => format!(
            "{head}() {{ {{ {other} {value} = null; }} {kind} {value} = null; return {used}; }}"
        ),
        7 => format!(
            "{head}() {{ {{ {kind} {value} = null; if (this != null) {{ return {used}; }} }} {other} {value} = null; return {used}; }}"
        ),
        8 => format!("{head}() {{ {{ {kind} {value} = null; }} return {used}; }}"),
        9 => format!("{head}() {{ Object o = {used}; {kind} {value} = null; return o; }}"),
        10 => format!(
            "{head}({kind}[] all) {{ for ({kind} {value} : all) {{ return {used}; }} return 1; }}"
        ),
        11 => format!(
            "{head}() {{ for ({kind} {value} : ({kind}[]) (Object) {used}) {{ }} return 1; }}"
        ),
        12 => format!(
            "{head}() {{ for ({kind} {value} = null; {used} != null; ) {{ return {used}; }} return 1; }}"
        ),
        13 => format!(
            "{head}() {{ do {{ {kind} {value} = null; }} while ((Object) {used} != null); return 1; }}"
        ),
        14 => format!(
            "{head}(Object o) {{ if (o instanceof {kind} {value}) {{ return {used}; }} return {used}; }}"
        ),
        15 => format!(
            "{head}(Object o) {{ if (!(o instanceof {kind} {value})) {{ return {used}; }} return {used}; }}"
        ),
        16 => format!(
            "{head}({other} c) {{ java.util.function.Function<{kind}, Object> s = {value} -> {used}; return {used}; }}"
        ),
        17 => format!("{head}({kind}[] {value}) {{ return {used}; }}"),
        18 => format!("{head}({kind} {value}[]) {{ return {used}; }}"),
        19 => format!("{head}({kind}... {value}) {{ return {used}; }}"),
        20 => format!("{head}() {{ var {value} = ({kind}) null; return {used}; }}"),
        21 => format!("<A extends {other}> {head}({kind} {value}) {{ return {used}; }}"),
        22 => format!(
            "{head}({other} c) {{ class B {{ int x; int f(int a) {{ return 2; }} }} {kind} {value} = null; return {used}; }}"
        ),
        23 => format!(
            "{head}({kind} {value}) {{ return new Object() {{ {other} {value} = null; Object in() {{ return {used}; }} }}; }}"
        ),
        24 => format!(
            "{head}({kind} {value}) {{ Object o = new Object() {{ {other} {value} = null; }}; return {used}; }}"
        ),
        // No variable: a field, or a type's name.
        _ => format!("{head}() {{ return {used}; }}"),
    }
}

/// A use behind a value in a lambda, a `switch` or an initializer (PREC-06), on a line.
fn placed(rng: &mut Rng, number: usize) -> String {
    let value = *rng.pick(&VALUES);
    let (kind, other) = (*rng.pick(&KINDS), *rng.pick(&KINDS));
    let used = format!("{value}.{}", used(rng));
    let head = format!("Object place{number}");
    let supplier = "java.util.function.Supplier<Object>";
    let function = format!("java.util.function.Function<{kind}, Object>");
    let is_static = if rng.chance(30) { "static " } else { "" };
    let local = "class B { int x; int f(int a) { return 2; } }";
    match rng.below(20) {
        0 => format!("{head}() {{ {function} s = ({kind} {value}) -> {used}; return s; }}"),
        1 => format!("{head}() {{ {function} s = {value} -> {used}; return s; }}"),
        2 => format!("{head}({kind} {value}) {{ {supplier} s = () -> {used}; return s; }}"),
        3 => format!(
            "{head}() {{ {supplier} s = () -> {{ {kind} {value} = null; return {used}; }}; return s; }}"
        ),
        4 => format!("{head}() {{ {function} s = ({kind} {value}) -> 1; return {used}; }}"),
        5 => format!(
            "{head}() {{ {function} s = ({kind} {value}) -> {{ {local} return {used}; }}; return s; }}"
        ),
        6 | 7 => format!(
            "{head}(int n) {{ switch (n) {{ case 1: {kind} {value} = null; default: {value} = null; return {used}; }} }}"
        ),
        8 => format!(
            "{head}(int n) {{ switch (n) {{ case 1: return {used}; default: {kind} {value} = null; return {used}; }} }}"
        ),
        9 => format!(
            "{head}(int n) {{ switch (n) {{ case 1: {{ {other} {value} = null; }} case 2: {kind} {value} = null; default: {value} = null; return {used}; }} }}"
        ),
        10 => format!(
            "{head}(int n) {{ return switch (n) {{ case 1 -> {{ {kind} {value} = null; yield {used}; }} case 2 -> {{ {other} {value} = null; yield {used}; }} default -> {used}; }}; }}"
        ),
        11 => format!(
            "{head}(Object n) {{ return switch (n) {{ case {kind} {value} -> {used}; default -> {used}; }}; }}"
        ),
        12 => format!(
            "{head}(int n) {{ switch (n) {{ case 1: {local} default: {kind} {value} = null; return {used}; }} }}"
        ),
        // A label read past its arrow (IDX-75).
        13 => format!(
            "{head}(int n, {other} c) {{ final int k = 1; {function} s = switch (n) {{ case 2 + k -> {value} -> {used}; case 4, 5 * (k) -> ({kind} {value}) -> {used}; default -> ({kind} {value}) -> {used}; }}; return s; }}"
        ),
        14 | 15 => format!("{is_static}{{ {kind} {value} = null; Object o = {used}; }}"),
        16 => format!("{is_static}{{ {{ {other} {value} = null; }} Object o = {used}; }}"),
        17 => format!("{is_static}{{ {local} {kind} {value} = null; Object o = {used}; }}"),
        18 => format!("{is_static}{function} place{number} = ({kind} {value}) -> {used};"),
        _ => format!(
            "{is_static}{supplier} place{number} = () -> {{ {{ {other} {value} = null; }} {kind} {value} = null; return {used}; }};"
        ),
    }
}

/// A use behind `new`, a cast or a `var`, on a line.
fn made(rng: &mut Rng, number: usize) -> String {
    let value = *rng.pick(&VALUES);
    let (kind, other) = (*rng.pick(&KINDS), *rng.pick(&KINDS));
    let used = used(rng);
    let head = format!("Object made{number}");
    let body = "{ public int x; public int f(int a) { return 2; } }";
    match rng.below(20) {
        0..=2 => format!("{head}() {{ return new {kind}().{used}; }}"),
        3 | 4 => format!("{head}(Object o) {{ return (({kind}) o).{used}; }}"),
        5..=7 => format!("{head}() {{ var {value} = new {kind}(); return {value}.{used}; }}"),
        8 => format!("{head}() {{ return new {kind}() {body}.{used}; }}"),
        9 => format!("{head}() {{ return (({kind}) new {kind}() {body}).{used}; }}"),
        10 => format!("{head}() {{ var {value} = new {kind}() {body}; return {value}.{used}; }}"),
        11 => format!("{head}(Object o) {{ return (({kind} & java.io.Serializable) o).{used}; }}"),
        12 => format!("{head}(Object o) {{ return ((java.io.Serializable & {kind}) o).{used}; }}"),
        13 => format!("<A> {head}(Object o) {{ return (({kind}) o).{used}; }}"),
        14 => format!("{head}() {{ class B {body} return new {kind}().{used}; }}"),
        15 => format!(
            "{head}() {{ class B {body} var {value} = new {kind}(); return {value}.{used}; }}"
        ),
        16 => format!(
            "{head}() {{ {{ var {value} = new {other}(); }} for (var {value} = new {kind}(); ; ) {{ return {value}.{used}; }} }}"
        ),
        17 => format!(
            "{head}() {{ for (var {value} : new {kind}[] {{ new {kind}() }}) {{ return {value}.{used}; }} return 1; }}"
        ),
        18 => format!("{head}() {{ var {value} = new {kind}().x; return {value}.{used}; }}"),
        _ => format!("Object made{number} = new {kind}().{used};"),
    }
}

/// The program of `seed`.
pub(crate) fn receivers(seed: u64) -> Program {
    let mut rng = Rng(seed);
    // Its own draws, so that what else a seed gives stays as it is.
    let mut places = Rng(seed ^ 0xc2b2_ae3d_27d4_eb4f);
    let mut values = Rng(seed ^ 0x1656_67b1_9e37_79f9);
    let mut out = Program::new();
    for (at, (package, name)) in TYPES.iter().enumerate() {
        let interface = rng.chance(20);
        let above = TYPES.get(..at).filter(|above| !above.is_empty());
        let extends = match above {
            Some(above) if !interface && rng.chance(45) => {
                let (package, name) = *rng.pick(above);
                format!(" extends {package}.{name}")
            }
            _ if !interface && rng.chance(8) => " extends java.util.Observable".to_owned(),
            _ => String::new(),
        };
        let kind = if interface { "interface" } else { "class" };
        let of = if *name == "G" { "<T>" } else { "" };
        let mut text = format!(
            "package {package};\nimport p.*;\nimport p.A;\nimport p.B;\nimport p.C;\npublic {kind} {name}{of}{extends} {{\n"
        );
        for _ in 0..rng.below(4).saturating_add(1) {
            let _ = writeln!(text, "  {}", member(&mut rng, interface));
        }
        if rng.chance(60) {
            text.push_str("  public static class In {\n");
            for _ in 0..rng.below(2).saturating_add(1) {
                let _ = writeln!(text, "    {}", member(&mut rng, false));
            }
            text.push_str("  }\n");
        }
        out.push((format!("main/{package}/{name}.java"), text + "}\n"));
    }
    for (package, name) in [("p", "U"), ("q", "V")] {
        let of = *rng.pick(&["", "", "", "<A>", "<T extends D>"]);
        let mut text = format!("package {package};\n");
        for (from, kind) in TYPES {
            // A type of its own package may be known by the source layout alone.
            if from != package || rng.chance(40) {
                let _ = writeln!(text, "import {from}.{kind};");
            }
        }
        let _ = writeln!(text, "public class {name}{of} {{");
        for value in VALUES {
            if rng.chance(50) {
                let _ = writeln!(text, "  {} {value} = null;", rng.pick(&KINDS));
            }
        }
        if rng.chance(25) {
            let _ = writeln!(
                text,
                "  static class C {{ int x; int f(int a) {{ return 3; }} }}"
            );
        }
        for number in 0..14 {
            let _ = writeln!(text, "  {}", probe(&mut rng, number));
        }
        for number in 0..14 {
            let _ = writeln!(text, "  {}", placed(&mut places, number));
        }
        for number in 0..8 {
            let _ = writeln!(text, "  {}", made(&mut values, number));
        }
        out.push((format!("main/{package}/{name}.java"), text + "}\n"));
    }
    out
}
