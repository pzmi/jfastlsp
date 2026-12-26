//! Random Java programs whose local variables have the fields' names (IDX-73): each construct that declares a
//! variable, nested in the others, with uses of the four names before, in and after its scope. Everything is of
//! one type, `T`, so a use compiles whichever variable it is of, and only the scopes (JLS 6.3, 6.4.1) say which. Some
//! variables have a type's name instead, beside the places that take a type for certain (`T::new`, `User.this`), and
//! some are constants, which annotations hold.
//! A method is on one line: one that javac refuses is left out (`tools/javac-bindings/ProofSites.java`).

use super::generator::Rng;
use super::proof_generator::Program;

/// The names that fields and variables share.
const NAMES: [&str; 4] = ["a", "b", "c", "d"];

/// The names that constants of classes, of an interface and of methods share.
const CONSTANTS: [&str; 2] = ["K", "N"];
/// The names of types that a variable may have.
const TYPES: [&str; 5] = ["T", "User", "Far", "Marks", "Pair"];

const T: &str = "package p;
public class T extends RuntimeException implements AutoCloseable {
  public T[] each = {};
  public T at(Object... of) { return this; }
  public boolean is() { return each.length == 0; }
  public int count() { return each.length; }
  public static T of(Object... of) { return new T(); }
  public void close() {}
}
";
const BASE: &str = "package p;
public class Base extends T {
  public static T a = new T();
  public static T b = new T();
}
";

const HAS: &str = "package p;
public interface Has {
  int K = 4;
}
";
const MARKS: &str = "package p;
public class Marks {
  public @interface At { int value(); }
  public static final int N = 5;
}
";

/// The method being written: the names of the variables that a new one may not have.
struct Body {
    rng: Rng,
    taken: Vec<String>,
    /// Those of variables in scope that have no value yet: no use is of one.
    unset: Vec<String>,
    /// Those of the variables around the class body that is being written.
    around: Vec<String>,
    /// The class of the method.
    class: &'static str,
    made: usize,
}

impl Body {
    /// A name for a new variable, which is taken from here on.
    fn name(&mut self) -> String {
        let of: &[&str] = if self.rng.chance(15) { &TYPES } else { &NAMES };
        self.name_of(of)
    }

    fn name_of(&mut self, names: &[&'static str]) -> String {
        let free: Vec<&str> = names
            .iter()
            .copied()
            .filter(|n| !self.taken.iter().any(|t| t == n))
            .collect();
        let name = if free.is_empty() {
            self.made = self.made.saturating_add(1);
            format!("v{}", self.made)
        } else {
            (*self.rng.pick(&free)).to_owned()
        };
        self.taken.push(name.clone());
        name
    }

    /// What `write` writes, whose variables are over after it.
    fn scope(&mut self, write: impl FnOnce(&mut Self) -> String) -> String {
        let outside = self.taken.len();
        let text = write(self);
        self.taken.truncate(outside);
        text
    }

    /// What `write` writes in a class's body, where the variables around may be declared again.
    fn class(&mut self, write: impl FnOnce(&mut Self) -> String) -> String {
        let outside = (
            core::mem::take(&mut self.taken),
            core::mem::take(&mut self.unset),
        );
        let around = self.around.len();
        self.around.extend(outside.0.iter().cloned());
        let text = write(self);
        self.around.truncate(around);
        (self.taken, self.unset) = outside;
        text
    }

    fn one(&mut self) -> &'static str {
        let set: Vec<&str> = NAMES
            .into_iter()
            .filter(|n| !self.unset.iter().any(|u| u == n))
            .collect();
        if set.is_empty() {
            "this"
        } else {
            self.rng.pick(&set)
        }
    }

    /// The type `T` before a static member: a variable `T` may be meant, if it has a value.
    fn t(&self) -> &'static str {
        if self.unset.iter().any(|u| u == "T") {
            "p.T"
        } else {
            "T"
        }
    }

    /// Whether a variable has the name of the type `name`.
    fn hides(&self, name: &str) -> bool {
        self.taken.iter().chain(&self.around).any(|t| t == name)
    }

    /// An annotation that holds a constant, or none.
    fn mark(&mut self) -> String {
        if self.rng.chance(60) {
            return String::new();
        }
        let at = *self.rng.pick(&["At", "Marks.At", "p.Marks.At"]);
        format!("@{at}({}) ", self.rng.pick(&CONSTANTS))
    }

    /// A new variable with a value, in whose own initializer it is in scope.
    fn declared(&mut self, depth: u64) -> String {
        let name = self.name();
        self.unset.push(name.clone());
        let value = self.value(depth);
        self.unset.pop();
        format!("{name} = {value}")
    }

    /// A value of type `T`.
    fn value(&mut self, depth: u64) -> String {
        let one = self.one();
        let (t, class) = (self.t(), self.class);
        match self.rng.below(if depth == 0 { 4 } else { 17 }) {
            0 | 1 => one.to_owned(),
            2 => format!("{one}.at({})", self.one()),
            3 => format!("{t}.of({one}, {})", self.one()),
            4 => self.scope(|b| {
                let (of, n) = (b.value(0), b.name());
                let (yes, no) = (b.value(0), b.value(0));
                format!("({of} instanceof T {n} ? {yes} : {no})")
            }),
            5 => self.scope(|b| {
                let (of, n) = (b.value(0), b.name());
                let (and, yes) = (b.value(0), b.value(0));
                let no = b.value(0);
                format!("(!({of} instanceof T {n}) || {and}.is() ? {yes} : {no})")
            }),
            6 => self.scope(|b| {
                let n = b.name();
                let given = b.value(depth.saturating_sub(1));
                format!("{t}.of((java.util.function.UnaryOperator<T>) {n} -> {given})")
            }),
            7 => self.scope(|b| {
                let (one, two) = (b.mark(), b.mark());
                let (n, m) = (b.name(), b.name());
                let body = b.statements(depth.saturating_sub(1));
                let given = b.value(0);
                format!("{t}.of((java.util.function.BinaryOperator<T>) ({one}T {n}, {two}T {m}) -> {{ {body} return {given}; }})")
            }),
            8 => {
                let of = self.value(0);
                let base = *self.rng.pick(&["T", "Base", "Base"]);
                let body = self.class_body(depth.saturating_sub(1));
                format!("new {base}() {{ {body} }}.at({of})")
            }
            9 => {
                let of = self.value(0);
                let (first, second) = (self.pattern(), self.pattern());
                let other = self.value(0);
                format!("(switch ((Object) {of}) {{ {first} {second} default -> {other}; }})")
            }
            10 => format!("this.at({one})"),
            11 => format!("{class}.this.at({one})"),
            12 => format!("{class}.super.at({one})"),
            13 => format!("{t}.of((java.util.function.Supplier<T>) T::new)"),
            14 => format!("{t}.of((java.util.function.BiFunction<T, T, Object>) User.Pair::new)"),
            _ if self.hides("User") => format!("p.User.{one}.at({})", self.one()),
            _ => format!("User.{one}.at({})", self.one()),
        }
    }

    /// A `switch` whose rules give lambdas, each with a use for the last operand of its label (IDX-75).
    fn lambdas(&mut self) -> String {
        self.made = self.made.saturating_add(1);
        let head = format!("java.util.function.UnaryOperator<T> f{}", self.made);
        let of = self.value(0);
        let given = |b: &mut Self| {
            b.scope(|b| {
                let n = b.name();
                let value = b.value(1);
                match b.rng.below(3) {
                    0 => format!("({n}) -> {value};"),
                    1 => format!("(T {n}) -> {value};"),
                    _ => format!("{n} -> {value};"),
                }
            })
        };
        if self.rng.chance(40) {
            let (one, two) = (*self.rng.pick(&CONSTANTS), *self.rng.pick(&CONSTANTS));
            let (first, second) = (given(self), given(self));
            return format!(
                "{head} = switch ({of}.count()) {{ case 10 + {one} -> {first} case 0, -{two} -> {second} default -> null; }};"
            );
        }
        let rules: Vec<String> = (0..2)
            .map(|_| {
                self.scope(|b| {
                    let n = b.name();
                    let (one, last) = (b.value(0), b.one());
                    let test = match b.rng.below(3) {
                        0 => format!("{one} != {last}"),
                        1 => format!("{one}.is() && this == {last}"),
                        _ => format!("{last}.is() || {one} == ({last})"),
                    };
                    format!("case T {n} when {test} -> {}", given(b))
                })
            })
            .collect();
        format!(
            "{head} = switch ((Object) {of}) {{ {} default -> null; }};",
            rules.join(" ")
        )
    }

    /// A rule of a `switch`, with a guard, so that another may follow.
    fn pattern(&mut self) -> String {
        self.scope(|b| {
            let n = b.name();
            let pattern = if b.rng.chance(50) {
                format!("T {n}")
            } else {
                format!("Pair(T {n}, T {})", b.name())
            };
            let guard = b.value(0);
            let given = b.value(0);
            if b.rng.chance(50) {
                format!("case {pattern} when {guard}.is() -> {given};")
            } else {
                let body = b.statements(0);
                format!("case {pattern} when {guard}.is() -> {{ {body} yield {given}; }}")
            }
        })
    }

    /// A field that may have a variable's name, and a method.
    fn class_body(&mut self, depth: u64) -> String {
        self.class(|b| {
            let field = if b.rng.chance(50) {
                let (n, of) = (b.one(), b.value(0));
                format!("T {n} = p.T.of({of}); ")
            } else {
                String::new()
            };
            let mark = b.mark();
            let n = b.name();
            let body = b.statements(depth);
            let given = b.value(0);
            format!("{field}T in({mark}T {n}) {{ {body} return {given}; }}")
        })
    }

    fn statements(&mut self, depth: u64) -> String {
        let count = self.rng.below(3).saturating_add(1);
        let all: Vec<String> = (0..count).map(|_| self.statement(depth)).collect();
        all.join(" ")
    }

    fn block(&mut self, depth: u64) -> String {
        self.scope(|b| format!("{{ {} }}", b.statements(depth)))
    }

    /// A loop's body: a block or one statement.
    fn body(&mut self, depth: u64) -> String {
        if self.rng.chance(50) {
            self.block(depth)
        } else {
            format!("{}.of({});", self.t(), self.value(depth))
        }
    }

    /// A record in the method: its members, inherited ones too, are in scope in its header.
    fn record(&mut self) -> String {
        self.made = self.made.saturating_add(1);
        let name = format!("R{}", self.made);
        self.class(|b| {
            let head = b.mark();
            let (one, two, three) = (b.mark(), b.mark(), b.mark());
            let (n, m) = (b.name(), b.name());
            let given = b.name();
            let above = *b.rng.pick(&[" implements Has", ""]);
            let own = *b.rng.pick(&["static final int N = 7; ", ""]);
            format!("{head}record {name}({one}T {n}, {two}T {m}){above} {{ {own}T in({three}T {given}) {{ return {n}.at({m}); }} }}")
        })
    }

    fn statement(&mut self, depth: u64) -> String {
        let less = depth.saturating_sub(1);
        match self.rng.below(if depth == 0 { 6 } else { 19 }) {
            0 => format!("{}.of({});", self.t(), self.value(depth)),
            1 | 2 => {
                format!("{}T {};", self.mark(), self.declared(depth))
            }
            3 => {
                format!("T {}, {};", self.declared(0), self.declared(0))
            }
            4 => {
                let name = self.name_of(&CONSTANTS);
                format!("final int {name} = 3;")
            }
            5 => self.record(),
            6 => self.block(less),
            7 | 8 => {
                let of = self.value(less);
                self.scope(|b| {
                    let n = b.name();
                    format!("for (T {n} : {of}.each) {}", b.body(less))
                })
            }
            9 => self.scope(|b| {
                let (one, two) = (b.declared(0), b.declared(0));
                let (test, next) = (b.value(0), b.value(0));
                format!(
                    "for (T {one}, {two}; {test}.is(); {next}.at()) {}",
                    b.body(less)
                )
            }),
            10 | 11 => {
                let tried = self.scope(|b| {
                    let one = b.declared(1);
                    let more = if b.rng.chance(50) {
                        format!("; T {}", b.declared(0))
                    } else {
                        String::new()
                    };
                    format!("try (T {one}{more}) {}", b.block(less))
                });
                let caught = self.scope(|b| {
                    let n = b.name();
                    format!("catch (T {n}) {}", b.block(less))
                });
                let last = self.block(less);
                match self.rng.below(4) {
                    0 => tried,
                    1 => format!("{tried} {caught}"),
                    2 => format!("{tried} finally {last}"),
                    _ => format!("{tried} {caught} finally {last}"),
                }
            }
            12 => {
                let of = self.value(0);
                self.scope(|b| {
                    let before = b.taken.len();
                    let one = b.statements(less);
                    // The second group may be reached without the first's values.
                    let unset = core::mem::take(&mut b.unset);
                    b.unset = b.taken.iter().skip(before).chain(&unset).cloned().collect();
                    let two = b.statements(less);
                    b.unset = unset;
                    format!(
                        "switch ({of}.count()) {{ case 1: {one} case 2: {{ {two} }} default: }}"
                    )
                })
            }
            13 => {
                // In scope after it, when its body leaves.
                let of = self.value(0);
                let leaves = self.value(0);
                let n = self.name();
                format!("if (!({of} instanceof T {n})) {{ return {leaves}; }}")
            }
            14 => self.scope(|b| {
                let of = b.value(0);
                let n = b.name();
                let (then, other) = (b.block(less), b.block(less));
                format!("if ({of} instanceof T {n}) {then} else {other}")
            }),
            15 | 16 => self.lambdas(),
            _ => {
                self.made = self.made.saturating_add(1);
                let name = format!("L{}", self.made);
                let base = *self.rng.pick(&["T", "Base", "Base"]);
                let body = self.class_body(less);
                format!(
                    "class {name} extends {base} {{ {body} }} {}.of(new {name}());",
                    self.t()
                )
            }
        }
    }
}

/// The program of `seed`: a class with two fields and two inherited ones, and one that imports the inherited.
pub(crate) fn program(seed: u64) -> Program {
    let mut body = Body {
        rng: Rng(seed),
        taken: Vec::new(),
        unset: Vec::new(),
        around: Vec::new(),
        class: "User",
        made: 0,
    };
    let mut probes = |class: &'static str, count: usize| -> String {
        body.class = class;
        let probe = |n: usize| {
            body.class(|b| {
                let given = if b.rng.chance(40) {
                    format!("{}T {}", b.mark(), b.name())
                } else {
                    String::new()
                };
                let text = b.statements(2);
                let last = b.value(1);
                format!("  T probe{n}({given}) {{ {text} return {last}; }}\n")
            })
        };
        (0..count).map(probe).collect()
    };
    let user = format!(
        "package p;\nimport p.Marks.At;\npublic class User extends Base {{\n  public static final int K = 1;\n  public static final int N = 2;\n  public record Pair(T a, T b) {{}}\n  public static T c = new T();\n  public static T d = T.of(c);\n{}}}\n",
        probes("User", 6)
    );
    let far = format!(
        "package q;\nimport p.*;\nimport p.Marks.At;\nimport p.User.Pair;\nimport static p.User.K;\nimport static p.User.N;\nimport static p.Base.*;\nimport static p.User.c;\nimport static p.User.d;\npublic class Far extends T {{\n{}}}\n",
        probes("Far", 4)
    );
    let files = [
        ("p/T", T.to_owned()),
        ("p/Base", BASE.to_owned()),
        ("p/Has", HAS.to_owned()),
        ("p/Marks", MARKS.to_owned()),
        ("p/User", user),
        ("q/Far", far),
    ];
    files
        .map(|(path, text)| (format!("main/{path}.java"), text))
        .into()
}
