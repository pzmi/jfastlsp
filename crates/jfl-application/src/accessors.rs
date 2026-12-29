//! The names of the methods that a code generator writes for a field: one place for the rule, so that what may implement a
//! method (`queries::generators`) and what a language's resolver asks of a type cannot disagree.

/// Whether a method that reads, sets or changes a field `field` may be named `name`, by the most that Lombok makes of it in
/// any version and by any setting.
///
/// By custom `get`, `is` or `set` stands before the field's name, whole or without its own `is`, whatever the field's type is. Before
/// Lombok 0.10 a field `hasTip`, `getTip` or `isTip` had its own name read it. With `styled`, where a style of naming may have
/// been asked for, the name is the field's, less a prefix that a setting names (`mArea`), after one of the three, `with` or
/// nothing, and may end in `By`.
///
/// The first letter may be in either case, and no version changes another. The case of one that is not ASCII is not worked
/// out: any first letter counts for it.
///
/// Pinned by: `accessors::tests::should_count_every_name_of_an_accessor_when_a_field_has_one`.
#[must_use]
pub fn may_be_accessor(name: &str, field: &str, styled: bool) -> bool {
    if !styled {
        let bare = field.strip_prefix("is");
        let of = |rest| {
            is_but_for_case(rest, field) || bare.is_some_and(|bare| is_but_for_case(rest, bare))
        };
        let starts = |verbs: [&str; 3]| verbs.map(|verb| name.strip_prefix(verb));
        let own = name == field && starts(["get", "has", "is"]).iter().any(Option::is_some);
        return own || starts(["get", "is", "set"]).into_iter().flatten().any(of);
    }
    let of = |rest: &str| {
        let mut tails = field.char_indices().filter_map(|(at, _)| field.get(at..));
        tails.any(|tail| is_but_for_case(rest, tail))
    };
    ["", "get", "is", "set", "with"]
        .iter()
        .filter_map(|verb| name.strip_prefix(verb))
        .any(|rest| of(rest) || rest.strip_suffix("By").is_some_and(of))
}

/// How the accessors of a field are named.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Naming {
    /// `get` and `set` before the field's name.
    Custom,
    /// The same of a primitive `boolean`: `is` in place of `get`, and the field's own `is` left out.
    OfBoolean,
    /// By the field's name alone.
    Fluent,
    /// `with` before the field's name, whatever its style is.
    With,
    /// The same of a primitive `boolean`: the field's own `is` left out.
    WithOfBoolean,
}

/// Whether Lombok 1.18.38 names the method that reads the field `field`, or `sets` it, `name`. Unlike [`may_be_accessor`] it is exact,
/// so it holds for that version, where no `lombok.config` says otherwise. The few letters with a title case of their own (`ǆ`)
/// have no name here.
///
/// Pinned by: `accessors::tests::should_know_the_one_name_of_an_accessor_when_its_naming_is_known`.
#[must_use]
pub fn is_accessor_of(name: &str, field: &str, naming: Naming, sets: bool) -> bool {
    !field.is_empty() && name == accessor_of(field, naming, sets)
}

/// The one name of the method that reads `field`, or `sets` it.
#[must_use]
pub fn accessor_of(field: &str, naming: Naming, sets: bool) -> String {
    let without_its_is = || {
        let bare = field.strip_prefix("is");
        let bare = bare.filter(|bare| bare.starts_with(|c: char| !c.is_lowercase()));
        bare.unwrap_or(field)
    };
    let (verb, field) = match naming {
        Naming::Fluent => return field.to_owned(),
        Naming::Custom => (if sets { "set" } else { "get" }, field),
        Naming::OfBoolean => (if sets { "set" } else { "is" }, without_its_is()),
        Naming::With => ("with", field),
        Naming::WithOfBoolean => ("with", without_its_is()),
    };
    let mut rest = field.chars();
    // Java's `toUpperCase` of one character leaves the ones that become two as they are.
    let first = rest.next().map(|first| {
        let mut upper = first.to_uppercase();
        match (upper.next(), upper.next()) {
            (Some(upper), None) => upper,
            _ => first,
        }
    });
    let start = verb.chars().chain(first);
    start.chain(rest).collect()
}

/// The names of the fields that a method `name` may be the accessor of by [`is_accessor_of`], so that they can be looked up. A field whose first
/// letter has no such way back from upper case (`\u{17f}`) is left out.
///
/// Pinned by: `accessors::tests::should_know_the_one_name_of_an_accessor_when_its_naming_is_known`.
pub fn fields_of_accessor(name: &str) -> impl Iterator<Item = String> + '_ {
    let after = |verb| {
        name.strip_prefix(verb)
            .filter(|rest: &&str| !rest.is_empty())
    };
    let by_custom = ["get", "is", "set", "with"].into_iter().filter_map(after);
    let of = |rest: &str| {
        let mut tail = rest.chars();
        let first: String = tail
            .next()
            .into_iter()
            .flat_map(char::to_lowercase)
            .collect();
        [first + tail.as_str(), rest.to_owned(), format!("is{rest}")]
    };
    core::iter::once(name.to_owned()).chain(by_custom.flat_map(of))
}

/// Whether a method that a class writes with the name `written` keeps Lombok 1.18.38 from writing the one that reads its field
/// `field`, or `sets` it, where both take as many arguments.
///
/// Lombok takes no notice of case, and for a `boolean` it looks for each name that its accessor may have: by `is` and by `get`,
/// with and without the field's own `is`. A `fluent` field counts as one, for its naming does not say its type.
///
/// Pinned by: `accessors::tests::should_count_what_keeps_lombok_from_writing_an_accessor_when_a_method_is_written`.
#[must_use]
pub fn stops_accessor(written: &str, field: &str, naming: Naming, sets: bool) -> bool {
    let verbs: &[&str] = match (naming, sets) {
        (Naming::Fluent, _) => &[""],
        (Naming::With | Naming::WithOfBoolean, _) => &["with"],
        (_, true) => &["set"],
        (Naming::OfBoolean, false) => &["get", "is"],
        (Naming::Custom, false) => &["get"],
    };
    verbs.iter().any(|verb| {
        let Some((start, rest)) = written.split_at_checked(verb.len()) else {
            return false;
        };
        start.eq_ignore_ascii_case(verb)
            && match naming {
                Naming::Custom | Naming::With => is_in_any_case(rest, field),
                Naming::OfBoolean | Naming::Fluent | Naming::WithOfBoolean => {
                    share_a_name(rest, field)
                }
            }
    })
}

/// Whether the accessors of two fields of a class may have one name: the fields' names are the same but for case and an `is` before them.
///
/// Pinned by: `accessors::tests::should_count_what_keeps_lombok_from_writing_an_accessor_when_a_method_is_written`.
#[must_use]
pub fn share_a_name(one: &str, other: &str) -> bool {
    [Some(one), without_is(one)]
        .into_iter()
        .flatten()
        .any(|one| {
            let mut names = [Some(other), without_is(other)].into_iter().flatten();
            names.any(|other| is_in_any_case(one, other))
        })
}

fn without_is(name: &str) -> Option<&str> {
    let (is, bare) = name.split_at_checked(2)?;
    is.eq_ignore_ascii_case("is").then_some(bare)
}

/// Whether two names are the same but for case.
fn is_in_any_case(one: &str, other: &str) -> bool {
    let folded = |name: &str| name.to_uppercase().to_lowercase();
    one == other || folded(one) == folded(other)
}

/// Whether two names are the same but for the case of their letters, with any first letter for one that is not ASCII.
fn is_but_for_case(one: &str, other: &str) -> bool {
    let (mut one, mut other) = (one.chars(), other.chars());
    let first = match (one.next(), other.next()) {
        (Some(a), Some(b)) => !a.is_ascii() || !b.is_ascii() || a.eq_ignore_ascii_case(&b),
        _ => false,
    };
    first && one.as_str().eq_ignore_ascii_case(other.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_know_the_one_name_of_an_accessor_when_its_naming_is_known() {
        // given: a field, its naming, and what Lombok 1.18.38 calls the methods that read and set it
        let cases = [
            ("total", Naming::Custom, "getTotal", "setTotal"),
            ("uShape", Naming::Custom, "getUShape", "setUShape"),
            ("URL", Naming::Custom, "getURL", "setURL"),
            ("isOld", Naming::Custom, "getIsOld", "setIsOld"),
            ("open", Naming::OfBoolean, "isOpen", "setOpen"),
            ("isDone", Naming::OfBoolean, "isDone", "setDone"),
            ("island", Naming::OfBoolean, "isIsland", "setIsland"),
            ("is", Naming::OfBoolean, "isIs", "setIs"),
            ("isOn", Naming::Fluent, "isOn", "isOn"),
            ("code", Naming::With, "withCode", "withCode"),
            ("isOn", Naming::With, "withIsOn", "withIsOn"),
            ("isOn", Naming::WithOfBoolean, "withOn", "withOn"),
        ];
        for (field, naming, reads, sets) in cases {
            // when
            let of =
                |name: &str| [false, true].map(|sets| is_accessor_of(name, field, naming, sets));
            // then
            assert_eq!(of(reads), [true, reads == sets], "{reads} of {field}");
            assert_eq!(of(sets), [reads == sets, true], "{sets} of {field}");
            assert_eq!(of("getTota"), [false, false], "{field}");
            for name in [reads, sets] {
                assert!(fields_of_accessor(name).any(|of| of == field), "{name}");
            }
        }
    }

    #[test]
    fn should_count_what_keeps_lombok_from_writing_an_accessor_when_a_method_is_written() {
        // given: a field, its naming, the methods that keep its getter or its setter from being written, and some that do not
        type Case<'a> = (&'a str, Naming, bool, &'a [&'a str], &'a [&'a str]);
        let cases: [Case<'_>; 6] = [
            (
                "code",
                Naming::Custom,
                false,
                &["getCode", "getcode", "GETCODE"],
                &["isCode", "setCode", "code", "get", "g\u{e9}"],
            ),
            (
                "code",
                Naming::Custom,
                true,
                &["setCode", "setCODE"],
                &["getCode", "setCodes", "code"],
            ),
            (
                "isOld",
                Naming::Custom,
                false,
                &["getIsOld"],
                &["getOld", "isOld"],
            ),
            (
                "on",
                Naming::OfBoolean,
                false,
                &["isOn", "getOn", "getIsOn", "ison"],
                &["on", "setOn", "isOnly"],
            ),
            (
                "isOn",
                Naming::OfBoolean,
                true,
                &["setOn", "setIsOn"],
                &["isOn", "getOn"],
            ),
            (
                "tri",
                Naming::Fluent,
                true,
                &["tri", "Tri"],
                &["getTri", "tr"],
            ),
        ];
        for (field, naming, sets, stop, pass) in cases {
            // when
            let of = |written: &str| stops_accessor(written, field, naming, sets);
            // then
            assert!(stop.iter().all(|name| of(name)), "{field}: {stop:?}");
            assert!(!pass.iter().any(|name| of(name)), "{field}: {pass:?}");
        }
        let share = [
            ("total", "toTal"),
            ("isOn", "on"),
            ("on", "IsOn"),
            ("isOn", "isOn"),
        ];
        assert!(share.iter().all(|(one, other)| share_a_name(one, other)));
        assert!(!share_a_name("total", "totals") && !share_a_name("is", "on"));
    }

    #[test]
    fn should_count_every_name_of_an_accessor_when_a_field_has_one() {
        // given: a field, the names that it may have by custom, those that a style adds, and some that are none
        type Case<'a> = (&'a str, &'a [&'a str], &'a [&'a str], &'a [&'a str]);
        let cases: [Case<'_>; 9] = [
            (
                "code",
                &["getCode", "isCode", "setCode", "getcode"],
                &["code", "ode", "getOde", "setE", "withCode", "codeBy"],
                &["get", "getCodes", "hasCode", "CodeGet", "co", "getCod"],
            ),
            (
                "mArea",
                &["getMArea", "getmArea", "setMArea"],
                &["getArea", "area", "withArea", "withAreaBy"],
                &["getWidth", "getAreas", "hasArea", "By"],
            ),
            (
                "isOn",
                &["isOn", "getOn", "setOn", "isIsOn", "getIsOn", "setIsOn"],
                &["on", "n"],
                &["getO", "hasOn"],
            ),
            ("on", &["isOn", "getOn"], &["on"], &["isOnly", "no"]),
            (
                "is",
                &["isIs", "getIs", "setIs", "is"],
                &["getS", "s"],
                &["get", "set"],
            ),
            (
                "hasTip",
                &["hasTip", "getHasTip"],
                &["tip", "getTip"],
                &["isTi"],
            ),
            (
                "getTip",
                &["getTip", "getGetTip"],
                &["tip", "isTip"],
                &["setTi"],
            ),
            (
                "\u{1c6}x",
                &["get\u{1c5}x", "get\u{1c4}x", "getAx"],
                &["x", "getX"],
                &["get\u{1c5}yz"],
            ),
            ("\u{131}d", &["getId", "getid"], &["d", "Id"], &["getIt"]),
        ];
        for (field, custom, styled, none) in cases {
            for (names, may) in [
                (custom, [true, true]),
                (styled, [false, true]),
                (none, [false, false]),
            ] {
                for name in names {
                    // when
                    let said = [false, true].map(|styled| may_be_accessor(name, field, styled));
                    // then
                    assert_eq!(said, may, "{name} of {field}");
                }
            }
        }
    }
}
