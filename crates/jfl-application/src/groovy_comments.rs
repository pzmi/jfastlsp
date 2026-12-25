//! Where a Groovy file's comments are, told by what its lexer does up to the first place where that is in doubt. A word in
//! a comment does nothing (IDX-62).
//!
//! **A doubt ends the search:** what is after it is no comment here, so every word there counts. Doubts are a `/` that opens no
//! comment (a slashy string or a division) and `$/`; a `#` (Groovy 3 takes a `#!` after blanks, too); a string without its end; a
//! backslash in one before anything but an escape that every version has, since Groovy then reads `'''` as an empty string
//! and a quote; a fourth quote after three, which the versions read differently; a `$` that starts no name and no `${`; a closing
//! bracket that is not the last opened one's. One inside a string is a doubt from the start of the outermost open string, since
//! that may be none. A file with a `\u` is in doubt from its start: Groovy 2.5 reads one before anything else.
//!
//! A comment in a string's `${…}` is one. A newline in the braces of a one-line string is one for Groovy 3 and later, and 2.5
//! refuses the file.

use core::ops::Range;

/// What is open, innermost last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Open {
    /// A bracket, by the one that closes it.
    Bracket(char),
    /// A string, by its quote, and whether three of them end it.
    Text(char, bool),
}

/// The comments of `text`, in order, that are before the first doubt. Linear in `text`, and what is open is kept in a list no
/// longer than it.
///
/// Pinned by: this module's tests.
pub(crate) fn comments(text: &str) -> Vec<Range<usize>> {
    if text.contains("\\u") {
        return Vec::new();
    }
    let mut lexer = Lexer {
        text,
        found: Vec::new(),
        open: Vec::new(),
        outermost: None,
    };
    let mut at = 0_usize;
    let doubt = loop {
        let Some(rest) = text.get(at..).filter(|rest| !rest.is_empty()) else {
            break None;
        };
        match lexer.step(at, rest) {
            Some(length) => at = at.saturating_add(length),
            None => break Some(at),
        }
    };
    // A string that is open at the end, or around the doubt, may be none.
    let string = lexer.outermost.map(|(start, _)| start);
    let end = string.or(doubt).unwrap_or(text.len());
    lexer.found.retain(|comment| comment.end <= end);
    lexer.found
}

struct Lexer<'t> {
    text: &'t str,
    found: Vec<Range<usize>>,
    open: Vec<Open>,
    /// Where the outermost open string starts, and how much is open around it.
    outermost: Option<(usize, usize)>,
}

impl Lexer<'_> {
    /// How many bytes the next piece of the text has, which is at `at` and starts `rest`; `None` for a doubt.
    fn step(&mut self, at: usize, rest: &str) -> Option<usize> {
        let first = rest.chars().next()?;
        if let Some(&Open::Text(quote, three)) = self.open.last() {
            return self.in_text(rest, first, quote, three);
        }
        match first {
            '/' if rest.starts_with("//") => {
                let length = rest.find(['\n', '\r']).unwrap_or(rest.len());
                self.comment(at, length)
            }
            '/' if rest.starts_with("/*") => {
                let length = rest.get(2..)?.find("*/")?.checked_add(4)?;
                self.comment(at, length)
            }
            '/' | '#' => None,
            '$' if rest.starts_with("$/") => None,
            '\'' | '"' => {
                let three = is_three(rest, first);
                self.outermost.get_or_insert((at, self.open.len()));
                self.open.push(Open::Text(first, three));
                Some(if three { 3 } else { 1 })
            }
            '(' | '[' | '{' => {
                let end = match first {
                    '(' => ')',
                    '[' => ']',
                    _ => '}',
                };
                self.open.push(Open::Bracket(end));
                Some(1)
            }
            ')' | ']' | '}' => (self.open.pop()? == Open::Bracket(first)).then_some(1),
            _ => Some(first.len_utf8()),
        }
    }

    /// The same inside a string.
    fn in_text(&mut self, rest: &str, first: char, quote: char, three: bool) -> Option<usize> {
        match first {
            '\\' => {
                let escaped = rest.chars().nth(1)?;
                "btnfr\"'\\$\n\r".contains(escaped).then_some(2)
            }
            '\n' | '\r' if !three => None,
            '$' if quote == '"' => {
                let after = rest.get(1..)?;
                if after.starts_with('{') {
                    self.open.push(Open::Bracket('}'));
                    return Some(2);
                }
                after
                    .starts_with(|c: char| c.is_alphabetic() || c == '_')
                    .then_some(1)
            }
            c if c == quote && !three => self.close(1),
            c if c == quote && is_three(rest, quote) => {
                let fourth = rest.get(3..)?.starts_with(quote);
                if fourth { None } else { self.close(3) }
            }
            _ => Some(first.len_utf8()),
        }
    }

    fn close(&mut self, length: usize) -> Option<usize> {
        self.open.pop()?;
        let around = self.open.len();
        self.outermost = self.outermost.filter(|(_, depth)| *depth != around);
        Some(length)
    }

    fn comment(&mut self, at: usize, length: usize) -> Option<usize> {
        debug_assert!(self.text.is_char_boundary(at), "{at}");
        self.found.push(at..at.checked_add(length)?);
        Some(length)
    }
}

/// Whether `text` starts with three of `quote`.
fn is_three(text: &str, quote: char) -> bool {
    text.chars().take_while(|c| *c == quote).take(3).count() == 3
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each comment of `text`.
    fn found(text: &str) -> Vec<&str> {
        let found = comments(text).into_iter();
        found.filter_map(|comment| text.get(comment)).collect()
    }

    /// Those of `cases` where something else is found than is wanted, with what is.
    fn wrong<'t>(cases: &[(&'t str, &[&str])]) -> Vec<(&'t str, Vec<&'t str>)> {
        cases
            .iter()
            .filter(|(text, want)| found(text) != *want)
            .map(|(text, _)| (*text, found(text)))
            .collect()
    }

    #[test]
    fn should_find_each_comment_when_nothing_before_it_is_in_doubt() {
        // given
        let cases: [(&str, &[&str]); 28] = [
            ("a // b\nc", &["// b"]),
            ("a // b\r\nc // d", &["// b", "// d"]),
            ("a // b\rc", &["// b"]),
            // neither a backslash nor another line's end carries one on or ends it
            ("a // b \\\nc", &["// b \\"]),
            (
                "a // b\u{c}c\u{85}d\u{2028}e\nf",
                &["// b\u{c}c\u{85}d\u{2028}e"],
            ),
            ("/// a\nb", &["/// a"]),
            // they do not nest
            ("/* a /* b */ c /* d */", &["/* a /* b */", "/* d */"]),
            ("/*/ a */ b", &["/*/ a */"]),
            ("/**/ a /***/ b", &["/**/", "/***/"]),
            ("// a /* b\nc", &["// a /* b"]),
            ("/* // */ a", &["/* // */"]),
            // a quote in a comment opens nothing
            ("// it's \"\na // b", &["// it's \"", "// b"]),
            ("/* \" */ a /* ''' */", &["/* \" */", "/* ''' */"]),
            // a string holds none
            (r#"'//' + "/*" // a"#, &["// a"]),
            (r#"'\'//' + "\"//" // a"#, &["// a"]),
            (r"'\\' // a", &["// a"]),
            ("'' // a", &["// a"]),
            ("'$ ${' // a", &["// a"]),
            ("'''a // '' \n b''' // c", &["// c"]),
            (r#""""a "" \""" // b""" // c"#, &["// c"]),
            ("'a \\\n // b' // c", &["// c"]),
            ("''''a // ''' // b", &["// b"]),
            // the code in one does
            (r#""${ /* a */ b }//" // c"#, &["/* a */", "// c"]),
            (r#""${ f("}//") { "/*" } }//" // a"#, &["// a"]),
            (r#""$a.b//" + "\${//" // c"#, &["// c"]),
            (r#""${ '}' }${ [')'] }//" // a"#, &["// a"]),
            ("a { b(c[0]) } // d", &["// d"]),
            ("/* é */ 'é' // 高", &["/* é */", "// 高"]),
        ];
        // when
        let wrong = wrong(&cases);
        // then
        assert_eq!(wrong, Vec::new());
    }

    #[test]
    fn should_end_when_a_file_opens_very_many_of_everything() {
        // given: a search of what is open at each string's end would take hours
        let many = 300_000;
        let texts = [
            "(".repeat(many) + &"'a'".repeat(many) + "// a",
            r#""${"#.repeat(many) + &r#"}""#.repeat(many) + "// a",
        ];
        for text in texts {
            // when
            let found = found(&text);
            // then
            assert_eq!(found.len(), 1);
        }
    }

    /// A fixed table of what was compiled and run, since no Groovy is there when the tests run: where a version is named,
    /// it ran code that stands where a simpler reading has a comment, or read the rest otherwise. "2.5" is that version's grammar, in
    /// 3.0.24's compiler.
    #[test]
    fn should_find_none_after_a_doubt_when_groovy_may_read_the_text_otherwise() {
        // given: what is found, which is before the doubt
        let cases: [(&str, &[&str]); 36] = [
            // a slashy string, a dollar-slashy one (2.5, 3.0.24, 5.0.0), and the division that looks like one
            ("a /*1*/; b = /x/*2; c = 1 /* 2 */", &["/*1*/"]),
            ("a = ~/'/ // ' // b", &[]),
            ("a = $/ ' /$ // ' // b", &[]),
            ("a$/2 // b", &[]),
            ("a = $//* ' /$ // b", &[]),
            ("a = 4 / 2 // b", &[]),
            (r#""${ /"/ }" // b"#, &[]),
            // `#!` at the start (all three), and after blanks (3.0.24, 5.0.0)
            ("#! /*\nb /* */", &[]),
            (" #! /*\nb /* */", &[]),
            ("\t#! '''\nb // '''", &[]),
            ("\\\n#! /*\nb /* */", &[]),
            // three quotes that are an empty string and a quote, since no version has the escape (3.0.24, 5.0.0)
            (r"/*1*/ p '''make' k // \d ''' // b", &["/*1*/"]),
            (r"p '''make' k // \ ''' // b", &[]),
            (r"p '''make' k // \s ''' // b", &[]),
            (r#"p """make" k // \d """ // b"#, &[]),
            (r#"p """make" k // \d $k """ // b"#, &[]),
            (r#"/*1*/ "${ /*2*/ p '''a' // \d ''' }" // b"#, &["/*1*/"]),
            // a fourth quote: 2.5 ends the string at the third, 3.0.24 and 5.0.0 keep one in it
            ("a = '''b'''' // ' // d", &[]),
            (r#"a = """b"""" // " // d"#, &[]),
            // an escape that 2.5 reads before anything else
            (r"\u002f* a *\u002f b // c", &[]),
            (r"/* a */ // \u000a b", &[]),
            // no end
            ("a /* b", &[]),
            ("/*/", &[]),
            ("a // b\n'c // d", &["// b"]),
            ("a // b\n'c // d\ne // f", &["// b"]),
            ("'''a // b", &[]),
            (r#""${ a // b"#, &[]),
            ("'a\n// b' // c", &[]),
            (r#""${ 'a' /* b */ } \d" // c"#, &[]),
            (r"'a\", &[]),
            // a line's end in a one-line string, alone too
            ("'a\r' // b", &[]),
            // a `$` that starts no name
            (r#""$1" // b"#, &[]),
            (r#""a$" // b"#, &[]),
            (r#""$$a" // b"#, &[]),
            // brackets that do not match
            ("a } // b", &[]),
            (r#""${ a ] }" // b"#, &[]),
        ];
        // when
        let wrong = wrong(&cases);
        // then
        assert_eq!(wrong, Vec::new());
    }
}
