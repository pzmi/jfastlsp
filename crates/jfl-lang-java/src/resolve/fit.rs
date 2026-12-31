//! Whether a use may be of the declarations that are offered as its likely definition: by what the cached JARs say of
//! the library types above (PROJ-11, [`super::library`]), and by the arguments of a call (PREC-18).
//!
//! Asked only where a type that is not read may have a method of the name: one above the class, one that a static import
//! names, or an anonymous class around the call, whose methods and supertypes no summary holds. A call that fits none of
//! the methods of the view may then be of that type's. Where every such type is read there is no other method to be
//! meant, and the methods are offered while the call is still being written.
//!
//! **What does not fit** (JLS 15.12.2): a number of arguments that the method does not take, or an argument that is one
//! literal alone, given to a parameter whose written type takes no such literal: a primitive that it is not widened to,
//! or a class whose name is none of the literal's own type and of what that extends. **Whatever is not known fits**:
//! every other argument, a parameter of a type variable, a signature or a text that cannot be followed. It decides what
//! is offered and never what is proved.
//!
//! Pinned by: `resolve::fit::tests` and `jfl-composition`'s
//! `tests/definitions/unfit.rs::should_offer_no_method_when_the_call_fits_none_and_an_unread_type_is_above`.

use jfl_application::library_names::LibraryNames;
use jfl_application::queries::snapshot::{Hit, Outcome, Unproved};
use jfl_domain::{DeclKind, RefShape, ReferenceSite};

use super::Resolver;
use super::library::Held;
use crate::scan;

/// An argument that is one literal alone, a number with its sign.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Literal {
    Text,
    Character,
    Boolean,
    Int,
    Long,
    Float,
    Double,
    Null,
}

impl Resolver<'_, '_> {
    /// Whether the use at `site` of `file` may be of one of the declarations that `outcome` offers; `true` for
    /// everything that is not asked: another shape, or an outcome that no type left unread may add to.
    ///
    /// Where a cached JAR has the name in a type above, they are not meant. Where all of those types are known and none
    /// has it, no other can be meant. Else a call's arguments tell.
    pub(crate) fn may_fit(
        &self,
        libraries: &LibraryNames,
        (file, text): (u32, &str),
        site: &ReferenceSite,
        outcome: &Outcome,
    ) -> bool {
        let hits = match outcome {
            Outcome::Overloads {
                all, outside: true, ..
            }
            | Outcome::Unproved(all, Unproved::Supertype) => all,
            _ => return true,
        };
        if hits.is_empty() {
            return true;
        }
        self.fits(
            self.held(libraries, (file, text), site, hits),
            text,
            site,
            hits,
        )
    }

    /// Whether the use at `site` may be of one of `hits`, where a type above them that no file declares is `held` to have the
    /// name or not ([`Resolver::may_fit`]).
    pub(super) fn fits(&self, held: Held, text: &str, site: &ReferenceSite, hits: &[Hit]) -> bool {
        match held {
            Held::Has => return false,
            Held::Lacks => return true,
            Held::Unknown => {}
        }
        if !matches!(site.shape, RefShape::Call | RefShape::QualifiedCall) {
            return true;
        }
        let end = usize::try_from(site.range.end().get()).unwrap_or(usize::MAX);
        // A comma between type arguments is read as one between arguments: the extractor's count tells.
        let given = arguments(text, end)
            .filter(|given| given.len() == usize::from(site.arity.0))
            .unwrap_or_default();
        let given: Vec<Option<Literal>> = given.into_iter().map(literal).collect();
        hits.iter()
            .any(|&hit| self.takes(hit, site.arity.0, &given))
    }

    /// Whether the method `hit` may take `arity` arguments, of which `given` are read.
    fn takes(&self, hit: Hit, arity: u8, given: &[Option<Literal>]) -> bool {
        let Some((summary, method)) = self
            .file(hit.file)
            .zip(self.decl(hit))
            .map(|(file, method)| (&file.summary, method))
            .filter(|(_, method)| method.kind == DeclKind::Method)
        else {
            return true;
        };
        if !self.applicable(hit, arity) {
            return false;
        }
        let Some(written) =
            scan::written_parameters(summary.str(method.signature), summary.str(method.name))
        else {
            return true;
        };
        let around = self.types_around(hit.file, method.parent);
        let variable = |name: &str| {
            let of_type = |&decl: &_| {
                summary.declaration(decl).is_none_or(|d| {
                    scan::declares_type_parameter(
                        summary.str(d.signature),
                        summary.str(d.name),
                        d.kind,
                        name,
                    )
                })
            };
            scan::declares_type_parameter(
                summary.str(method.signature),
                summary.str(method.name),
                method.kind,
                name,
            ) || around.iter().any(of_type)
        };
        given.iter().enumerate().all(|(at, given)| {
            given.is_none_or(|given| {
                parameter_takes(&written.types, at, usize::from(arity), given, &variable)
            })
        })
    }
}

/// Whether the parameter for the argument `at` of `count` may take the literal `given`.
fn parameter_takes(
    types: &[String],
    at: usize,
    count: usize,
    given: Literal,
    variable: &dyn Fn(&str) -> bool,
) -> bool {
    let last = types.len().saturating_sub(1);
    let Some(written) = types.get(at.min(last)) else {
        return true;
    };
    match written.strip_suffix("...") {
        // One element of several, or the array itself.
        Some(element) if at >= last => {
            type_takes(element, given, variable) || count == types.len() && given == Literal::Null
        }
        _ => type_takes(written, given, variable),
    }
}

/// Whether a parameter of the type `written` may take the literal `given` (JLS 5.3): by itself, widened or boxed. A
/// constant is not narrowed for a call, so `byte`, `short` and their boxes take none.
///
/// Held against javac 21 for every literal and 38 types, 2026-12-29: `tests::should_take_a_literal_when_the_type_may_hold_it` has the
/// kinds of them.
fn type_takes(written: &str, given: Literal, variable: &dyn Fn(&str) -> bool) -> bool {
    use Literal::{Boolean, Character, Double, Float, Int, Long, Null, Text};
    if written.ends_with("[]") {
        return given == Null;
    }
    let primitive = match written {
        "byte" | "short" => Some(false),
        "char" => Some(given == Character),
        "int" => Some(matches!(given, Int | Character)),
        "long" => Some(matches!(given, Int | Character | Long)),
        "float" => Some(matches!(given, Int | Character | Long | Float)),
        "double" => Some(matches!(given, Int | Character | Long | Float | Double)),
        "boolean" => Some(given == Boolean),
        _ => None,
    };
    if let Some(takes) = primitive {
        return takes;
    }
    let (name, arguments) = written.split_once('<').unwrap_or((written, ">"));
    if given == Null || !arguments.ends_with('>') || variable(name) {
        return true;
    }
    let simple = name.rsplit('.').next().unwrap_or(name);
    // The literals' types are final, and these are all that they extend, by the name alone: another class of the
    // same name is taken too.
    match simple {
        "Object" | "Comparable" | "Serializable" | "Constable" => true,
        "ConstantDesc" => !matches!(given, Boolean | Character),
        "Number" => matches!(given, Int | Long | Float | Double),
        "String" | "CharSequence" => given == Text,
        "Character" => given == Character,
        "Boolean" => given == Boolean,
        "Integer" => given == Int,
        "Long" => given == Long,
        "Float" => given == Float,
        "Double" => given == Double,
        _ => false,
    }
}

/// The arguments of the call whose name ends at `end`, as written; `None` where the text cannot be followed. A comma
/// between type arguments parts too.
fn arguments(text: &str, end: usize) -> Option<Vec<&str>> {
    let bytes = text.as_bytes();
    let mut at = past_comments(text, end)?;
    if bytes.get(at) != Some(&b'(') {
        return None;
    }
    at = at.checked_add(1)?;
    let mut from = at;
    let mut depth = 0_usize;
    let mut given = Vec::new();
    loop {
        at = past_comments(text, at)?;
        let next = at.checked_add(1)?;
        at = match bytes.get(at)? {
            b'"' => scan::skip_string(text, at)?,
            b'\'' => scan::skip_char(bytes, at)?,
            // A Unicode escape may spell any of these.
            b'\\' => return None,
            b'(' | b'[' | b'{' => {
                depth = depth.checked_add(1)?;
                next
            }
            b')' if depth == 0 => {
                let last = text.get(from..at)?;
                if !given.is_empty() || past_comments(text, from)? != at {
                    given.push(last);
                }
                return Some(given);
            }
            b')' | b']' | b'}' => {
                depth = depth.checked_sub(1)?;
                next
            }
            b',' if depth == 0 => {
                given.push(text.get(from..at)?);
                from = next;
                next
            }
            _ => next,
        };
    }
}

/// Past the white space and the comments at `at`; `None` where a comment does not end.
fn past_comments(text: &str, mut at: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    loop {
        let rest = bytes.get(at..)?;
        let space = rest.iter().take_while(|b| b.is_ascii_whitespace()).count();
        at = at.checked_add(space)?;
        let rest = rest.get(space..)?;
        let length = if rest.starts_with(b"//") {
            rest.iter().take_while(|&&b| b != b'\n').count()
        } else if rest.starts_with(b"/*") {
            let body = rest.get(2..)?;
            let end = body.windows(2).position(|pair| pair == b"*/")?;
            end.checked_add(4)?
        } else {
            return Some(at);
        };
        at = at.checked_add(length)?;
    }
}

/// The literal that `argument` is, if it is one alone.
fn literal(argument: &str) -> Option<Literal> {
    let argument = argument.get(past_comments(argument, 0)?..)?.trim_end();
    match argument {
        "true" | "false" => return Some(Literal::Boolean),
        "null" => return Some(Literal::Null),
        _ => {}
    }
    match argument.as_bytes().first()? {
        b'"' => (scan::skip_string(argument, 0)? == argument.len()).then_some(Literal::Text),
        b'\'' => (scan::skip_char(argument.as_bytes(), 0)? == argument.len())
            .then_some(Literal::Character),
        b'+' | b'-' => number(argument.get(1..)?.trim_start()),
        _ => number(argument),
    }
}

/// The type of the number that `text` is, if it is one without a sign.
fn number(text: &str) -> Option<Literal> {
    let mut start = text.bytes();
    let first = start.next()?;
    let digit =
        first.is_ascii_digit() || first == b'.' && start.next().is_some_and(|b| b.is_ascii_digit());
    if !digit {
        return None;
    }
    let text = text.to_ascii_lowercase();
    let hexadecimal = text.starts_with("0x");
    let exponent = if hexadecimal { b'p' } else { b'e' };
    let mut before = 0;
    for b in text.bytes() {
        let sign = matches!(b, b'+' | b'-') && before == exponent;
        if !sign && !b.is_ascii_alphanumeric() && b != b'_' && b != b'.' {
            return None;
        }
        before = b;
    }
    let floating = text.contains('.') || text.bytes().any(|b| b == exponent);
    Some(match before {
        b'l' => Literal::Long,
        // Digits of a hexadecimal number, unless it has an exponent.
        b'f' if !hexadecimal || floating => Literal::Float,
        b'd' if !hexadecimal || floating => Literal::Double,
        _ if floating => Literal::Double,
        _ => Literal::Int,
    })
}

#[cfg(test)]
mod tests {
    use super::{Literal, arguments, literal, parameter_takes, type_takes};

    #[test]
    fn should_part_the_arguments_when_literals_comments_and_brackets_hold_commas() {
        // given
        let cases = [
            ("f()", Some(vec![])),
            ("f(/* a, b */)", Some(vec![])),
            ("f (1, \"a,)\", ',')", Some(vec!["1", " \"a,)\"", " ','"])),
            (
                "f/* ( */(g(1, 2), new int[] {3, 4})",
                Some(vec!["g(1, 2)", " new int[] {3, 4}"]),
            ),
            ("f(1 // one, two)\n)", Some(vec!["1 // one, two)\n"])),
            (
                "f(\"\"\"\n  a, \"b\")\n  \"\"\", 1)",
                Some(vec!["\"\"\"\n  a, \"b\")\n  \"\"\"", " 1"]),
            ),
            // Not told from a comma between arguments: the count is then another than the extractor's.
            ("f(new M<A, B>())", Some(vec!["new M<A", " B>()"])),
            ("f(\\u0031)", None),
            ("f(1", None),
            ("f(/* 1)", None),
            ("f::g", None),
        ];
        for (text, expected) in cases {
            // when
            let given = arguments(text, 1);
            // then
            assert_eq!(given, expected, "{text}");
        }
    }

    #[test]
    fn should_name_a_literal_only_when_it_is_the_whole_argument() {
        // given
        let cases = [
            ("\"a\"", Some(Literal::Text)),
            (" /* text */ \"\"\"\n a\"\"\" ", Some(Literal::Text)),
            ("\"a\" + b", None),
            ("\"a\".length()", None),
            ("'\\''", Some(Literal::Character)),
            ("true", Some(Literal::Boolean)),
            ("null", Some(Literal::Null)),
            ("- 1", Some(Literal::Int)),
            ("0x1f", Some(Literal::Int)),
            ("0b10", Some(Literal::Int)),
            ("1_000L", Some(Literal::Long)),
            ("0xdL", Some(Literal::Long)),
            ("1f", Some(Literal::Float)),
            ("0x1p-3f", Some(Literal::Float)),
            (".5", Some(Literal::Double)),
            ("1e-5", Some(Literal::Double)),
            ("1d", Some(Literal::Double)),
            ("1 + 2", None),
            ("0x1e-5", None),
            ("1 /* one */", None),
            ("-x", None),
            ("(1)", None),
            ("nullable", None),
            ("x", None),
            ("", None),
        ];
        for (argument, expected) in cases {
            // when
            let found = literal(argument);
            // then
            assert_eq!(found, expected, "{argument}");
        }
    }

    #[test]
    fn should_take_a_literal_when_the_type_may_hold_it() {
        use Literal::{Boolean, Character, Double, Float, Int, Long, Null, Text};
        // given
        let all = [Text, Character, Boolean, Int, Long, Float, Double, Null];
        let cases: [(&str, &[Literal]); 25] = [
            ("byte", &[]),
            ("short", &[]),
            ("char", &[Character]),
            ("int", &[Character, Int]),
            ("long", &[Character, Int, Long]),
            ("float", &[Character, Int, Long, Float]),
            ("double", &[Character, Int, Long, Float, Double]),
            ("boolean", &[Boolean]),
            ("Object", &all),
            ("java.lang.Object", &all),
            ("java.io.Serializable", &all),
            ("Comparable<?>", &all),
            ("T", &all),
            ("Constable", &all),
            ("ConstantDesc", &[Text, Int, Long, Float, Double, Null]),
            ("Number", &[Int, Long, Float, Double, Null]),
            ("String", &[Text, Null]),
            ("CharSequence", &[Text, Null]),
            ("Integer", &[Int, Null]),
            ("Long", &[Long, Null]),
            ("Short", &[Null]),
            ("Map<K,V>.Entry", &all),
            ("StackTraceElement", &[Null]),
            ("Class<T>", &[Null]),
            ("String[]", &[Null]),
        ];
        for (written, expected) in cases {
            // when
            let taken: Vec<Literal> = all
                .into_iter()
                .filter(|&given| type_takes(written, given, &|name| name == "T"))
                .collect();
            // then
            assert_eq!(taken, expected, "{written}");
        }
    }

    #[test]
    fn should_take_an_element_or_the_array_when_the_last_parameter_is_of_variable_arity() {
        // given
        let types = ["String".to_owned(), "int...".to_owned()];
        let takes = |at, count, given| parameter_takes(&types, at, count, given, &|_| false);
        // when
        let element = [takes(1, 2, Literal::Int), takes(2, 3, Literal::Int)];
        let other = [takes(1, 2, Literal::Text), takes(2, 3, Literal::Text)];
        let null = [takes(1, 2, Literal::Null), takes(1, 3, Literal::Null)];
        // then
        assert_eq!(element, [true, true]);
        assert_eq!(other, [false, false]);
        assert_eq!(null, [true, false]);
    }
}
