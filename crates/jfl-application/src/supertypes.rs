//! Where a file of another language may name a type in the header of one of its own, for a supertype or for
//! the type it declares, told from what stands before the name (IDX-54). A class there lends a Java class's method,
//! or is a subtype, only if a file gives one of its classes that type for a supertype, and hands its own method
//! to a Java class below it only if a file declares it; a file that calls the type, returns it or imports it does
//! neither.
//!
//! **Doubt is an answer.** No grammar runs here. [`Header::may_name`] says no only where what stands before the
//! name is on a list of what no supertype follows in that language; everything else is a yes. So is each name of
//! a language without such a list, of a Groovy or `.jte` file with a `\u` in it, and of a file that gives types
//! other names or has members generated; and so is a comment on the way.
//!
//! What stands before a supertype in Kotlin's grammar is the `:` of a class or an object, the `,` of such a
//! list, or the end of an annotation; in Groovy's and Java's `extends`, `implements`, `new` (of an anonymous
//! class), a `,` or an annotation. The name may be qualified, and in Kotlin quoted by backticks. The name a file
//! declares is right behind `class` or a word like it ([`Header::may_declare`]).
//!
//! **A file refused by the compiler version that builds it is a premise** (plan §2.1): it has no classes, so what a
//! parser makes of a header with an error in it is not looked for. So is a later version's syntax: this was checked
//! with the parsers of
//! Kotlin 2.0.21, 2.3.21 and 2.5.0, of Groovy 2.5.23, 3.0.24, 4.0.28, 5.0.0, 5.1.3 and 6.0.2, and of javac 21.
//!
//! Pinned by: this module's tests, and `jfl-composition`'s
//! `tests/definitions/lent.rs::should_count_a_file_of_another_language_when_it_may_lend_the_method`.

use std::collections::BTreeSet;

use crate::class_tools::{Token, tokens};
use crate::languages::Reading;

/// How far back a name's surroundings are read, in bytes, and over how many qualifiers and comments. Beyond any is
/// doubt: so a file is read in linear time, whatever is in it.
const FAR: usize = 1024;
const QUALIFIERS: usize = 16;
const COMMENTS: usize = 16;

/// A file, asked of each of its names.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Header<'t> {
    text: &'t str,
    /// `None` when each of its names may be one.
    language: Option<Language>,
    /// `None` when each of its names may be one that the file declares.
    declares: Option<Language>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Language {
    Kotlin,
    /// Groovy, the Java of a template, and what AspectJ declares.
    Java,
}

impl<'t> Header<'t> {
    pub(crate) fn new(reading: Reading, text: &'t str) -> Self {
        let language = match reading {
            Reading::Kotlin => Some(Language::Kotlin),
            // javac and Groovy 2.5 read `\u002a/` as the end of a comment: with an escape in the file, what is
            // before a name is not what it looks like. Kotlin reads one only in a string.
            Reading::Groovy | Reading::Jte if text.contains("\\u") => None,
            Reading::Groovy | Reading::Jte => Some(Language::Java),
            Reading::Gsp
            | Reading::Scala
            | Reading::Clojure
            | Reading::Xtend
            | Reading::Jsp
            | Reading::AspectJ
            | Reading::BeanShell
            | Reading::Maven
            | Reading::PluginService => None,
        };
        // An aspect's supertypes are not looked for, and what it declares is written as in Java.
        let aspect = reading == Reading::AspectJ && !text.contains("\\u");
        let declares = language.or(aspect.then_some(Language::Java));
        Self {
            text,
            language,
            declares,
        }
    }

    /// Whether the name that starts at `at` may be a supertype's.
    pub(crate) fn may_name(&self, at: usize) -> bool {
        let Some(language) = self.language else {
            return true;
        };
        let start = self.text.floor_char_boundary(at.saturating_sub(FAR));
        let Some(before) = self.text.get(start..at) else {
            return true;
        };
        // The quote that opens the name. Any other backtick ends a name that may hold anything: doubt.
        let before = Before {
            text: before.strip_suffix('`').unwrap_or(before),
            cut: start > 0,
        };
        // `@Base`: an annotation's.
        !before.text.ends_with('@')
            && before.behind_comments(|before| !before.follows_none(language).unwrap_or(false))
    }

    /// Whether the name from `at` to `end` is seen to be a supertype's: it stands in the list behind a class's or an
    /// object's `:`, `extends` or `implements`. Evidence, where [`Self::may_name`] is a doubt: what stands before it is
    /// read back to the word that declares the type, and anything that is not such a header is a no. So one behind a
    /// comment or an annotation, or too far from that word, is passed over, as is Groovy's `new Base() {}`.
    ///
    /// Pinned by: `supertypes::tests::should_see_a_supertype_only_when_it_is_in_the_list_of_a_type_s_header`.
    pub(crate) fn extends(&self, at: usize, end: usize) -> bool {
        let Some(language) = self.language else {
            return false;
        };
        let after = self.text.get(end..).unwrap_or("");
        // `Base.Builder`: the type is the last of them.
        if after.trim_start_matches('`').trim_start().starts_with('.') {
            return false;
        }
        let start = self.text.floor_char_boundary(at.saturating_sub(FAR));
        let before = self.text.get(start..at).unwrap_or("");
        let mut before = before.strip_suffix('`').unwrap_or(before).trim_end();
        for _ in 0..QUALIFIERS {
            let Some(qualifier) = before.strip_suffix('.') else {
                break;
            };
            before = last_word(qualifier.trim_end()).0.trim_end();
        }
        language.lists_supertypes(before)
    }

    /// Whether the name from `at` to `end` is seen to be that of an override, or of a method that may be one: behind Kotlin's
    /// `override fun`, or in Groovy, where an override need not say so, behind a type or a modifier on its line and before `(…) {` or `(…) throws`. A call of an inherited method
    /// is no evidence of an override: a test class calls the assertions of the class it extends.
    ///
    /// Pinned by: `supertypes::tests::should_see_a_method_only_when_it_is_declared_with_a_body`.
    pub(crate) fn defines(&self, at: usize, end: usize) -> bool {
        let Some(language) = self.language else {
            return false;
        };
        let after = self.text.get(end..).unwrap_or("");
        let after = after.strip_prefix('`').unwrap_or(after);
        let Some(inside) = after.trim_start_matches([' ', '\t']).strip_prefix('(') else {
            return false;
        };
        let start = self.text.floor_char_boundary(at.saturating_sub(FAR));
        let before = self.text.get(start..at).unwrap_or("");
        let before = before.strip_suffix('`').unwrap_or(before);
        let before = before.trim_end_matches([' ', '\t']);
        if language == Language::Kotlin {
            // `override fun <T> name(`: Kotlin has no override without the word.
            let generic = before.strip_suffix('>').and_then(|generic| {
                let (outside, parameters) = generic.rsplit_once("fun")?;
                let own = parameters.trim_start().starts_with('<');
                (own && !parameters.contains(['(', '{', '='])).then_some(outside)
            });
            let named = || match last_word(before) {
                (outside, "fun") => Some(outside),
                _ => None,
            };
            let mut rest = generic.or_else(named).unwrap_or("");
            loop {
                let (shorter, word) = last_word(rest.trim_end());
                match word {
                    "override" => return true,
                    "public" | "protected" | "internal" | "final" | "open" | "suspend"
                    | "operator" | "infix" => {
                        rest = shorter;
                    }
                    _ => return false,
                }
            }
        }
        let word = last_word(before).1;
        if matches!(
            word,
            "return" | "new" | "else" | "throw" | "assert" | "in" | "case"
        ) || (word.is_empty() && !before.ends_with(['>', ']']))
        {
            return false;
        }
        let mut open = 1_usize;
        let close = inside.char_indices().take(FAR).find(|(_, c)| {
            match c {
                '(' => open = open.saturating_add(1),
                ')' => open = open.saturating_sub(1),
                _ => {}
            }
            open == 0
        });
        let behind = close.and_then(|(at, _)| inside.get(at.saturating_add(1)..));
        let behind = behind.unwrap_or("").trim_start();
        behind.starts_with('{') || behind.starts_with("throws")
    }

    /// Whether `name`, which starts at `at`, may be a type's that this file declares.
    pub(crate) fn may_declare(&self, at: usize, name: &str) -> bool {
        let Some(language) = self.declares else {
            return true;
        };
        let start = self.text.floor_char_boundary(at.saturating_sub(FAR));
        let Some(text) = self.text.get(start..at) else {
            return true;
        };
        let quoted = text.strip_suffix('`');
        if quoted.is_none() && language.reserves(name) {
            return false;
        }
        let before = Before {
            text: quoted.unwrap_or(text),
            cut: start > 0,
        };
        before.behind_comments(|before| before.declares(language))
    }

    /// Whether the `by` at `at` may be Kotlin's delegation of a supertype: the class then calls the methods of
    /// another object and names neither them nor, there, its type.
    pub(crate) fn may_delegate(&self, at: usize) -> bool {
        if self.language != Some(Language::Kotlin) {
            return false;
        }
        let start = self.text.floor_char_boundary(at.saturating_sub(FAR));
        let Some(before) = self.text.get(start..at) else {
            return true;
        };
        let cut = start > 0;
        let Some(before) = (Before { text: before, cut }).trimmed() else {
            return true;
        };
        if before.text.is_empty() {
            return false;
        }
        let (rest, word) = before.word();
        // `Map<K, V> by`, `foo() by`: not looked into.
        word.is_empty() || !rest.no_supertype(Language::Kotlin).unwrap_or(false)
    }
}

/// The simple names of the types that the Java source `text` may declare, at any depth: read as what AspectJ declares, which is written as
/// in Java. The text is not parsed, so one with errors has them all too. `None` where a name need not be written as it is, or a word
/// need not be the one that it looks like:
///
/// - with a `\u` escape, or in a text that was no UTF-8;
/// - with a control character, or outside comments and strings any beyond ASCII but a letter or a digit. `javac` leaves some of these out of
///   a word (JLS 3.8), so that `T` with a joiner behind it is `T`, and takes others as a part of it (`T€`). Which one does what
///   depends on the JDK's version of Unicode, and few names have any.
///
/// Pinned by: `supertypes::tests::should_find_a_type_of_a_java_source_when_it_may_declare_it`.
pub(crate) fn declared_types(text: &str) -> Option<BTreeSet<Box<str>>> {
    let hidden = |c: char| c.is_control() && !matches!(c, '\t' | '\n' | '\r' | '\x0c');
    if text.contains("\\u") || text.contains(|c| hidden(c) || c == char::REPLACEMENT_CHARACTER) {
        return None;
    }
    let odd = |token: &Token<'_>| matches!(token, Token::Mark(mark) if !mark.is_ascii());
    if !text.is_ascii() && tokens(text)?.iter().any(odd) {
        return None;
    }
    let header = Header::new(Reading::AspectJ, text);
    let in_a_word = |c: char| c == '_' || c == '$' || c.is_alphanumeric();
    let mut names = BTreeSet::new();
    let mut rest = 0_usize;
    while let Some(start) = text.get(rest..).and_then(|text| text.find(in_a_word)) {
        let at = rest.saturating_add(start);
        let word = text.get(at..).unwrap_or("");
        let end = word.find(|c| !in_a_word(c)).unwrap_or(word.len());
        let name = word.get(..end).unwrap_or(word);
        if header.may_declare(at, name) {
            names.insert(name.into());
        }
        rest = at.saturating_add(end);
    }
    Some(names)
}

/// The text before a place, or the end of it.
#[derive(Debug, Clone, Copy)]
struct Before<'t> {
    text: &'t str,
    /// Whether there is more before it.
    cut: bool,
}

impl<'t> Before<'t> {
    const fn with(self, text: &'t str) -> Self {
        Self { text, ..self }
    }

    /// Without the white space at its end; `None` when a comment may be among them, or when
    /// that is all there is of it.
    fn trimmed(self) -> Option<Self> {
        let text = self.text.trim_end();
        let gap = self.text.get(text.len()..)?;
        if text.ends_with("*/") || (text.is_empty() && self.cut) {
            return None;
        }
        if gap.contains(['\n', '\r']) {
            // A `//` anywhere in the line before, a string's and a link's too.
            let mut lines = text.rsplitn(2, '\n');
            let line = lines.next()?;
            if line.contains("//") || (self.cut && lines.next().is_none()) {
                return None;
            }
        }
        Some(self.with(text))
    }

    /// Whether `test` holds of what is before the white space at its end and the comments there, if there may be
    /// any: then it is asked of what is before each of the last `/*` and `//`, one of which starts the first
    /// of them. They may start further back than was read: a doubt.
    fn behind_comments(self, test: impl Fn(Self) -> bool) -> bool {
        if let Some(before) = self.trimmed() {
            return test(before);
        }
        let marks = |mark| self.text.match_indices(mark).map(|(at, _)| at);
        let starts = || marks("/*").chain(marks("//"));
        (self.cut && self.comments_start_further())
            || starts().nth(COMMENTS).is_some()
            || starts()
                // Or it is no comment: `f("http://a")`.
                .chain([self.text.len()])
                .filter_map(|at| self.text.get(..at))
                .map(str::trim_end)
                // Another comes first.
                .filter(|before| !before.ends_with("*/"))
                .any(|before| test(self.with(before)))
    }

    /// Whether the first of the comments at its end may start before it.
    fn comments_start_further(self) -> bool {
        let mut text = self.text.trim_end();
        loop {
            if let Some(comment) = text.strip_suffix("*/") {
                let Some((before, inner)) = comment.rsplit_once("/*") else {
                    return true;
                };
                // One inside another: where the outer one starts is not looked for.
                if inner.contains("*/") {
                    let marks = |mark| self.text.matches(mark).count();
                    return marks("/*") < marks("*/");
                }
                text = before.trim_end();
            } else {
                let line = text.rfind('\n').map_or(0, |at| at.saturating_add(1));
                let Some(at) = text.get(line..).and_then(|line| line.find("//")) else {
                    return text.is_empty() || line == 0;
                };
                text = text.get(..line.saturating_add(at)).unwrap_or("").trim_end();
            }
        }
    }

    /// Whether a word that declares a type ends here.
    fn declares(self, language: Language) -> bool {
        let (rest, word) = self.word();
        let escaped = |text: &str| language == Language::Java && text.ends_with('\\');
        language.declares_after(word) || glued(word) || escaped(self.text) || escaped(rest.text)
    }

    /// What is before the name or number at its end, and that name: empty when there is none.
    fn word(self) -> (Self, &'t str) {
        let rest = self
            .text
            .trim_end_matches(|c: char| c == '_' || c.is_alphanumeric());
        let word = self.text.get(rest.len()..).unwrap_or("");
        (self.with(rest), word)
    }

    /// Whether nothing that ends here has a supertype after it, `None` for a doubt.
    fn no_supertype(self, language: Language) -> Option<bool> {
        self.trimmed()?.follows_none(language)
    }

    /// [`Self::no_supertype`], with no white space at its end.
    fn follows_none(self, language: Language) -> Option<bool> {
        let mut before = self;
        // `a.b.Base`: what is before `a`.
        for _ in 0..QUALIFIERS {
            let Some(qualified) = before.text.strip_suffix('.') else {
                return before.ends_without(language);
            };
            let (rest, word) = before.with(qualified).trimmed()?.word();
            // `@a.Base`
            if rest.text.ends_with('@') {
                return Some(true);
            }
            // `f().Base`, `` `a`.Base ``, `new .Base()`
            if word.is_empty() || language.reserves(word) || language.names_after(word) {
                return None;
            }
            before = rest.trimmed()?;
        }
        None
    }

    /// [`Self::no_supertype`], of what is before a name with its qualifiers.
    fn ends_without(self, language: Language) -> Option<bool> {
        let (rest, word) = self.word();
        if !word.is_empty() {
            if language.names_after(word) || glued(word) {
                return Some(false);
            }
            return Some(!rest.may_annotate(language.reserves(word))?);
        }
        let Some(last) = self.text.chars().next_back() else {
            // The file starts here.
            return Some(true);
        };
        Some(match last {
            // An annotation's type is not looked for behind its arguments: `)`, `]` and `>` are a doubt,
            // `->` is not.
            '>' => self.text.ends_with("->"),
            ':' if language == Language::Kotlin => self.colon_without()?,
            // `: (Base)`
            '(' if language == Language::Kotlin => {
                let outer = self.with(self.text.strip_suffix('(')?).trimmed()?;
                outer.text.is_empty() || !outer.word().1.is_empty()
            }
            '!' => language == Language::Java,
            '(' | '{' | '}' | '<' | '=' | ';' | ':' | '+' | '-' | '*' | '/' | '%' | '?' | '|'
            | '"' | '\'' | '[' | '~' => true,
            _ => false,
        })
    }

    /// Whether the word after it may be an annotation's name: `@Ann`, `@a.Ann`, `@field:Ann`. An escape is a
    /// doubt. A `reserved` word is one only as part of a longer or a quoted name.
    fn may_annotate(self, reserved: bool) -> Option<bool> {
        if self.text.is_empty() {
            return if self.cut { None } else { Some(false) };
        }
        if self.text.ends_with(['\\', '$', '#', '`']) {
            return Some(true);
        }
        Some(!reserved && self.trimmed()?.text.ends_with(['@', '.', ':']))
    }

    /// Whether the `:` at its end is no class's and no object's. It is a parameter's or a property's when a name
    /// is before it, and before that name what only stands before those: `(a: Base`, `, a: Base`, `{ a: Base`,
    /// `val a: Base`. `object` is no such name.
    fn colon_without(self) -> Option<bool> {
        let colon = self.with(self.text.strip_suffix(':')?);
        // `Base::f`, `a ?: Base()`; not `:::`
        if colon.text.ends_with([':', '?']) && !colon.text.ends_with("::") {
            return Some(true);
        }
        let (rest, name) = colon.trimmed()?.word();
        if name.is_empty() || matches!(name, "object" | "class" | "interface") || glued(name) {
            return Some(false);
        }
        let rest = rest.trimmed()?;
        let (_, word) = rest.word();
        Some(rest.text.ends_with(['(', ',', '{']) || matches!(word, "val" | "var"))
    }
}

/// Whether a word may be a number with another word after it: `1new Base() {}` is Groovy.
fn glued(word: &str) -> bool {
    word.starts_with(|c: char| c.is_numeric()) && word.contains(char::is_alphabetic)
}

/// `text` without the name or number at its end, and that: empty when there is none.
fn last_word(text: &str) -> (&str, &str) {
    let rest = text.trim_end_matches(|c: char| c == '_' || c.is_alphanumeric());
    (rest, text.get(rest.len()..).unwrap_or(""))
}

impl Language {
    /// Whether what follows `before` is one of the supertypes of the type that `before` ends in the header of.
    fn lists_supertypes(self, before: &str) -> bool {
        let clause = |word: &str| self == Self::Java && matches!(word, "extends" | "implements");
        let opens = before.ends_with(',')
            || clause(last_word(before).1)
            || (self == Self::Kotlin && before.ends_with(':'));
        if !opens {
            return false;
        }
        // Back to the word that declares the type, over what is in brackets.
        let (mut rest, mut inside, mut listed) = (before, 0_usize, false);
        loop {
            let (shorter, word) = last_word(rest);
            if !word.is_empty() {
                rest = shorter;
                if inside > 0 {
                    continue;
                }
                listed |= clause(word);
                match word {
                    "class" | "interface" | "object" | "enum" | "record" | "trait" if listed => {
                        return true;
                    }
                    "fun" | "val" | "var" | "where" | "import" | "return" => return false,
                    _ => continue,
                }
            }
            let mut chars = rest.chars();
            let Some(last) = chars.next_back() else {
                return false;
            };
            rest = chars.as_str();
            match last {
                ')' | ']' => inside = inside.saturating_add(1),
                '>' if !rest.ends_with('-') => inside = inside.saturating_add(1),
                '(' | '[' | '<' => {
                    let Some(outside) = inside.checked_sub(1) else {
                        return false;
                    };
                    inside = outside;
                }
                '{' | '}' | ';' | '=' if inside == 0 => return false,
                // One `:` opens the list; behind a second, the first was of no header.
                ':' if inside == 0 && self == Self::Kotlin => {
                    if listed {
                        return false;
                    }
                    listed = true;
                }
                _ => {}
            }
        }
    }

    /// Whether a supertype may follow `word`.
    fn names_after(self, word: &str) -> bool {
        match self {
            // Of a function type, which its parser takes of any.
            Self::Kotlin => matches!(word, "suspend" | "dynamic"),
            Self::Java => matches!(
                word,
                "extends" | "implements" | "with" | "new" | "permits" | "as"
            ),
        }
    }

    /// Whether a type's own name may follow `word`.
    fn declares_after(self, word: &str) -> bool {
        match self {
            Self::Kotlin => matches!(
                word,
                "class" | "enum" | "interface" | "object" | "typealias"
            ),
            Self::Java => matches!(
                word,
                "class" | "interface" | "trait" | "enum" | "record" | "aspect"
            ),
        }
    }

    /// Whether the language takes `word` for no name, so that a comment before it is no doubt.
    fn reserves(self, word: &str) -> bool {
        const KOTLIN: [&str; 24] = [
            "as",
            "break",
            "class",
            "continue",
            "do",
            "else",
            "false",
            "for",
            "fun",
            "if",
            "in",
            "interface",
            "is",
            "null",
            "object",
            "package",
            "return",
            "super",
            "this",
            "throw",
            "true",
            "val",
            "var",
            "while",
        ];
        const JAVA: [&str; 25] = [
            "class",
            "enum",
            "extends",
            "false",
            "for",
            "if",
            "implements",
            "interface",
            "null",
            "super",
            "this",
            "true",
            "abstract",
            "else",
            "final",
            "import",
            "instanceof",
            "package",
            "private",
            "protected",
            "public",
            "return",
            "static",
            "throw",
            "throws",
        ];
        match self {
            Self::Kotlin => KOTLIN.contains(&word),
            Self::Java => JAVA.contains(&word),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whether the `Base` of `text` may be a supertype.
    fn may(reading: Reading, text: &str) -> bool {
        Header::new(reading, text).may_name(text.rfind("Base").unwrap())
    }

    /// Those of `texts` whose `Base` is not told as `want`.
    fn not<'t>(want: bool, reading: Reading, texts: &[&'t str]) -> Vec<&'t str> {
        let wrong = |text: &&&str| may(reading, text) != want;
        texts.iter().filter(wrong).copied().collect()
    }

    #[test]
    fn should_find_a_type_of_a_java_source_when_it_may_declare_it() {
        // given
        let declared = [
            "package p; class Other {} class T {}",
            "class T<A> extends B {}",
            "public @interface T {}",
            "record T(int a) {}",
            "class Other { enum T {} }",
            "class /* a */ T {}",
            "class // a\n T {}",
            "\\u0063lass T {}",
            "class \\u0054 {}",
            "class Other { void f( { } } } class T {",
            "c\0l\0a\0s\0s\0 \0T\0",
            "class \u{FFFD} {}",
            // What javac may leave out of a word, a name or the keyword, and what may be a part of it.
            "class T\u{200D} {}",
            "cla\u{AD}ss T {}",
            "class\x01 T {}",
            "class T\u{85} {}",
            "class \x7fT {}",
        ];
        let odd = [
            "class A\u{20AC} {}",
            "class A\u{203F}B {}",
            "class Ae\u{301} {}",
        ];
        let not = [
            "class Größe { String s = \"€\"; /* T\u{200D} */ char c = '€'; } // © T\u{200D}",
            "class T$1 {} class $T {}",
            "",
            "class Other { T t; }",
            "class Other extends T {}",
            "class TOther {} class MyT {} class T_ {}",
            "import p.T; class Other { Object of() { return new T(); } }",
        ];

        // when
        let found = declared.map(|text| declared_types(text).is_none_or(|all| all.contains("T")));
        let missed = not.map(|text| declared_types(text).is_none_or(|all| all.contains("T")));

        let whole = declared_types("class A$B {} class Größe {}").unwrap();

        // then
        assert!(found.iter().all(|found| *found), "{found:?}");
        assert_eq!(odd.map(declared_types), [None, None, None]);
        assert!(
            whole.contains("A$B") && whole.contains("Größe"),
            "{whole:?}"
        );
        assert!(!missed.iter().any(|found| *found), "{missed:?}");
    }

    #[test]
    fn should_doubt_the_name_when_it_may_be_a_supertype() {
        // given
        let kotlin = [
            // the grammar's own places
            "class K : Base()",
            "class K: Base()",
            "class K\n    :\n    Base()",
            "class K : Runnable, Base()",
            "class K(a: Int) : Base()",
            "class K(\n  a: Int,\n) : Base()",
            "class K<T> : Base()",
            "class K private constructor() : Base()",
            "class K : a.b.Base()",
            "class K : a . b\n. Base()",
            "class K : `Base`()",
            "class K : a.`b`.Base()",
            "class K : Out<Int>.Base()",
            "class K : (Base)",
            "class K : A, ((Base))",
            "class `a b` : Base()",
            "class `(a` : Base()",
            "class K : @`a b` Base()",
            "class K : @`a b`.Ann Base()",
            "class K : `a (b`.Base()",
            "class K$ : Base()",
            "class Größe : Base()",
            "interface K : Base",
            "fun interface K : Base",
            "object K : Base()",
            "f(1object : Base() {})",
            "val a = object : suspend Base() {}",
            "data object K : Base()",
            "companion object : Base()",
            "val a = object : Base() {}",
            "f(object : Base() {})",
            "f(1, object : Base() {})",
            "{ object: Base() {} }",
            "enum class K : Base",
            // an annotation before the name
            "class K : @Ann Base()",
            "class K : @a.Ann Base()",
            "class K : @`Ann` Base()",
            "class K : @a.\nAnn Base()",
            "class K : @Ann(1) Base()",
            "class K : @[Ann Two] Base()",
            "class K : @Ann<Int> Base()",
            // comments, wherever they are
            "class K : /* a */ Base()",
            "class K : // a\n Base()",
            "class K : // a\r Base()",
            "class K : /* a */ /* b */ // c\n // d\n Base()",
            "class K : /* a /* b */ c */ Base()",
            "class K(a: Int = f(\"http://a\")) :\n // b\n Base()",
            "class K(a: Int = f(\"http://a\")) :\n Base()",
            "class K(a: Int = f(\"//a\")) :\n Base()",
            "class K // (\n : Base()",
            "class // (\n K : Base()",
            "class /* ( */ K : Base()",
            "class K : a. // b\n Base()",
            "class K : a./* b */Base()",
            "class K : @a./* b */Ann Base()",
            "class K : @a. // b\nAnn Base()",
            "class K : @`return` Base()",
            "class K : @$return Base()",
            // not looked into
            "fun f(): Base",
            "val T.a: Base",
            "class K<A, B> : Base()",
        ];
        let java = [
            "class K extends Base {}",
            "class K\nextends\nBase {}",
            "class K extends a.b.Base {}",
            "class K extends `Base` {}",
            "class K implements Base {}",
            "class K implements Runnable, Base {}",
            "enum K implements Base { A }",
            "trait K extends Base {}",
            "def a = new Base() {}",
            "f 1new Base() {}",
            "def a = new a.Base() {}",
            "def a = new @Ann Base() {}",
            "def a = new a.@Ann Base() {}",
            "def a = [:] as Base",
            "class K extends @Ann(1) Base {}",
            "class K extends /* a */ Base {}",
            "class K extends // a\n Base {}",
            "class K extends \\\n Base {}",
            "class K extends\\u0020Base {}",
            "class K extends Out$Base {}",
            "class K implements A<B>, Base {}",
            // an escape is read before the comments are, and may stand anywhere
            "class K extends /* c \\u002a/ Base {}",
            "class K extends /* c \\uu002a/ Base {}",
            "class K extends \\u002f/ c\nBase {}",
            "class K extends /\\u002f c\nBase {}",
            "class K extends \\u002f* c */ Base {}",
            "class K extends/\\u002a c \\u002a/Base {}",
            "'\\u00e9' + f(Base)",
        ];
        let without_a_list = [
            Reading::Gsp,
            Reading::Scala,
            Reading::Clojure,
            Reading::Xtend,
            Reading::Jsp,
            Reading::AspectJ,
            Reading::BeanShell,
        ];
        // when
        let missed = [
            not(true, Reading::Kotlin, &kotlin),
            not(true, Reading::Groovy, &java),
            not(true, Reading::Jte, &java),
            without_a_list
                .into_iter()
                .flat_map(|reading| not(true, reading, &["(Base"]))
                .collect(),
        ];
        // then
        assert_eq!(missed.concat(), Vec::<&str>::new());
    }

    #[test]
    fn should_know_the_name_of_a_type_when_the_file_declares_it() {
        // given
        let both = [
            "class Base",
            "interface\nBase",
            "class /* a */ Base",
            "class // a\n // b\n Base",
        ];
        let kotlin = [
            "object Base",
            "typealias Base = A",
            "fun interface `Base`",
            "enum Base",
        ];
        let groovy = [
            "trait Base {}",
            "enum Base {}",
            "record Base() {}",
            "@interface Base {}",
            "class \\\nBase {}",
            "class\\u0020Base {}",
            "class /* c \\u002a/ Base {}",
            "class \\u002f/ c\nBase {}",
        ];
        let uses = ["Base", "/* class */ Base", "a: Base", "class K : Base"];
        let extends = ["class K extends Base {}"];
        // a word of the language's own is no name
        let val = Header::new(Reading::Kotlin, "class /* a */ val");
        // when
        let declared = |reading, texts: &[&str]| {
            let one = |text: &&&str| {
                Header::new(reading, text).may_declare(text.rfind("Base").unwrap(), "Base")
            };
            texts.iter().filter(one).count()
        };
        // then
        assert_eq!(declared(Reading::Kotlin, &both), both.len());
        assert_eq!(declared(Reading::Kotlin, &kotlin), kotlin.len());
        assert_eq!(declared(Reading::Groovy, &both), both.len());
        assert_eq!(declared(Reading::Groovy, &groovy), groovy.len());
        assert_eq!(declared(Reading::Scala, &["f(Base)"]), 1);
        assert_eq!(declared(Reading::Kotlin, &uses), 0);
        assert_eq!(declared(Reading::Groovy, &extends), 0);
        assert!(!val.may_declare(14, "val"));
    }

    #[test]
    fn should_say_no_when_only_a_use_can_stand_there() {
        // given
        let kotlin = [
            "Base",
            "import a.b.Base",
            "package a\nimport a.Base",
            "fun f(a: Base)",
            "fun f(a: a.b.Base)",
            "fun f(b: Int, a: Base)",
            "fun f(\n  a: Base,\n)",
            "val a: Base = b",
            "private lateinit var a: Base",
            "{ a: Base -> a }",
            "val a = Base()",
            "f(Base())",
            "a ?: Base()",
            "a::Base",
            "a is Base",
            "a as Base",
            "a !is Base",
            "List<Base>",
            "() -> Base",
            "return Base()",
            "the Base class",
            "/** [Base] */",
            "/* a */ val b: Base",
            "// a\nreturn Base()",
            "// a\nBase()",
            "f() /* a */ /* b */\n// c\n@Base",
            "/** a */ @Base fun f() {}",
            "/** @return Base */",
        ];
        let java = [
            "Base",
            "import a.Base",
            "import static a.Base.f",
            "Base a = null",
            "final Base a",
            "f(Base a)",
            "(Base) a",
            "return Base.f()",
            "a instanceof Base",
            "List<Base> a",
            "[a: Base]",
            "/* a */ import a.Base",
            "@import a.Base",
            "{ Base a -> a }",
        ];
        // when
        let doubted = [
            not(false, Reading::Kotlin, &kotlin),
            not(false, Reading::Groovy, &java),
            not(false, Reading::Jte, &java),
        ];
        // then
        assert_eq!(doubted.concat(), Vec::<&str>::new());
    }

    #[test]
    fn should_see_a_supertype_only_when_it_is_in_the_list_of_a_type_s_header() {
        // given: each with `Base` where a supertype is, and where a use, a doubt or another type's part is
        let kotlin = [
            "class K : Base()",
            "class K\n    :\n    Base()",
            "class K<T : Any>(val a: Int = f(1)) : Runnable, Base()",
            "class K : Out<Int>(), a.b.Base",
            "class K(b: A) : A by b, `Base`()",
            "interface K : Base",
            "enum class K : Base { A }",
            "val a = object : Base() {}",
            "companion object : Base()",
        ];
        let groovy = [
            "class K extends Base {}",
            "class K<T extends A> extends a.b.Base {}",
            "class K extends A implements B, Base {}",
            "interface K extends A, Base {}",
            "enum K implements Base { A }",
            "trait K implements Base {}",
        ];
        let no_kotlin = [
            "fun f(): Base",
            "class K { fun f(): Base = g() }",
            "class K { val a: Base = b }",
            "class K(a: Base)",
            "class K(a: Int, b: Base) : A()",
            "class K : List<Base>",
            "class K<T> : A where T : Base",
            "class K : Base.Builder()",
            "class K : `Base`.Builder()",
            "class K : A(1, Base)",
            "class K { init { f(1, Base) } }",
            "enum class K { A, Base }",
            "val a: Base",
            "{ a: Int, b: Base -> a }",
            "import a.Base",
            "class Base : A()",
            "K::class; a ?: Base",
            "class K : A by b ?: Base",
        ];
        let no_groovy = [
            "import a.Base\n\nBase a = null",
            "class K { void f() throws A, Base {} }",
            "class K<T extends Base> {}",
            "class K extends Base.Builder {}",
            "class K extends A { Base b }",
            "class K extends A { def f(a, Base b) {} }",
            "def a = [1, Base]",
            "new Base() {}",
            "class Base {}",
        ];
        // when
        let seen = |reading, texts: &[&'static str], want: bool| -> Vec<&'static str> {
            let extends = |text: &str| {
                let at = text.rfind("Base").unwrap();
                Header::new(reading, text).extends(at, at + 4)
            };
            let wrong = texts.iter().filter(|text| extends(text) != want);
            wrong.copied().collect()
        };
        let wrong = [
            seen(Reading::Kotlin, &kotlin, true),
            seen(Reading::Kotlin, &no_kotlin, false),
            seen(Reading::Groovy, &groovy, true),
            seen(Reading::Groovy, &no_groovy, false),
            // languages with no such list
            seen(Reading::Scala, &["class K extends Base"], false),
            seen(Reading::Jsp, &["<%@ page import=\"a.Base\" %>"], false),
        ];
        // then
        assert_eq!(wrong.concat(), Vec::<&str>::new());
    }

    #[test]
    fn should_see_a_method_only_when_it_is_declared_with_a_body() {
        // given
        let cases = [
            (Reading::Kotlin, "override fun ping() {}", true),
            (Reading::Kotlin, "override fun ping(): Int = 1", true),
            (Reading::Kotlin, "override suspend fun `ping`() {}", true),
            (
                Reading::Kotlin,
                "public override\nfun <T : A<T>> ping(t: T) {}",
                true,
            ),
            (Reading::Kotlin, "fun ping() {}", false),
            (Reading::Kotlin, "fun <T> ping(t: T) {}", false),
            (Reading::Kotlin, "override val a = 1; fun ping() {}", false),
            (Reading::Kotlin, "ping()", false),
            (Reading::Kotlin, "val a = b.ping()", false),
            (Reading::Kotlin, "fun f() = ping()", false),
            (Reading::Kotlin, "fun f(a: List<A>) { a > ping() }", false),
            (Reading::Kotlin, "import a.ping", false),
            (Reading::Groovy, "void ping() {}", true),
            (
                Reading::Groovy,
                "List<A> ping(A a, f = g()) throws E {}",
                true,
            ),
            (Reading::Groovy, "A[] ping()\n{}", true),
            (Reading::Groovy, "ping()", false),
            (Reading::Groovy, "a\nping() {}", false),
            (Reading::Groovy, "a.ping() { b }", false),
            (Reading::Groovy, "return ping() { b }", false),
            (Reading::Groovy, "println ping()", false),
            (Reading::Groovy, "abstract void ping()", false),
            (Reading::Scala, "override def ping() {}", false),
        ];
        for (reading, text, want) in cases {
            let at = text.rfind("ping").unwrap();
            // when
            let defines = Header::new(reading, text).defines(at, at + 4);
            // then
            assert_eq!(defines, want, "{reading:?} {text}");
        }
    }

    #[test]
    fn should_doubt_when_what_is_before_the_name_is_too_far() {
        // given
        let cases = [
            (format!("f({}Base())", " ".repeat(FAR / 2)), false),
            (format!("f({}Base())", " ".repeat(FAR + 1)), true),
            (format!("f({}Base())", "a.".repeat(4)), false),
            (format!("f({}Base())", "a.".repeat(QUALIFIERS + 1)), true),
            // the line before a break, cut
            (format!("({}\nBase", "a".repeat(FAR)), true),
        ];
        for (text, want) in cases {
            // when
            let doubt = may(Reading::Kotlin, &text);
            // then
            assert_eq!(doubt, want, "{text:?}");
        }
    }

    #[test]
    fn should_know_a_delegation_when_a_supertype_is_before_the_word() {
        // given
        let delegations = [
            "class K(b: Base) : Runnable by b",
            "class K(b: Base) : A(), Runnable by b",
            "class K(b: Base) : List<Int> by b",
            "class K(b: Base) : j.l.Runnable\n by b",
            "class K(b: Base) : Runnable /* a */ by b",
            "object : Runnable by b",
        ];
        let others = [
            "val a by lazy { 1 }",
            "val a: Int by lazy { 1 }",
            "made available by the",
            "by",
        ];
        // when
        let by =
            |text: &&str| Header::new(Reading::Kotlin, text).may_delegate(text.find("by").unwrap());
        // then
        assert_eq!(
            delegations.iter().filter(|text| by(text)).count(),
            delegations.len()
        );
        assert_eq!(others.iter().filter(|text| by(text)).count(), 0);
    }
}
