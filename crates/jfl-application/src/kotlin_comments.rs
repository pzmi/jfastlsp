//! Where a Kotlin file's comments are, told by what its lexer does: a `//` in a string is none, and a quote in a
//! comment opens no string. A word in a comment names nothing. Outside a string Kotlin translates no escape, so
//! `\u002a/` ends no comment, as it does in Java and Groovy 2.5.
//!
//! **Doubt is `None`**, and then every word counts: a string or a quoted name without its end, a string whose `$`
//! means something else (`$$"…"`), a script's `#!`.

use core::ops::Range;

/// What the text is inside of, innermost last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Inside {
    /// `"…"`
    Line,
    /// `"""…"""`
    Raw,
    /// `${…}` in either, or `{…}` in that.
    Braces,
}

/// Each comment of `text`, in order, or `None` for a doubt.
///
/// Pinned by: this module's tests.
pub(crate) fn comments(text: &str) -> Option<Vec<Range<usize>>> {
    if text.starts_with("#!") || text.starts_with("\u{feff}#!") {
        return None;
    }
    let mut found = Vec::new();
    let mut inside: Vec<Inside> = Vec::new();
    let mut rest = text;
    let mut dollar = false;
    while let Some(first) = rest.chars().next() {
        let at = text.len().checked_sub(rest.len())?;
        let after_dollar = core::mem::replace(&mut dollar, false);
        rest = match (inside.last(), first) {
            (Some(Inside::Line), '\n' | '\r') => return None,
            (Some(Inside::Line), '\\') => {
                let escaped = rest.strip_prefix('\\')?;
                if escaped.starts_with(['\n', '\r']) {
                    return None;
                }
                skip(escaped, 1)?
            }
            (Some(Inside::Line), '"') => {
                inside.pop();
                skip(rest, 1)?
            }
            (Some(Inside::Raw), '"') => {
                let after = rest.trim_start_matches('"');
                if rest.starts_with("\"\"\"") {
                    inside.pop();
                }
                after
            }
            (Some(Inside::Line | Inside::Raw), '$') => {
                let after = skip(rest, 1)?;
                if let Some(code) = after.strip_prefix('{') {
                    inside.push(Inside::Braces);
                    code
                } else if after.starts_with('`') {
                    quoted(after, '`')?
                } else {
                    after
                }
            }
            (Some(Inside::Line | Inside::Raw), _) => skip(rest, 1)?,
            (_, '"') if after_dollar => return None,
            (_, '"') => {
                if let Some(raw) = rest.strip_prefix("\"\"\"") {
                    inside.push(Inside::Raw);
                    raw
                } else {
                    inside.push(Inside::Line);
                    skip(rest, 1)?
                }
            }
            (_, '\'' | '`') => quoted(rest, first)?,
            (Some(Inside::Braces), '{') => {
                inside.push(Inside::Braces);
                skip(rest, 1)?
            }
            (Some(Inside::Braces), '}') => {
                inside.pop();
                skip(rest, 1)?
            }
            (_, '/') if rest.starts_with("//") => {
                let end = rest.find(['\n', '\r']).unwrap_or(rest.len());
                let after = rest.get(end..)?;
                found.push(at..text.len().checked_sub(after.len())?);
                after
            }
            (_, '/') if rest.starts_with("/*") => {
                let after = block(rest)?;
                found.push(at..text.len().checked_sub(after.len())?);
                after
            }
            _ => {
                dollar = first == '$';
                skip(rest, 1)?
            }
        };
    }
    inside.is_empty().then_some(found)
}

fn skip(text: &str, chars: usize) -> Option<&str> {
    let mut text_after = text.chars();
    for _ in 0..chars {
        text_after.next()?;
    }
    Some(text_after.as_str())
}

/// What is after the quoted name or character that `text` starts with.
fn quoted(text: &str, quote: char) -> Option<&str> {
    let name = text.strip_prefix(quote)?;
    if name.starts_with(quote) {
        return None;
    }
    let mut chars = name.chars();
    loop {
        match chars.next()? {
            '\n' | '\r' => return None,
            '\\' if quote == '\'' => {
                chars.next().filter(|c| !matches!(c, '\n' | '\r'))?;
            }
            c if c == quote => return Some(chars.as_str()),
            _ => {}
        }
    }
}

/// What is after the comment that `text` starts with; they nest.
fn block(text: &str) -> Option<&str> {
    let mut rest = text.strip_prefix("/*")?;
    let mut depth = 1_usize;
    while depth > 0 {
        let at = rest.find(['*', '/'])?;
        rest = rest.get(at..)?;
        if let Some(after) = rest.strip_prefix("*/") {
            depth = depth.checked_sub(1)?;
            rest = after;
        } else if let Some(after) = rest.strip_prefix("/*") {
            depth = depth.checked_add(1)?;
            rest = after;
        } else {
            rest = skip(rest, 1)?;
        }
    }
    Some(rest)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each comment of `text`.
    fn found(text: &str) -> Option<Vec<&str>> {
        comments(text).map(|found| found.into_iter().filter_map(|c| text.get(c)).collect())
    }

    #[test]
    fn should_find_each_comment_when_the_text_has_strings_and_names_that_look_like_one() {
        // given: compared with Kotlin 2.0.21's own lexer, as many generated texts were (IDX-52's card)
        let cases: [(&str, &[&str]); 31] = [
            ("a // b\nc", &["// b"]),
            ("a // b\r\nc // d", &["// b", "// d"]),
            ("a // b\rc", &["// b"]),
            ("a /* b */ c", &["/* b */"]),
            ("/** a [B] */ class C", &["/** a [B] */"]),
            // nested
            ("/* a /* b */ c */ d", &["/* a /* b */ c */"]),
            ("/*/* a */*/ b", &["/*/* a */*/"]),
            ("/**/ a /***/ b", &["/**/", "/***/"]),
            // one kind inside the other
            ("// a /* b\nc", &["// a /* b"]),
            ("/* // */ a", &["/* // */"]),
            // a quote in a comment opens nothing
            ("// it's \"\na // b", &["// it's \"", "// b"]),
            ("/* \" */ a /* ` */", &["/* \" */", "/* ` */"]),
            // no comment
            ("a / b * c", &[]),
            (r#""http://a""#, &[]),
            (r#""/*" + a + "*/""#, &[]),
            (r#""\"//" // a"#, &["// a"]),
            (r#""\\" // a"#, &["// a"]),
            // a raw string: a backslash is nothing there, and its last quotes may be its own
            ("\"\"\"/* \n // \"\"\" // a", &["// a"]),
            (r#""""\""" // a"#, &["// a"]),
            (r#""""a"""" // a"#, &["// a"]),
            (r#"""""a" // """ // b"#, &["// b"]),
            // a template is code, with comments and strings of its own
            (r#""${ /* a */ b }//""#, &["/* a */"]),
            (r#""${f("//") { "}" }}/*" // a"#, &["// a"]),
            (r#""""${"//"}/*""" // a"#, &["// a"]),
            (r#""$a//$`b"//`" // c"#, &["// c"]),
            // an escape is text, but in a string
            (r"/* a \u002a/ b */ c", &[r"/* a \u002a/ b */"]),
            (r"\u002f/ a // b", &["// b"]),
            (r"a \u002f\u002f b /\u002a c", &[]),
            (r#""\u0022 // a" // b"#, &["// b"]),
            // a character, a quoted name
            (r"'\'' + '/' + '\\' // a", &["// a"]),
            ("'\"' /* a */ + `b // \"` // c", &["/* a */", "// c"]),
        ];
        // when
        let wrong: Vec<_> = cases
            .into_iter()
            .filter(|(text, want)| found(text).as_deref() != Some(want))
            .map(|(text, _)| (text, found(text)))
            .collect();
        // then
        assert_eq!(wrong, Vec::new());
    }

    #[test]
    fn should_say_nothing_when_the_text_has_no_end_of_what_it_opens() {
        // given
        let texts = [
            "a /* b",
            "/* a /* b */ c",
            "/*/",
            "\"a\n // b\"",
            "\"a // b",
            "\"a\\\n // b\"",
            "\"\"\"a\" // b",
            "\"${a // b\"",
            "`a\n // b",
            "``a // b",
            "'a // b",
            "'\\",
            // the dollars say how many a template needs
            "$$\"\"\"${ // \"\"\"",
            "$$\"\"\"a\"\"\" // b",
            // a script
            "#!/* a\nb",
            "#!/bin/a\nb // c",
            "\u{feff}#!/* a\nb",
        ];
        // when
        let told: Vec<_> = texts
            .into_iter()
            .filter(|t| comments(t).is_some())
            .collect();
        // then
        assert_eq!(told, Vec::<&str>::new());
    }
}
