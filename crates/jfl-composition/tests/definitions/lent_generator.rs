//! A seeded generator of small Java programs for the differential of what a subtype lends
//! (`lent_programs.rs`, IDX-53): a few types whose supertype clauses write each other's names in every
//! way Java has (simple, qualified, by each kind of import, inherited, shadowed), with library
//! interfaces among them, a name often shared by a library's type and the program's. Classes,
//! interfaces, records and enums, generic ones too; member types of any access, some not static; types
//! in local and anonymous classes; bounds of several types; methods with and without parameters;
//! static methods and fields by the names of types, which a static import may mean. One package is
//! `javax.mine`, as an API's sources have, and few programs declare a type of `java.lang`.
//!
//! A program's files are under `main/` (compiled), `test/` (another source set: in the view, not
//! compiled, as main code does not see it), `lib/` (compiled, not in the view: a library) and `gen/`
//! (the same, a class that extends one of the program's, as a generated one: only named to reach the
//! member types that it inherits). Many
//! programs do not compile; javac decides, and only those that do are asked about.
//!
//! Deterministic: the same seed gives the same program. After the generator that the review of IDX-53
//! found its faults with.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use super::generator::Rng;

/// A program: its files by path.
pub(crate) type Program = BTreeMap<String, String>;

/// The seeds that the gate asks: some in a row, and some of the first 9,000 in which a fault planted in
/// the rule was wrong. The last has a type variable that no object can be of: below a record and an interface that it does
/// not implement. Found for this generator: another one makes other programs of them.
#[cfg(feature = "long-fuzz")]
pub(crate) fn gate() -> Vec<u64> {
    let chosen = [1339, 1604, 3217, 3446, 4718, 5149, 5254, 6678, 7928, 30284];
    (1..=600).chain(chosen).collect()
}

/// The library beside the JDK.
const LIBRARY: [(&str, &str); 4] = [
    (
        "lib/x/Map.java",
        "package x;\npublic class Map { public static class Entry {} }\n",
    ),
    (
        "lib/x/Sink.java",
        "package x;\npublic interface Sink { void accept(Map.Entry e); }\n",
    ),
    (
        "lib/x/Drain.java",
        "package x;\npublic interface Drain { void accept(java.util.Map.Entry e); }\n",
    ),
    (
        "lib/x/D.java",
        "package x;\npublic interface D { void run(); String get(); }\n",
    ),
];

const PACKAGES: [&str; 4] = ["p", "q", "r", "javax.mine"];
const TOP: [&str; 6] = ["A", "B", "C", "D", "E", "Runnable"];
const NESTED: [&str; 4] = ["N", "A", "Runnable", "AutoCloseable"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Class,
    Interface,
    Record,
    Enum,
}

/// A type that a later one may name.
#[derive(Debug, Clone)]
struct Known {
    package: String,
    /// Its name with the types around it: `A`, `A.N`.
    name: String,
    kind: Kind,
    /// The type its `extends` clause names, if one of the program's: its package and name.
    above: Option<(String, String)>,
    /// The name of a type that a static method or a field of it has.
    namesake: Option<&'static str>,
    /// Under `gen/`.
    generated: bool,
}

/// The type being written: what its file imports, and the types there are.
struct Writer<'a> {
    rng: &'a mut Rng,
    package: String,
    imports: BTreeSet<String>,
    known: Vec<Known>,
    /// The type that the last reference named.
    named: Option<(String, String)>,
    /// Whether the program has member types that not every file sees, and static members by the
    /// names of types.
    hidden: bool,
}

pub(crate) fn program(seed: u64) -> Program {
    let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
    let mut files: Program = LIBRARY
        .iter()
        .map(|&(path, text)| (path.to_owned(), text.to_owned()))
        .collect();
    let mut order: Vec<(&str, &str)> = Vec::new();
    for _ in 0..rng.below(4).saturating_add(2) {
        let one = (*rng.pick(&PACKAGES), *rng.pick(&TOP));
        if !order.contains(&one) {
            order.push(one);
        }
    }
    let hidden = rng.chance(40);
    let mut known: Vec<Known> = Vec::new();
    if rng.chance(4) {
        // `java.lang` sees nothing of the program's.
        let name = *rng.pick(&["A", "B", "C"]);
        let (word, kind) = *rng.pick(&[("class", Kind::Class), ("interface", Kind::Interface)]);
        let mut writer = Writer {
            rng: &mut rng,
            package: "java.lang".to_owned(),
            imports: BTreeSet::new(),
            known,
            named: None,
            hidden,
        };
        let methods = writer.methods(kind);
        known = writer.known;
        files.insert(
            format!("main/java/lang/{name}.java"),
            format!("package java.lang;\npublic abstract {word} {name} {{{methods} }}\n"),
        );
        known.push(Known {
            package: "java.lang".to_owned(),
            name: name.to_owned(),
            kind,
            above: None,
            namesake: None,
            generated: false,
        });
    }
    for &(package, name) in &order {
        let mut writer = Writer {
            rng: &mut rng,
            package: package.to_owned(),
            imports: BTreeSet::new(),
            known,
            named: None,
            hidden,
        };
        let text = writer.file(name);
        known = writer.known;
        files.insert(
            format!("main/{}/{name}.java", package.replace('.', "/")),
            text,
        );
    }
    if rng.chance(20) {
        let classes: Vec<Known> = known
            .iter()
            .filter(|k| k.kind == Kind::Class && !k.name.contains('.') && k.package != "java.lang")
            .cloned()
            .collect();
        if !classes.is_empty() {
            let above = rng.pick(&classes).clone();
            let text = format!(
                "package g;\npublic abstract class G extends {}.{} {{}}\n",
                above.package, above.name
            );
            files.insert("gen/g/G.java".to_owned(), text);
            known.push(Known {
                package: "g".to_owned(),
                name: "G".to_owned(),
                kind: Kind::Class,
                above: Some((above.package, above.name)),
                namesake: None,
                generated: true,
            });
        }
    }
    let package = *rng.pick(&PACKAGES);
    let text = Writer {
        rng: &mut rng,
        package: package.to_owned(),
        imports: BTreeSet::new(),
        known,
        named: None,
        hidden,
    }
    .lenders();
    files.insert(format!("main/{}/Z.java", package.replace('.', "/")), text);
    order.push((package, "Z"));
    if rng.chance(40) {
        // A type that main code does not see, in a package that has a type and by the name of another.
        let ((package, _), (_, name)) = (*rng.pick(&order), *rng.pick(&order));
        if !order.contains(&(package, name)) {
            let kind = rng.pick(&["class", "interface"]);
            files.insert(
                format!("test/{}/{name}.java", package.replace('.', "/")),
                format!("package {package};\npublic {kind} {name} {{}}\n"),
            );
        }
    }
    files
}

impl Writer<'_> {
    fn file(&mut self, name: &str) -> String {
        let kind = match self.rng.below(12) {
            0..7 => Kind::Class,
            7..10 => Kind::Interface,
            10 => Kind::Record,
            _ => Kind::Enum,
        };
        let (head, above) = self.head(kind, name);
        let mut body = self.methods(kind);
        let namesake = self.namesake(&mut body);
        // A type of the name that a static import may not mean.
        let beside = self.rng.chance(60).then_some(namesake).flatten();
        let outer = kind;
        let mut nested = Vec::new();
        for inner in NESTED {
            let beside = beside == Some(inner);
            if inner == name || !beside && !self.rng.chance(30) {
                continue;
            }
            let kind = if self.rng.chance(66) {
                Kind::Class
            } else {
                Kind::Interface
            };
            let (head, above, methods) = if beside {
                let word = if kind == Kind::Class {
                    "class"
                } else {
                    "interface"
                };
                (format!("{word} {inner}"), None, String::new())
            } else {
                let (head, above) = self.head(kind, inner);
                (head, above, self.methods(kind))
            };
            // Most as a type of another package can name it; an interface's are all public and static.
            let modifiers =
                if outer == Kind::Interface || !self.hidden || !beside && self.rng.chance(60) {
                    "public static"
                } else {
                    *self
                        .rng
                        .pick(&["private static", "static", "protected static", "public"])
                };
            let _ = write!(body, "\n  {modifiers} {head} {{{methods} }}");
            nested.push(Known {
                package: self.package.clone(),
                name: format!("{name}.{inner}"),
                kind,
                above,
                namesake: None,
                generated: false,
            });
        }
        if kind == Kind::Class && self.rng.chance(8) {
            let local = self.local();
            let _ = write!(body, "\n  void loc() {{ {local} }}");
        }
        if kind == Kind::Class && self.rng.chance(3) {
            let (class, library) = (self.reference(Kind::Class), self.library());
            if let Some(class) = class {
                let _ = write!(body, "\n  <T extends {class} & {library}> void b(T t) {{}}");
            }
        }
        self.known.push(Known {
            package: self.package.clone(),
            name: name.to_owned(),
            kind,
            above,
            namesake,
            generated: false,
        });
        self.known.extend(nested);
        let imports: String = self.imports.iter().map(|i| format!("{i}\n")).collect();
        let constants = if kind == Kind::Enum { " K;" } else { "" };
        format!(
            "package {};\n{imports}public {head} {{{constants}{body}\n}}\n",
            self.package
        )
    }

    /// A class with a type in it, seldom two, that extends a class of the program and has another
    /// supertype: what the differential is about, in every program. The program's other types have
    /// few such, since each hides a fault in what is said of the rest.
    fn lenders(mut self) -> String {
        let mut body = String::new();
        for i in 0..self.rng.below(5).saturating_sub(2).max(1) {
            let of_the_jdk = |k: &&Known| k.package == "java.lang" && k.kind == Kind::Class;
            let of_the_jdk = self.known.iter().find(of_the_jdk).map(|k| k.name.clone());
            let class = match of_the_jdk {
                Some(name) if self.rng.chance(60) => name,
                _ => match self.reference(Kind::Class) {
                    Some(class) => class,
                    None => break,
                },
            };
            let other = if i == 0
                && let Some(name) = self.imported_namesake()
            {
                name.to_owned()
            } else if self.rng.chance(75) {
                self.library()
            } else {
                self.reference(Kind::Interface)
                    .unwrap_or_else(|| self.library())
            };
            let lends = format!("abstract class S{i} extends {class} implements {other} {{}}");
            let _ = match self.rng.below(9) {
                0 | 6 => write!(body, "\n  void m{i}() {{ {lends} }}"),
                1 | 7 => {
                    let around = self
                        .reference(Kind::Class)
                        .unwrap_or_else(|| "Object".to_owned());
                    write!(body, "\n  Object o{i} = new {around}() {{ {lends} }};")
                }
                8 => write!(
                    body,
                    "\n  <T extends {class} & {other}> void m{i}(T t) {{}}"
                ),
                _ => write!(body, "\n  static {lends}"),
            };
        }
        let above = match self.rng.below(5) {
            4 if self.known.iter().any(|k| k.generated) => Some("g.G".to_owned()),
            0 => self.reference(Kind::Class),
            1 => Some((*self.rng.pick(&["Exception", "Thread"])).to_owned()),
            _ => None,
        };
        let above = above.map_or_else(String::new, |above| format!(" extends {above}"));
        let imports: String = self.imports.iter().map(|i| format!("{i}\n")).collect();
        format!(
            "package {};\n{imports}public abstract class Z{above} {{{body}\n}}\n",
            self.package
        )
    }

    /// The name of a type, after an import of a static method or a field by it, which may not mean the
    /// type; `None` often, and when the program has none.
    fn imported_namesake(&mut self) -> Option<&'static str> {
        let all: Vec<(String, &'static str)> = self
            .known
            .iter()
            .filter_map(|k| {
                let name = k.namesake?;
                Some((
                    format!("import static {}.{}.{name};", k.package, k.name),
                    name,
                ))
            })
            .collect();
        if all.is_empty() || !self.rng.chance(70) {
            return None;
        }
        let (import, name) = self.rng.pick(&all).clone();
        self.imports.insert(import);
        Some(name)
    }

    /// Adds to a type's `body`, seldom, a static method or a field by the name of a type.
    fn namesake(&mut self, body: &mut String) -> Option<&'static str> {
        if !self.hidden || !self.rng.chance(40) {
            return None;
        }
        let name = *self
            .rng
            .pick(&["A", "N", "Runnable", "Runnable", "AutoCloseable"]);
        let _ = if self.rng.chance(70) {
            write!(body, " public static void {name}() {{}}")
        } else {
            write!(body, " public static final int {name} = 0;")
        };
        Some(name)
    }

    /// A type's name as one of the forms Java has, its import added; `None` when there is none of
    /// the kind.
    fn reference(&mut self, kind: Kind) -> Option<String> {
        let members = self.rng.chance(40);
        let of_kind: Vec<Known> = self
            .known
            .iter()
            .filter(|k| k.kind == kind && !k.generated && (!members || k.name.contains('.')))
            .cloned()
            .collect();
        let at = self.rng.below(u64::try_from(of_kind.len()).unwrap().max(1));
        let Known { package, name, .. } = of_kind.get(usize::try_from(at).unwrap())?.clone();
        self.named = Some((package.clone(), name.clone()));
        let form = self.rng.below(8);
        if let Some((top, inner)) = name.split_once('.') {
            // The type it is written as a member of: its own, or one that inherits it.
            let heir = self.heir(&package, top);
            match form {
                0 => {
                    self.imports.insert(format!("import {package}.{name};"));
                    return Some(inner.to_owned());
                }
                1 => {
                    self.imports.insert(format!("import static {heir}.*;"));
                    return Some(inner.to_owned());
                }
                2 => {
                    self.imports
                        .insert(format!("import static {heir}.{inner};"));
                    return Some(inner.to_owned());
                }
                // Inherited, if it compiles.
                3 => return Some(inner.to_owned()),
                4 | 5 => return Some(format!("{heir}.{inner}")),
                _ => {}
            }
        }
        if form >= 6 {
            return Some(format!("{package}.{name}"));
        }
        if package != self.package && (package != "java.lang" || self.rng.chance(30)) {
            let top = name.split('.').next().unwrap();
            let import = if self.rng.chance(60) {
                format!("import {package}.{top};")
            } else {
                format!("import {package}.*;")
            };
            self.imports.insert(import);
        }
        Some(name)
    }

    /// The qualified name of the class `name` of `package`, or of one below it.
    fn heir(&mut self, package: &str, name: &str) -> String {
        let mut heir = (package.to_owned(), name.to_owned());
        while self.rng.chance(60) {
            let below = |k: &&Known| k.above.as_ref() == Some(&heir) && !k.name.contains('.');
            let below: Vec<&Known> = self.known.iter().filter(below).collect();
            if below.is_empty() {
                break;
            }
            let k = *self.rng.pick(&below);
            heir = (k.package.clone(), k.name.clone());
        }
        format!("{}.{}", heir.0, heir.1)
    }

    /// A library's interface.
    fn library(&mut self) -> String {
        let one = *self.rng.pick(&[
            "Runnable",
            "Runnable",
            "java.lang.Runnable",
            "AutoCloseable",
            "java.lang.AutoCloseable",
            "java.io.Serializable",
            "java.util.function.Consumer<String>",
            "java.util.function.Consumer<Object>",
            "java.util.function.Supplier<String>",
            "x.Sink",
            "x.Drain",
            "x.D",
        ]);
        if let Some(name) = one.strip_prefix("x.")
            && self.rng.chance(50)
        {
            let import = *self.rng.pick(&["import x.*;", "import x.D;"]);
            self.imports.insert(import.to_owned());
            return name.to_owned();
        }
        one.to_owned()
    }

    /// A type's declaration up to its body, and the program's type that it extends.
    fn head(&mut self, kind: Kind, name: &str) -> (String, Option<(String, String)>) {
        let mut interfaces = BTreeSet::new();
        let ours = if kind == Kind::Class { 35 } else { 45 };
        if self.rng.chance(ours) {
            interfaces.extend(self.reference(Kind::Interface));
        }
        if self.rng.chance(8) {
            interfaces.insert(self.library());
        }
        self.named = None;
        let class = if kind != Kind::Class {
            None
        } else if self.rng.chance(75) {
            self.reference(Kind::Class)
        } else if self.rng.chance(20) {
            Some(
                (*self
                    .rng
                    .pick(&["Exception", "java.util.ArrayList", "Thread"]))
                .to_owned(),
            )
        } else {
            None
        };
        let above = self.named.take();
        let generic = if matches!(kind, Kind::Class | Kind::Interface) && self.rng.chance(12) {
            "<T>"
        } else {
            ""
        };
        let (word, components) = match kind {
            Kind::Class => ("abstract class", ""),
            Kind::Interface => ("interface", ""),
            Kind::Record => ("record", *self.rng.pick(&["(String get)", "(int other)"])),
            Kind::Enum => ("enum", ""),
        };
        let mut head = format!("{word} {name}{generic}{components}");
        if let Some(class) = class {
            let _ = write!(head, " extends {class}");
        }
        if !interfaces.is_empty() {
            let word = if kind == Kind::Interface {
                "extends"
            } else {
                "implements"
            };
            let list: Vec<String> = interfaces.into_iter().collect();
            let _ = write!(head, " {word} {}", list.join(", "));
        }
        (head, above)
    }

    /// Some methods, by the names and parameters of the libraries'.
    fn methods(&mut self, kind: Kind) -> String {
        let mut out = String::new();
        for (returns, name, body) in [
            ("void", "run", "{}"),
            ("void", "close", "{}"),
            ("String", "get", "{ return null; }"),
            ("void", "accept", "{}"),
        ] {
            if !self.rng.chance(if name == "accept" { 22 } else { 32 }) {
                continue;
            }
            let parameter = if name == "accept" {
                self.parameter()
            } else {
                ""
            };
            let _ = match (kind, self.rng.chance(12)) {
                (Kind::Interface, true) => write!(out, " {returns} {name}({parameter});"),
                (Kind::Interface, false) => {
                    write!(out, " default {returns} {name}({parameter}) {body}")
                }
                (Kind::Class, true) => {
                    write!(out, " public abstract {returns} {name}({parameter});")
                }
                _ => write!(out, " public {returns} {name}({parameter}) {body}"),
            };
        }
        out
    }

    fn parameter(&mut self) -> &'static str {
        let (parameter, import) = *self.rng.pick(&[
            ("String s", ""),
            ("Object o", ""),
            ("java.lang.String s", ""),
            ("Map.Entry e", "import java.util.Map;"),
            ("Map.Entry e", "import x.Map;"),
            ("Map.Entry e", "import java.util.*;"),
            ("Map.Entry e", "import x.*;"),
            ("java.util.Map.Entry e", ""),
            ("int i", ""),
        ]);
        if !import.is_empty() {
            self.imports.insert(import.to_owned());
        }
        parameter
    }

    /// The statements of a method that declares types the summary leaves out, names used once.
    fn local(&mut self) -> String {
        let supertype = |writer: &mut Self| {
            writer
                .reference(Kind::Class)
                .unwrap_or_else(|| "Object".to_owned())
        };
        let class = supertype(self);
        let interface = if self.rng.chance(50) {
            self.reference(Kind::Interface)
        } else {
            None
        };
        let interface = interface.unwrap_or_else(|| self.library());
        let methods = self.methods(Kind::Class);
        let lends = format!("abstract class L extends {class} implements {interface} {{}}");
        match self.rng.below(7) {
            0 => lends,
            1 => format!("new {}() {{ {lends} }};", supertype(self)),
            2 => format!("abstract class Q extends {} {{ {lends} }}", supertype(self)),
            // The lender is a local class, or below one.
            3 => format!(
                "abstract class G {{{methods} }} abstract class L extends G implements {interface} {{}}"
            ),
            4 => format!(
                "abstract class G extends {class} {{{methods} }} abstract class L extends G implements {interface} {{}}"
            ),
            // The interface is one.
            5 => format!(
                "interface G extends {interface} {{}} abstract class L extends {class} implements G {{}}"
            ),
            _ => format!(
                "abstract class L extends {class} {{}} abstract class K extends L implements {interface} {{}}"
            ),
        }
    }
}
