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
