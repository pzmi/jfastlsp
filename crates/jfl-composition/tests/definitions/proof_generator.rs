//! Random Java programs for what is proved of a name (PREC-03, PREC-04): few names, each at once a type's, a
//! member type's, a field's and a variable's, in two packages and a library's, below one another and imported
//! each way Java has, with the uses that the proofs are of. The library has a type of one of the packages too, and a
//! file may declare a second type of its package. A use, an import and a member each have a line,
//! so what javac refuses is left out by its line (`tools/javac-bindings/ProofSites.java`) and nothing here has to
//! know what compiles.

use std::fmt::Write as _;

use super::erased_generator::erased;
use super::generator::Rng;
use super::proof_fields::fields;
use super::proof_receivers::receivers;

/// Files by path: under `main/` the view's, under `lib/` a library's, which the view does not have.
pub(crate) type Program = Vec<(String, String)>;

/// The names that types, fields and variables share.
const NAMES: [&str; 4] = ["A", "B", "C", "D"];
/// Each type by its file's root, its package and its name.
const TYPES: [(&str, &str, &str); 9] = [
    ("main", "p", "A"),
    ("main", "p", "B"),
    ("main", "p", "C"),
    ("main", "q", "A"),
    ("main", "q", "D"),
    ("main", "q", "E"),
    ("lib", "p", "D"),
    ("lib", "l", "C"),
    ("lib", "l", "L"),
];
const METHODS: [&str; 3] = ["f", "g", "h"];
const ACCESS: [&str; 6] = [
    "public ",
    "public ",
    "public ",
    "protected ",
    "",
    "private ",
];
const ARGUMENTS: [&str; 4] = ["1", "\"s\"", "null", "'c'"];
const PARAMETERS: [&str; 4] = ["int", "String", "Object", "long"];

/// The seeds the gate asks: programs that share names, of which javac takes 171, lattices of interfaces, members behind
/// values and behind fields, methods written again by their erasure, and programs of variables with the fields' names.
#[cfg(feature = "long-fuzz")]
pub(crate) fn gate() -> Vec<u64> {
    (1..=1000)
        .chain(LATTICES + 1..=LATTICES + 150)
        .chain(RECEIVERS + 1..=RECEIVERS + 150)
        .chain(FIELDS + 1..=FIELDS + 150)
        .chain(ERASED + 1..=ERASED + 300)
        .chain(LOCALS + 1..=LOCALS + 12)
        .collect()
}

/// From this seed on a program is a lattice of interfaces ([`lattice`]).
pub(crate) const LATTICES: u64 = 1_000_000;
/// And from this one on it is of members behind values ([`receivers`]).
pub(crate) const RECEIVERS: u64 = 2_000_000;
/// And from this one on it is of members behind fields ([`fields`]).
pub(crate) const FIELDS: u64 = 2_500_000;
/// And from this one on it is of a method written again below, by its erasure or as it is seen there ([`erased`]).
pub(crate) const ERASED: u64 = 2_750_000;

/// From this seed on a program is of variables with the fields' names (`local_generator.rs`).
pub(crate) const LOCALS: u64 = 3_000_000;

/// A member of an interface of [`lattice`], or of a class.
fn shared(rng: &mut Rng, interface: bool) -> String {
    if rng.chance(30) {
        let name = rng.pick(&["x", "y", "z"]);
        return if interface {
            format!("int {name} = 1;")
        } else {
            format!("static int {name} = 1;")
        };
    }
    let name = rng.pick(&METHODS);
    let parameters = rng.pick(&[
        "",
        "int a",
        "int a",
        "String a",
        "int a, int b",
        "int... a",
        "int[] a",
    ]);
    match (interface, rng.below(10)) {
        (true, 0..=4) => format!("int {name}({parameters});"),
        (true, 5..=7) => format!("default int {name}({parameters}) {{ return 1; }}"),
        (true, _) => format!("static int {name}({parameters}) {{ return 1; }}"),
        (false, _) => format!("public int {name}({parameters}) {{ return 1; }}"),
    }
}

/// Up to three of `above`, in any order.
fn some_of(rng: &mut Rng, above: &[String]) -> Vec<String> {
    let mut left = above.to_vec();
    let mut out = Vec::new();
    for _ in 0..rng.below(4) {
        if !left.is_empty() {
            let taken = rng.pick(&left).clone();
            left.retain(|name| *name != taken);
            out.push(taken);
        }
    }
    out
}

/// The program of a seed from [`LATTICES`] on: interfaces, each below some of those before it, and two classes below
/// some of them, with uses of what they inherit. More than one path leads to most interfaces (PREC-11).
fn lattice(seed: u64) -> Program {
    let mut rng = Rng(seed);
    let mut out = Program::new();
    let mut interfaces: Vec<String> = Vec::new();
    let file = |name: &str, text: String| (format!("main/p/{name}.java"), text);
    // In some, `J` overrides an `int...` of `I` with an `int[]`, or the other way round.
    let pair = match rng.below(5) {
        0 => ["int... a", "int[] a"],
        1 => ["int[] a", "int... a"],
        _ => ["", ""],
    };
    for (at, name) in ["I", "J", "K", "M"].into_iter().enumerate() {
        let mut above = some_of(&mut rng, &interfaces);
        let paired = pair.get(at).filter(|parameters| !parameters.is_empty());
        if paired.is_some() && at == 1 {
            above = interfaces.clone();
        }
        let extends = match above.is_empty() {
            true => String::new(),
            false => format!(" extends {}", above.join(", ")),
        };
        let mut text = format!("package p;\npublic interface {name}{extends} {{\n");
        for _ in 0..rng.below(3) {
            let _ = writeln!(text, "  {}", shared(&mut rng, true));
        }
        if let Some(parameters) = paired {
            let _ = writeln!(text, "  int h({parameters});");
        }
        out.push(file(name, text + "}\n"));
        interfaces.push(name.to_owned());
    }
    for name in ["V", "W"] {
        let above = some_of(&mut rng, &interfaces);
        let extends = if name == "W" && rng.chance(40) {
            " extends V"
        } else {
            ""
        };
        let implements = match above.is_empty() {
            true => String::new(),
            false => format!(" implements {}", above.join(", ")),
        };
        let mut text =
            format!("package p;\npublic abstract class {name}{extends}{implements} {{\n");
        for _ in 0..rng.below(3) {
            let _ = writeln!(text, "  {}", shared(&mut rng, false));
        }
        for number in 0..8 {
            let behind = *rng.pick(&["", "", "", "this.", "this.", "K.", "M.", "V."]);
            let used = if rng.chance(35) {
                format!("{behind}{}", rng.pick(&["x", "y", "z"]))
            } else {
                let given = rng.pick(&["", "1", "1", "\"s\"", "1, 2", "new int[0]"]);
                format!("{behind}{}({given})", rng.pick(&METHODS))
            };
            let _ = writeln!(text, "  Object probe{number}() {{ return {used}; }}");
        }
        out.push(file(name, text + "}\n"));
    }
    out
}

fn arguments(rng: &mut Rng) -> String {
    let count = rng.below(3);
    let given: Vec<&str> = (0..count).map(|_| *rng.pick(&ARGUMENTS)).collect();
    given.join(", ")
}

/// A type of [`TYPES`] by its simple or its qualified name.
fn supertype(rng: &mut Rng) -> String {
    let (_, package, name) = *rng.pick(&TYPES);
    if rng.chance(50) {
        name.to_owned()
    } else {
        format!("{package}.{name}")
    }
}

/// A field, a method or a member type without a member, on a line.
fn member(rng: &mut Rng, interface: bool) -> String {
    let access = if interface { "" } else { *rng.pick(&ACCESS) };
    let is_static = if !interface && rng.chance(75) {
        "static "
    } else {
        ""
    };
    match rng.below(10) {
        0..=3 => {
            let name = if rng.chance(60) {
                *rng.pick(&NAMES)
            } else {
                *rng.pick(&["x", "y"])
            };
            let kind = if NAMES.contains(&name) == rng.chance(20) {
                "int"
            } else {
                *rng.pick(&NAMES)
            };
            let value = if kind == "int" { "1" } else { "null" };
            format!("{access}{is_static}{kind} {name} = {value};")
        }
        4..=8 => {
            let name = *rng.pick(&METHODS);
            let count = rng.below(3);
            let mut parameters: Vec<String> = (0..count)
                .map(|n| format!("{} a{n}", rng.pick(&PARAMETERS)))
                .collect();
            if rng.chance(8) {
                parameters.push("Object... more".to_owned());
            }
            let is_static = if interface { "static " } else { is_static };
            let parameters = parameters.join(", ");
            format!("{access}{is_static}int {name}({parameters}) {{ return 1; }}")
        }
        _ => {
            let extends = if rng.chance(40) {
                format!(" extends {}", supertype(rng))
            } else {
                String::new()
            };
            let name = *rng.pick(&NAMES);
            let field = if rng.chance(60) { "x" } else { "y" };
            let body = format!(
                "public static int {field} = 2; public static int f(int a) {{ return 1; }}"
            );
            format!("{access}{is_static}class {name}{extends} {{ {body} }}")
        }
    }
}

/// What a use is of: a member behind a type's name, or one by its own.
fn used(rng: &mut Rng) -> String {
    if rng.chance(10) {
        return format!("new {}()", rng.pick(&["A", "B", "C", "D", "E"]));
    }
    if rng.chance(15) {
        return if rng.chance(40) {
            format!("this.{}({})", rng.pick(&METHODS), arguments(rng))
        } else {
            format!("this.{}", rng.pick(&["A", "B", "x", "y", "x", "y"]))
        };
    }
    let behind = if rng.chance(60) {
        format!("{}.", rng.pick(&["A", "B", "C", "D", "E", "L"]))
    } else {
        String::new()
    };
    if rng.chance(50) {
        format!("{behind}{}({})", rng.pick(&METHODS), arguments(rng))
    } else if behind.is_empty() || rng.chance(25) {
        format!("{behind}{}", rng.pick(&NAMES))
    } else {
        format!("{behind}{}", rng.pick(&["x", "y"]))
    }
}

/// A method that has a use, and it may be a variable of a type's name around, before or after it.
fn probe(rng: &mut Rng, number: usize) -> String {
    let used = used(rng);
    let is_static = if rng.chance(40) { "static " } else { "" };
    // Mostly the name that the use is behind.
    let name = match used.split_once('.') {
        Some(("this", member)) if rng.chance(75) => member.split('(').next().unwrap_or(member),
        Some((behind, _)) if behind != "this" && rng.chance(75) => behind,
        _ => *rng.pick(&NAMES),
    };
    let kind = *rng.pick(&["A", "B", "int", "C", "D"]);
    let head = format!("{is_static}Object probe{number}");
    match rng.below(23) {
        0 => format!("{head}({kind} {name}) {{ return {used}; }}"),
        1 => format!("{head}() {{ {kind} {name}; {name} = null; return {used}; }}"),
        2 => format!("{head}() {{ {{ {kind} {name}; }} return {used}; }}"),
        3 => format!(
            "{head}(Object o) {{ if (o instanceof {kind} {name}) {{ return {used}; }} return 1; }}"
        ),
        4 => format!(
            "{head}(Object o) {{ if (!(o instanceof {kind} {name})) {{ return 1; }} return {used}; }}"
        ),
        5 => format!(
            "{head}() {{ java.util.function.Supplier<Object> s = () -> {used}; return s; }}"
        ),
        6 => format!(
            "{head}() {{ return new Object() {{ int {name} = 3; Object in() {{ return {used}; }} }}; }}"
        ),
        7 => format!("{head}() {{ class {name} {{ static int x = 4; }} return {used}; }}"),
        8 => format!("{is_static}<{name}> Object probe{number}() {{ return {used}; }}"),
        9 => format!(
            "{head}({kind}[] all) {{ for ({kind} {name} : all) {{ return {used}; }} return 1; }}"
        ),
        10 => format!("{head}({kind}[] all) {{ for ({kind} {name} : all) {{ }} return {used}; }}"),
        11 => format!("{head}() {{ for (int {name} = 0; ; ) {{ return {used}; }} }}"),
        12 => format!(
            "{head}() {{ java.util.function.Function<{kind}, Object> s = {name} -> 1; return {used}; }}"
        ),
        13 => format!(
            "{head}() {{ try {{ return {used}; }} catch (RuntimeException {name}) {{ return 1; }} }}"
        ),
        14 => format!(
            "{head}(java.io.StringReader in) throws Exception {{ try (var {name} = in) {{ }} return {used}; }}"
        ),
        15 => format!("{head}() {{ Object o = {used}; {kind} {name}; return o; }}"),
        _ => format!("{head}() {{ return {used}; }}"),
    }
}

/// A use in a lambda, a `switch` or an initializer, on a line, with a variable of a name that it may be of in the
/// places where one hides it and where it does not (PREC-06).
fn placed(rng: &mut Rng, number: usize, interface: bool) -> String {
    let used = used(rng);
    let own = used.trim_start_matches("this.");
    let first = own.split(['.', '(']).next().unwrap_or(own);
    let name = if rng.chance(65) && !first.starts_with("new ") {
        first
    } else {
        *rng.pick(&NAMES)
    };
    let kind = *rng.pick(&["A", "B", "int", "C", "D"]);
    let supplier = "java.util.function.Supplier<Object>";
    let function = format!("java.util.function.Function<{kind}, Object>");
    let is_static = if rng.chance(40) { "static " } else { "" };
    if interface || rng.chance(45) {
        let field = format!(
            "{}Object place{number}",
            if interface { "" } else { is_static }
        );
        return match rng.below(9) {
            0 => format!("{supplier} place{number} = () -> {used};"),
            1 => format!("{function} place{number} = {name} -> {used};"),
            2 => format!("{function} place{number} = ({kind} {name}) -> {{ return {used}; }};"),
            3 => {
                format!("Object other{number} = ({function}) {name} -> 1, place{number} = {used};")
            }
            4 => format!("{field} = switch (1) {{ case 1 -> {used}; default -> 2; }};"),
            5 => format!("{field} = new Object() {{ int {name} = 3; {{ Object o = {used}; }} }};"),
            _ => format!("{field} = {used};"),
        };
    }
    let block = if is_static.is_empty() { "" } else { "static " };
    let head = format!("{is_static}Object place{number}");
    match rng.below(21) {
        0 | 1 => format!("{block}{{ Object o = {used}; }}"),
        2 => format!("{block}{{ {kind} {name}; Object o = {used}; }}"),
        3 => format!("{block}{{ {{ {kind} {name}; }} {supplier} s = () -> {used}; }}"),
        4 => format!("{head}() {{ {function} s = {name} -> {used}; return s; }}"),
        5 => format!("{head}() {{ {function} s = ({kind} {name}) -> {used}; return s; }}"),
        6 => format!(
            "{head}() {{ {supplier} s = () -> {{ {kind} {name}; return {used}; }}; return s; }}"
        ),
        7 => format!(
            "{head}() {{ {supplier} s = () -> {{ {supplier} t = () -> {used}; return t; }}; return s; }}"
        ),
        8 => format!(
            "{head}() {{ {supplier} s = () -> new Object() {{ int {name} = 3; Object in() {{ return {used}; }} }}; return s; }}"
        ),
        9 => format!(
            "{head}(int n) {{ switch (n) {{ case 1: {kind} {name}; default: return {used}; }} }}"
        ),
        10 => format!(
            "{head}(int n) {{ switch (n) {{ case 1: return {used}; default: return 2; }} }}"
        ),
        11 => format!(
            "{head}(int n) {{ switch (n) {{ case {name}: return {used}; default: return 2; }} }}"
        ),
        12 => format!(
            "{head}(int n) {{ return switch (n) {{ case 1 -> {{ yield {used}; }} default -> 2; }}; }}"
        ),
        13 => format!(
            "{head}(Object n) {{ return switch (n) {{ case {kind} {name} -> {used}; default -> 2; }}; }}"
        ),
        14 => format!(
            "{head}(Object n) {{ return switch (n) {{ case String {name} -> 1; default -> {used}; }}; }}"
        ),
        15 => format!("{head}() {{ switch (String.valueOf({used})) {{ default: return 2; }} }}"),
        16 => format!(
            "{head}() {{ {supplier} s = () -> {{ class {name} {{ static int x = 4; }} return {used}; }}; return s; }}"
        ),
        // A label or guard that ends in an operand, before a lambda (IDX-75).
        17 => format!(
            "{head}(Object n, boolean g) {{ {function} s = switch (n) {{ case String t when !g -> {name} -> {used}; default -> ({name}) -> {used}; }}; return s; }}"
        ),
        18 => format!(
            "{head}(int n) {{ final int k = 1; {function} s = switch (n) {{ case 2 + k -> {name} -> {used}; case 4, 5 * (k) -> {name} -> ({kind}) {used}; default -> null; }}; return s; }}"
        ),
        19 => format!(
            "{head}(Object n, boolean g) {{ {supplier} s = switch (n) {{ case String t when g && n.equals({used}) == g -> () -> {used}; case Integer t when (Boolean) g -> () -> {used}; default -> null; }}; return s; }}"
        ),
        _ => format!("{head}() {{ {supplier} s = () -> {used}; return s; }}"),
    }
}

fn import(rng: &mut Rng) -> String {
    let (_, package, name) = *rng.pick(&TYPES);
    let member = match rng.below(3) {
        0 => *rng.pick(&METHODS),
        1 => *rng.pick(&NAMES),
        _ => *rng.pick(&["x", "y"]),
    };
    match rng.below(10) {
        0..=3 => format!("import {package}.{name};"),
        4 => format!("import {package}.*;"),
        5 => format!("import {package}.{name}.{};", rng.pick(&NAMES)),
        6 => format!("import static {package}.{name}.*;"),
        _ => format!("import static {package}.{name}.{member};"),
    }
}

/// The members of a type; `places` draws the uses of [`placed`], so that what else a seed gives stays as it is.
fn members(
    rng: &mut Rng,
    places: &mut Rng,
    interface: bool,
    probes: &mut usize,
    indent: &str,
    out: &mut String,
) {
    for _ in 0..rng.below(5).saturating_add(1) {
        let _ = writeln!(out, "{indent}{}", member(rng, interface));
    }
    if !interface {
        for _ in 0..rng.below(4).saturating_add(1) {
            *probes = probes.saturating_add(1);
            let _ = writeln!(out, "{indent}{}", probe(rng, *probes));
        }
    }
    for _ in 0..places.below(4) {
        *probes = probes.saturating_add(1);
        let _ = writeln!(out, "{indent}{}", placed(places, *probes, interface));
    }
}

/// The program of `seed`.
pub(crate) fn program(seed: u64) -> Program {
    if seed >= LOCALS {
        return super::local_generator::program(seed);
    }
    if seed >= ERASED {
        return erased(seed);
    }
    if seed >= FIELDS {
        return fields(seed);
    }
    if seed >= RECEIVERS {
        return receivers(seed);
    }
    if seed >= LATTICES {
        return lattice(seed);
    }
    let mut rng = Rng(seed);
    // Its own draws, so that what else a seed gives stays as it is.
    let mut creations = Rng(seed ^ 0x9e37_79b9_7f4a_7c15);
    let mut places = Rng(seed ^ 0xc2b2_ae3d_27d4_eb4f);
    let mut inners: Vec<String> = Vec::new();
    let mut out = Program::new();
    let mut probes = 0;
    for (at, (root, package, name)) in TYPES.iter().enumerate() {
        let mut text = format!("package {package};\n");
        for _ in 0..rng.below(6) {
            let _ = writeln!(text, "{}", import(&mut rng));
        }
        let interface = rng.chance(15);
        let kind = if interface { "interface" } else { "class" };
        // Only a type before it, so that none is below itself.
        let above = TYPES.get(..at).filter(|above| !above.is_empty());
        let extends = match above {
            Some(above) if !interface && rng.chance(45) => {
                let (_, of, name) = *rng.pick(above);
                if of == *package && rng.chance(60) {
                    format!(" extends {name}")
                } else {
                    format!(" extends {of}.{name}")
                }
            }
            _ if !interface && rng.chance(8) => " extends l.L".to_owned(),
            _ => String::new(),
        };
        let extends = if *root == "lib" {
            String::new()
        } else {
            extends
        };
        let _ = writeln!(text, "public {kind} {name}{extends} {{");
        members(
            &mut rng,
            &mut places,
            interface,
            &mut probes,
            "  ",
            &mut text,
        );
        if !interface && !inners.is_empty() && creations.chance(60) {
            // An inner class of what is before `new`, whose name a type in scope often has too.
            let made = creations.pick(&inners);
            let _ = writeln!(text, "  static Object made() {{ return {made}; }}");
        }
        if !interface && rng.chance(50) {
            let extends = if rng.chance(50) {
                format!(" extends {}", supertype(&mut rng))
            } else {
                String::new()
            };
            let inner = *rng.pick(&["A", "B", "In", "In"]);
            let is_static = if rng.chance(50) { "static " } else { "" };
            if is_static.is_empty() {
                inners.push(format!("new {package}.{name}().new {inner}()"));
            }
            let _ = writeln!(text, "  {is_static}class {inner}{extends} {{");
            members(&mut rng, &mut places, false, &mut probes, "    ", &mut text);
            text.push_str("  }\n");
        }
        text.push_str("}\n");
        if *root == "main" && rng.chance(20) {
            let second = *rng.pick(&["B", "C", "D", "E"]);
            let _ = writeln!(
                text,
                "class {second} {{ static int x = 5; static int f(int a) {{ return 1; }} }}"
            );
        }
        out.push((format!("{root}/{package}/{name}.java"), text));
    }
    out
}
