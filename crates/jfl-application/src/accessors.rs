//! The names of the methods that a code generator writes for a field: one place for the rule, so that what may implement a
//! method (`queries::generators`) and what a language's resolver asks of a type cannot disagree.

/// Whether a method that reads, sets or changes a field `field` may be named `name`, by the most that Lombok makes of it in
/// any version and by any setting. The name is the field's, less a prefix that a setting names (`mArea`), after `get`, `is`,
/// `set`, `with` or nothing, and may end in `By`.
///
/// The first letter may be in either case, and no version changes another. The case of one that is not ASCII is not worked
/// out: any first letter counts for it.
///
/// Pinned by: `accessors::tests::should_count_every_name_of_an_accessor_when_a_field_has_one`.
#[must_use]
pub fn may_be_accessor(name: &str, field: &str) -> bool {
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
        // given: a field, names that its accessors may have, and names that they may not
        let cases: [(&str, &[&str], &[&str]); 5] = [
            (
                "mArea",
                &[
                    "getArea",
                    "setMArea",
                    "getmArea",
                    "area",
                    "withArea",
                    "withAreaBy",
                ],
                &["get", "getWidth", "getAreas", "hasArea", "By"],
            ),
            ("isOpen", &["isOpen", "getOpen", "setIsOpen"], &["getOpe"]),
            ("on", &["isOn", "on"], &["isOnly", "no"]),
            (
                "\u{1c6}x",
                &["get\u{1c5}x", "get\u{1c4}x", "getX"],
                &["get\u{1c5}yz"],
            ),
            ("\u{131}d", &["getId", "getid"], &["getIt"]),
        ];
        for (field, names, others) in cases {
            for (listed, may) in [(names, true), (others, false)] {
                for name in listed {
                    // when
                    let said = may_be_accessor(name, field);
                    // then
                    assert_eq!(said, may, "{name} of {field}");
                }
            }
        }
    }
}
