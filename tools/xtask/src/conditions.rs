//! What `force-conditions` ([`crate::force`]) can force in a Rust file, read from its syntax tree: the
//! places on given lines where a condition stands, and what each is to be instead.
//!
//! - The condition of an `if` and of a `while`, the guard of a `match` arm, what a `.filter(…)` keeps, the
//!   right side of `|=` and `&=`, and the whole body of a function that returns `bool`: each is made `true`,
//!   then `false`. What is no `bool` there (`flags |= 4`) does not compile, and is counted as that.
//! - Each operand of `&&` and `||` by itself, made what leaves the others to decide: `true` for `&&`, `false`
//!   for `||`. The other value would be the whole chain's, which is forced on its own.
//! - A chain with a `let` in it cannot be made one value; its operands can, and the first of them is made
//!   `false` too, for the chain.
//!
//! Code that only a test build has is left out, and what stands inside a macro call is not seen.

use std::collections::{BTreeMap, HashSet};
use std::ops::{Range, RangeInclusive};

use syn::spanned::Spanned as _;
use syn::visit::{self, Visit};
use syn::{BinOp, Expr, UnOp};

/// One change of a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Forced {
    /// The bytes that are replaced.
    pub(crate) bytes: Range<usize>,
    /// The line they begin on, from 1.
    pub(crate) line: usize,
    /// What the condition is made.
    pub(crate) to: bool,
    /// What the bytes are replaced with.
    text: String,
}

impl Forced {
    /// `source` with this change.
    pub(crate) fn applied(&self, source: &str) -> Option<String> {
        let before = source.get(..self.bytes.start)?;
        let after = source.get(self.bytes.end..)?;
        Some(format!("{before}{}{after}", self.text))
    }

    /// Where it is, what stood there and what it is made, on one line.
    pub(crate) fn describe(&self, file: &str, source: &str) -> String {
        let was = source.get(self.bytes.clone()).unwrap_or("");
        let was = was.split_whitespace().collect::<Vec<_>>().join(" ");
        let short: String = was.chars().take(120).collect();
        let more = if short.len() < was.len() { " …" } else { "" };
        format!("{file}:{}: `{short}{more}` made {}", self.line, self.to)
    }
}

/// What can be forced in `source` where it touches one of `lines`, in the order of the file; `Err` when it
/// is not Rust.
pub(crate) fn forced(source: &str, lines: &[RangeInclusive<usize>]) -> Result<Vec<Forced>, String> {
    let file = syn::parse_file(source).map_err(|err| {
        let at = err.span().start();
        format!("line {}: {err}", at.line)
    })?;
    let mut found = Conditions {
        lines,
        forced: BTreeMap::new(),
        done: HashSet::new(),
    };
    found.visit_file(&file);
    let forced = found.forced.into_iter();
    Ok(forced
        .map(|((start, end, to), (line, text))| Forced {
            bytes: start..end,
            line,
            to,
            text,
        })
        .collect())
}

/// Both values, in the order they are tried.
const BOTH: &[bool] = &[true, false];

struct Conditions<'l> {
    lines: &'l [RangeInclusive<usize>],
    /// By first byte, end and value, so that what two rules find is forced once: the line and the new text.
    forced: BTreeMap<(usize, usize, bool), (usize, String)>,
    /// The chains that are taken apart, each part of a longer one included.
    done: HashSet<Range<usize>>,
}

impl Conditions<'_> {
    /// Adds what is at `span`, made each of `values`, as `text` writes it, if a wanted line has part of it.
    fn add(&mut self, span: proc_macro2::Span, values: &[bool], text: impl Fn(bool) -> String) {
        let (first, last) = (span.start().line, span.end().line);
        if !(self.lines.iter()).any(|lines| *lines.start() <= last && first <= *lines.end()) {
            return;
        }
        let bytes = span.byte_range();
        for to in values {
            let key = (bytes.start, bytes.end, *to);
            self.forced.entry(key).or_insert_with(|| (first, text(*to)));
        }
    }

    /// Adds the condition `at`, made each of `values`, and what it is made of.
    fn condition(&mut self, at: &Expr, values: &[bool]) {
        let at = bare(at);
        let plain = !holds_let(at);
        if plain {
            self.add(at.span(), values, |to| to.to_string());
        }
        if let Some((neutral, operands)) = self.chain(at) {
            if !plain
                && values.contains(&false)
                && let Some(first) = operands.iter().find(|part| !holds_let(part))
            {
                self.add(first.span(), &[false], |to| to.to_string());
            }
            for part in operands {
                self.condition(part, &[neutral]);
            }
        } else if let Expr::Unary(not) = at
            && matches!(not.op, UnOp::Not(_))
        {
            // The whole is forced already: only what a chain below is made of is new.
            self.condition(&not.expr, &[]);
        }
    }

    /// What a chain of `&&` or of `||` is made of, and the value of an operand that leaves the others to
    /// decide.
    fn chain<'e>(&mut self, at: &'e Expr) -> Option<(bool, Vec<&'e Expr>)> {
        let and = joins(at)?;
        let mut parts = Vec::new();
        let mut waiting = vec![at];
        while let Some(part) = waiting.pop() {
            match part {
                Expr::Binary(inner) if joins(part) == Some(and) => {
                    self.done.insert(part.span().byte_range());
                    waiting.extend([&*inner.right, &*inner.left]);
                }
                _ => parts.push(part),
            }
        }
        Some((and, parts))
    }

    /// The whole body of a function that returns `bool`.
    fn body(&mut self, signature: &syn::Signature, block: &syn::Block) {
        let syn::ReturnType::Type(_, returned) = &signature.output else {
            return;
        };
        if !matches!(&**returned, syn::Type::Path(path) if path.path.is_ident("bool")) {
            return;
        }
        if let [syn::Stmt::Expr(value, None)] = block.stmts.as_slice() {
            self.condition(value, BOTH);
        } else {
            self.add(block.span(), BOTH, |to| format!("{{ {to} }}"));
        }
    }
}

/// Whether `at` is an `&&` (`true`), an `||` (`false`) or neither.
fn joins(at: &Expr) -> Option<bool> {
    match at {
        Expr::Binary(both) => match both.op {
            BinOp::And(_) => Some(true),
            BinOp::Or(_) => Some(false),
            _ => None,
        },
        _ => None,
    }
}

/// `at` without the parentheses around it.
fn bare(mut at: &Expr) -> &Expr {
    while let Expr::Paren(inner) = at {
        at = &inner.expr;
    }
    at
}

/// Whether `at` is a `let` or a chain with one, which no value can stand for.
fn holds_let(at: &Expr) -> bool {
    let at = bare(at);
    match at {
        Expr::Let(_) => true,
        Expr::Binary(both) => {
            joins(at).is_some() && (holds_let(&both.left) || holds_let(&both.right))
        }
        _ => false,
    }
}

/// Whether what has these attributes is there only in a test build.
fn only_in_tests(attributes: &[syn::Attribute]) -> bool {
    attributes.iter().any(|attribute| {
        let cfg_test = attribute.path().is_ident("cfg")
            && (attribute.parse_args::<syn::Path>()).is_ok_and(|what| what.is_ident("test"));
        cfg_test || attribute.path().is_ident("test")
    })
}

impl<'ast> Visit<'ast> for Conditions<'_> {
    fn visit_item_mod(&mut self, at: &'ast syn::ItemMod) {
        if !only_in_tests(&at.attrs) {
            visit::visit_item_mod(self, at);
        }
    }

    fn visit_item_impl(&mut self, at: &'ast syn::ItemImpl) {
        if !only_in_tests(&at.attrs) {
            visit::visit_item_impl(self, at);
        }
    }

    fn visit_item_fn(&mut self, at: &'ast syn::ItemFn) {
        if !only_in_tests(&at.attrs) {
            self.body(&at.sig, &at.block);
            visit::visit_item_fn(self, at);
        }
    }

    fn visit_impl_item_fn(&mut self, at: &'ast syn::ImplItemFn) {
        if !only_in_tests(&at.attrs) {
            self.body(&at.sig, &at.block);
            visit::visit_impl_item_fn(self, at);
        }
    }

    fn visit_trait_item_fn(&mut self, at: &'ast syn::TraitItemFn) {
        if let Some(block) = &at.default {
            self.body(&at.sig, block);
        }
        visit::visit_trait_item_fn(self, at);
    }

    fn visit_expr_if(&mut self, at: &'ast syn::ExprIf) {
        self.condition(&at.cond, BOTH);
        visit::visit_expr_if(self, at);
    }

    fn visit_expr_while(&mut self, at: &'ast syn::ExprWhile) {
        self.condition(&at.cond, BOTH);
        visit::visit_expr_while(self, at);
    }

    fn visit_pat_guard(&mut self, at: &'ast syn::PatGuard) {
        self.condition(&at.guard, BOTH);
        visit::visit_pat_guard(self, at);
    }

    fn visit_expr_method_call(&mut self, at: &'ast syn::ExprMethodCall) {
        if at.method == "filter"
            && let Some(keeps) = at.args.first()
            && at.args.len() == 1
        {
            match keeps {
                Expr::Closure(closure) if !matches!(*closure.body, Expr::Block(_)) => {
                    self.condition(&closure.body, BOTH);
                }
                Expr::Closure(closure) => {
                    self.add(closure.body.span(), BOTH, |to| format!("{{ {to} }}"));
                }
                _ => self.add(keeps.span(), BOTH, |to| format!("|_| {to}")),
            }
        }
        visit::visit_expr_method_call(self, at);
    }

    fn visit_expr_binary(&mut self, at: &'ast syn::ExprBinary) {
        if matches!(at.op, BinOp::BitOrAssign(_) | BinOp::BitAndAssign(_)) {
            self.condition(&at.right, BOTH);
        }
        visit::visit_expr_binary(self, at);
    }

    /// A chain that no rule above has seen: the value of a `let`, an argument, what a closure returns.
    fn visit_expr(&mut self, at: &'ast Expr) {
        if joins(at).is_some() && !self.done.contains(&at.span().byte_range()) {
            self.condition(at, BOTH);
        }
        visit::visit_expr(self, at);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What is forced in `source`, all of its lines wanted: what stood there and what it is made.
    fn all(source: &str) -> Vec<(String, bool)> {
        let lines = 1..=source.lines().count();
        let forced = forced(source, &[lines]).expect("Rust");
        let was = |at: &Forced| source[at.bytes.clone()].to_owned();
        forced.iter().map(|at| (was(at), at.to)).collect()
    }

    /// `(text, both values)` as [`all`] gives it, `false` first.
    fn both(text: &str) -> [(String, bool); 2] {
        [false, true].map(|to| (text.to_owned(), to))
    }

    fn one(text: &str, to: bool) -> (String, bool) {
        (text.to_owned(), to)
    }

    #[test]
    fn should_force_a_condition_both_ways_when_it_decides_alone() {
        // given
        let places = [
            ("fn f() { if c.d(1) {} }", "c.d(1)"),
            ("fn f() { while !c {} }", "!c"),
            ("fn f() { match x { 1 if c => {} _ => {} } }", "c"),
            ("fn f() { x.filter(|y| y.z) }", "y.z"),
            ("fn f() { x.filter(is_z) }", "is_z"),
            ("fn f() { x |= y.z() }", "y.z()"),
            ("fn f() { x &= y }", "y"),
            ("fn f() -> bool { x.y() }", "x.y()"),
            ("impl T { fn f() -> bool { g(); x } }", "{ g(); x }"),
            ("trait T { fn f() -> bool { x } }", "x"),
            ("fn f() { if c\n  .d() {} }", "c\n  .d()"),
        ];
        for (source, condition) in places {
            // when
            let found = all(source);
            // then
            assert_eq!(found, both(condition), "{source}");
        }
    }

    #[test]
    fn should_force_each_operand_to_what_leaves_the_others_to_decide_when_they_are_joined() {
        // given
        let joined = [
            (
                "fn f() { let x = a && b; }",
                "a && b",
                vec![one("a", true), one("b", true)],
            ),
            (
                "fn f() { g(a || b) }",
                "a || b",
                vec![one("a", false), one("b", false)],
            ),
            (
                "fn f() { if a && (b || c) {} }",
                "a && (b || c)",
                vec![
                    one("a", true),
                    one("b || c", true),
                    one("b", false),
                    one("c", false),
                ],
            ),
            (
                "fn f() { if !(a && b) {} }",
                "!(a && b)",
                vec![one("a", true), one("b", true)],
            ),
        ];
        for (source, whole, operands) in joined {
            // when
            let mut found = all(source);
            // then
            let mut wanted = [both(whole).to_vec(), operands].concat();
            found.sort();
            wanted.sort();
            assert_eq!(found, wanted, "{source}");
        }
    }

    #[test]
    fn should_force_only_the_operands_when_a_chain_has_a_let() {
        // given
        let source = "fn f() { if let Some(x) = y && x.z && w {} if let Some(x) = y {} }";
        // when
        let found = all(source);
        // then
        assert_eq!(found, [one("x.z", false), one("x.z", true), one("w", true)]);
    }

    #[test]
    fn should_force_nothing_when_only_a_test_build_has_the_code_or_the_line_is_not_wanted() {
        // given
        let source = "#[cfg(test)]\nmod tests { fn f() -> bool { a } }\n#[test]\nfn g() { if a {} }\nfn h() { if a {} }\nfn i() {\n  if b\n    .c() {}\n}\n";
        // when
        let found = [Some(1..=4), Some(8..=8), Some(6..=6), None].map(|lines| {
            let forced = forced(source, lines.as_slice()).expect("Rust");
            forced.iter().map(|at| at.line).collect::<Vec<_>>()
        });
        // then
        assert_eq!(found, [vec![], vec![7, 7], vec![], vec![]]);
    }

    #[test]
    fn should_replace_only_the_condition_when_it_is_applied_after_other_characters() {
        // given
        let source = "fn f() {\n  g(\"żółw\");\n  if a.b\n    .c() { x.filter(is_y); }\n}\n";
        // when
        let forced = forced(source, std::slice::from_ref(&(3..=4))).expect("Rust");
        let applied: Vec<_> = forced.iter().filter_map(|at| at.applied(source)).collect();
        // then
        let with = |condition: &str, kept: &str| {
            format!("fn f() {{\n  g(\"żółw\");\n  if {condition} {{ x.filter({kept}); }}\n}}\n")
        };
        let was = "a.b\n    .c()";
        assert_eq!(
            applied,
            [
                with("false", "is_y"),
                with("true", "is_y"),
                with(was, "|_| false"),
                with(was, "|_| true")
            ]
        );
        assert_eq!(
            forced[0].describe("src/a.rs", source),
            "src/a.rs:3: `a.b .c()` made false"
        );
    }

    #[test]
    fn should_say_where_when_a_file_is_not_rust() {
        // given
        let source = "fn f() {}\nfn ();\n";
        // when
        let refused = forced(source, std::slice::from_ref(&(1..=2)));
        // then
        assert!(refused.is_err_and(|why| why.starts_with("line 2: ")));
    }
}
