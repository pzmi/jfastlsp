//! What a file with a syntax error declares, read by its layout (PROJ-12).
//!
//! The parser goes on behind an error where it likes. One brace that is missing at the end of a method makes statements of
//! all methods behind it, and 70 % of what the file declares there is lost: a use of a lost method then leads to others of
//! its name. People and agents lay out Java by its blocks, though, and one edit moves no line that it does not touch. So the
//! braces are paired by the indentation of the lines, and what a body holds is left out where the declarations are read:
//! an error in a body then costs nothing outside it.
//!
//! **A guess, for leads alone.** The file keeps its mark ([`jfl_domain::FileSummary::syntax_errors`]), which takes every proof
//! that goes by what it declares and every `complete`. Only a file with an error is read so, and only where the reading has
//! no more errors than the file (`extract.rs`).
//!
//! **Each text is as long as the file's,** and every byte of it is the file's own, a blank for one, or a brace, a `;` or a comment's
//! end in the place of a blank: so every offset in it is one of the file.
//!
//! In order: the marks that a merge left; a comment without its end, which ends where its starred lines do; the braces; and
//! then what is not read for declarations, the bodies and a member that breaks off before the next begins.
//!
//! Pinned by: `mend::tests`, and `jfl-composition`'s `tests/definitions/broken.rs`
//! (`should_lead_to_the_method_and_to_no_other_of_its_name_when_a_brace_before_it_is_missing`, and what no break may prove).

use jfl_domain::Modifiers;

use crate::extract::Budget;

/// The columns that a tab counts for.
const TAB: usize = 4;

/// The two readings of a broken file.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Mended {
    /// With its braces and comments ended: where the uses are read.
    pub(crate) code: String,
    /// And without what the bodies hold: where the declarations are read.
    pub(crate) headers: String,
}

/// Reads `src` by its layout; `None` where that is no other text, a brace has no place, or the budget is spent.
pub(crate) fn mend(src: &str, budget: &Budget) -> Option<Mended> {
    budget.charge(src.len());
    let mut code = src.as_bytes().to_vec();
    let mut headers = code.clone();
    for (at, second) in conflicts(src) {
        blank(&mut headers, at);
        if !second {
            blank(&mut code, at);
        }
    }
    let tokens = tokens(&mut headers, &mut code, budget)?;
    for (at, byte) in braces(&headers, &tokens, budget)? {
        *headers.get_mut(at)? = byte;
        // Behind the second side of a conflict, the text of the uses has another byte there.
        let place = code.get_mut(at)?;
        if byte == b' ' || place.is_ascii_whitespace() {
            *place = byte;
        }
    }
    let tokens = self::tokens(&mut headers, &mut code, budget)?;
    let (spans, ends) = unread(&headers, &tokens, budget)?;
    for span in spans {
        blank(&mut headers, span);
    }
    for end in ends {
        // The blank behind it: another begins on a later line.
        let behind = headers.get_mut(end)?;
        if behind.is_ascii_whitespace() {
            *behind = b';';
        }
    }
    let (code, headers) = (
        String::from_utf8(code).ok()?,
        String::from_utf8(headers).ok()?,
    );
    (headers != src).then_some(Mended { code, headers })
}

/// Bytes of a text, from a start to an end.
type Span = (usize, usize);

/// Makes blanks of `span`, but for the ends of its lines.
fn blank(text: &mut [u8], (start, end): Span) {
    for byte in text.get_mut(start..end).into_iter().flatten() {
        if !matches!(byte, b'\n' | b'\r') {
            *byte = b' ';
        }
    }
}

/// The marks of a merge in `src`, and with `true` its second sides, which say again what the first does.
fn conflicts(src: &str) -> Vec<(Span, bool)> {
    let mut found = Vec::new();
    let mut at = 0_usize;
    // The start of the second side that is open.
    let mut second: Option<usize> = None;
    let mut open = false;
    for line in src.split_inclusive('\n') {
        let end = at.saturating_add(line.len());
        let mark = |of: &str| {
            line.strip_prefix(of)
                .is_some_and(|rest| rest.chars().next().is_none_or(char::is_whitespace))
        };
        if mark("<<<<<<<") {
            open = true;
            found.push(((at, end), false));
        } else if open && (mark("|||||||") || mark("=======")) {
            second = second.or(Some(at));
            found.push(((at, end), false));
        } else if mark(">>>>>>>") {
            open = false;
            found.push(((at, end), false));
            if let Some(start) = second.take() {
                found.push(((start, end), true));
            }
        }
        at = end;
    }
    found
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// `//` and what is behind it on its line.
    LineComment,
    Comment,
    Literal,
    Word,
    /// One byte that is none of these.
    Sign(u8),
}

#[derive(Debug, Clone, Copy)]
struct Token {
    kind: Kind,
    start: usize,
    end: usize,
    /// How far its line is indented.
    indent: usize,
    /// Whether it is the first of its line.
    first: bool,
}

impl Token {
    fn is(&self, sign: u8) -> bool {
        self.kind == Kind::Sign(sign)
    }

    fn is_comment(&self) -> bool {
        matches!(self.kind, Kind::LineComment | Kind::Comment)
    }
}

/// The tokens of `text`, without its blanks. A comment that lost its end gets it in `text` and in `other`; `None` where there
/// is no place for it.
///
/// A quote without its partner ends with its line, as the compiler reads it.
fn tokens(text: &mut [u8], other: &mut [u8], budget: &Budget) -> Option<Vec<Token>> {
    let mut tokens = Vec::new();
    let (mut at, mut indent, mut first) = (0_usize, 0_usize, true);
    while let Some(&byte) = text.get(at) {
        budget.charge(1);
        let rest = text.get(at..)?;
        let (kind, len) = match byte {
            b'\n' => {
                (indent, first) = (0, true);
                at = at.saturating_add(1);
                continue;
            }
            _ if byte.is_ascii_whitespace() => {
                if first {
                    indent = indent.saturating_add(if byte == b'\t' { TAB } else { 1 });
                }
                at = at.saturating_add(1);
                continue;
            }
            b'/' if rest.starts_with(b"//") => (Kind::LineComment, line(rest)),
            b'/' if rest.starts_with(b"/*") => {
                let (len, ended) = comment(rest, budget)?;
                if !ended {
                    let end = at.saturating_add(len);
                    for (at, byte) in ending(text, at, end)? {
                        *text.get_mut(at)? = byte;
                        *other.get_mut(at)? = byte;
                    }
                    // Read again, with its end.
                    continue;
                }
                (Kind::Comment, len)
            }
            b'"' if rest.starts_with(b"\"\"\"") => (Kind::Literal, text_block(rest)),
            b'"' | b'\'' => (Kind::Literal, quoted(rest, byte)),
            _ if is_word(byte) => (Kind::Word, rest.iter().take_while(|b| is_word(**b)).count()),
            _ => (Kind::Sign(byte), 1),
        };
        budget.charge(len);
        budget.check().ok()?;
        let end = at.saturating_add(len);
        tokens.push(Token {
            kind,
            start: at,
            end,
            indent,
            first,
        });
        // What is behind the lines of a comment or a text block is on the last of them: no line begins there.
        first = false;
        at = end;
    }
    Some(tokens)
}

fn is_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'$') || !byte.is_ascii()
}

/// How much of `text` is before its first line end.
fn line(text: &[u8]) -> usize {
    text.iter().position(|b| *b == b'\n').unwrap_or(text.len())
}

fn quoted(text: &[u8], quote: u8) -> usize {
    let mut escaped = true;
    for (at, &byte) in text.iter().enumerate() {
        if byte == b'\n' {
            return at;
        }
        // The first is the quote that opens it.
        if byte == quote && !escaped {
            return at.saturating_add(1);
        }
        escaped = byte == b'\\' && !escaped;
    }
    text.len()
}

fn text_block(text: &[u8]) -> usize {
    let mut at = 3_usize;
    while let Some(rest) = text.get(at..) {
        if rest.starts_with(b"\"\"\"") {
            return at.saturating_add(3);
        }
        at = at.saturating_add(if rest.starts_with(b"\\") { 2 } else { 1 });
    }
    text.len()
}

/// How long the comment is that `text` begins with, and whether it has its end. **It lost it where there is none, or where a
/// line in it begins another comment:** the end is then the other's. It is held to end with the last of the starred lines
/// that follow its first.
fn comment(text: &[u8], budget: &Budget) -> Option<(usize, bool)> {
    let inside = text.get(2..)?;
    let end = inside.windows(2).position(|two| two == b"*/");
    let len = end.map_or(text.len(), |at| at.saturating_add(4));
    budget.charge(len);
    let mut starred = None;
    let mut another = false;
    let mut at = 0_usize;
    for (nth, line) in text
        .get(..len)?
        .split_inclusive(|b| *b == b'\n')
        .enumerate()
    {
        let words = line.trim_ascii_start();
        another |= nth > 0 && words.starts_with(b"/*");
        if starred.is_none() && nth > 0 && !words.starts_with(b"*") {
            starred = Some(at);
        }
        at = at.saturating_add(line.len());
    }
    if end.is_some() && !another {
        return Some((len, true));
    }
    // The line end before the first line that is not of it.
    let of = starred.unwrap_or(len);
    let ends = text.get(..of)?.trim_ascii_end().len();
    Some((ends, false))
}

/// `*/` at the end of the comment from `start` to `end`: in the blanks behind it on its line, or in place of its last two bytes, or
/// over the end of its line, for the next one then begins on it.
///
/// Pinned by: `mend::tests::should_begin_a_line_behind_a_comment_when_it_lost_its_end`.
fn ending(text: &[u8], start: usize, end: usize) -> Option<[(usize, u8); 2]> {
    let two = |at: usize| text.get(at..at.saturating_add(2));
    let blanks = two(end).filter(|two| two.trim_ascii().is_empty());
    let on_its_line = blanks.filter(|two| !two.contains(&b'\n')).map(|_| end);
    let is_free =
        |at: &usize| *at >= start.saturating_add(2) && two(*at).is_some_and(<[u8]>::is_ascii);
    let in_it = || end.checked_sub(2).filter(is_free);
    let at = on_its_line.or_else(in_it).or(blanks.map(|_| end))?;
    Some([(at, b'*'), (at.saturating_add(1), b'/')])
}

/// The bytes before token `n` that a brace may take the place of: the blanks behind the last token that is no comment, but for
/// the end of a line comment, or of a line that a literal goes up to: its quote may have no partner.
fn room<'a>(text: &'a [u8], tokens: &'a [Token], n: usize) -> impl Iterator<Item = usize> + 'a {
    let to = tokens.get(n).map_or(text.len(), |token| token.start);
    let before = tokens.get(..n).unwrap_or(&[]);
    let from = before.iter().rposition(|token| !token.is_comment());
    let comments = before
        .get(from.map_or(0, |at| at.saturating_add(1))..)
        .unwrap_or(&[]);
    let from = from.and_then(|at| before.get(at)).map_or(0, |token| {
        let to_the_end = token.kind == Kind::Literal && text.get(token.end) == Some(&b'\n');
        token.end.saturating_add(usize::from(to_the_end))
    });
    let mut comments = comments.iter().peekable();
    (from..to).filter(move |&at| {
        while comments
            .next_if(|c| c.end < at || c.end == at && c.kind != Kind::LineComment)
            .is_some()
        {}
        comments.peek().is_none_or(|c| at < c.start)
    })
}

/// A brace that is open.
struct Open {
    /// How far the statement is indented that it is of: so far is the brace that ends it.
    indent: usize,
    /// How far its own line is indented, a later one of the statement: so far may the brace be that ends it, as well.
    line: usize,
    /// What goes on behind that brace, where this one is inside parentheses.
    goes_on: Option<Statement>,
    /// Where the statements in it begin, and how far each is indented.
    heads: Vec<(usize, usize)>,
}

/// The statement or the member that the walk is in.
#[derive(Debug, Clone, Copy)]
struct Statement {
    indent: usize,
    /// How many of its parentheses are open.
    parens: usize,
    /// Whether a `;` in its parentheses is of its own (`for`, and the resources of `try`).
    semicolons: bool,
}

/// The braces that `text` lacks or has too many of, each with its place: a brace, or a blank for one that ends nothing. None
/// where all pair.
///
/// Where each brace has a partner, one may still be in the wrong place, behind a later statement: the layout is then taken only
/// where it moves such braces back, and adds or takes away none. A line that is too far out alone moves another.
///
/// **A line says what is open:** a statement or a member is indented further than what holds it, and the brace that ends a
/// block as far as what began it. So a line that begins one of them too far out ends the blocks before it, and a brace
/// that ends nothing there is either one too many, or that of a block whose lines are indented but whose brace is missing.
fn braces(text: &[u8], tokens: &[Token], budget: &Budget) -> Option<Vec<(usize, u8)>> {
    let found = by_lines(text, tokens, budget);
    if !is_balanced(tokens) {
        return found.map(|(edits, _)| edits);
    }
    let moves = |(edits, early): &(Vec<(usize, u8)>, usize)| {
        let count = |of: u8| edits.iter().filter(|(_, byte)| *byte == of).count();
        [count(b'{'), count(b' '), count(b'}')] == [0, *early, *early]
    };
    Some(
        found
            .filter(moves)
            .map_or_else(Vec::new, |(edits, _)| edits),
    )
}

/// What the lines say of the braces, and how many of these end a block too early ([`ends_too_early`]).
fn by_lines(text: &[u8], tokens: &[Token], budget: &Budget) -> Option<(Vec<(usize, u8)>, usize)> {
    let mut edits: Vec<(usize, u8)> = Vec::new();
    let mut open: Vec<Open> = Vec::new();
    let mut tops: Vec<(usize, usize)> = Vec::new();
    let mut now: Option<Statement> = None;
    let mut early = 0_usize;
    for (n, token) in tokens
        .iter()
        .enumerate()
        .filter(|(_, token)| !token.is_comment())
    {
        budget.charge(1);
        budget.check().ok()?;
        let word = text.get(token.start..token.end)?;
        let ends = token.is(b'}');
        if token.first && (token.kind == Kind::Word || token.is(b'@')) {
            // A line further out than the statement it is in is none of it, nor one no further in than what holds the block: that
            // statement breaks off.
            let inside = open.last().is_none_or(|open| open.indent < token.indent);
            now = now.filter(|statement| inside && statement.indent <= token.indent);
        }
        if token.first && (ends || now.is_none()) {
            // A `case` may stand as far out as its `switch`.
            let level = usize::from(!ends && !matches!(word, b"case" | b"default"));
            let mut room = room(text, tokens, n);
            while let Some(block) =
                open.pop_if(|open| open.indent.saturating_add(level) > token.indent)
            {
                edits.push((room.next()?, b'}'));
                now = block.goes_on.filter(|_| ends);
            }
        }
        if ends {
            if ends_too_early(&open, tokens, n) {
                edits.push((token.start, b' '));
                early = early.saturating_add(1);
                now = None;
                continue;
            }
            let is_own =
                |open: &mut Open| !token.first || [open.indent, open.line].contains(&token.indent);
            if let Some(block) = open.pop_if(is_own) {
                now = block.goes_on;
                continue;
            }
            let heads = heads_of(&mut open, &mut tops, token.indent);
            let head = heads.pop_if(|(_, indent)| *indent == token.indent);
            let place = head
                .filter(|_| token.first)
                .and_then(|(at, _)| opening(text, tokens, at, n, budget));
            edits.push(place.map_or((token.start, b' '), |at| (at, b'{')));
            now = None;
            continue;
        }
        let mut statement = now.unwrap_or_else(|| {
            heads_of(&mut open, &mut tops, token.indent).push((n, token.indent));
            Statement {
                indent: token.indent,
                parens: 0,
                semicolons: matches!(word, b"for" | b"try"),
            }
        });
        now = match token.kind {
            Kind::Sign(b'{') => {
                open.push(Open {
                    indent: statement.indent,
                    line: token.indent,
                    goes_on: (statement.parens > 0).then_some(statement),
                    heads: Vec::new(),
                });
                None
            }
            Kind::Sign(b';') if statement.parens == 0 || !statement.semicolons => None,
            // Behind the body of an enum's constant.
            Kind::Sign(b',') if now.is_none() => None,
            Kind::Sign(sign @ (b'(' | b')')) => {
                statement.parens = match sign {
                    b'(' => statement.parens.saturating_add(1),
                    _ => statement.parens.saturating_sub(1),
                };
                Some(statement)
            }
            _ => Some(statement),
        };
    }
    Some((edits, early))
}

/// Whether the brace at token `n`, the last of its line and behind a statement, ends nothing: the next line is still in the
/// block that it would end, or has the brace that ends it.
fn ends_too_early(open: &[Open], tokens: &[Token], n: usize) -> bool {
    let is_behind_one = tokens
        .get(..n)
        .and_then(<[Token]>::last)
        .is_some_and(|before| before.is(b';') || before.is(b'}'));
    let mut behind = tokens.iter().skip(n.saturating_add(1));
    let next = behind.find(|token| !token.is_comment());
    let (Some(token), Some(next), Some(block)) = (tokens.get(n), next, open.last()) else {
        return false;
    };
    let is_inside = match next.kind {
        Kind::Word | Kind::Sign(b'@') => next.indent > block.indent,
        Kind::Sign(b'}') => next.indent == block.indent,
        _ => false,
    };
    !token.first && next.first && is_behind_one && block.goes_on.is_none() && is_inside
}

/// The statements of the innermost block that are no further in than `indent`: one that is, and that a line no further in than
/// that follows, is behind.
fn heads_of<'a>(
    open: &'a mut [Open],
    tops: &'a mut Vec<(usize, usize)>,
    indent: usize,
) -> &'a mut Vec<(usize, usize)> {
    let heads = open.last_mut().map_or(tops, |open| &mut open.heads);
    while heads.pop_if(|(_, of)| *of > indent).is_some() {}
    heads
}

/// Whether each brace has its partner, whatever the layout.
fn is_balanced(tokens: &[Token]) -> bool {
    let mut open = 0_usize;
    for token in tokens {
        if token.is(b'{') {
            open = open.saturating_add(1);
        } else if token.is(b'}') {
            let Some(left) = open.checked_sub(1) else {
                return false;
            };
            open = left;
        }
    }
    open == 0
}

/// Where the brace is missing that the head at token `from` had behind it: before the first of its lines that is indented
/// further than it, outside its parentheses and behind its `throws`. An annotation's line is as far in as the head is.
fn opening(
    text: &[u8],
    tokens: &[Token],
    from: usize,
    to: usize,
    budget: &Budget,
) -> Option<usize> {
    let indent = tokens.get(from)?.indent;
    let mut parens = 0_usize;
    for (n, token) in tokens.iter().enumerate().take(to).skip(from) {
        budget.charge(1);
        let word = text.get(token.start..token.end)?;
        let begins = token.first && parens == 0 && token.indent > indent && !token.is_comment();
        if begins && !is_header(word) {
            return room(text, tokens, n).next();
        }
        match token.kind {
            Kind::Sign(b'(') => parens = parens.saturating_add(1),
            Kind::Sign(b')') => parens = parens.saturating_sub(1),
            _ => {}
        }
    }
    None
}

/// A body that is left out.
struct Body {
    start: usize,
    /// How many braces are open in it, its own with them.
    open: usize,
    /// The member goes on behind it: it is in the member's parentheses, or in the value of a field.
    goes_on: bool,
}

/// The member that the walk is in, or the type.
struct Member {
    start: usize,
    indent: usize,
    parens: usize,
    /// It has annotations and modifiers alone so far.
    is_bare: bool,
    /// How many arrays are open in the arguments of its annotations, whose words are of the declaration.
    arrays: usize,
    /// The next word is of an annotation's name.
    in_name: bool,
    /// An annotation's name was before: its arguments may follow.
    is_annotated: bool,
    /// It has a word that makes it a type, and a `record` may be one.
    is_type: bool,
    may_be_record: bool,
    is_enum: bool,
    /// The value of a field began.
    has_value: bool,
    /// What a member's name may follow was right before: a type.
    is_typed: bool,
    /// It has a name behind its type.
    is_named: bool,
}

impl Member {
    fn new(token: &Token) -> Self {
        Self {
            start: token.start,
            indent: token.indent,
            parens: 0,
            is_bare: true,
            arrays: 0,
            in_name: false,
            is_annotated: false,
            is_type: false,
            may_be_record: false,
            is_enum: false,
            has_value: false,
            is_typed: false,
            is_named: false,
        }
    }

    /// Whether the token, the first of its line, begins another member, and this one breaks off: a line no further in does
    /// that by a word, and each by one that stands inside no member.
    fn breaks_off(&self, token: &Token, word: &[u8]) -> bool {
        let begins = match token.kind {
            Kind::Sign(b'@') => token.indent <= self.indent,
            Kind::Word => {
                matches!(word, b"public" | b"protected" | b"private" | b"static")
                    || token.indent <= self.indent && !is_header(word)
            }
            _ => false,
        };
        begins && (self.parens > 0 || !self.is_bare)
    }

    fn take(&mut self, token: &Token, word: &[u8]) {
        let annotated = core::mem::take(&mut self.is_annotated);
        let in_name = core::mem::take(&mut self.in_name);
        match token.kind {
            Kind::Sign(b'(') => {
                self.is_bare &= self.parens > 0 || annotated;
                self.parens = self.parens.saturating_add(1);
            }
            Kind::Sign(b')') => self.parens = self.parens.saturating_sub(1),
            _ if self.parens > 0 => {}
            Kind::Sign(b'@') => self.in_name = true,
            Kind::Sign(b'.') if annotated => self.in_name = true,
            Kind::Word if in_name && word != b"interface" => self.is_annotated = true,
            // `non-sealed` has a sign inside.
            Kind::Sign(b'-') => {}
            Kind::Word if is_modifier(word) => {}
            _ => {
                self.is_bare = false;
                let typed = core::mem::replace(
                    &mut self.is_typed,
                    matches!(token.kind, Kind::Word | Kind::Sign(b'>' | b']')),
                );
                self.is_named |= typed && token.kind == Kind::Word && !self.has_value;
                self.has_value |= token.is(b'=');
                let is_word = token.kind == Kind::Word;
                self.is_enum |= word == b"enum";
                self.is_type |= self.may_be_record && is_word
                    || matches!(word, b"class" | b"interface" | b"enum");
                self.may_be_record = word == b"record";
            }
        }
    }
}

/// Whether `word` goes on with a header, on a line of its own.
fn is_header(word: &[u8]) -> bool {
    matches!(word, b"throws" | b"extends" | b"implements" | b"permits")
}

fn is_modifier(word: &[u8]) -> bool {
    word == b"non"
        || core::str::from_utf8(word)
            .is_ok_and(|word| crate::extract::keyword(word) != Modifiers::empty())
}

/// What the declarations are read without: what each body holds, and each member that breaks off before another begins. And where
/// one lacks its `;` alone.
fn unread(text: &[u8], tokens: &[Token], budget: &Budget) -> Option<(Vec<Span>, Vec<usize>)> {
    let mut spans: Vec<Span> = Vec::new();
    let mut ends: Vec<usize> = Vec::new();
    // The types that are open, each with whether its constants are not behind yet.
    let mut types: Vec<bool> = Vec::new();
    let mut body: Option<Body> = None;
    let mut now: Option<Member> = None;
    let mut last = 0_usize;
    for token in tokens.iter().filter(|token| !token.is_comment()) {
        budget.charge(1);
        budget.check().ok()?;
        if let Some(open) = &mut body {
            if token.is(b'{') {
                open.open = open.open.saturating_add(1);
            } else if token.is(b'}') {
                open.open = open.open.saturating_sub(1);
            }
            if open.open == 0 {
                spans.push((open.start, token.start));
                if !open.goes_on {
                    now = None;
                }
                body = None;
                last = token.end;
            }
            continue;
        }
        let word = text.get(token.start..token.end)?;
        if let Some(member) = now.take_if(|m| token.first && m.breaks_off(token, word)) {
            // One with its name and nothing open lacks its end alone.
            if member.is_named && member.parens == 0 && !member.is_type {
                ends.push(last);
            } else {
                spans.push((member.start, last));
            }
        }
        last = token.end;
        if token.is(b'}') {
            let array = now.as_mut().and_then(|member| {
                member.arrays = member.arrays.checked_sub(1)?;
                Some(())
            });
            if array.is_none() {
                types.pop();
                now = None;
            }
            continue;
        }
        let member = now.get_or_insert_with(|| Member::new(token));
        let constants = types.last().copied().unwrap_or(false);
        match token.kind {
            Kind::Sign(b'{') if member.is_type && !member.has_value && member.parens == 0 => {
                types.push(member.is_enum);
                now = None;
            }
            Kind::Sign(b'{') if member.is_bare && member.parens > 0 => {
                member.arrays = member.arrays.saturating_add(1);
            }
            Kind::Sign(b'{') => {
                body = Some(Body {
                    start: token.end,
                    open: 1,
                    goes_on: member.parens > 0 || member.has_value,
                });
            }
            Kind::Sign(b';') => {
                if let Some(constants) = types.last_mut() {
                    *constants = false;
                }
                now = None;
            }
            Kind::Sign(b',') if constants && member.parens == 0 => now = None,
            _ => member.take(token, word),
        }
    }
    // One that the end of the file cuts.
    spans.extend(body.map(|body| (body.start, text.len())));
    Some((spans, ends))
}

#[cfg(test)]
mod tests {
    use jfl_domain::FileSummary;

    use super::*;
    use crate::extract::{Worker, index_counted};
    use crate::grammar::{Grammar, GrammarSpec};

    const WHOLE: &str = "\
package p;

import q.*;

/** A list. */
@Deprecated
public class A<T> extends B {
    private static final int[] SIZES = { 1, 2 };
    private final Runnable run = () -> {
        go();
    };

    static B b = B.of()
            .name(() -> {
                return 1;
            })
            .build();

    /** Goes. */
    @Named({ \"a\", \"b\" })
    public void go(int a,
            String b) {
        if (a > 0) { // more
            for (int i = 0; i < a; i++) {
                go(i, \"}\");
            }
        }
        list.forEach(one -> {
            one.go();
        });
    }

    // a comment
    int size() {
        switch (a) {
        case 1:
            return 1;
        default:
            return 2;
        }
    }

    enum Kind {
        ONE,
        TWO(2) {
            int of() {
                return 2;
            }
        },
        THREE;

        /** Of. */
        public int of() {
            return 1;
        }
    }

    record Pair(int a, int b) {
        Pair {
            check(a);
        }
    }

    void last() {
        go(1, null);
    }
}
";

    fn grammar() -> std::sync::Arc<Grammar> {
        Grammar::new(&GrammarSpec::orchard()).unwrap()
    }

    fn summary(grammar: &Grammar, text: &str) -> FileSummary {
        let (indexed, _) = index_counted(grammar, &mut Worker::new(), text.as_bytes());
        indexed.unwrap().summary
    }

    /// What `text` declares: each name with where it is, counted from `after` where it is behind that, and what it is in.
    fn declared(
        grammar: &Grammar,
        text: &str,
        after: usize,
    ) -> Vec<(String, usize, Option<String>)> {
        let summary = summary(grammar, text);
        let name = |of| {
            summary
                .str(summary.declaration(of).unwrap().name)
                .to_owned()
        };
        let of = summary.declarations().map(|(id, declared)| {
            let at = usize::try_from(declared.name_range.start().get()).unwrap();
            (
                name(id),
                at.checked_sub(after).unwrap_or(at),
                declared.parent.map(name),
            )
        });
        of.collect()
    }

    /// `WHOLE` with `with` in place of the first `from` behind `near`, and where the rest begins in each of the two.
    fn broken(near: &str, from: &str, with: &str) -> (String, usize, usize) {
        let at = WHOLE.find(near).unwrap();
        let at = at
            .checked_add(WHOLE.get(at..).unwrap().find(from).unwrap())
            .unwrap();
        let (before, rest) = WHOLE.split_at(at);
        let rest = rest.strip_prefix(from).unwrap();
        let text = [before, with, rest].concat();
        let behind = text.len().checked_sub(rest.len()).unwrap();
        (text, WHOLE.len().checked_sub(rest.len()).unwrap(), behind)
    }

    #[test]
    fn should_find_what_the_whole_file_declares_when_one_edit_breaks_it() {
        // given: a text behind which it breaks, what is taken there, and what comes in its place
        let grammar = grammar();
        let cases = [
            (
                "a brace that ends a method",
                "        });\n",
                "    }",
                "    ",
            ),
            ("a brace that ends a block", "go(i, ", "            }", ""),
            (
                "a brace that ends a type's last method",
                "last()",
                "    }",
                "",
            ),
            (
                "a brace that ends a type in it",
                "check(a)",
                "\n    }\n",
                "\n",
            ),
            ("a brace that begins a method", "size()", " {", " "),
            ("a brace that begins a block", "a > 0", " {", ""),
            ("a brace too many", "return 2;", "\n", " }\n"),
            ("a brace behind a statement", "go(i, ", "\n", " {\n"),
            (
                "half an if with its brace",
                "one.go()",
                "        });\n",
                "        });\n        if (a.\n        if (a) {\n",
            ),
            (
                "a brace that begins an annotated method",
                "String b)",
                " {",
                "",
            ),
            (
                "half a method too far out",
                "THREE",
                "        /** Of",
                "    public void half(int a\n\n        /** Of",
            ),
            ("a field's end", "SIZES", ";", ""),
            (
                "the rest of a method, from the middle of a call",
                "list.forEach(",
                "one -> {\n            one.go();\n        });\n    }\n",
                "a,\n",
            ),
            (
                "a brace that is behind a later statement",
                "go(i, ",
                "\n            }\n        }\n        list.forEach(one -> {\n            one.go();",
                "\n            }\n        \n        list.forEach(one -> {\n            one.go();}",
            ),
            (
                "a brace that is behind a later member",
                "// more",
                "        });\n    }\n\n    // a comment\n    int size() {\n        switch (a) {\n        case 1:\n            return 1;\n        default:\n            return 2;\n        }\n    }\n",
                "        });\n     \n\n    // a comment\n    int size() {\n        switch (a) {\n        case 1:\n            return 1;\n        default:\n            return 2; }\n        }\n    }\n",
            ),
            ("half a call", "switch", "switch", "go(a.\n        switch"),
            ("a parenthesis", "for", "(", ""),
            ("a quote", "go(i, ", "\"}\"", "\"}"),
            (
                "the rest of a method",
                "// more",
                " more\n            for (int i = 0; i < a; i++) {\n                go(i, \"}\");\n            }\n        }\n        list.forEach(one -> {\n            one.go();\n        });\n    }\n",
                "\n",
            ),
            (
                "half an annotation",
                "/** Goes. */",
                "    @",
                "    @Foo(a =\n\n    @",
            ),
            (
                "half a method",
                "    // a comment",
                "    int",
                "    public void half(int a\n\n    int",
            ),
            ("a comment's end", "Goes.", " */", ""),
            (
                "a merge",
                "size()",
                "        switch (a) {\n",
                "<<<<<<< HEAD\n        switch (a) {\n=======\n        switch (b) {\n>>>>>>> other\n",
            ),
        ];
        for (case, near, from, with) in cases {
            let (text, whole_from, from) = broken(near, from, with);
            // when
            let found = declared(&grammar, &text, from);
            // then
            let whole = declared(&grammar, WHOLE, whole_from);
            assert_eq!(found, whole, "{case}\n{text}");
            assert!(!found.is_empty());
        }
    }

    /// The name of each that `text` declares, with that of what it is in.
    fn names(text: &str) -> Vec<(String, Option<String>)> {
        let found = declared(&grammar(), text, 0).into_iter();
        found.map(|(name, _, of)| (name, of)).collect()
    }

    /// `A`, and these in it.
    fn in_a(members: &[&str]) -> Vec<(String, Option<String>)> {
        let of = |name: &&str| ((*name).to_owned(), Some("A".to_owned()));
        let members = members.iter().map(of);
        core::iter::once(("A".to_owned(), None))
            .chain(members)
            .collect()
    }

    /// The names that `text` uses.
    fn used(text: &str) -> Vec<String> {
        let summary = summary(&grammar(), text);
        let of = summary.references().iter();
        of.map(|site| summary.str(site.name).to_owned()).collect()
    }

    #[test]
    fn should_read_the_first_side_when_a_merge_is_between_members() {
        // given: with the base and without, and with what looks like a mark and is none before it and in it
        let (mine, base, other) = (
            "    void mine() { m(); }\n",
            "    void base() { b(); }\n",
            "    void other() { o(); }\n",
        );
        let title = "    /*\n=======\n    Title\n=======\n    */\n";
        let block = "    String s = \"\"\"\n=======\n        \"\"\";\n";
        let longer = "    /*\n==========\n    */\n";
        let two = format!("<<<<<<< HEAD\n{mine}=======\n{other}>>>>>>> it\n");
        let twice = format!("{two}    void k() {{ }}\n{title}    void l() {{ }}\n{two}");
        let three = format!("<<<<<<< HEAD\n{mine}||||||| 1a2b\n{base}=======\n{other}>>>>>>> it\n");
        let after_one = format!("<<<<<<< HEAD\n{longer}{mine}=======\n{other}>>>>>>> it\n");
        let cases = [
            ("", two.clone(), &["a", "mine", "z"][..], &["m", "o"][..]),
            (
                "",
                two.replace('\n', "\r\n"),
                &["a", "mine", "z"],
                &["m", "o"],
            ),
            ("", three, &["a", "mine", "z"], &["m", "b", "o"]),
            ("", after_one, &["a", "mine", "z"], &["m", "o"]),
            (
                "",
                twice,
                &["a", "mine", "k", "l", "mine", "z"],
                &["m", "o", "m", "o"],
            ),
            (title, two.clone(), &["a", "mine", "z"], &["m", "o"]),
            (block, two, &["s", "a", "mine", "z"], &["String", "m", "o"]),
        ];
        for (before, merge, declares, uses) in cases {
            let text =
                format!("class A {{\n{before}    void a() {{ }}\n{merge}    void z() {{ }}\n}}\n");
            // when
            let (found, used) = (names(&text), used(&text));
            // then: what both sides use is read, for an agent asks from either
            assert_eq!(found, in_a(declares), "{text}");
            assert_eq!(used, uses, "{text}");
        }
    }

    #[test]
    fn should_read_the_file_when_a_merge_ends_with_it() {
        // given: its last mark has no name and no line end
        let text = "class A {\n}\n<<<<<<<\n=======\nclass B {\n}\n>>>>>>>";
        // when
        let found = names(text);
        // then
        assert_eq!(found, in_a(&[]));
    }

    #[test]
    fn should_keep_the_uses_of_the_second_side_when_more_braces_are_missing_than_have_room_before_it()
     {
        // given: twenty blocks and their method without a brace that ends them, and a side that the declarations are read without
        let mut text = "class A {\n    void a() {\n".to_owned();
        for depth in 2..22_usize {
            text.push_str(&"    ".repeat(depth));
            text.push_str("if (q) {\n");
        }
        text.push_str("<<<<<<<\n=======\nZed zed;\n>>>>>>>\n    void z() { }\n}\n");
        // when
        let (found, used) = (names(&text), used(&text));
        // then
        assert_eq!(found, in_a(&["a", "z"]));
        assert!(used.iter().any(|name| name == "Zed"), "{used:?}");
    }

    #[test]
    fn should_begin_a_line_behind_a_comment_when_it_lost_its_end() {
        // given: the line behind says that the method before is over. A comment of one letter that is not ASCII has no place but the line end
        for comment in ["/* c", "/** Says.\n     * More."] {
            let text = format!(
                "class A {{\n    void a() {{\n        x();\n    {comment}\n    void b() {{ }}\n}}\n"
            );
            // when
            let found = names(&text);
            // then
            assert_eq!(found, in_a(&["a", "b"]), "{text}");
        }
        let short = names("class A {\n    /*\u{105}\n    void b() { }\n}\n");
        assert_eq!(short, in_a(&["b"]));
    }

    #[test]
    fn should_measure_a_line_by_its_tabs_when_a_brace_is_missing() {
        // given: a member behind a tab, without the brace that ends it, and the next behind as many blanks
        let text = "class A {\n\tvoid a() {\n\t\tx();\n    void b() { }\n}\n";
        // when
        let found = names(text);
        // then
        assert_eq!(found, in_a(&["a", "b"]));
    }

    #[test]
    fn should_read_nothing_in_a_text_block_when_a_brace_is_missing_behind_it() {
        // given: a block with braces, a quote and an escaped end, all further out than the member; and one without its end
        let block = "    String s = \"\"\"\n  } \" {\n  \\\"\"\" }\n  \"\"\";\n";
        let text =
            format!("class A {{\n{block}    void a() {{\n        x();\n    void b() {{ }}\n}}\n");
        let endless = "class A {\n    void a() { }\n    String s = \"\"\"\n    void b() { }\n}\n";
        // when
        let (found, of_endless) = (names(&text), names(endless));
        // then
        assert_eq!(found, in_a(&["s", "a", "b"]));
        assert_eq!(of_endless.get(..2), in_a(&["a"]).get(..));
    }

    #[test]
    fn should_begin_a_member_with_any_name_when_the_statement_before_it_breaks_off() {
        for name in ["T", "_t", "$t", "\u{105}t"] {
            // given
            let text =
                format!("class A {{\n    void a() {{\n        x(\n    {name} b() {{ }}\n}}\n");
            // when
            let found = names(&text);
            // then
            assert_eq!(found, in_a(&["a", "b"]), "{text}");
        }
    }

    #[test]
    fn should_read_a_file_as_the_parser_does_when_its_layout_says_less() {
        // given: a brace is missing, and the lines are laid out by nothing
        let grammar = grammar();
        let text =
            "class A {\nvoid a() {\nif (a) {\nb();\n}\nvoid c() { }\n}\nclass B { void d() { } }\n";
        // when
        let found = declared(&grammar, text, 0);
        // then
        let names: Vec<&str> = found.iter().map(|(name, ..)| name.as_str()).collect();
        assert_eq!(names, ["A", "a", "c", "B", "d"]);
    }

    #[test]
    fn should_find_the_next_member_when_a_statement_on_its_block_s_line_breaks_off() {
        // given
        let grammar = grammar();
        for body in [
            "{ own = a",
            "{ r = (",
            "{\n        for (;;) { own = x\" .go(); }\n    }",
        ] {
            let text =
                format!("class A {{\n    void a() {body}\n    @X\n    public void b() {{ }}\n}}\n");
            // when
            let found = declared(&grammar, &text, 0);
            // then
            let of: Vec<_> = found
                .iter()
                .map(|(name, _, of)| (name.as_str(), of.as_deref()))
                .collect();
            assert_eq!(
                of,
                [("A", None), ("a", Some("A")), ("b", Some("A"))],
                "{text}"
            );
        }
    }

    #[test]
    fn should_keep_every_use_when_a_file_is_read_by_its_layout() {
        // given
        let grammar = grammar();
        let (missing, ..) = broken("        });\n", "    }", "     ");
        // One too many, and the same without it: every use is where it was.
        let too_many = "class A {\n    void a() {\n        x(); }\n        if (q(r)) {\n            y(z);\n        }\n        u(w);\n    }\n}\n";
        let without = too_many.replacen("; }", ";  ", 1);
        let uses = |text: &str| {
            let summary = summary(&grammar, text);
            let of = summary.references().iter();
            of.map(|r| (summary.str(r.name).to_owned(), r.range, r.shape))
                .collect::<Vec<_>>()
        };
        // when
        let found = [uses(&missing), uses(too_many)];
        // then
        assert_eq!(found, [uses(WHOLE), uses(&without)]);
    }

    proptest::proptest! {
        #[test]
        fn should_only_put_blanks_braces_and_ends_of_comments_in_a_text_when_it_is_any(
            pieces in proptest::collection::vec(proptest::sample::select(PIECES), 0..60),
        ) {
            // given
            let text = pieces.concat();
            // when
            let mended = mend(&text, &Budget::new(text.len()));
            // then
            for read in mended.iter().flat_map(|mended| [&mended.code, &mended.headers]) {
                proptest::prop_assert_eq!(read.len(), text.len());
                let mut changed = text.bytes().zip(read.bytes()).filter(|(was, is)| was != is);
                proptest::prop_assert!(changed.all(|(_, is)| b" {}*/;".contains(&is)), "{:?}", read);
            }
        }
    }

    const PIECES: &[&str] = &[
        "\n",
        "\n    ",
        "\n        ",
        "\t",
        " ",
        "\r\n",
        "{",
        "}",
        "(",
        ")",
        ";",
        ",",
        "=",
        "@",
        "'",
        "\"",
        "\"\"\"",
        "/*",
        "*/",
        "//",
        "\\",
        "class",
        "record",
        "enum",
        "void",
        "public",
        "final",
        "for",
        "case",
        "if",
        "a",
        "\u{105}",
        "\u{1f600}",
        "-",
        ".",
        "\n<<<<<<< a\n",
        "\n=======\n",
        "\n>>>>>>> b\n",
        "\n|||||||\n",
        "\n * ",
    ];
}
