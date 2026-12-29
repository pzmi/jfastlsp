//! What the queries read from a file's text beside its summary: the receiver written before a
//! name, a type's qualifier, whether a site may sit inside a class the summary does not hold (an
//! anonymous or local class), a declaration's type parameters, and a Javadoc comment's words.
//!
//! **Every answer here is conservative.** A summary leaves anonymous and local classes out
//! (IDX-07), so a name inside one may bind to a member the summary never saw (an inherited one of
//! the anonymous class's supertype). The scanner looks for such a class around a site, and when
//! it cannot tell (an unterminated comment or literal, a construct it does not follow) it says
//! the scope is open, which costs precision (the answer falls to `possible`) and never
//! correctness. Pinned by `scan::tests`.

use jfl_domain::{ByteOffset, ByteRange, DeclKind};

/// The byte at `i`, if any. Every reading here goes by it, so that the tests count what one costs.
fn byte(bytes: &[u8], i: usize) -> Option<u8> {
    #[cfg(test)]
    tests::READ.with(|read| read.set(read.get().saturating_add(1)));
    bytes.get(i).copied()
}

/// Java's separators and identifiers are ASCII; a non-ASCII byte is taken as part of an
/// identifier, which only ever widens a match.
fn is_ident_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'$' || b >= 0x80
}

/// The offset before `end` with white space skipped backwards (no comments: a comment between a
/// receiver and its dot makes the receiver unknown, which is conservative).
fn skip_space_back(text: &[u8], mut end: usize) -> usize {
    while let Some(prev) = end.checked_sub(1)
        && byte(text, prev).is_some_and(|b| b.is_ascii_whitespace())
    {
        end = prev;
    }
    end
}

fn skip_space(text: &[u8], mut at: usize) -> usize {
    while byte(text, at).is_some_and(|b| b.is_ascii_whitespace()) {
        at = at.saturating_add(1);
    }
    at
}

/// Past the identifier starting at `at`.
fn ident_end(text: &[u8], mut at: usize) -> usize {
    while byte(text, at).is_some_and(is_ident_byte) {
        at = at.saturating_add(1);
    }
    at
}

/// The identifier ending at `end`: its start.
fn ident_back(text: &[u8], end: usize) -> Option<usize> {
    let mut start = end;
    while let Some(prev) = start.checked_sub(1)
        && byte(text, prev).is_some_and(is_ident_byte)
    {
        start = prev;
    }
    (start < end && !byte(text, start).is_some_and(|b| b.is_ascii_digit())).then_some(start)
}

/// Whether `text[at..]` starts with the two bytes `pair`.
fn starts(text: &[u8], at: usize, pair: [u8; 2]) -> bool {
    text.get(at..at.saturating_add(2)) == Some(&pair[..])
}

/// What is written before a name, as far as the queries use it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Before {
    /// Nothing that qualifies it: the name stands alone.
    Nothing,
    /// `this.` or `this::`.
    This,
    /// `Outer.this.`: the qualifier's bytes `start..end` (`Outer`).
    QualifiedThis {
        /// Its first byte.
        start: usize,
        /// Past its last byte.
        end: usize,
    },
    /// An identifier and a dot (or `::`): the identifier's bytes `start..end`.
    Ident {
        /// Its first byte.
        start: usize,
        /// Past its last byte.
        end: usize,
    },
    /// Something else and a dot (or `::`): a call's result, `super`, a literal, an array element.
    Other,
}

/// What precedes the name starting at `start`: `.` or `::` and the receiver before it.
pub(crate) fn before(text: &str, start: usize) -> Before {
    let bytes = text.as_bytes();
    let at = skip_space_back(bytes, start);
    let dot = match (at.checked_sub(1), at.checked_sub(2)) {
        (Some(one), _) if byte(bytes, one) == Some(b'.') => one,
        (_, Some(two)) if starts(bytes, two, *b"::") => two,
        _ => return Before::Nothing,
    };
    let end = skip_space_back(bytes, dot);
    let Some(ident) = ident_back(bytes, end) else {
        return Before::Other;
    };
    match text.get(ident..end) {
        Some("this") => {
            // `Outer.this`: the qualifier names the instance's type (JLS 15.8.4).
            let before_this = skip_space_back(bytes, ident);
            match before_this.checked_sub(1) {
                Some(dot) if byte(bytes, dot) == Some(b'.') => {
                    let q_end = skip_space_back(bytes, dot);
                    match ident_back(bytes, q_end) {
                        Some(q_start) => Before::QualifiedThis {
                            start: q_start,
                            end: q_end,
                        },
                        None => Before::Other,
                    }
                }
                _ => Before::This,
            }
        }
        Some("super") => Before::Other,
        Some(_) => Before::Ident { start: ident, end },
        None => Before::Other,
    }
}

/// The last names of the types that `text` writes right before a variable `name` anywhere in it: `Inner` of
/// `final Outer.Inner<T> name =`, and that of `Inner first, name;`; of `var name = new Outer.Inner()` what `new` makes. A filter's reading: a comment, a string or a keyword
/// there is taken for what it looks like, or missed.
///
/// Pinned by: `scan::tests::should_read_the_type_before_a_variable_when_it_is_declared_anywhere`.
pub(crate) fn types_of<'t>(text: &'t str, name: &str) -> Vec<&'t str> {
    let bytes = text.as_bytes();
    let mut types: Vec<&str> = Vec::new();
    for at in memchr::memmem::find_iter(bytes, name) {
        let touches =
            |at: Option<usize>| at.and_then(|at| byte(bytes, at)).is_some_and(is_ident_byte);
        if touches(at.checked_sub(1)) || touches(at.checked_add(name.len())) {
            continue;
        }
        let before = skip_space_back(bytes, at);
        let Some(last) = before.checked_sub(1) else {
            continue;
        };
        let end = match byte(bytes, last) {
            Some(b',') => first_type_end(text, last),
            Some(b'>') => group_back(bytes, before, b'<', b'>'),
            _ => Some(before),
        };
        let end = end.map(|end| skip_space_back(bytes, end));
        let found = end.and_then(|end| text.get(ident_back(bytes, end)?..end));
        let found = match found {
            Some("var") => type_made(text, at.saturating_add(name.len())),
            found => found,
        };
        if let Some(found) = found
            && !types.contains(&found)
        {
            types.push(found);
        }
    }
    types
}

/// The last name of the type in ` = new T(…)` at `at`, which is asked for each `var` of a text, so no further than
/// [`DECLARATION`].
///
/// Pinned by: `scan::tests::should_read_no_more_than_a_window_when_a_token_is_repeated`.
fn type_made(text: &str, at: usize) -> Option<&str> {
    let text = near(text, at, at.saturating_add(DECLARATION));
    let bytes = text.as_bytes();
    let equals = skip_space(bytes, 0);
    if byte(bytes, equals) != Some(b'=') {
        return None;
    }
    let value = skip_space(bytes, equals.checked_add(1)?);
    let end = ident_end(bytes, value);
    if text.get(value..end) != Some("new") {
        return None;
    }
    type_names(text, end)?.0.last().copied()
}

/// The last name of the type that the text of the value before the dot of the name at `start` says it has: `T` of
/// `new T(…).name` and of `((T) o).name`. A filter's reading, as [`types_of`]'s.
///
/// Pinned by: `scan::tests::should_read_the_type_of_a_value_when_new_or_a_cast_is_before_the_dot`.
pub(crate) fn type_of_value(text: &str, start: usize) -> Option<&str> {
    let bytes = text.as_bytes();
    let dot = skip_space_back(bytes, start).checked_sub(1)?;
    let end = skip_space_back(bytes, dot);
    let from = value_back(bytes, end)?.saturating_sub(VALUE);
    // No reading leaves the value and what is right before it, so a long file is not read again for each of its names.
    let text = near(text, from, end);
    let bytes = text.as_bytes();
    let open = value_back(bytes, bytes.len())?;
    let inner = skip_space(bytes, open.checked_add(1)?);
    let before = skip_space_back(bytes, open);
    if let Some(name) = made_before(text, before) {
        return Some(name);
    }
    // A cast.
    if byte(bytes, inner) != Some(b'(') {
        return None;
    }
    let (names, end) = type_names(text, inner.checked_add(1)?)?;
    (byte(bytes, end) == Some(b')')).then(|| names.last().copied())?
}

/// The call that a name may be behind ([`may_follow_a_call`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Call {
    /// `build()`, or one that is not told because a comment follows it.
    Build,
    Other,
}

/// Whether the value before the dot of the name at `start` may be a call's. A filter's reading: any value in parentheses counts, and
/// whatever a comment ends or a line with `//` in it, which may hide one.
///
/// Pinned by: `scan::tests::should_say_that_a_name_may_follow_a_call_when_one_or_a_comment_is_before_its_dot`.
pub(crate) fn may_follow_a_call(text: &str, start: usize) -> Option<Call> {
    let bytes = text.as_bytes();
    let before = skip_space_back(bytes, start);
    let dot = before.checked_sub(1)?;
    if byte(bytes, dot) != Some(b'.') {
        return may_end_a_comment(bytes, before).then_some(Call::Build);
    }
    let end = skip_space_back(bytes, dot);
    let last = end.checked_sub(1)?;
    if byte(bytes, last) != Some(b')') {
        return may_end_a_comment(bytes, end).then_some(Call::Build);
    }
    let open = skip_space_back(bytes, last);
    let named = open
        .checked_sub(1)
        .filter(|&open| byte(bytes, open) == Some(b'('))
        .map(|open| skip_space_back(bytes, open));
    let name = named.and_then(|end| text.get(ident_back(bytes, end)?..end));
    Some(if name == Some("build") {
        Call::Build
    } else {
        Call::Other
    })
}

/// Whether a comment may end at `end`: its last two characters say so, or its line has `//` in it.
fn may_end_a_comment(bytes: &[u8], end: usize) -> bool {
    let near = bytes
        .get(end.saturating_sub(VALUE)..end)
        .unwrap_or_default();
    let line = near.rsplit(|b| matches!(b, b'\n' | b'\r')).next();
    near.ends_with(b"*/") || line.is_some_and(|line| line.windows(2).any(|pair| pair == b"//"))
}

/// The last name of the type after a `new` that ends at `end`, before the arguments.
fn made_before(text: &str, end: usize) -> Option<&str> {
    let bytes = text.as_bytes();
    let mut at = end;
    let mut last = None;
    loop {
        if byte(bytes, at.checked_sub(1)?) == Some(b'>') {
            at = skip_space_back(bytes, group_back(bytes, at, b'<', b'>')?);
        }
        let start = ident_back(bytes, at)?;
        let name = text.get(start..at)?;
        let before = skip_space_back(bytes, start);
        last = last.or(Some(name));
        if byte(bytes, before.checked_sub(1)?) == Some(b'.') {
            at = skip_space_back(bytes, before.checked_sub(1)?);
            continue;
        }
        let word = text.get(ident_back(bytes, before)?..before);
        return last.filter(|_| word == Some("new"));
    }
}

/// How far back the start of a value in parentheses, of a creation's arguments or of its type's, is looked for.
const VALUE: usize = 4096;

/// The parenthesis that the one ending at `end` closes, whatever stands between them.
fn value_back(bytes: &[u8], end: usize) -> Option<usize> {
    let mut depth = 0_usize;
    let mut at = end;
    while end.saturating_sub(at) < VALUE {
        at = at.checked_sub(1)?;
        match byte(bytes, at)? {
            b')' => depth = depth.saturating_add(1),
            b'(' => depth = depth.checked_sub(1)?,
            _ => {}
        }
        if depth == 0 {
            return (byte(bytes, at) == Some(b'(')).then_some(at);
        }
    }
    None
}

/// `text` from `from` to `to`, without a character that either cuts.
fn near(text: &str, mut from: usize, to: usize) -> &str {
    let mut to = to.min(text.len());
    while !text.is_char_boundary(to) {
        to = to.saturating_sub(1);
    }
    while from < to && !text.is_char_boundary(from) {
        from = from.saturating_add(1);
    }
    text.get(from..to).unwrap_or("")
}

/// How far back the first declarator of a declaration is looked for, and how far ahead the type that a `var` is made of.
const DECLARATION: usize = 512;

/// The end of the type's name in the declaration that has a comma at `comma`: of `T` in `final T a = f(1, 2), b`.
fn first_type_end(text: &str, comma: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut start = comma;
    let mut depth = 0_usize;
    while let Some(before) = start.checked_sub(1)
        && comma.saturating_sub(start) < DECLARATION
    {
        match byte(bytes, before)? {
            b')' => depth = depth.saturating_add(1),
            b'(' if depth > 0 => depth = depth.saturating_sub(1),
            b'(' | b';' | b'{' | b'}' => break,
            _ => {}
        }
        start = before;
    }
    let mut at = start.checked_add(past_modifiers(text.get(start..comma)?)?)?;
    loop {
        let end = ident_end(bytes, at);
        let next = skip_space(bytes, end);
        if byte(bytes, next) != Some(b'.') {
            return Some(end);
        }
        at = skip_space(bytes, next.checked_add(1)?);
    }
}

/// Whether `::` follows the name ending at `end` (`Type::new`, `Type::method`).
pub(crate) fn followed_by_method_ref(text: &str, end: usize) -> bool {
    let bytes = text.as_bytes();
    starts(bytes, skip_space(bytes, end), *b"::")
}

/// The dotted name ending at `end` (`com.acme.Money` for the `Money` of `com.acme.Money m;`),
/// identifiers and dots with white space between, or `None` when the chain holds anything else.
pub(crate) fn dotted_ending_at<'t>(text: &'t str, start: usize, end: usize) -> Option<String> {
    let bytes = text.as_bytes();
    let mut parts: Vec<&'t str> = vec![text.get(start..end)?];
    let mut at = start;
    loop {
        let before_dot = skip_space_back(bytes, at);
        let Some(dot) = before_dot.checked_sub(1) else {
            break;
        };
        if byte(bytes, dot) != Some(b'.') {
            break;
        }
        let last = skip_space_back(bytes, dot);
        let first = ident_back(bytes, last)?;
        parts.push(text.get(first..last)?);
        at = first;
    }
    parts.reverse();
    Some(parts.join("."))
}

/// Whether the bare name at `start..end` is an annotation element's key (`@Column(name = "n")`):
/// `(` or `,` before it and a single `=` after it. An assignment written the same way
/// (`for (i = 0; …)`) matches too, which is conservative.
///
/// Pinned by: `scan::tests::should_tell_keys_labels_and_binders_when_bare_names_are_read`.
pub(crate) fn is_element_key(text: &str, start: usize, end: usize) -> bool {
    let bytes = text.as_bytes();
    let after = skip_space(bytes, end);
    let assigns =
        byte(bytes, after) == Some(b'=') && byte(bytes, after.saturating_add(1)) != Some(b'=');
    let opened = skip_space_back(bytes, start)
        .checked_sub(1)
        .and_then(|at| byte(bytes, at))
        .is_some_and(|b| b == b'(' || b == b',');
    assigns && opened
}

/// Whether the bare name starting at `start` is a `case` label (`case RED:`, `case A, B ->`): the
/// identifiers, dots, commas and white space before it reach the keyword `case`. A label names
/// a constant of the selector's type, which syntax does not give.
///
/// Pinned by: `scan::tests::should_tell_keys_labels_and_binders_when_bare_names_are_read`.
pub(crate) fn is_case_label(text: &str, start: usize) -> bool {
    let bytes = text.as_bytes();
    let mut at = start;
    loop {
        at = skip_space_back(bytes, at);
        let Some(prev) = at.checked_sub(1) else {
            return false;
        };
        match byte(bytes, prev) {
            Some(b',' | b'.') => at = prev,
            Some(b) if is_ident_byte(b) => {
                let Some(word) = ident_back(bytes, at) else {
                    return false;
                };
                if text.get(word..at) == Some("case") {
                    return true;
                }
                at = word;
            }
            _ => return false,
        }
    }
}

/// Java's keywords (and literals): a name after one of these is not declared by it (`final T x`
/// declares `x`, not `T`; `return x` uses `x`). `var` is left out: `var x` declares `x`.
const KEYWORDS: [&str; 53] = [
    "abstract",
    "assert",
    "boolean",
    "break",
    "byte",
    "case",
    "catch",
    "char",
    "class",
    "const",
    "continue",
    "default",
    "do",
    "double",
    "else",
    "enum",
    "extends",
    "final",
    "finally",
    "float",
    "for",
    "goto",
    "if",
    "implements",
    "import",
    "instanceof",
    "int",
    "interface",
    "long",
    "native",
    "new",
    "package",
    "private",
    "protected",
    "public",
    "return",
    "short",
    "static",
    "strictfp",
    "super",
    "switch",
    "synchronized",
    "this",
    "throw",
    "throws",
    "transient",
    "try",
    "void",
    "volatile",
    "while",
    "yield",
    "sealed",
    "permits",
];

/// Whether `name` may be declared as a local in `text[from..to]` (a member's text): written after
/// a type (`Integer count`, `List<T> count`, `int[] count`, `var count`), as a lambda parameter
/// (`count ->`, `(a, count) ->`). Pattern variables, catch, for and resource variables are of the
/// first form. Strings and comments are not skipped, which only finds more (conservative): a bare
/// use of such a name in the member is then never read as a field.
///
/// Pinned by: `scan::tests::should_tell_keys_labels_and_binders_when_bare_names_are_read`.
pub(crate) fn may_bind_locally(text: &str, from: usize, to: usize, name: &str) -> bool {
    let Some(region) = text.get(..to.min(text.len())) else {
        return true;
    };
    let bytes = region.as_bytes();
    let mut search = from.min(region.len());
    while let Some(found) = region.get(search..).and_then(|rest| rest.find(name)) {
        let start = search.saturating_add(found);
        let end = start.saturating_add(name.len());
        search = end;
        let whole = !start
            .checked_sub(1)
            .and_then(|b| byte(bytes, b))
            .is_some_and(is_ident_byte)
            && !byte(bytes, end).is_some_and(is_ident_byte);
        if !whole {
            continue;
        }
        let next = skip_space(bytes, end);
        if starts(bytes, next, *b"->") {
            return true;
        }
        let prev_end = skip_space_back(bytes, start);
        let Some(prev) = prev_end.checked_sub(1) else {
            continue;
        };
        match byte(bytes, prev) {
            Some(b'>' | b']') => {
                // `List<T> name`, `int[] name`; but not `x -> name` or `a >= name`.
                let arrow = prev.checked_sub(1).and_then(|p| byte(bytes, p));
                if !matches!(arrow, Some(b'-' | b'>' | b'<' | b'=')) {
                    return true;
                }
            }
            Some(b'.') if starts(bytes, prev.saturating_sub(2), *b"..") => return true,
            Some(b) if is_ident_byte(b) => {
                let word_start = ident_back(bytes, prev_end).unwrap_or(prev_end);
                let word = region.get(word_start..prev_end).unwrap_or("");
                // A primitive type declares (`int x`); other keywords do not; `@Name x` is an
                // annotation before a type.
                let primitive = matches!(
                    word,
                    "boolean" | "byte" | "char" | "short" | "int" | "long" | "float" | "double"
                );
                let annotation = word_start
                    .checked_sub(1)
                    .is_some_and(|at| byte(bytes, at) == Some(b'@'));
                if primitive || (!KEYWORDS.contains(&word) && !annotation) {
                    return true;
                }
            }
            Some(b'(' | b',') if matches!(byte(bytes, next), Some(b',' | b')')) => {
                // A parameter of a lambda whose list is followed by `->`.
                let mut depth = 0_usize;
                let mut at = next;
                while let Some(b) = byte(bytes, at) {
                    match b {
                        b'(' => depth = depth.saturating_add(1),
                        b')' if depth == 0 => {
                            if starts(bytes, skip_space(bytes, at.saturating_add(1)), *b"->") {
                                return true;
                            }
                            break;
                        }
                        b')' => depth = depth.saturating_sub(1),
                        _ => {}
                    }
                    at = at.saturating_add(1);
                }
            }
            _ => {}
        }
    }
    false
}

/// What may enclose a site that the summary does not hold.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Scope {
    /// The site may be inside an anonymous or local class body, whose members the summary does
    /// not hold.
    pub(crate) anonymous: bool,
    /// The names of local classes, interfaces, enums and records declared in the region before
    /// the site (all of them, not only those still in scope: wider is conservative).
    pub(crate) local_types: Vec<String>,
    /// The scanner lost track (an unterminated comment or literal, unbalanced brackets): treat
    /// everything as open.
    pub(crate) unknown: bool,
}

impl Scope {
    /// Whether a name could bind to something the summary does not hold.
    pub(crate) fn open(&self) -> bool {
        self.anonymous || self.unknown
    }
}

const LOCAL_TYPE_KEYWORDS: [&str; 4] = ["class", "interface", "enum", "record"];

/// Scans `text[region_start..site]`, the innermost member declaration around a site (or the type
/// around it when no member is), for anonymous and local class bodies still open at the site, and
/// local type declarations.
///
/// Pinned by: `scan::tests::should_find_an_anonymous_body_when_the_site_is_inside_one` and
/// `scan::tests::should_close_an_anonymous_body_when_the_site_is_after_it`.
pub(crate) fn scope(text: &str, region_start: usize, site: usize) -> Scope {
    let Some(region) = text.get(..site) else {
        return Scope {
            unknown: true,
            ..Scope::default()
        };
    };
    let bytes = region.as_bytes();
    let mut out = Scope::default();
    // The brace depth of each anonymous body still open.
    let mut open_bodies: Vec<usize> = Vec::new();
    let mut depth = 0_usize;
    // Set after `new`, until its argument list ends and a body may follow.
    let mut after_new: Option<NewState> = None;
    // Set after a local type's name, until its body opens.
    let mut after_local = false;
    let mut i = region_start;
    while let Some(b) = byte(bytes, i) {
        let next = i.saturating_add(1);
        match b {
            b'/' if byte(bytes, next) == Some(b'/') => {
                while byte(bytes, i).is_some_and(|c| c != b'\n') {
                    i = i.saturating_add(1);
                }
                continue;
            }
            b'/' if byte(bytes, next) == Some(b'*') => {
                let after = i.saturating_add(2);
                let Some(close) = region.get(after..).and_then(|rest| rest.find("*/")) else {
                    out.unknown = true;
                    return out;
                };
                i = after.saturating_add(close).saturating_add(2);
                continue;
            }
            b'"' => {
                let Some(past) = skip_string(region, i) else {
                    out.unknown = true;
                    return out;
                };
                i = past;
                continue;
            }
            b'\'' => {
                let Some(past) = skip_char(bytes, i) else {
                    out.unknown = true;
                    return out;
                };
                i = past;
                continue;
            }
            b'(' => {
                if let Some(state) = after_new.as_mut() {
                    state.parens = state.parens.saturating_add(1);
                }
            }
            b')' => {
                if let Some(state) = after_new.as_mut() {
                    match state.parens.checked_sub(1) {
                        None => after_new = None,
                        Some(left) => {
                            state.parens = left;
                            state.args_closed = left == 0;
                        }
                    }
                }
            }
            b'{' => {
                if after_new.is_some_and(|s| s.args_closed || s.annotated) || after_local {
                    open_bodies.push(depth);
                }
                after_local = false;
                after_new = None;
                depth = depth.saturating_add(1);
            }
            b'}' => {
                let Some(outer) = depth.checked_sub(1) else {
                    out.unknown = true;
                    return out;
                };
                depth = outer;
                if open_bodies.last() == Some(&depth) {
                    open_bodies.pop();
                }
                after_new = None;
            }
            b'@' => {
                if let Some(state) = after_new.as_mut() {
                    state.annotated = true;
                }
            }
            b';' => {
                after_new = None;
                after_local = false;
            }
            b'[' => after_new = None,
            _ if is_ident_byte(b) => {
                let start = i;
                i = ident_end(bytes, i);
                let word = region.get(start..i).unwrap_or("");
                let after_dot = skip_space_back(bytes, start)
                    .checked_sub(1)
                    .is_some_and(|dot| byte(bytes, dot) == Some(b'.'));
                if word == "new" {
                    after_new = Some(NewState::default());
                } else if after_new.is_some_and(|s| s.args_closed && !s.annotated) {
                    // `new T() x`: no body follows.
                    after_new = None;
                } else if !after_dot && LOCAL_TYPE_KEYWORDS.contains(&word) {
                    let name_start = skip_space(bytes, i);
                    let name_end = ident_end(bytes, name_start);
                    if let Some(name) = region.get(name_start..name_end)
                        && !name.is_empty()
                    {
                        out.local_types.push(name.to_owned());
                        after_local = true;
                    }
                }
                continue;
            }
            _ => {}
        }
        i = next;
    }
    out.anonymous = !open_bodies.is_empty();
    out
}

#[derive(Debug, Clone, Copy, Default)]
struct NewState {
    parens: usize,
    args_closed: bool,
    /// An annotation came after `new` (`new @A(x) T() {`): the parentheses are not followed,
    /// and the next `{` before a `;` or `[` is taken for a body (conservative).
    annotated: bool,
}

/// Past the string literal (or text block) starting at `at`.
pub(crate) fn skip_string(text: &str, at: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let block = |i: usize| text.get(i..).is_some_and(|rest| rest.starts_with("\"\"\""));
    if block(at) {
        let mut i = at.saturating_add(3);
        loop {
            match byte(bytes, i)? {
                b'\\' => i = i.saturating_add(2),
                b'"' if block(i) => return Some(i.saturating_add(3)),
                _ => i = i.saturating_add(1),
            }
        }
    }
    skip_quoted(bytes, at, b'"')
}

/// Past the character literal starting at `at`.
pub(crate) fn skip_char(bytes: &[u8], at: usize) -> Option<usize> {
    skip_quoted(bytes, at, b'\'')
}

/// Past the one-line literal opened by `quote` at `at`.
fn skip_quoted(bytes: &[u8], at: usize, quote: u8) -> Option<usize> {
    let mut i = at.saturating_add(1);
    loop {
        match byte(bytes, i)? {
            b'\\' => i = i.saturating_add(2),
            b'\n' => return None,
            b if b == quote => return Some(i.saturating_add(1)),
            _ => i = i.saturating_add(1),
        }
    }
}

/// The modifiers that may precede a type's keyword, a field's type or a callable's type-parameter clause.
const MODIFIERS: [&str; 14] = [
    "public",
    "protected",
    "private",
    "static",
    "final",
    "abstract",
    "default",
    "synchronized",
    "native",
    "strictfp",
    "transient",
    "volatile",
    "sealed",
    "non",
];

/// Whether a declaration of `kind` named `declared`, with this summary `signature`, declares a
/// type parameter `name`: a type's clause follows its name (`class Box<E>`), a method's or
/// constructor's precedes its return type or name, after annotations and modifiers
/// (`public <T> T pick(…)`). Other kinds declare none. When the signature cannot be followed (an
/// annotation's arguments that do not end), the answer is yes, which is conservative. A type's
/// name is matched only after its annotations, modifiers and keyword (the second review's N5).
///
/// Pinned by: `scan::tests::should_find_a_type_parameter_when_a_signature_declares_one` and
/// `scan::tests::should_find_a_type_parameter_when_annotations_stand_in_the_clause`.
pub(crate) fn declares_type_parameter(
    signature: &str,
    declared: &str,
    kind: DeclKind,
    name: &str,
) -> bool {
    match type_parameters_at(signature, declared, kind) {
        ParametersAt::At(at) => type_parameters(signature, at).is_none_or(|parameters| {
            let mut parameters = parameters.iter();
            parameters.any(|parameter| same_name(parameter, name))
        }),
        ParametersAt::Absent => false,
        ParametersAt::Unknown => true,
    }
}

/// Whether that declaration declares any type parameter; the answer is yes when its signature cannot be followed.
///
/// Pinned by: `scan::tests::should_say_whether_a_declaration_has_type_parameters_when_its_signature_is_read`.
pub(crate) fn has_type_parameters(signature: &str, declared: &str, kind: DeclKind) -> bool {
    !matches!(
        type_parameters_at(signature, declared, kind),
        ParametersAt::Absent
    )
}

/// Where a declaration's type parameters are.
enum ParametersAt {
    /// The first of them begins here.
    At(usize),
    /// It has none.
    Absent,
    /// Its signature cannot be followed.
    Unknown,
}

fn type_parameters_at(signature: &str, declared: &str, kind: DeclKind) -> ParametersAt {
    let clause = if kind.is_type() {
        let Some(at) = past_type_name(signature, declared) else {
            return ParametersAt::Unknown;
        };
        at
    } else if matches!(kind, DeclKind::Method | DeclKind::Constructor) {
        let Some(at) = past_modifiers(signature) else {
            return ParametersAt::Unknown;
        };
        at
    } else {
        return ParametersAt::Absent;
    };
    if byte(signature.as_bytes(), clause) == Some(b'<') {
        ParametersAt::At(clause.saturating_add(1))
    } else {
        ParametersAt::Absent
    }
}

/// What a method's signature writes of its parameters, without annotations, `final` and the parameters' names, and with
/// a space between two words alone: `Map<K,? extends V>[]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WrittenParameters {
    /// The method's own type parameters, `T extends A&B,U`.
    pub(crate) own: String,
    /// Each parameter's type, dimensions and `...` included; a receiver parameter (`B this`) is left out.
    pub(crate) types: Vec<String>,
}

/// The parameters that the `signature` of the method `declared` writes; `None` when it cannot be followed.
///
/// Pinned by: `scan::tests::should_read_the_parameters_when_a_method_s_signature_writes_them`.
pub(crate) fn written_parameters(signature: &str, declared: &str) -> Option<WrittenParameters> {
    let bytes = signature.as_bytes();
    let own = match type_parameters_at(signature, declared, DeclKind::Method) {
        ParametersAt::At(from) => {
            let end = skip_arguments(signature, from.checked_sub(1)?)?;
            normal(signature.get(from..end.checked_sub(1)?)?)?
        }
        ParametersAt::Absent => String::new(),
        ParametersAt::Unknown => return None,
    };
    // The type parameters, the result's type and the name; annotations may stand between them.
    let mut at = 0;
    loop {
        at = past_modifiers(signature.get(at..)?)?.checked_add(at)?;
        at = match byte(bytes, at)? {
            b'(' => break,
            b'<' => skip_arguments(signature, at)?,
            b'.' | b'[' | b']' => at.checked_add(1)?,
            b if is_ident_byte(b) => ident_end(bytes, at),
            _ => return None,
        };
    }
    let end = skip_parens(signature, at)?.checked_sub(1)?;
    let list = normal(signature.get(at.checked_add(1)?..end)?)?;
    let mut types = Vec::new();
    for parameter in items(&list) {
        let mut head = parameter;
        let mut dimensions = String::new();
        while let Some(rest) = head.strip_suffix("[]") {
            head = rest;
            dimensions.push_str("[]");
        }
        let written = head.trim_end_matches(|c: char| u8::try_from(c).map_or(true, is_ident_byte));
        if written.is_empty() || written.len() == head.len() {
            return None;
        }
        if head.get(written.len()..) != Some("this") {
            types.push(format!("{}{dimensions}", written.trim_end()));
        }
    }
    Some(WrittenParameters { own, types })
}

/// The parts of `list`, a [`normal`] text, between the commas that are in no brackets.
pub(crate) fn items(list: &str) -> impl Iterator<Item = &str> {
    let mut depth = 0_usize;
    list.split(move |c| {
        match c {
            '<' => depth = depth.saturating_add(1),
            '>' => depth = depth.saturating_sub(1),
            _ => {}
        }
        c == ',' && depth == 0
    })
    .filter(|item| !item.is_empty())
}

/// `text`, types and names, without annotations and `final`, and with a space between two words alone; `None` where
/// anything else is in it, an escape too.
fn normal(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = String::new();
    let mut at = 0;
    while let Some(b) = byte(bytes, at) {
        at = match b {
            b'@' => past_modifiers(text.get(at..)?)?.checked_add(at)?,
            b'<' | b'>' | b'?' | b',' | b'.' | b'[' | b']' | b'&' => {
                out.push(char::from(b));
                at.checked_add(1)?
            }
            _ if b.is_ascii_whitespace() => at.checked_add(1)?,
            _ if is_ident_byte(b) => {
                let end = ident_end(bytes, at);
                let word = text.get(at..end)?;
                if word != "final" {
                    if out.bytes().next_back().is_some_and(is_ident_byte) {
                        out.push(' ');
                    }
                    out.push_str(word);
                }
                end
            }
            _ => return None,
        };
    }
    Some(out)
}

/// How many type parameters the `signature` of the type `declared` has; `None` when it cannot be followed.
///
/// Pinned by: `scan::tests::should_count_a_type_s_parameters_when_its_signature_declares_them`.
pub(crate) fn count_of_type_parameters(signature: &str, declared: &str) -> Option<usize> {
    let clause = past_type_name(signature, declared)?;
    if byte(signature.as_bytes(), clause) != Some(b'<') {
        return Some(0);
    }
    type_parameters(signature, clause.checked_add(1)?).map(|parameters| parameters.len())
}

/// Where a type's `signature` goes on past its name `declared`. After the annotations and modifiers stands the keyword, then
/// the name: an annotation's argument may spell the name (`@SuppressWarnings("Box3") class Box3<Money>`), so it is matched
/// only there. `None` for any other shape.
fn past_type_name(signature: &str, declared: &str) -> Option<usize> {
    let bytes = signature.as_bytes();
    let at = past_modifiers(signature)?;
    let end = ident_end(bytes, at);
    let at = match signature.get(at..end) {
        Some("class" | "interface" | "enum" | "record") => skip_space(bytes, end),
        // `@interface` was read as an annotation by `past_modifiers`.
        _ => at,
    };
    let end = ident_end(bytes, at);
    (signature.get(at..end) == Some(declared)).then(|| skip_space(bytes, end))
}

/// Whether the `signature` of the class `declared` extends a class; `None` when it cannot be followed.
///
/// Pinned by: `scan::tests::should_say_whether_a_class_extends_another_when_a_header_is_read`.
pub(crate) fn extends(signature: &str, declared: &str) -> Option<bool> {
    let bytes = signature.as_bytes();
    let word = |at| {
        let end = ident_end(bytes, at);
        (signature.get(at..end), skip_space(bytes, end))
    };
    let (keyword, at) = word(past_modifiers(signature)?);
    let (name, mut at) = word(at);
    if keyword != Some("class") || name != Some(declared) {
        return None;
    }
    if byte(bytes, at) == Some(b'<') {
        at = skip_space(bytes, skip_arguments(signature, at)?);
    }
    Some(word(at).0 == Some("extends"))
}

/// The type parameters of the clause whose first one begins at `at`: annotations stand before a parameter
/// and in its bounds, and their arguments may hold any character. `None` when it is not `T`, `T extends …` and commas.
fn type_parameters(text: &str, mut at: usize) -> Option<Vec<&str>> {
    let bytes = text.as_bytes();
    let mut parameters = Vec::new();
    loop {
        at = past_modifiers(text.get(at..)?)?.checked_add(at)?;
        let end = ident_end(bytes, at);
        parameters.push(text.get(at..end).filter(|name| !name.is_empty())?);
        at = skip_space(bytes, end);
        let bounded = text.get(at..ident_end(bytes, at)) == Some("extends");
        // To the comma or the end of the clause.
        let mut depth = 0_usize;
        loop {
            match byte(bytes, at)? {
                b'(' => {
                    at = skip_parens(text, at)?;
                    continue;
                }
                b'<' => depth = depth.checked_add(1)?,
                b'>' if depth == 0 => return Some(parameters),
                b'>' => depth = depth.checked_sub(1)?,
                b',' if depth == 0 => break,
                _ if !bounded => return None,
                _ => {}
            }
            at = at.checked_add(1)?;
        }
        at = at.checked_add(1)?;
    }
}

/// Whether two names may be one to Java, which drops the characters of a name that are neither letters nor digits but
/// format it (JLS 3.8): any beside letters, digits, `_` and `$` counts as one.
fn same_name(one: &str, other: &str) -> bool {
    let kept = |c: &char| c.is_alphanumeric() || matches!(c, '_' | '$');
    one == other
        || (!(one.is_ascii() && other.is_ascii())
            && one.chars().filter(kept).eq(other.chars().filter(kept)))
}

/// Where a declaration's signature goes on past its annotations (their arguments skipped, strings
/// included) and modifiers; `None` when an annotation's arguments do not close.
fn past_modifiers(signature: &str) -> Option<usize> {
    past_annotations(signature, |_, _| {})
}

/// The annotations before a declaration's type or keyword in its `signature`, each with what is between its parentheses; `None`
/// when they do not close.
///
/// Pinned by: `scan::tests::should_give_each_annotation_its_arguments_when_a_header_is_read`.
pub(crate) fn annotations(signature: &str) -> Option<Vec<(&str, &str)>> {
    let mut found = Vec::new();
    past_annotations(signature, |name, arguments| found.push((name, arguments)))?;
    Some(found)
}

/// [`past_modifiers`], each annotation's name and arguments given to `each` on the way.
fn past_annotations<'s>(
    signature: &'s str,
    mut each: impl FnMut(&'s str, &'s str),
) -> Option<usize> {
    let bytes = signature.as_bytes();
    let mut at = 0;
    loop {
        at = skip_space(bytes, at);
        match byte(bytes, at) {
            Some(b'@') => {
                let mut end = at.saturating_add(1);
                while byte(bytes, end).is_some_and(|b| is_ident_byte(b) || b == b'.') {
                    end = ident_end(bytes, end).max(end.saturating_add(1));
                }
                let open = skip_space(bytes, end);
                let mut arguments = "";
                let name = signature.get(at.saturating_add(1)..end).unwrap_or("");
                at = if byte(bytes, open) == Some(b'(') {
                    let close = skip_parens(signature, open)?;
                    let within = open.saturating_add(1)..close.saturating_sub(1);
                    arguments = signature.get(within).unwrap_or("");
                    close
                } else {
                    end
                };
                each(name, arguments);
            }
            Some(b) if is_ident_byte(b) => {
                let end = ident_end(bytes, at);
                let word = signature.get(at..end).unwrap_or("");
                if !MODIFIERS.contains(&word) {
                    return Some(at);
                }
                // `non-sealed`.
                at = if word == "non" && byte(bytes, end) == Some(b'-') {
                    ident_end(bytes, end.saturating_add(1))
                } else {
                    end
                };
            }
            _ => return Some(at),
        }
    }
}

/// The names of the class type that a field's `signature` writes before its name `declared`, outermost first and without
/// type arguments and annotations, and how many arguments the first has, if any; `None` for an array, a primitive's too, and for
/// what cannot be followed. A primitive is given as a name, which no type has.
///
/// Pinned by: `scan::tests::should_read_a_field_s_type_when_its_signature_writes_one`.
pub(crate) fn type_of_field<'s>(
    signature: &'s str,
    declared: &str,
) -> Option<(Vec<&'s str>, Option<usize>)> {
    let (names, end) = type_names(signature, 0)?;
    let first = skip_space(
        signature.as_bytes(),
        ident_end(signature.as_bytes(), past_modifiers(signature)?),
    );
    let arguments = count_arguments(signature, first);
    // Dimensions stand between the type and the name or after the name.
    (signature.get(end..) == Some(declared)).then_some((names, arguments))
}

/// The names of the class type that the method `declared` returns by its `signature`, outermost first and without type arguments and
/// annotations; `None` for an array and a constructor, and for what cannot be followed.
///
/// Pinned by: `scan::tests::should_read_what_a_method_returns_when_its_signature_writes_it`.
pub(crate) fn type_of_result<'s>(signature: &'s str, declared: &str) -> Option<Vec<&'s str>> {
    let mut at = past_modifiers(signature)?;
    if byte(signature.as_bytes(), at) == Some(b'<') {
        at = skip_arguments(signature, at)?;
    }
    let (names, end) = type_names(signature, at)?;
    let after = signature.get(end..)?.strip_prefix(declared)?;
    after.trim_start().starts_with('(').then_some(names)
}

/// The names of the type at `at`, outermost first, modifiers and annotations before it and type arguments passed over,
/// and what follows it and white space.
fn type_names(text: &str, at: usize) -> Option<(Vec<&str>, usize)> {
    let bytes = text.as_bytes();
    let mut names = Vec::new();
    let mut at = at;
    loop {
        // Annotations may stand before each name.
        at = past_modifiers(text.get(at..)?)?.checked_add(at)?;
        let end = ident_end(bytes, at);
        names.push(text.get(at..end).filter(|name| !name.is_empty())?);
        at = skip_space(bytes, end);
        if byte(bytes, at) == Some(b'<') {
            at = skip_space(bytes, skip_arguments(text, at)?);
        }
        if byte(bytes, at) != Some(b'.') {
            return Some((names, at));
        }
        at = at.checked_add(1)?;
    }
}

/// How many type arguments are opened at `at`: the commas between them are those outside every other bracket.
fn count_arguments(text: &str, at: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    if byte(bytes, at) != Some(b'<') {
        return None;
    }
    let (mut depth, mut count, mut i) = (0_usize, 1_usize, at);
    loop {
        match byte(bytes, i)? {
            b'<' => depth = depth.saturating_add(1),
            b'>' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(count);
                }
            }
            b',' if depth == 1 => count = count.saturating_add(1),
            b'(' => {
                i = skip_parens(text, i)?;
                continue;
            }
            _ => {}
        }
        i = i.saturating_add(1);
    }
}

/// Past the type arguments opened at `at`, the arguments of their annotations skipped.
fn skip_arguments(text: &str, at: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut depth = 0_usize;
    let mut i = at;
    loop {
        match byte(bytes, i)? {
            b'<' => depth = depth.saturating_add(1),
            b'>' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(i.saturating_add(1));
                }
            }
            b'(' => {
                i = skip_parens(text, i)?;
                continue;
            }
            _ => {}
        }
        i = i.saturating_add(1);
    }
}

/// Whether Lombok may make the field of `signature` lazily, `@Getter(lazy = true)`, which makes it an `AtomicReference`:
/// both words are in it, or an escape that may spell one. No other feature changes the type of a written field.
///
/// Pinned by: `scan::tests::should_say_that_a_field_may_be_lazy_when_its_signature_may_say_so`, and `jfl-composition`'s
/// `tests/definitions/lombok_members.rs::should_refuse_a_member_behind_a_field_when_lombok_may_change_the_field_s_type`.
pub(crate) fn may_be_lazy(signature: &str) -> bool {
    signature.contains('\\') || (signature.contains("Getter") && signature.contains("lazy"))
}

/// Past the parenthesised group opened at `at`, string and character literals skipped.
fn skip_parens(text: &str, at: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut depth = 0_usize;
    let mut i = at;
    loop {
        match byte(bytes, i)? {
            b'(' => depth = depth.saturating_add(1),
            b')' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(i.saturating_add(1));
                }
            }
            b'"' => {
                i = skip_string(text, i)?;
                continue;
            }
            b'\'' => {
                i = skip_char(bytes, i)?;
                continue;
            }
            _ => {}
        }
        i = i.saturating_add(1);
    }
}

/// The most bytes of Javadoc a hover carries.
pub(crate) const MAX_DOC_BYTES: usize = 16 * 1024;

/// A Javadoc comment's words: `/**`, `*/` and each line's leading `*` dropped, lines trimmed,
/// blank lines at either end dropped; cut at [`MAX_DOC_BYTES`] on a character boundary.
///
/// Pinned by: `scan::tests::should_strip_the_comment_markers_when_javadoc_is_read`.
pub(crate) fn javadoc_words(comment: &str) -> String {
    let body = comment
        .strip_prefix("/**")
        .unwrap_or(comment)
        .strip_suffix("*/")
        .unwrap_or(comment);
    let lines: Vec<&str> = body
        .lines()
        .map(|line| {
            let line = line.trim();
            line.strip_prefix('*').map_or(line, str::trim_start)
        })
        .collect();
    let first = lines
        .iter()
        .position(|l| !l.is_empty())
        .unwrap_or(lines.len());
    let last = lines
        .iter()
        .rposition(|l| !l.is_empty())
        .map_or(first, |l| l.saturating_add(1));
    let mut words = lines.get(first..last).unwrap_or(&[]).join("\n");
    if words.len() > MAX_DOC_BYTES {
        let mut end = MAX_DOC_BYTES;
        while !words.is_char_boundary(end) {
            end = end.saturating_sub(1);
        }
        words.truncate(end);
    }
    words
}

/// The byte ranges of the identifiers spelled `name` within `range` of `text`, comments skipped:
/// an import's segments. An identifier written with Unicode escapes is not found.
///
/// Pinned by: `scan::tests::should_find_each_segment_and_skip_comments_when_an_import_is_read`.
pub(crate) fn identifiers(text: &str, range: ByteRange, name: &str) -> Vec<ByteRange> {
    let bytes = text.as_bytes();
    let (Ok(mut at), Ok(end)) = (
        usize::try_from(range.start().get()),
        usize::try_from(range.end().get()),
    ) else {
        return Vec::new();
    };
    let end = end.min(bytes.len());
    let mut out = Vec::new();
    while at < end {
        let rest = bytes.get(at..end).unwrap_or(&[]);
        if rest.starts_with(b"//") {
            at = rest
                .iter()
                .position(|&b| b == b'\n')
                .map_or(end, |n| at.saturating_add(n));
        } else if rest.starts_with(b"/*") {
            at = rest
                .windows(2)
                .skip(2)
                .position(|w| w == b"*/")
                .map_or(end, |n| at.saturating_add(n).saturating_add(4));
        } else if byte(bytes, at).is_some_and(is_ident_byte) {
            let to = ident_end(bytes, at).min(end);
            if bytes.get(at..to) == Some(name.as_bytes())
                && let (Ok(s), Ok(e)) = (u32::try_from(at), u32::try_from(to))
                && let Ok(found) = ByteRange::new(ByteOffset::new(s), ByteOffset::new(e))
            {
                out.push(found);
            }
            at = to.max(at.saturating_add(1));
        } else {
            at = at.saturating_add(1);
        }
    }
    out
}

/// Whether the instance creation whose type name ends at `name_end` (`new T(…)`) opens a class
/// body (`new T(…) { … }`, an anonymous class): `Some(true)` or `Some(false)` when the text says
/// so plainly, `None` when it cannot tell (a comment or a text block inside, type arguments it
/// does not follow, the end of the text). Every unsure case is `None`, which an implementations
/// answer keeps as a candidate: only a creation proved to have no body is left out.
///
/// Pinned by: `scan::tests::should_tell_an_anonymous_class_only_when_the_text_is_plain`.
pub(crate) fn opens_class_body(text: &str, name_end: usize) -> Option<bool> {
    let bytes = text.as_bytes();
    let mut at = skip_space(bytes, name_end);
    if byte(bytes, at) == Some(b'<') {
        let mut depth = 0_usize;
        loop {
            match byte(bytes, at)? {
                b'<' => depth = depth.saturating_add(1),
                b'>' => {
                    depth = depth.checked_sub(1)?;
                    if depth == 0 {
                        at = at.saturating_add(1);
                        break;
                    }
                }
                b'/' | b'"' | b'\'' | b'(' | b')' | b'{' | b'}' | b';' => return None,
                _ => {}
            }
            at = at.saturating_add(1);
        }
        at = skip_space(bytes, at);
    }
    match byte(bytes, at)? {
        b'(' => {}
        // An array creation or an initializer: no class body.
        b'[' => return Some(false),
        _ => return None,
    }
    let close = skip_parens(text, at)?;
    let inside = bytes.get(at..close)?;
    // A comment may hold an unbalanced parenthesis; a text block, quotes `skip_string` reads
    // otherwise. Either leaves the end of the arguments unknown.
    if inside.windows(2).any(|w| w == b"//" || w == b"/*")
        || inside.windows(3).any(|w| w == b"\"\"\"")
    {
        return None;
    }
    match byte(bytes, skip_space(bytes, close))? {
        b'{' => Some(true),
        b'/' => None,
        _ => Some(false),
    }
}

/// What the code before a type use says of it as a supertype ([`Code::supertype_clause`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Clause {
    /// Plainly not in a class's `extends` or `implements` clause, by one of the contexts the
    /// reader knows: a parameter's, a field's or a variable's type (after `(`, `;`, `{`, `}`, a
    /// modifier), a type argument (after `<` or a list in one), a type parameter's bound
    /// (`<T extends`, `& X`), a wildcard's (`? extends`), a cast, `throws`, `instanceof`, an
    /// import.
    No,
    /// In the `extends` or `implements` clause of the class, interface, enum or record whose name
    /// spans these bytes.
    Of(usize, usize),
    /// Any other text (a construct the reader does not follow, a Unicode escape in the code, a
    /// clause longer than [`CLAUSE_WINDOW`]): a caller keeps the use as a candidate.
    Unsure,
}

/// The furthest the reader looks back from a use, in bytes: past it the answer is
/// [`Clause::Unsure`], so a file of long lists costs each use at most this much, never the
/// length of the list.
pub(crate) const CLAUSE_WINDOW: usize = 2048;

/// The words before a type use that say it is in no supertype clause: modifiers, statement and
/// declaration keywords, and `module-info`'s. Any other word before a use is [`Clause::Unsure`].
const NOT_A_CLAUSE: [&[u8]; 33] = [
    b"final",
    b"static",
    b"public",
    b"private",
    b"protected",
    b"abstract",
    b"transient",
    b"volatile",
    b"synchronized",
    b"native",
    b"default",
    b"strictfp",
    b"return",
    b"new",
    b"throws",
    b"throw",
    b"instanceof",
    b"case",
    b"import",
    b"permits",
    b"super",
    b"yield",
    b"else",
    b"do",
    b"assert",
    b"requires",
    b"exports",
    b"opens",
    b"uses",
    b"provides",
    b"with",
    b"to",
    b"transitive",
];

/// A file's code for the backward readings: its bytes with every comment and the inside of every
/// literal blanked to spaces (newlines kept), so whatever a comment or a string holds never reads
/// as code, read forward once from the file's start, where nothing is ambiguous.
pub(crate) struct Code {
    bytes: Vec<u8>,
    /// A backslash outside every literal: a Unicode escape, which may spell any byte of the code
    /// (JLS 3.3), so no reading of this file is plain.
    escapes: bool,
}

impl Code {
    /// The code of `text`.
    ///
    /// Pinned by: `scan::tests::should_blank_comments_and_literals_when_code_is_read`.
    pub(crate) fn new(text: &str) -> Self {
        let mut bytes = text.as_bytes().to_vec();
        let mut escapes = false;
        let mut at = 0_usize;
        let blank = |bytes: &mut [u8], from: usize, to: usize| {
            for b in bytes.iter_mut().take(to).skip(from) {
                if *b != b'\n' {
                    *b = b' ';
                }
            }
        };
        let is = |bytes: &[u8], at: usize, s: &[u8]| {
            bytes.get(at..at.saturating_add(s.len())) == Some(s)
        };
        while let Some(b) = byte(&bytes, at) {
            let len = bytes.len();
            let next = at.saturating_add(1);
            if is(&bytes, at, b"//") {
                let end = bytes
                    .iter()
                    .skip(at)
                    .position(|&c| c == b'\n')
                    .map_or(len, |p| at.saturating_add(p));
                blank(&mut bytes, at, end);
                at = end;
            } else if is(&bytes, at, b"/*") {
                let end = bytes
                    .windows(2)
                    .skip(at.saturating_add(2))
                    .position(|w| w == b"*/")
                    .map_or(len, |p| {
                        at.saturating_add(2).saturating_add(p).saturating_add(2)
                    });
                blank(&mut bytes, at, end);
                at = end;
            } else if is(&bytes, at, b"\"\"\"") {
                let mut end = at.saturating_add(3);
                while end < len && !is(&bytes, end, b"\"\"\"") {
                    end = end.saturating_add(if byte(&bytes, end) == Some(b'\\') {
                        2
                    } else {
                        1
                    });
                }
                let end = end.saturating_add(3).min(len);
                blank(&mut bytes, at.saturating_add(1), end.saturating_sub(1));
                at = end;
            } else if b == b'"' || b == b'\'' {
                let mut end = next;
                while let Some(c) = byte(&bytes, end) {
                    if c == b || c == b'\n' {
                        break;
                    }
                    end = end.saturating_add(if c == b'\\' { 2 } else { 1 });
                }
                let end = end.min(len);
                blank(&mut bytes, next, end);
                at = end.saturating_add(1);
            } else {
                escapes |= b == b'\\';
                at = next;
            }
        }
        Self { bytes, escapes }
    }

    /// Whether the type use starting at `start` is a supertype in a class's `extends` or
    /// `implements` clause, and of which class: read backwards past the use's qualifier, the
    /// supertypes and type annotations before it in the list, to the keyword, then past an
    /// `extends` before an `implements`, the class's record header and type parameters, to its
    /// name and its `class`, `interface`, `enum` or `record`. A summary leaves local classes out
    /// (IDX-07), so this is how an implementations answer finds them. The reading is an
    /// allowlist: only the contexts [`Clause::No`] names are `No`; anything else it does not
    /// follow is [`Clause::Unsure`], which the answer keeps as a candidate, never as nothing.
    ///
    /// Pinned by: `scan::tests::should_find_the_class_of_a_supertype_clause_only_when_the_text_is_plain`
    /// and `::should_be_unsure_when_a_clause_is_longer_than_the_window`.
    pub(crate) fn supertype_clause(&self, start: usize) -> Clause {
        if self.escapes {
            return Clause::Unsure;
        }
        // The window, begun where no word is cut.
        let mut floor = start.saturating_sub(CLAUSE_WINDOW);
        while floor > 0 && floor < start && byte(&self.bytes, floor).is_some_and(is_ident_byte) {
            floor = floor.saturating_add(1);
        }
        let Some(window) = self.bytes.get(floor..) else {
            return Clause::Unsure;
        };
        match clause(window, start.saturating_sub(floor)) {
            Some(Clause::Of(from, to)) => {
                Clause::Of(from.saturating_add(floor), to.saturating_add(floor))
            }
            Some(other) => other,
            None => Clause::Unsure,
        }
    }

    /// The names (byte ranges) of every class, interface, enum and record the code declares, by
    /// the word before them; `None` when the file has a Unicode escape, which may spell one.
    ///
    /// Pinned by: `scan::tests::should_name_every_declared_class_when_the_code_is_plain`.
    pub(crate) fn declared_names(&self) -> Option<Vec<(usize, usize)>> {
        if self.escapes {
            return None;
        }
        let b = &self.bytes;
        let mut names = Vec::new();
        let mut at = 0_usize;
        while at < b.len() {
            if !byte(b, at).is_some_and(is_ident_byte) {
                at = at.saturating_add(1);
                continue;
            }
            let end = ident_end(b, at);
            let after_dot = skip_space_back(b, at)
                .checked_sub(1)
                .and_then(|p| byte(b, p))
                == Some(b'.');
            if matches!(
                b.get(at..end),
                Some(b"class" | b"interface" | b"enum" | b"record")
            ) && !after_dot
            {
                let name = skip_space(b, end);
                let name_end = ident_end(b, name);
                if name_end > name && !byte(b, name).is_some_and(|c| c.is_ascii_digit()) {
                    names.push((name, name_end));
                }
            }
            at = end;
        }
        Some(names)
    }

    /// Whether the code opens a brace in `from..to`: everywhere in a file with a Unicode escape
    /// in its code, since `\u007b` is a brace once the escape is decoded (JLS 3.3).
    ///
    /// Pinned by: `scan::tests::should_see_a_brace_when_the_file_has_a_unicode_escape`.
    pub(crate) fn opens_brace(&self, from: usize, to: usize) -> bool {
        if self.escapes {
            return true;
        }
        self.bytes
            .get(from..to.min(self.bytes.len()))
            .is_none_or(|s| s.contains(&b'{'))
    }
}

/// Before `end`, past one type as written in a supertype list (`a.b.C<D, E<F>>`): its start, or
/// `None` when the code is not that plainly.
fn type_back(text: &[u8], end: usize) -> Option<usize> {
    let mut at = skip_space_back(text, end);
    if byte(text, at.checked_sub(1)?) == Some(b'>') {
        let mut depth = 0_usize;
        loop {
            at = at.checked_sub(1)?;
            match byte(text, at)? {
                b'>' => depth = depth.saturating_add(1),
                b'<' => {
                    depth = depth.checked_sub(1)?;
                    if depth == 0 {
                        break;
                    }
                }
                b'"' | b'\'' | b'(' | b')' | b'{' | b'}' | b';' | b'@' => return None,
                _ => {}
            }
        }
        at = skip_space_back(text, at);
    }
    qualified_back(text, at)
}

/// Before `end`, past one dotted name (`a.b.C`): its start.
fn qualified_back(text: &[u8], end: usize) -> Option<usize> {
    let mut start = ident_back(text, end)?;
    loop {
        let before = skip_space_back(text, start);
        if byte(text, before.checked_sub(1)?) != Some(b'.') {
            return Some(start);
        }
        start = ident_back(text, skip_space_back(text, before.checked_sub(1)?))?;
    }
}

/// Back from `end` past one balanced group closed at `end - 1` by `close` and opened by `open`:
/// the group's start, or `None` when the code is not plain (a brace, a statement's end, the
/// window's start). A literal's inside is blank in [`Code`], so its quotes are passed over.
fn group_back(text: &[u8], end: usize, open: u8, close: u8) -> Option<usize> {
    let mut at = end;
    let mut depth = 0_usize;
    loop {
        at = at.checked_sub(1)?;
        match byte(text, at)? {
            b if b == close => depth = depth.saturating_add(1),
            b if b == open => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(at);
                }
            }
            b'{' | b'}' | b';' => return None,
            _ => {}
        }
    }
}

/// Before `end`, past a type annotation (`@a.Ann`, `@Ann(x = 1)`) ending there: its `@`'s offset,
/// or `None` when no annotation ends there.
fn annotation_back(text: &[u8], end: usize) -> Option<usize> {
    let mut at = skip_space_back(text, end);
    if byte(text, at.checked_sub(1)?) == Some(b')') {
        at = skip_space_back(text, group_back(text, at, b'(', b')')?);
    }
    let name = qualified_back(text, at)?;
    let at = skip_space_back(text, name).checked_sub(1)?;
    (byte(text, at) == Some(b'@')).then_some(at)
}

/// [`Code::supertype_clause`] over a window of code (`None`: [`Clause::Unsure`]).
fn clause(b: &[u8], start: usize) -> Option<Clause> {
    // The qualifier of a qualified use (`a.b.Shape` when the site is `Shape`).
    let mut at = start;
    loop {
        let before = skip_space_back(b, at);
        let dot = before.checked_sub(1)?;
        if byte(b, dot) != Some(b'.') {
            at = before;
            break;
        }
        at = ident_back(b, skip_space_back(b, dot))?;
    }
    // The type annotations and supertypes before it in the list, to the keyword.
    let mut listed = false;
    let keyword = loop {
        let prev = at.checked_sub(1)?;
        match byte(b, prev)? {
            b',' => {
                at = skip_space_back(b, type_back(b, prev)?);
                listed = true;
            }
            b'<' | b'(' | b'?' | b'&' | b'=' | b';' | b'{' | b'}' | b'>' | b'[' | b']' | b':'
            | b'!' | b'|' | b'+' | b'-' | b'*' | b'/' | b'%' | b'^' | b'~' | b'@' => {
                return Some(Clause::No);
            }
            b')' => at = skip_space_back(b, annotation_back(b, at)?),
            c if is_ident_byte(c) => {
                if let Some(annotation) = annotation_back(b, at) {
                    at = skip_space_back(b, annotation);
                    continue;
                }
                let word_start = ident_back(b, at)?;
                let word = b.get(word_start..at)?;
                if word == b"extends" || word == b"implements" {
                    at = word_start;
                    break word;
                }
                // In a list of types only a keyword or an annotation comes before an element: a
                // word there makes the element a name, as in a parameter list.
                return (listed || NOT_A_CLAUSE.contains(&word)).then_some(Clause::No);
            }
            _ => return None,
        }
    };
    // An `extends` before an `implements`, then the class's record header and type parameters,
    // then its name and keyword.
    at = skip_space_back(b, at);
    let mut prev = byte(b, at.checked_sub(1)?)?;
    if prev == b'?' {
        return Some(Clause::No);
    }
    if keyword == b"implements"
        && let Some(base) = type_back(b, at)
        && let base_end = skip_space_back(b, base)
        && let Some(word) = ident_back(b, base_end)
        && b.get(word..base_end) == Some(b"extends")
    {
        at = skip_space_back(b, word);
        prev = byte(b, at.checked_sub(1)?)?;
    }
    if prev == b')' {
        at = skip_space_back(b, group_back(b, at, b'(', b')')?);
        prev = byte(b, at.checked_sub(1)?)?;
    }
    if prev == b'>' {
        at = skip_space_back(b, group_back(b, at, b'<', b'>')?);
    }
    let name_end = at;
    let name_start = ident_back(b, name_end)?;
    let keyword_end = skip_space_back(b, name_start);
    match byte(b, keyword_end.checked_sub(1)?)? {
        // A type parameter's bound: `<T extends Shape>`, `<K, T extends Shape>`.
        b'<' | b',' => Some(Clause::No),
        c if is_ident_byte(c) => {
            let word = b.get(ident_back(b, keyword_end)?..keyword_end)?;
            matches!(word, b"class" | b"interface" | b"enum" | b"record")
                .then_some(Clause::Of(name_start, name_end))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    thread_local! {
        /// How many bytes [`byte`] was asked for.
        pub(super) static READ: core::cell::Cell<usize> = const { core::cell::Cell::new(0) };
    }

    /// The bytes that `reading` asks for.
    fn read(reading: impl FnOnce()) -> usize {
        READ.with(|read| read.set(0));
        reading();
        READ.with(core::cell::Cell::get)
    }

    /// Tokens that open something and never close it, or close what nothing opened, each with a name `x`.
    const REPEATED: [&str; 27] = [
        "x<",
        "x>",
        "x(",
        "x)",
        "x[",
        "x{",
        "x,",
        "x.",
        "x\"",
        "x'",
        "x\"\"\"",
        "x/*",
        "x;",
        "@x(",
        "case x,",
        ".x().",
        "> x ",
        "var x=new A<",
        "var x=new @A(",
        "var x=new A.",
        "new x(",
        "((x)",
        "((x<",
        "(x).",
        "new x<A>.",
        ").x",
        ">().x",
    ];

    /// `token`, `times` over, in the code and in a comment.
    fn repeated(token: &str, times: usize) -> [String; 2] {
        let all = token.repeat(times);
        [format!("/*{all}*/ x.x"), all]
    }

    /// A reading at one place of a text costs what is near it: one that goes on to the end of the file is quadratic
    /// once it is asked for each place.
    #[test]
    fn should_read_no_more_than_a_window_when_a_token_is_repeated() {
        // given: the readings that a query asks for many names of one file
        type Reading = fn(&str, &Code, usize, usize);
        let readings: [(&str, Reading); 5] = [
            ("before", |text, _, start, _| _ = before(text, start)),
            ("type_of_value", |text, _, start, _| {
                _ = type_of_value(text, start);
            }),
            ("type_made", |text, _, _, end| _ = type_made(text, end)),
            ("supertype_clause", |_, code, start, _| {
                _ = code.supertype_clause(start);
            }),
            ("opens_class_body", |text, _, _, end| {
                _ = opens_class_body(text, end);
            }),
        ];
        let mut over = BTreeSet::new();
        for token in REPEATED {
            let name = token.find('x').unwrap();
            for text in repeated(token, 20_000) {
                let code = Code::new(&text);
                let first = text.find(token).unwrap();
                for (reading, ask) in readings {
                    for nth in [2, 10_000, 19_999] {
                        // when
                        let start = first + nth * token.len() + name;
                        let cost = read(|| ask(&text, &code, start, start + 1));
                        if cost > 6 * VALUE {
                            over.insert((reading, token));
                        }
                    }
                }
            }
        }
        // then: the arguments of an instance creation are still read to their end, IDX-77
        let known = ["@x(", "new x(", "x(", "x<"].map(|token| ("opens_class_body", token));
        assert_eq!(over, BTreeSet::from(known));
    }

    /// The same of the one reading that looks at each place of a text by itself.
    #[test]
    fn should_read_a_window_for_each_place_when_the_types_of_a_repeated_name_are_asked() {
        let mut over = BTreeSet::new();
        for token in REPEATED {
            // given
            for text in repeated(token, 3_000) {
                // when
                let cost = read(|| _ = types_of(&text, "x"));
                if cost > 3_000 * 4 * DECLARATION {
                    over.insert(token);
                }
            }
        }
        // then: type arguments before a name are still read back to where they open, IDX-77
        assert_eq!(over, BTreeSet::from(["> x ", "x>"]));
    }

    #[test]
    fn should_find_the_class_of_a_supertype_clause_only_when_the_text_is_plain() {
        // given: each text with the use of `Shape` asked about (the last one)
        let cases: [(&str, Clause); 33] = [
            ("{ class Local implements Shape {", Clause::Of(8, 13)),
            (
                "{ record R(int x) implements Comparable<R>, Shape {",
                Clause::Of(9, 10),
            ),
            (
                "{ class L<T extends Number> extends a.b.Shape {",
                Clause::Of(8, 9),
            ),
            ("{ interface I extends A, Shape {", Clause::Of(12, 13)),
            ("{ enum E implements Op<X, Y>, Shape {", Clause::Of(7, 8)),
            (
                "{ class Local extends Base implements Shape {",
                Clause::Of(8, 13),
            ),
            (
                "{ class Local extends Base<T> implements Shape {",
                Clause::Of(8, 13),
            ),
            (
                "{ class L<T> extends Base<T> implements A, Shape {",
                Clause::Of(8, 9),
            ),
            (
                "{ non-sealed class L extends B implements Shape {",
                Clause::Of(19, 20),
            ),
            (
                "{ class Local // a local shape\n implements Shape {",
                Clause::Of(8, 13),
            ),
            (
                "{ class L implements\n // the one\n Shape {",
                Clause::Of(8, 9),
            ),
            ("{ class L implements /* c */ Shape {", Clause::Of(8, 9)),
            ("{ class L implements @Ann Shape {", Clause::Of(8, 9)),
            ("{ class L implements @a.Ann Shape {", Clause::Of(8, 9)),
            ("{ class L implements @a.b.Ann X, Shape {", Clause::Of(8, 9)),
            ("{ class L implements @A(1) X, Shape {", Clause::Of(8, 9)),
            (
                "{ record R(@Size(max = 1, message = \"x\") String s) implements Shape {",
                Clause::Of(9, 10),
            ),
            ("{ class L \\u0069mplements Shape {", Clause::Unsure),
            ("{ class L implements Outer<X>.Shape {", Clause::Unsure),
            ("{ class L wraps Shape {", Clause::Unsure),
            ("void m(Shape s) {", Clause::No),
            ("void m(int a, Shape s) {", Clause::No),
            ("List<? extends Shape> all;", Clause::No),
            ("<T extends Shape> void m() {", Clause::No),
            ("class A<K, T extends Shape> {", Clause::No),
            ("<T extends A & Shape> void m() {", Clause::No),
            ("Map<K, Shape> m;", Clause::No),
            ("final Shape s = null;", Clause::No),
            ("{ Shape s;", Clause::No),
            ("{ @Nullable Shape s;", Clause::No),
            ("void m() throws A, Shape {", Clause::No),
            ("x = (Shape) y;", Clause::No),
            ("Shape s;", Clause::Unsure),
        ];

        // when
        let got: Vec<Clause> = cases
            .iter()
            .map(|(text, _)| Code::new(text).supertype_clause(text.rfind("Shape").unwrap()))
            .collect();

        // then
        let expected: Vec<Clause> = cases.iter().map(|(_, c)| *c).collect();
        assert_eq!(got, expected);
    }

    #[test]
    fn should_be_unsure_when_a_clause_is_longer_than_the_window() {
        // given: a local class whose list puts the use further back than the window, and one
        // just inside it
        let list = |n: usize| format!("{{ class L implements {}Shape {{", "Other, ".repeat(n));
        let far = list(CLAUSE_WINDOW / 7 + 1);
        let near = list(CLAUSE_WINDOW / 7 - 10);

        // when
        let got = [&far, &near].map(|t| Code::new(t).supertype_clause(t.rfind("Shape").unwrap()));

        // then
        assert_eq!(got, [Clause::Unsure, Clause::Of(8, 9)]);
    }

    #[test]
    fn should_blank_comments_and_literals_when_code_is_read() {
        // given
        let text = "a /* b */ c // d\n\"e\\\"f\" 'g' \"\"\"\nh\n\"\"\" i";

        // when
        let code = Code::new(text);

        // then: the same length, newlines kept, only code left
        assert_eq!(
            String::from_utf8(code.bytes).unwrap(),
            "a         c     \n\"    \" ' ' \"  \n \n  \" i"
        );
        assert!(!code.escapes);
        assert!(Code::new("class \\u0041 {}").escapes);
    }

    #[test]
    fn should_see_a_brace_when_the_file_has_a_unicode_escape() {
        // given: a block opened by an escape, and the same text written plainly with no brace
        let escaped = "class H implements T \\u007b \\u007b class L extends T {} \\u007d }";
        let plain = "class H implements T  class L extends T {} }";
        let to = |text: &str| text.find("class L").unwrap();
        // when
        let seen = Code::new(escaped).opens_brace(7, to(escaped));
        let unseen = Code::new(plain).opens_brace(7, to(plain));
        // then
        assert_eq!((seen, unseen), (true, false));
    }

    #[test]
    fn should_name_every_declared_class_when_the_code_is_plain() {
        // given
        let text = "class A { void m() { record R(int x) {} Object o = A.class; // class C\n enum E {} } }";

        // when
        let names = Code::new(text).declared_names().unwrap();

        // then
        let spans: Vec<&str> = names.iter().map(|&(s, e)| &text[s..e]).collect();
        assert_eq!(spans, ["A", "R", "E"]);
        assert_eq!(Code::new("class \\u0041 {}").declared_names(), None);
    }

    #[test]
    fn should_tell_an_anonymous_class_only_when_the_text_is_plain() {
        // given: each text with the end of `T`'s name after `new `
        let cases = [
            ("new T() {}", Some(true)),
            ("new T(a, b)\n    { void m() {} }", Some(true)),
            ("new T<String>(x) {", Some(true)),
            ("new T<Map<K, V>>(f(1), \")\") {", Some(true)),
            ("new T();", Some(false)),
            ("new T(a).run();", Some(false)),
            ("new T[3];", Some(false)),
            ("new T(/* ) */ a) {}", None),
            ("new T(a) // {\n;", None),
            ("new T(\"\"\"\n)\n\"\"\") {", None),
            ("new T(a", None),
            ("new T", None),
        ];
        for (text, want) in cases {
            // when
            let got = opens_class_body(text, 5);
            // then
            assert_eq!(got, want, "{text}");
        }
    }

    fn at(text: &str, needle: &str) -> usize {
        text.find(needle).unwrap()
    }

    #[test]
    fn should_read_the_receiver_when_a_name_follows_a_dot() {
        // given
        let text = "a = Billing . standard(); this.audit(x); f().g(); x::y; super.z(); h();";
        // when
        let found = [
            before(text, at(text, "standard")),
            before(text, at(text, "audit")),
            before(text, at(text, "g()")),
            before(text, at(text, "y;")),
            before(text, at(text, "z()")),
            before(text, at(text, "h()")),
        ];
        // then
        let billing = at(text, "Billing");
        assert_eq!(
            found,
            [
                Before::Ident {
                    start: billing,
                    end: billing + 7
                },
                Before::This,
                Before::Other,
                Before::Ident {
                    start: at(text, "x::"),
                    end: at(text, "x::") + 1
                },
                Before::Other,
                Before::Nothing,
            ]
        );
    }

    #[test]
    fn should_join_the_qualifier_when_a_type_name_is_qualified() {
        // given
        let text = "com . acme.Money m; Money n;";
        let first = at(text, "Money");
        let second = at(text, "Money n");
        // when
        let qualified = dotted_ending_at(text, first, first + 5);
        let simple = dotted_ending_at(text, second, second + 5);
        // then
        assert_eq!(qualified.as_deref(), Some("com.acme.Money"));
        assert_eq!(simple.as_deref(), Some("Money"));
    }

    #[test]
    fn should_find_an_anonymous_body_when_the_site_is_inside_one() {
        // given
        let text = "Runnable task() { return new Runnable() { public void run() { size(); } }; }";
        // when
        let scope = scope(text, 0, at(text, "size"));
        // then
        assert!(scope.anonymous);
        assert!(scope.open());
    }

    #[test]
    fn should_find_an_anonymous_body_when_its_type_is_annotated() {
        // given
        let text = "void m() { Object o = new @A(x = 1) Object() { void z() { size(); } }; }";
        // when
        let scope = scope(text, 0, at(text, "size"));
        // then
        assert!(scope.open());
    }

    #[test]
    fn should_close_an_anonymous_body_when_the_site_is_after_it() {
        // given
        let text = "void m() { Object o = new Object() { int x() { return 1; } }; size(); \
                    int[] a = new int[] {1}; String s = \"new X() {\"; char c = '{'; \
                    /* new Y() { */ new Z(); after(); }";
        // when
        let first = scope(text, 0, at(text, "size"));
        let second = scope(text, 0, at(text, "after"));
        // then
        assert_eq!(first, Scope::default());
        assert_eq!(second, Scope::default());
    }

    #[test]
    fn should_tell_keys_labels_and_binders_when_bare_names_are_read() {
        // given
        let key = "@Column(name = \"n\") String name; x == name;";
        let label = "switch (c) { case RED: f(RED); case A, B -> g(); }";
        let member = "int f(Object o, List<String> vs) { if (o instanceof Integer count) return count; \
                      vs.forEach(text -> text.length()); h((a, item) -> 0); return field + other; }";
        let field = "@Nullable private final Billing billing = Billing.standard();";
        // when
        let keys = [
            is_element_key(key, at(key, "name ="), at(key, "name =") + 4),
            is_element_key(key, at(key, "name;"), at(key, "name;") + 4),
        ];
        let labels = [
            is_case_label(label, at(label, "RED:")),
            is_case_label(label, at(label, "RED)")),
            is_case_label(label, at(label, "B ->")),
        ];
        let binders = [
            may_bind_locally(member, 0, member.len(), "count"),
            may_bind_locally(member, 0, member.len(), "text"),
            may_bind_locally(member, 0, member.len(), "item"),
            may_bind_locally(member, 0, member.len(), "field"),
            may_bind_locally(member, 0, member.len(), "other"),
            may_bind_locally(field, 0, field.len(), "Billing"),
            may_bind_locally(field, 0, field.len(), "billing"),
        ];
        // then
        assert_eq!(keys, [true, false]);
        assert_eq!(labels, [true, false, true]);
        assert_eq!(binders, [true, true, true, false, false, false, true]);
    }

    #[test]
    fn should_read_the_qualifier_when_this_is_qualified() {
        // given
        let text = "Outer.this.close(); this.open();";
        // when
        let qualified = before(text, at(text, "close"));
        let plain = before(text, at(text, "open"));
        // then
        assert_eq!(qualified, Before::QualifiedThis { start: 0, end: 5 });
        assert_eq!(plain, Before::This);
    }

    #[test]
    fn should_find_a_local_class_body_when_the_site_is_inside_one() {
        // given
        let text = "void m() { class Local extends Base { void run() { size(); } } after(); }";
        // when
        let inside = scope(text, 0, at(text, "size"));
        let after = scope(text, 0, at(text, "after"));
        // then
        assert!(inside.open());
        assert!(!after.open());
        assert_eq!(after.local_types, vec!["Local".to_owned()]);
    }

    #[test]
    fn should_record_local_types_when_a_method_declares_one() {
        // given
        let text = "void m() { class Local {} Object c = Local.class; use(); }";
        // when
        let scope = scope(text, 0, at(text, "use"));
        // then
        assert_eq!(scope.local_types, vec!["Local".to_owned()]);
        assert!(!scope.open());
    }

    #[test]
    fn should_call_the_scope_unknown_when_a_comment_or_literal_never_ends() {
        // given
        let comment = "void m() { /* never closed x(); ";
        let literal = "void m() { String s = \"never closed\n x(); }";
        // when
        let first = scope(comment, 0, comment.len());
        let second = scope(literal, 0, at(literal, "x()"));
        // then
        assert!(first.open());
        assert!(second.open());
    }

    #[test]
    fn should_find_a_type_parameter_when_a_signature_declares_one() {
        // given
        let method =
            "@SafeVarargs(x = \")\") public static <T extends Comparable<T>, U> T pick(T a, U b)";
        let generic_return = "public List<Receipt> receipts()";
        let class = "class Box<E extends Base<Money>> extends Base<Receipt>";
        let field = "private final List<Receipt> receipts";
        // The second review's N5: the class's name inside an annotation's argument.
        let annotated = "@SuppressWarnings(\"Box3\") class Box3<Money>";
        let annotation_type = "public @interface Tag";
        // when
        let found = [
            declares_type_parameter(method, "pick", DeclKind::Method, "T"),
            declares_type_parameter(method, "pick", DeclKind::Method, "U"),
            declares_type_parameter(method, "pick", DeclKind::Method, "Comparable"),
            declares_type_parameter(generic_return, "receipts", DeclKind::Method, "Receipt"),
            declares_type_parameter(class, "Box", DeclKind::Class, "E"),
            declares_type_parameter(class, "Box", DeclKind::Class, "Money"),
            declares_type_parameter(class, "Box", DeclKind::Class, "Receipt"),
            declares_type_parameter(field, "receipts", DeclKind::Field, "Receipt"),
            declares_type_parameter(annotated, "Box3", DeclKind::Class, "Money"),
            declares_type_parameter(annotation_type, "Tag", DeclKind::Annotation, "Tag"),
        ];
        // then
        assert_eq!(
            found,
            [
                true, true, false, false, true, false, false, false, true, false
            ]
        );
    }

    #[test]
    fn should_find_a_type_parameter_when_annotations_stand_in_the_clause() {
        for (clause, want) in [
            ("<@N T>", true),
            ("<@N(\"<\") @a.b.M(x = { 1, 2 }) T extends B>", true),
            ("<U extends @N(\"<\") B, T>", true),
            ("<U extends @N(\">\") B, T>", true),
            (
                "<U extends @N(\"T,\") C<@M(',') D, E<T[]>> & F, @N T>",
                true,
            ),
            // a format character is no part of the name
            ("<T\u{ad}>", true),
            // what cannot be followed
            ("<@ N U>", true),
            ("<U V>", true),
            ("<U extends B", true),
            ("<@N(\"U>", true),
            ("<@T U>", false),
            ("<@N(T.class) U extends @T C<T>, V>", false),
            ("<\u{c4}>", false),
            ("", false),
        ] {
            // given
            let class = format!("@N(\"<T>\") class H{clause} extends D<T>");
            let method = format!("public {clause} D<T> m(T a)");
            // when
            let found = [
                declares_type_parameter(&class, "H", DeclKind::Class, "T"),
                declares_type_parameter(&method, "m", DeclKind::Method, "T"),
            ];
            // then
            assert_eq!(found, [want; 2], "{clause}");
        }
    }

    #[test]
    fn should_say_whether_a_declaration_has_type_parameters_when_its_signature_is_read() {
        // given
        let (class, method) = (DeclKind::Class, DeclKind::Method);
        for (signature, declared, kind, want) in [
            ("public class B<T> extends A<T>", "B", class, true),
            ("class B extends A<String>", "B", class, false),
            ("@N(\"B<T>\") class B", "B", class, false),
            ("static <T> void f(T a)", "f", method, true),
            (
                "<T extends C<T>, @N(\">\") U> void f(T a)",
                "f",
                method,
                true,
            ),
            ("List<String> f(List<T> a)", "f", method, false),
            ("List<String> f", "f", DeclKind::Field, false),
            // what cannot be followed
            ("@N(\" class B", "B", class, true),
            ("class \\u0042", "B", class, true),
        ] {
            // when
            let found = has_type_parameters(signature, declared, kind);
            // then
            assert_eq!(found, want, "{signature}");
        }
    }

    #[test]
    fn should_read_the_parameters_when_a_method_s_signature_writes_them() {
        // given: the own type parameters, and each parameter's type
        type Want = Option<(&'static str, &'static [&'static str])>;
        let cases: [(&str, Want); 22] = [
            ("void f()", Some(("", &[]))),
            ("void f( )", Some(("", &[]))),
            ("public void f(T a)", Some(("", &["T"]))),
            ("void f(final T a, int b)", Some(("", &["T", "int"]))),
            (
                "void f(T[] a, T... b, T c[], T [] d[])",
                Some(("", &["T[]", "T...", "T[]", "T[][]"])),
            ),
            ("void f(List<T> a)", Some(("", &["List<T>"]))),
            (
                "void f(Map< K,List<V> > [] a, V b)",
                Some(("", &["Map<K,List<V>>[]", "V"])),
            ),
            (
                "void f(List<?extends  T> a, List<? super T> b)",
                Some(("", &["List<?extends T>", "List<?super T>"])),
            ),
            (
                "void f(java.util.List<T> a)",
                Some(("", &["java.util.List<T>"])),
            ),
            ("void f(Outer<T>.Inner a)", Some(("", &["Outer<T>.Inner"]))),
            (
                "<U extends A<U> & B, V> java.util.List<U>[] f(U a)",
                Some(("U extends A<U>&B,V", &["U"])),
            ),
            (
                "@N(\"f(\") public <@M(')') U> @N(x = \"(\") List<U> f(@N(\",)\") U a, T b)",
                Some(("U", &["U", "T"])),
            ),
            (
                "void f(java.lang.@N(\")\") Object a, List<@N String> b)",
                Some(("", &["java.lang.Object", "List<String>"])),
            ),
            (
                "void f(T @N(\"),\") [] a, T @M ... b, T @M c)",
                Some(("", &["T[]", "T...", "T"])),
            ),
            ("void f(B<T> this, T a)", Some(("", &["T"]))),
            ("void f(Outer Outer.this, T a)", Some(("", &["T"]))),
            ("int f(T a)[] throws E", Some(("", &["T"]))),
            ("void f(Żółć ą)", Some(("", &["Żółć"]))),
            // what cannot be followed
            ("void f(\\u0054 a)", None),
            ("void f(T a", None),
            ("void f(T)", None),
            ("void f", None),
        ];
        for (signature, want) in cases {
            // when
            let found = written_parameters(signature, "f");
            // then
            let want = want.map(|(own, types)| WrittenParameters {
                own: own.to_owned(),
                types: types.iter().map(|&of| of.to_owned()).collect(),
            });
            assert_eq!(found, want, "{signature}");
        }
    }

    #[test]
    fn should_strip_the_comment_markers_when_javadoc_is_read() {
        // given
        let comment =
            "/**\n     * Charges {@code amount} once.\n     *\n     * Twice is wrong.\n     */";
        // when
        let words = javadoc_words(comment);
        // then
        assert_eq!(words, "Charges {@code amount} once.\n\nTwice is wrong.");
        assert_eq!(javadoc_words("/** One line. */"), "One line.");
    }

    #[test]
    fn should_read_the_type_before_a_variable_when_it_is_declared_anywhere() {
        // given
        let cases: [(&str, &[&str]); 11] = [
            ("void m(final A x, B y) {}", &["A"]),
            ("a.b.C<D, E<F>> x = 1; G\n  x;", &["C", "G"]),
            ("; A y = f(1, 2), x = y;", &["A"]),
            ("} @N(\")\") final a.B<C> y, z = null, x;", &["B"]),
            // nothing that a type's name can be: no name, or a word that no type has
            ("x.f(); (x); !x; f(a, x); y = x;", &["a"]),
            ("return x; A xx; A yx;", &["return"]),
            ("A[] x; int x;", &["int"]),
            ("var x = new a.B<C>.D(1);", &["D"]),
            (
                "for (var x : new A()) x = new B(); var x = y; var x; var x == new C();",
                &[],
            ),
            (", x", &[]),
            ("x", &[]),
        ];
        for (text, want) in cases {
            // when
            let found = types_of(text, "x");
            // then
            assert_eq!(found, want, "{text}");
        }
    }

    #[test]
    fn should_say_that_a_name_may_follow_a_call_when_one_or_a_comment_is_before_its_dot() {
        for (before, follows) in [
            ("a.build().", Some(Call::Build)),
            ("a.build ( )\n    . ", Some(Call::Build)),
            ("a.b(1).", Some(Call::Other)),
            ("a.rebuild().", Some(Call::Other)),
            ("(a).", Some(Call::Other)),
            ("a.b() // here\n    .", Some(Call::Build)),
            ("a.b() /* here */.", Some(Call::Build)),
            ("a.b()./* here */ ", Some(Call::Build)),
            ("a.b(). // here\n    ", Some(Call::Build)),
            // no call, whatever a line before says
            ("// here\n a.", None),
            ("a::", None),
            ("", None),
        ] {
            // given
            let text = format!("{before}name()");
            // when
            let found = may_follow_a_call(&text, before.len());
            // then
            assert_eq!(found, follows, "{before:?}");
        }
    }

    #[test]
    fn should_read_what_a_method_returns_when_its_signature_writes_it() {
        for (signature, names) in [
            ("A name()", Some(vec!["A"])),
            (
                "@X(1) public static <T extends B<T>> A.B<T> name(int a)",
                Some(vec!["A", "B"]),
            ),
            ("void name()", Some(vec!["void"])),
            ("A[] name()", None),
            ("name(int a)", None),
            ("A names()", None),
        ] {
            // given
            let declared = "name";
            // when
            let found = type_of_result(signature, declared);
            // then
            assert_eq!(found, names, "{signature}");
        }
    }

    #[test]
    fn should_read_the_type_of_a_value_when_new_or_a_cast_is_before_the_dot() {
        for (value, want) in [
            ("= new A()", Some("A")),
            ("(new a . B<C, D>.E<>(f(1), new G()))\n ", None),
            ("= new a . B<C, D>.E<>(f(1), new G())\n ", Some("E")),
            ("return new A(() -> { b(); })", Some("A")),
            ("= ((A) o)", Some("A")),
            (
                "= ( (@N(1) a.B<C>.D) new E() { int f() { return 1; } })",
                Some("D"),
            ),
            ("= ((A & B) o)", None),
            ("= ((A[]) o)", None),
            ("= (o)", None),
            ("= a(o)", None),
            ("= renew A()", None),
            ("= )", None),
            ("= a", None),
        ] {
            // given
            let text = format!("{value}.at");
            // when
            let found = type_of_value(&text, text.len() - 2);
            // then
            assert_eq!(found, want, "{text}");
        }
    }

    #[test]
    fn should_say_whether_a_class_extends_another_when_a_header_is_read() {
        // given
        let cases = [
            ("class A extends B", Some(true)),
            (
                "@Named(\"class A extends B\") public final class A implements B",
                Some(false),
            ),
            ("class A<T extends B<T>> implements C", Some(false)),
            ("class A<@N(\">\") T extends B<T>> extends C<T>", Some(true)),
            ("class A", Some(false)),
            ("enum A implements B", None),
        ];
        for (signature, extends_one) in cases {
            // when
            let found = extends(signature, "A");
            // then
            assert_eq!(found, extends_one, "{signature}");
        }
    }

    #[test]
    fn should_read_a_field_s_type_when_its_signature_writes_one() {
        // given
        let cases: [(&str, Option<&[&str]>); 17] = [
            ("A x", Some(&["A"])),
            ("private static final A x", Some(&["A"])),
            ("transient volatile A x", Some(&["A"])),
            ("@N(\")\") @a.b.M final A x", Some(&["A"])),
            ("A<B, C<D[]>> x", Some(&["A"])),
            ("A<@N(\">\") B> x", Some(&["A"])),
            ("A<B>.C x", Some(&["A", "C"])),
            ("a . b.@N(1) C x", Some(&["a", "b", "C"])),
            // a type by the variable's name, and a name that begins with it
            ("x x", Some(&["x"])),
            ("A xx", None),
            ("A[] x", None),
            ("A x[]", None),
            ("A @N [] x", None),
            ("A... x", None),
            ("A<B x", None),
            ("@N(\"A x", None),
            ("x", None),
        ];
        for (signature, want) in cases {
            // when
            let found = type_of_field(signature, "x").map(|(names, _)| names);
            // then
            assert_eq!(found.as_deref(), want, "{signature}");
        }
    }

    #[test]
    fn should_count_the_type_arguments_of_a_field_when_its_first_name_has_some() {
        // given
        let cases = [
            ("private Entry x", None),
            ("private Entry<String> x", Some(1)),
            (
                "final Entry <Map<A, B>, @N(a = \"<,\", b = 1) C[]> x",
                Some(2),
            ),
            ("@N({1, 2}) Map.Entry<A, B> x", None),
            ("Outer<A, B, C>.Inner<D> x", Some(3)),
        ];
        for (signature, expected) in cases {
            // when
            let found = type_of_field(signature, "x");
            // then
            assert_eq!(found.map(|(_, count)| count), Some(expected), "{signature}");
        }
    }

    #[test]
    fn should_count_a_type_s_parameters_when_its_signature_declares_them() {
        // given
        let cases = [
            ("class A", Some(0)),
            ("public final class A extends B<C, D>", Some(0)),
            ("@N(\"A<X>\") class A<K extends Comparable<K>, V>", Some(2)),
            ("interface A <T>", Some(1)),
            ("record A<T>(Map<T, T> all)", Some(1)),
            ("class A<T", None),
            ("class B<T>", None),
        ];
        for (signature, expected) in cases {
            // when
            let count = count_of_type_parameters(signature, "A");
            // then
            assert_eq!(count, expected, "{signature}");
        }
    }

    #[test]
    fn should_give_each_annotation_its_arguments_when_a_header_is_read() {
        // given
        type Annotations<'a> = &'a [(&'a str, &'a str)];
        let cases: [(&str, Option<Annotations<'_>>); 4] = [
            (
                "@Getter(AccessLevel.NONE) private @lombok.Setter final @A(\")\") int x",
                Some(&[
                    ("Getter", "AccessLevel.NONE"),
                    ("lombok.Setter", ""),
                    ("A", "\")\""),
                ]),
            ),
            ("@Data() public class A", Some(&[("Data", "")])),
            ("private int x", Some(&[])),
            ("@Getter(AccessLevel.NONE int x", None),
        ];
        for (signature, expected) in cases {
            // when
            let found = annotations(signature);
            // then
            assert_eq!(found.as_deref(), expected, "{signature}");
        }
    }

    #[test]
    fn should_say_that_a_field_may_be_lazy_when_its_signature_may_say_so() {
        // given
        let cases = [
            ("@Getter(lazy = true) private final A x", true),
            ("@lombok.Getter(value = PACKAGE, lazy=true) A x", true),
            ("@Getter(l\\u0061zy = true) A x", true),
            ("@G\\u0065tter(lazy = true) A x", true),
            ("@Getter A x", false),
            ("@N(lazy = true) A x", false),
            ("A x", false),
        ];
        for (signature, want) in cases {
            // when
            let lazy = may_be_lazy(signature);
            // then
            assert_eq!(lazy, want, "{signature}");
        }
    }

    #[test]
    fn should_see_a_method_reference_when_two_colons_follow() {
        // given
        let text = "Function<String, R> f = R :: new;";
        let r = at(text, "R ::");
        // when
        let found = followed_by_method_ref(text, r + 1);
        // then
        assert!(found);
        assert!(!followed_by_method_ref(text, at(text, "f =") + 1));
    }

    #[test]
    fn should_find_each_segment_and_skip_comments_when_an_import_is_read() {
        // given: an import naming `Outer` twice, once in a comment
        let text = "import static a.Outer /* Outer */ . Outer2.Outer.m; // Outer\nclass Outer {}";
        let end = u32::try_from(text.find('\n').unwrap()).unwrap();
        let range = ByteRange::new(ByteOffset::new(0), ByteOffset::new(end)).unwrap();
        // when
        let found: Vec<(u32, u32)> = identifiers(text, range, "Outer")
            .into_iter()
            .map(|r| (r.start().get(), r.end().get()))
            .collect();
        // then
        assert_eq!(found, [(16, 21), (43, 48)]);
    }
}
