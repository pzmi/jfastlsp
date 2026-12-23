//! The names a file of another JVM language holds (IDX-34): such a file is read as text, never
//! parsed, and asked one question, whether it could name a Java declaration. [`read_names`] makes the
//! file's [`OtherNames`] from its bytes; [`OtherNames::mention`] answers for one [`NamedTarget`]:
//! [`Mention::No`], [`Mention::Named`] or [`Mention::May`]. Only `No` lets a file go unmentioned by an
//! answer that says `complete`, so every doubt here falls on the other two (ADR 0014).
//!
//! **A name** is a maximal run of ASCII letters, digits and `_`, in code, strings and comments
//! alike: `$foo`, `` `foo` `` and `foo-bar` all hold `foo`. Reading more than the language would only
//! adds mentions. A run that starts with a digit is kept whole and matched by its end (`0until`).
//!
//! **Nothing is cut or hashed.** The names are kept as text, all of them, so no collision and no cap
//! can hide one. A file that cannot be read this way holds no names and is *hidden*: it may name every
//! target ([`Mention::May`]). That is a file that could not be read, is larger than
//! [`MAX_SOURCE_BYTES`], is not UTF-8, or holds anything not known to leave its names as they are
//! written (`hides`: an allowlist of characters, escapes and markup). Such a file can cost a
//! `complete`, never give one. The key a file's names are shared under names the whole content, as a
//! summary's does (`shared_summaries`).
//!
//! **What each rule is for** is in `doc/tasks.md`, IDX-34, each with the case that breaks the narrower
//! one, run with the language's own compiler. The convention tables below ([`Reading::calls_unnamed`])
//! are from each language's compiler or specification.
//!
//! Pinned by: this module's tests and `jfl-composition`'s
//! `tests/definitions/other_languages.rs::should_never_claim_complete_when_a_file_of_another_language_uses_the_target`.

use jfl_domain::{DeclKind, Digest, KeyHasher, SyntaxInputs, SyntaxKey};

use crate::languages::Reading;
use crate::syntax_indexer::{MAX_SOURCE_BYTES, strip_bom};

/// The version of what [`read_names`] makes of the same bytes, an input of [`names_key`].
const NAMES_VERSION: u32 = 1;

/// Whether a file could name a target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mention {
    /// It does not.
    No,
    /// It holds a name the language could reach the target by.
    Named,
    /// It cannot be told from the names: the file may use the target with no such name in it.
    May,
}

/// A Java declaration a file of another language might name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NamedTarget<'a> {
    /// Its simple name; a constructor's is its type's.
    pub name: &'a str,
    /// What it is.
    pub kind: DeclKind,
    /// Whether it is declared `private`: only some languages reach it ([`Reading::reaches_private`]).
    pub private: bool,
}

/// The names of one file, sorted without regard to ASCII case (then by byte), each once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OtherNames {
    reading: Reading,
    /// Whether a name may be in the file and not in `text`.
    hidden: bool,
    /// Whether a JSP file sets properties it does not name (`<jsp:setProperty property="*">`).
    sets_any: bool,
    /// Whether the file has code generated that uses members it does not name ([`generators`]).
    uses_any: bool,
    /// The names, end to end.
    text: Box<str>,
    /// Where each name ends in `text`.
    ends: Box<[u32]>,
}

/// The words, by language, that have a compiler generate uses of members the file does not name, so
/// that a file with one may use any member.
///
/// # Groovy
///
/// Every annotation of `apache/groovy` marked `@GroovyASTTransformationClass` or
/// `@AnnotationCollector`, core and subprojects, at the tags of 2.5.23, 4.0.28 and 6.0.2: 70. **To
/// compare a new version, list them again: one that is in neither list below is missing here.** What
/// 4.0 added to 2.5: `Final`, `GQ`, `ImmutableProperties`, `NonSealed`, `NullCheck`, `PlatformLog`,
/// `RecordBase`, `RecordType`, `Sealed`; 6.0 to 4.0: `ActiveObject`, `Decreases`,
/// `HttpBuilderClient`, `Invariant`, `Modifies`, `OperatorRename`, `Parallel`, `SafeRegex`,
/// `ThrowsIf`. **One is left out of the list only when its transform
/// generates no call of a member the file does not name, whatever its attributes**, read in its source at
/// each tag and run on 2.5.23, 4.0.28 and 6.0.2 where it can be, on a class with a Java superclass and a
/// Java-typed field that have every kind of accessor (no call seen; `@ToString`, the control, made four on
/// 2.5.23). Those, 19:
///
/// - they mark, check or move what is written, and generate no code: `ASTTest` (run on 6.0.2 only),
///   `AutoFinal`, `Category`, `CompileDynamic`, `CompileStatic`, `Field`, `Final`, `Newify`, `NonSealed`,
///   `OptionField` and `UnparsedField` (`Field` and a mark), `PackageScope`, `Sealed`, `TypeChecked`;
/// - they generate a lock on a field of the class itself, a null test, or constructors that call the
///   superclass's (a constructor may be called beside any Groovy file): `Synchronized`, `NullCheck`,
///   `InheritConstructors`;
/// - they call a logger by fixed names, which are all in Groovy's table ([`Reading::calls_unnamed`]):
///   `Commons`, `Slf4j`. Their `loggingStrategy` changes nothing: the transform reads the attribute's
///   default (run on all three).
///
/// `extensions` in the list is no annotation: a type checking extension, which `@CompileStatic` and
/// `@TypeChecked` take by that attribute, may put calls into the code (run on all three), and without the
/// word there is none. Of their like, `@Log4j2(staticLocation=true)` calls `atInfo` and
/// `withLocation`, `@OperatorRename` takes a method's name from any constant, `@Log4j` and `@Log` read a
/// level's constant, `@PlatformLog` calls `getModule` and `@SourceURI` `create`: all in the list.
///
/// All the others are in the list, whether or not one is known to call an unnamed member: every one
/// that generates or wraps a method's body. What a transform calls changes with its version and its
/// attributes (`@Immutable` calls a superclass's getters on all three, `@ToString` on 2.5), and two lists of
/// harmless ones made by judging that were wrong. For a GSP Grails' own (6.2) are too, `BindingFormat`
/// apart, which names a format. An annotation another library defines is a premise (plan §2.1), in a
/// Groovy file Grails' as well.
///
/// # The others
///
/// - Xtend 2.38 has eight active annotations. `Delegate` forwards; `Accessors`, `Data`,
///   `EqualsHashCode`, `FinalFieldsConstructor`, `Property` and `ToString` use the annotated class's
///   own fields and `Object`'s methods.
/// - Scala 3's `export` forwards. `@BeanProperty` and its like (2.12 to 3.3) declare accessors of
///   their own class; a macro annotation is another library's, so a premise.
/// - Kotlin's compiler plugins: `Parcelize` reads a property type's `CREATOR` (its documentation).
///   `assign`, which Gradle's plugin calls for `a = b`, is in Kotlin's table. The others
///   (all-open, no-arg, serialization, Lombok, Compose, power-assert, SAM with receiver) call
///   library types or the Kotlin class's own members. `by` is a premise (plan §2.1): half of all
///   comments hold the word.
/// - Clojure's `proxy` and `gen-class` with `:extends` generate a forwarder for every method of the
///   superclass.
///
/// An annotation put together of others in the view has their words where it is declared, and that
/// file counts.
///
/// Pinned by: `other_names::tests::should_mention_every_member_when_a_word_has_code_generated`.
const fn generators(reading: Reading) -> &'static [&'static str] {
    match reading {
        Reading::Groovy | Reading::Gsp => &GROOVY_GENERATORS,
        Reading::Xtend => &["Delegate"],
        Reading::Scala => &["export"],
        Reading::Kotlin => &["Parcelize"],
        Reading::Clojure => &["proxy", "extends"],
        Reading::Jsp | Reading::AspectJ | Reading::BeanShell | Reading::Jte => &[],
    }
}

/// See [`generators`].
const GROOVY_GENERATORS: [&str; 52] = [
    "ActiveObject",
    "AutoClone",
    "AutoExternalize",
    "AutoImplement",
    "BaseScript",
    "Bindable",
    "Builder",
    "Canonical",
    "ConditionalInterrupt",
    "Decreases",
    "Delegate",
    "EqualsAndHashCode",
    "ExternalizeMethods",
    "ExternalizeVerifier",
    "GQ",
    "HttpBuilderClient",
    "Immutable",
    "ImmutableBase",
    "ImmutableProperties",
    "IndexedProperty",
    "Invariant",
    "Lazy",
    "ListenerList",
    "Log",
    "Log4j",
    "Log4j2",
    "MapConstructor",
    "Memoized",
    "Mixin",
    "Modifies",
    "NamedVariant",
    "NotYetImplemented",
    "OperatorRename",
    "Parallel",
    "PlatformLog",
    "RecordBase",
    "RecordType",
    "SafeRegex",
    "Singleton",
    "Sortable",
    "SourceURI",
    "TailRecursive",
    "ThreadInterrupt",
    "ThrowsIf",
    "TimedInterrupt",
    "ToString",
    "Trait",
    "TupleConstructor",
    "Vetoable",
    "WithReadLock",
    "WithWriteLock",
    "extensions",
];

/// Grails' own transforms, for a GSP: see [`generators`].
const GRAILS_GENERATORS: [&str; 8] = [
    "ApiDelegate",
    "Artefact",
    "Enhances",
    "Entity",
    "GrailsCompileStatic",
    "GrailsTypeChecked",
    "LineNumber",
    "TagLib",
];

/// The bytes a name is made of.
const fn is_name_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// The order of the names: without regard to ASCII case, then by byte. Digits come before letters.
fn order(a: &str, b: &str) -> core::cmp::Ordering {
    folded(a, b).then_with(|| a.cmp(b))
}

/// `a` against `b` without regard to ASCII case.
fn folded(a: &str, b: &str) -> core::cmp::Ordering {
    a.bytes()
        .map(|b| b.to_ascii_lowercase())
        .cmp(b.bytes().map(|b| b.to_ascii_lowercase()))
}

/// The key the names of `file` (the digest of its bytes after a dropped byte-order mark) are shared
/// under when read as `reading`: never a summary's, whose grammar has another name.
pub fn names_key<H: KeyHasher>(reading: Reading, file: Digest, hasher: H) -> SyntaxKey {
    SyntaxKey::derive(
        &SyntaxInputs {
            file,
            grammar: reading.key_name(),
            grammar_version: "names",
            summariser_version: NAMES_VERSION,
        },
        hasher,
    )
}

/// The names of a file of `reading` whose whole content is `bytes`. Linear in the bytes but for the
/// sort of the names, and never panics on any input.
///
/// Pinned by: `other_names::tests::should_find_every_name_when_text_is_made_of_names_and_separators`.
#[must_use]
pub fn read_names(reading: Reading, bytes: &[u8]) -> OtherNames {
    let bytes = strip_bom(bytes);
    // An aspect may use every target whatever it names: nothing to keep.
    if reading == Reading::AspectJ || bytes.len() > MAX_SOURCE_BYTES {
        return OtherNames::hidden(reading);
    }
    let Ok(text) = core::str::from_utf8(bytes) else {
        return OtherNames::hidden(reading);
    };
    if hides(reading, text) {
        return OtherNames::hidden(reading);
    }
    let mut names: Vec<&str> = Vec::new();
    for run in runs(text) {
        names.push(run);
        // `"\nfoo()"` holds `nfoo` as it is written, and `foo` as code made of the string would.
        let before = run
            .as_ptr()
            .addr()
            .checked_sub(text.as_ptr().addr().saturating_add(1));
        if before.and_then(|at| text.as_bytes().get(at)) == Some(&b'\\') {
            names.extend(run.get(1..).filter(|rest| !rest.is_empty()));
        }
        if reading == Reading::Clojure && run.contains('_') {
            // `a_b-c` is `a_b_c` in Java: its parts are looked up one by one.
            names.extend(run.split('_').filter(|part| !part.is_empty()));
        }
    }
    names.sort_unstable_by(|a, b| order(a, b));
    names.dedup();
    let mut kept = String::with_capacity(names.iter().map(|n| n.len()).sum());
    let mut ends = Vec::with_capacity(names.len());
    for name in names {
        kept.push_str(name);
        let Ok(end) = u32::try_from(kept.len()) else {
            return OtherNames::hidden(reading);
        };
        ends.push(end);
    }
    let mut names = OtherNames {
        reading,
        hidden: false,
        sets_any: false,
        uses_any: false,
        text: kept.into_boxed_str(),
        ends: ends.into_boxed_slice(),
    };
    names.sets_any = reading == Reading::Jsp
        && names.has("setProperty")
        && (text.contains('*') || text.contains("&#"));
    names.uses_any = generators(reading).iter().any(|word| names.has(word))
        || (reading == Reading::Gsp && GRAILS_GENERATORS.iter().any(|word| names.has(word)));
    names
}

/// The maximal runs of name bytes of `text`, in order. A `\uXXXX` that is no name byte separates as
/// the character it stands for does (`\u0020foo` holds `foo`); one that is a name byte never gets
/// here (`hides`).
fn runs(text: &str) -> impl Iterator<Item = &str> {
    let bytes = text.as_bytes();
    let mut at = 0_usize;
    core::iter::from_fn(move || {
        loop {
            let rest = bytes.get(at..)?;
            let skip = rest.iter().position(|b| is_name_byte(*b) || *b == b'\\')?;
            at = at.saturating_add(skip);
            let rest = bytes.get(at..)?;
            if rest.first() == Some(&b'\\') {
                let width = unicode_escape(rest).map_or(1, |(_, width)| width);
                at = at.saturating_add(width);
                continue;
            }
            let len = rest
                .iter()
                .position(|b| !is_name_byte(*b))
                .unwrap_or(rest.len());
            let run = text.get(at..at.saturating_add(len));
            at = at.saturating_add(len);
            return run;
        }
    })
}

/// The character a `\uXXXX` at the start of `bytes` stands for (any number of `u`), and its length.
fn unicode_escape(bytes: &[u8]) -> Option<(u32, usize)> {
    let after = bytes.strip_prefix(b"\\")?;
    let us = after.iter().take_while(|b| **b == b'u').count();
    if us == 0 {
        return None;
    }
    let digits = after.get(us..us.checked_add(4)?)?;
    let value = number(digits, 16)?;
    Some((value, us.checked_add(5)?))
}

/// `digits` in `radix`, `None` when one is no digit of it or the number is too large.
fn number(digits: &[u8], radix: u32) -> Option<u32> {
    digits.iter().try_fold(0_u32, |value, digit| {
        value
            .checked_mul(radix)?
            .checked_add(char::from(*digit).to_digit(radix)?)
    })
}

/// Whether `text` may hold a name that [`runs`] does not find. **An allowlist:** what can stand between
/// or for the characters of a name is known to be harmless, or the file is hidden. The other way
/// round, a list of the spellings that hide a name, was found short by its first review.
///
/// - A character is harmless unless it is a control character (another encoding), one Java identifiers
///   ignore, or one with an ASCII letter for its other case (`b.\u{17F}ize` calls `getSize` in
///   BeanShell and Xtend): [`is_kept`] and [`is_folding`].
/// - A backslash: [`is_plain_escape`]. Kotlin has no escape outside its literals, where no name is.
/// - The markup of a JSP document: [`markup_hides`].
///
/// Pinned by: `other_names::tests::should_name_nothing_and_every_target_when_a_name_may_be_hidden`.
fn hides(reading: Reading, text: &str) -> bool {
    let characters = text
        .chars()
        .any(|c| !(is_kept(c) || matches!(c, '\t' | '\n' | '\r' | '\u{C}')) || is_folding(c));
    characters
        || (reading != Reading::Kotlin
            && text
                .match_indices('\\')
                .any(|(at, _)| !is_plain_escape(text.as_bytes(), at)))
        || (reading == Reading::Jsp && markup_hides(text))
}

/// Whether `c` is no control character and no character Java drops from an identifier.
const fn is_kept(c: char) -> bool {
    !c.is_ascii_control() && !is_ignorable(c)
}

/// Whether `c` is no ASCII letter and has one in its other case.
fn is_folding(c: char) -> bool {
    !c.is_ascii()
        && c.to_uppercase()
            .chain(c.to_lowercase())
            .any(|mapped| mapped.is_ascii_alphabetic())
}

/// Whether `code`, written as an escape or a reference, stands for a character that is kept, folds to
/// no ASCII letter, and is neither a name's nor a backslash, which could begin another escape.
fn is_plain_code(code: u32) -> bool {
    char::from_u32(code).is_some_and(|c| {
        is_kept(c) && !is_folding(c) && c != '\\' && !u8::try_from(code).is_ok_and(is_name_byte)
    })
}

/// Whether the backslash at `at` is known to spell no part of a name: one of the escapes that stand
/// for no name's character, a regular expression's class or an escaped punctuation mark (in a slashy
/// string they stand for themselves), a `\uXXXX` of a plain character that is no name's, or a line
/// continuation after a character that is no name's. A digit (octal), any other letter and the end of
/// the file are not known.
fn is_plain_escape(bytes: &[u8], at: usize) -> bool {
    let rest = bytes.get(at..).unwrap_or_default();
    match rest.get(1) {
        Some(b'b' | b'f' | b'n' | b'r' | b's' | b't') => true,
        Some(b'd' | b'w' | b'B' | b'D' | b'S' | b'W') => true,
        Some(b'u') => unicode_escape(rest).is_some_and(|(code, _)| is_plain_code(code)),
        // Not after another line end: that may be a continuation too, with a name before it.
        Some(b'\n' | b'\r') => at
            .checked_sub(1)
            .and_then(|before| bytes.get(before))
            .is_some_and(|b| {
                matches!(b, b' ' | b'\t')
                    || (b.is_ascii_punctuation() && !matches!(b, b'_' | b'\\'))
            }),
        Some(b'_') | None => false,
        Some(b) => b.is_ascii_punctuation() || matches!(b, b' ' | b'\t'),
    }
}

/// The entities that stand for no letter, in XML and in the DTDs of HTML.
const PLAIN_ENTITIES: [&str; 17] = [
    "amp", "lt", "gt", "quot", "apos", "nbsp", "copy", "reg", "trade", "laquo", "raquo", "middot",
    "bull", "ndash", "mdash", "hellip", "times",
];

/// Whether the markup of a JSP file may split or spell a name, were it a document (XML; the file does
/// not say, a deployment descriptor may): a DTD of its own, a reference that is not plain, a
/// processing instruction other than the leading declaration, or a comment or a CDATA section with
/// text right before or right after it.
fn markup_hides(text: &str) -> bool {
    let bytes = text.as_bytes();
    // A DTD of its own may give an entity of any name any text, and need not be in the file. The
    // W3C's are known; with no system identifier the file is a page, for XML wants one.
    let own = |rest: &str| {
        // Up to the `>` that ends it: one in a literal does not. A `'` is refused below.
        let mut inside = false;
        let ends = |c: char| {
            inside ^= c == '"';
            c == '>' && !inside
        };
        let head = rest.split(ends).next().unwrap_or_default();
        let mut quoted = head.split('"').skip(1).step_by(2);
        let public = quoted.next().unwrap_or_default();
        let system = quoted.next();
        head.contains(['[', '\''])
            || !public.starts_with("-//W3C//DTD ")
            || system.is_some_and(|at| {
                !(at.starts_with("http://www.w3.org/") || at.starts_with("https://www.w3.org/"))
            })
    };
    let mut declares = false;
    for (at, _) in text.match_indices("<!") {
        let rest = text.get(at..).unwrap_or_default();
        let starts = |with: &str| {
            rest.get(..with.len())
                .is_some_and(|head| head.eq_ignore_ascii_case(with))
        };
        if starts("<!DOCTYPE") && !starts("<!DOCTYPE html>") {
            if own(rest) {
                return true;
            }
            declares = true;
        }
    }
    let entities = text.match_indices('&').any(|(at, _)| {
        let after = bytes.get(at.saturating_add(1)..).unwrap_or_default();
        if after.first() == Some(&b'#') {
            return !is_plain_reference(after);
        }
        let len = after
            .iter()
            .take_while(|b| b.is_ascii_alphanumeric() || !b.is_ascii() || b"_.:-".contains(b))
            .count();
        let name = after.get(..len).unwrap_or_default();
        // With no DTD, an entity but XML's five is an error in a document and plain text in a page.
        declares
            && len > 0
            && after.get(len) == Some(&b';')
            && !PLAIN_ENTITIES.iter().any(|plain| plain.as_bytes() == name)
    });
    let start = text.len().saturating_sub(text.trim_ascii_start().len());
    let instruction = text.match_indices("<?").any(|(at, _)| {
        let declaration = text
            .get(at..)
            .and_then(|rest| rest.strip_prefix("<?xml"))
            .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_whitespace()));
        at != start || !declaration
    });
    let after_text = |at: usize| {
        at.checked_sub(1)
            .and_then(|before| bytes.get(before))
            .is_some_and(|b| *b != b'>' && !b.is_ascii_whitespace())
    };
    let before_text = |at: usize| {
        let rest = text.get(at..).unwrap_or_default();
        !(rest.is_empty()
            || rest.starts_with("</")
            || rest.starts_with(|c: char| c.is_ascii_whitespace()))
    };
    let data = text
        .match_indices("<![CDATA[")
        .any(|(at, _)| after_text(at))
        || text
            .match_indices("]]>")
            .any(|(at, border)| before_text(at.saturating_add(border.len())));
    // A page has comments beside its tags everywhere: it takes text on both sides to join a name.
    let comment = text.match_indices("<!--").any(|(at, _)| {
        let end = text.get(at..).and_then(|rest| rest.find("-->"));
        after_text(at)
            && end.is_none_or(|end| before_text(at.saturating_add(end).saturating_add(3)))
    });
    entities || instruction || data || comment
}

/// Whether `bytes`, from the `#` on, is a whole character reference (`#160;`, `#xA0;`) to a plain
/// character that is no name's.
fn is_plain_reference(bytes: &[u8]) -> bool {
    let digits = bytes.strip_prefix(b"#").unwrap_or_default();
    let (digits, radix) = match digits.strip_prefix(b"x") {
        Some(hex) => (hex, 16),
        None => (digits, 10),
    };
    let len = digits.iter().position(|b| *b == b';').unwrap_or_default();
    digits
        .get(..len)
        .filter(|digits| !digits.is_empty())
        .and_then(|digits| number(digits, radix))
        .is_some_and(is_plain_code)
}

/// The characters `Character.isIdentifierIgnorable` names beside the ASCII controls: C1 controls and
/// the format characters (Unicode's `Cf`).
const fn is_ignorable(c: char) -> bool {
    matches!(c,
        '\u{80}'..='\u{9F}' | '\u{AD}' | '\u{600}'..='\u{605}' | '\u{61C}' | '\u{6DD}' | '\u{70F}'
        | '\u{890}'..='\u{891}' | '\u{8E2}' | '\u{180E}' | '\u{200B}'..='\u{200F}'
        | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{206F}' | '\u{FEFF}' | '\u{FFF9}'..='\u{FFFB}'
        | '\u{110BD}' | '\u{110CD}' | '\u{13430}'..='\u{1343F}' | '\u{1BCA0}'..='\u{1BCA3}'
        | '\u{1D173}'..='\u{1D17A}' | '\u{E0001}'..='\u{E007F}')
}

impl OtherNames {
    /// A file of `reading` that could not be read as names: it may name every target the language
    /// reaches.
    #[must_use]
    pub fn hidden(reading: Reading) -> Self {
        Self {
            reading,
            hidden: true,
            sets_any: false,
            uses_any: false,
            text: Box::default(),
            ends: Box::default(),
        }
    }

    /// The language it was read as.
    #[must_use]
    pub const fn reading(&self) -> Reading {
        self.reading
    }

    /// How many distinct names it holds, and the bytes they take.
    #[must_use]
    pub fn size(&self) -> (usize, usize) {
        let ends = self.ends.len().saturating_mul(size_of::<u32>());
        (self.ends.len(), self.text.len().saturating_add(ends))
    }

    fn name(&self, at: usize) -> Option<&str> {
        let end = usize::try_from(*self.ends.get(at)?).ok()?;
        let start = match at.checked_sub(1) {
            Some(before) => usize::try_from(*self.ends.get(before)?).ok()?,
            None => 0,
        };
        self.text.get(start..end)
    }

    /// The first name for which `below` is false, the names being sorted by it.
    fn first_not(&self, below: impl Fn(&str) -> bool) -> usize {
        let (mut low, mut high) = (0_usize, self.ends.len());
        while low < high {
            let middle = low.midpoint(high);
            if self.name(middle).is_some_and(&below) {
                low = middle.saturating_add(1);
            } else {
                high = middle;
            }
        }
        low
    }

    /// The names that start with a digit: they come first.
    fn numbers(&self) -> impl Iterator<Item = &str> {
        (0..self.ends.len())
            .map_while(|at| self.name(at))
            .take_while(|name| name.as_bytes().first().is_some_and(u8::is_ascii_digit))
    }

    /// Whether the file holds `name`, on its own or at the end of a run that starts with a digit.
    fn has(&self, name: &str) -> bool {
        self.name(self.first_not(|n| order(n, name).is_lt())) == Some(name)
            || self.numbers().any(|n| n.ends_with(name))
    }

    /// [`Self::has`], without regard to ASCII case.
    fn has_in_any_case(&self, name: &str) -> bool {
        let ends = |n: &str| {
            n.len()
                .checked_sub(name.len())
                .and_then(|at| n.get(at..))
                .is_some_and(|end| end.eq_ignore_ascii_case(name))
        };
        self.name(self.first_not(|n| folded(n, name).is_lt()))
            .is_some_and(|n| n.eq_ignore_ascii_case(name))
            || self.numbers().any(ends)
    }

    /// Whether the file could name `target`.
    ///
    /// Pinned by: `other_names::tests::should_mention_the_target_when_the_language_can_reach_it_by_what_is_written`.
    #[must_use]
    pub fn mention(&self, target: &NamedTarget<'_>) -> Mention {
        let NamedTarget {
            name,
            kind,
            private,
        } = *target;
        if private && !self.reading.reaches_private() {
            return Mention::No;
        }
        // A component's accessor and an annotation's element are called as methods.
        let method = matches!(
            kind,
            DeclKind::Method | DeclKind::RecordComponent | DeclKind::AnnotationElement
        );
        let may = self.hidden
            || name.is_empty()
            || !name.bytes().all(is_name_byte)
            || (method && self.calls_unnamed(name))
            // `b.dim = [1, 2]` calls `Dim(int, int)`.
            || (kind == DeclKind::Constructor
                && matches!(self.reading, Reading::Groovy | Reading::Gsp))
            || (self.reading == Reading::Clojure && munged(name))
            || (self.uses_any && !kind.is_type())
            || (kind == DeclKind::Constructor && self.may_alias(name));
        if may {
            return Mention::May;
        }
        let property = || {
            ["get", "set", "is"].iter().any(|prefix| {
                name.strip_prefix(prefix)
                    .filter(|rest| !rest.is_empty())
                    .is_some_and(|rest| {
                        self.has_in_any_case(rest)
                            || (*prefix == "set" && self.has_in_any_case(&format!("is{rest}")))
                    })
            })
        };
        let hyphened = || {
            let parts = || name.split('_').filter(|part| !part.is_empty());
            name.contains('_') && parts().all(|part| self.has(part))
        };
        // `def dispatch foo(…)` calls the superclass's `_foo` from the `foo` it generates.
        let dispatched = || name.strip_prefix('_').is_some_and(|rest| self.has(rest));
        if self.has(name)
            || (method && property())
            || (method && self.reading == Reading::Xtend && dispatched())
            || (self.reading == Reading::Clojure && hyphened())
        {
            Mention::Named
        } else {
            Mention::No
        }
    }

    /// Whether the file may give the type `name` another name for the view: `typealias D = Dim` lets
    /// another file call the constructor as `D(3, 4)`, so no place in this one is where it is called.
    fn may_alias(&self, name: &str) -> bool {
        let word = match self.reading {
            Reading::Kotlin => "typealias",
            Reading::Scala => "type",
            _ => return false,
        };
        self.has(word) && self.has(name)
    }

    /// Whether its names could not be read, so that it counts for every target its language reaches.
    #[must_use]
    pub const fn is_hidden(&self) -> bool {
        self.hidden
    }

    /// Whether the file may call a method of this name without writing it or its property.
    fn calls_unnamed(&self, name: &str) -> bool {
        self.reading.calls_unnamed(name) || (self.sets_any && name.starts_with("set"))
    }
}

/// Whether `name` holds a word Clojure writes as punctuation (`empty_QMARK_` is `empty?`).
fn munged(name: &str) -> bool {
    // Words may share a border (`_LT__GT_` and `_LT_GT_` alike), so each `_` opens one.
    name.match_indices('_').any(|(at, _)| {
        name.get(at.saturating_add(1)..)
            .and_then(|rest| rest.split_once('_'))
            .is_some_and(|(word, _)| {
                !word.is_empty() && word.bytes().all(|b| b.is_ascii_uppercase())
            })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(reading: Reading, text: &str) -> OtherNames {
        read_names(reading, text.as_bytes())
    }

    fn method(name: &str) -> NamedTarget<'_> {
        NamedTarget {
            name,
            kind: DeclKind::Method,
            private: false,
        }
    }

    #[test]
    fn should_mention_the_target_when_the_language_can_reach_it_by_what_is_written() {
        // given
        use Mention::{May, Named, No};
        use Reading::{BeanShell, Clojure, Groovy, Gsp, Jsp, Jte, Kotlin, Scala, Xtend};
        let cases = [
            (Kotlin, "b.foo()", "foo", Named),
            (Kotlin, "b.Foo() foos _foo", "foo", No),
            (Kotlin, "$foo", "foo", Named),
            (Kotlin, "0until foo1", "until", Named),
            (Kotlin, "0Until", "until", No),
            (Kotlin, "b.url", "getURL", Named),
            (Kotlin, "b.isActive = true", "setActive", Named),
            (Kotlin, "b.isActive", "getActive", No),
            (Kotlin, "active", "isActive", Named),
            (Kotlin, "get", "getURL", No),
            (Kotlin, "a", "component12", May),
            (Kotlin, "a", "componentX", No),
            (Kotlin, "a", "get", May),
            (Kotlin, "a", "leftShift", No),
            (Kotlin, "\"\\u0066oo\"", "foo", No),
            (Groovy, "a", "leftShift", May),
            (Groovy, "a", "addTickListener", May),
            (Groovy, "a", "addTick", No),
            (Gsp, "a", "getAt", May),
            (Scala, "a", "_2", May),
            (Scala, "a", "apply", May),
            (Xtend, "a", "operator_plus", May),
            (Clojure, "(.foo-bar b)", "foo_bar", Named),
            (Clojure, "(.a_b-c b)", "a_b_c", Named),
            (Clojure, "(.foo b)", "foo_bar", No),
            (Clojure, "a", "empty_QMARK_", May),
            (Clojure, "a", "MAX_QMARK_LEN", May),
            (Kotlin, "foo-bar", "foo_bar", No),
            (
                Jsp,
                "<jsp:setProperty name='b' property='*'/>",
                "setURL",
                May,
            ),
            (
                Jsp,
                "<jsp:setProperty name='b' property='x'/>",
                "setURL",
                No,
            ),
            (Jsp, "<%-- * --%>", "setURL", No),
            (Jte, "a", "get", No),
            (BeanShell, "b{\"active\"}", "isActive", Named),
            (Groovy, "a += b", "leftShiftAssign", May),
            (Kotlin, "a", "leftShiftAssign", No),
            (Groovy, "@Slf4j class A {}", "isInfoEnabled", May),
            (Groovy, "a", "clone", May),
            (Clojure, "(with-open [x b] 1)", "close", May),
            (Kotlin, "a = b", "assign", May),
            (Scala, "a derives B", "derived", May),
            (Xtend, "def dispatch foo()", "_foo", Named),
            (Kotlin, "foo", "_foo", No),
            (Groovy, "@ToString class A extends T {}", "zap", May),
            (Groovy, "@Builder(forClass = T)", "setZap", May),
            (Groovy, "ToStringToo", "zap", No),
            (Scala, "export b.*", "zap", May),
            (Kotlin, "export b", "zap", No),
            (Groovy, "Eval.me('a\\nfoo()')", "foo", Named),
            (Kotlin, "a", "we$ird", May),
            (Kotlin, "a", "", May),
        ];
        // when
        let found: Vec<Mention> = cases
            .iter()
            .map(|(reading, text, name, _)| names(*reading, text).mention(&method(name)))
            .collect();
        // then
        for ((reading, text, name, want), found) in cases.iter().zip(found) {
            assert_eq!(found, *want, "{name} in {reading:?} {text:?}");
        }
    }

    #[test]
    fn should_mention_every_member_when_a_word_has_code_generated() {
        // given
        use Reading::{BeanShell, Clojure, Groovy, Gsp, Jsp, Jte, Kotlin, Scala, Xtend};
        let member = |kind| NamedTarget {
            name: "zap",
            kind,
            private: false,
        };
        let grails = GRAILS_GENERATORS.iter().map(|word| (Gsp, *word));
        let all = [
            BeanShell, Clojure, Groovy, Gsp, Jsp, Jte, Kotlin, Scala, Xtend,
        ];
        let words = all
            .iter()
            .flat_map(|of| generators(*of).iter().map(move |word| (*of, *word)))
            .chain(grails);
        for (reading, word) in words {
            // when
            let with = names(reading, &format!("@x.{word}(a) b"));
            let without = names(reading, &format!("@x.{word}s(a) b"));
            // then
            for kind in [DeclKind::Method, DeclKind::Field] {
                assert_eq!(with.mention(&member(kind)), Mention::May, "{word}");
                assert_eq!(without.mention(&member(kind)), Mention::No, "{word}");
            }
            assert_eq!(with.mention(&member(DeclKind::Class)), Mention::No);
        }
        // and each other annotation of Groovy's sources is known to have none generated
        let harmless = [
            "ASTTest",
            "AutoFinal",
            "Category",
            "Commons",
            "CompileDynamic",
            "CompileStatic",
            "Field",
            "Final",
            "InheritConstructors",
            "Newify",
            "NonSealed",
            "NullCheck",
            "OptionField",
            "PackageScope",
            "Sealed",
            "Slf4j",
            "Synchronized",
            "TypeChecked",
            "UnparsedField",
        ];
        let annotations = GROOVY_GENERATORS.len() - 1; // `extensions` is an attribute
        assert_eq!(annotations + harmless.len(), 70);
        for word in harmless {
            let with = names(Groovy, &format!("@{word} class A {{}}"));
            assert_eq!(
                with.mention(&member(DeclKind::Method)),
                Mention::No,
                "{word}"
            );
        }
    }

    #[test]
    fn should_tell_kinds_apart_when_a_name_is_a_type_s_a_constructor_s_or_a_field_s() {
        // given
        let target = |kind, private| NamedTarget {
            name: "getDim",
            kind,
            private,
        };
        let groovy = names(Reading::Groovy, "b.dim");
        let kotlin = names(Reading::Kotlin, "b.dim");
        let alias = names(Reading::Kotlin, "typealias D = getDim");
        let export = names(Reading::Scala, "export b.*");
        // when
        let found = [
            groovy.mention(&target(DeclKind::Method, true)),
            groovy.mention(&target(DeclKind::Constructor, false)),
            groovy.mention(&target(DeclKind::Field, false)),
            kotlin.mention(&target(DeclKind::Method, false)),
            kotlin.mention(&target(DeclKind::Method, true)),
            kotlin.mention(&target(DeclKind::RecordComponent, false)),
            kotlin.mention(&target(DeclKind::Constructor, false)),
            kotlin.mention(&target(DeclKind::Class, false)),
            alias.mention(&target(DeclKind::Constructor, false)),
            alias.mention(&target(DeclKind::Class, false)),
            export.mention(&target(DeclKind::Field, false)),
            export.mention(&target(DeclKind::Class, false)),
        ];
        // then
        use Mention::{May, Named, No};
        assert_eq!(
            found,
            [
                Named, May, No, Named, No, Named, No, No, May, Named, May, No
            ]
        );
    }

    #[test]
    fn should_name_nothing_and_every_target_when_a_name_may_be_hidden() {
        // given
        use Reading::{BeanShell, Clojure, Groovy, Gsp, Jsp, Jte, Kotlin, Scala, Xtend};
        let hidden = [
            (Groovy, "b.f\\u006fo()"),
            (Groovy, "b.f\\uuu006Fo()"),
            (Groovy, "b.\"\\146oo\"()"),
            (Groovy, "b.\"\\60\""),
            (Gsp, "b.\"fo\\\no\"()"),
            (Groovy, "b.\"fo\\\r\no\"()"),
            (Jte, "${b.f\\u006fo()}"),
            (Jsp, "f&#111;o"),
            (Jsp, "f&#x0006F;o"),
            (Jsp, "fo<![CDATA[o]]>"),
            (Jsp, "<![CDATA[fo]]><![CDATA[o]]>"),
            (Jsp, "<!DOCTYPE a [<!ENTITY f 'foo'>]>"),
            (Kotlin, "a\u{0}b"),
            (Kotlin, "\u{1b}$B"),
            (Scala, "fo\u{ad}o"),
            (Jsp, "fo\\u00ado"),
            (Clojure, "fo\u{7f}o"),
            (Groovy, "b.\"fo\\\n\\\no\"()"),
            (Gsp, "b.\"fo\\\r\n\\\r\no\"()"),
            (Groovy, "\"a \\1\""),
            (Groovy, "\"a\\x\""),
            (Groovy, "a\\u12"),
            (Groovy, "a\\u005cu0066oo"),
            (Groovy, "a\\"),
            (Jte, "\\146oo"),
            (BeanShell, "b{\"\\143ode\"}"),
            (BeanShell, "b.\u{17f}ize"),
            (BeanShell, "b.\\u0020\u{17f}ize"),
            (Groovy, "// stra\u{df}e"),
            (Xtend, "b.\u{131}ze"),
            (Xtend, "b.\u{212a}ey"),
            (Jsp, "fo&#xAD;o"),
            (Jsp, "fo&#x17F;o"),
            (Jsp, "fo&#12"),
            (Jsp, "fo<?x y?>o"),
            (Jsp, "<?php ?>"),
            (Jsp, "fo<!-- a -->o"),
            (Jsp, "fo<!-- --><![CDATA[o]]> "),
            (Jsp, " <![CDATA[fo]]>o"),
            (
                Jsp,
                "<!DOCTYPE a PUBLIC \"-//W3C//DTD x\" \"http://www.w3.org/\" [<!ENTITY nbsp \"\">]>&nbsp;",
            ),
            (
                Jsp,
                "<!DOCTYPE a PUBLIC \"-//W3C//DTD x\" \"http://www.w3.org/>\" [<!ENTITY nbsp \"\">]>&nbsp;",
            ),
            (Jsp, "<!DOCTYPE a SYSTEM \"a.dtd\">"),
            (
                Jsp,
                "<!DOCTYPE html PUBLIC \"-//W3C//DTD XHTML 1.0 Strict//EN\" \"my.dtd\">",
            ),
            (
                Jsp,
                "<!DOCTYPE html PUBLIC \"-//W3C//DTD HTML 4.01//EN\">&foo;",
            ),
        ];
        let plain = [
            (Groovy, "\\u0020foo"),
            (
                Groovy,
                "\"a\\nb \\\\ \\\n c, \\$x \\'\" + /\\d+\\.\\w/ + \\\n d",
            ),
            (Groovy, "\u{e9}t\u{e9} \\u00e9"),
            (Jsp, "it&#39;s &#233; &amp; <![CDATA[ foo ]]> &"),
            (Kotlin, "\u{feff}foo\t\r\n\u{c}"),
            (Kotlin, "caf\u{e9} \\u \\u12 \\146oo"),
            (
                Jsp,
                "<!DOCTYPE html PUBLIC \"-//W3C//DTD HTML 4.01//EN\" \"https://www.w3.org/TR/html4/loose.dtd\">",
            ),
            (
                Jsp,
                "\n<?xml version='1.0'?>\n<!DOCTYPE html>a &copy; b&eacute; <!-- c -->d&&",
            ),
            (
                Jsp,
                "<!DOCTYPE HTML PUBLIC \"-//W3C//DTD HTML 4.01//EN\" \"http://www.w3.org/TR/html4/strict.dtd\">&nbsp;<b>a</b><!-- b -->c",
            ),
            (Groovy, ""),
        ];
        // when
        let is_hidden = |(reading, text): &(Reading, &str)| names(*reading, text).hidden;
        // then
        for case in &hidden {
            assert!(is_hidden(case), "{case:?}");
        }
        for case in &plain {
            assert!(!is_hidden(case), "{case:?}");
        }
        let foo = names(Groovy, "\\u0020foo").mention(&method("foo"));
        assert_eq!(foo, Mention::Named);
        let unread = OtherNames::hidden(Kotlin);
        assert_eq!(unread.mention(&method("foo")), Mention::May);
        let latin = read_names(Kotlin, b"caf\xE9");
        assert_eq!(latin, unread);
        let large = vec![b' '; MAX_SOURCE_BYTES + 1];
        assert_eq!(read_names(Kotlin, &large), unread);
    }

    #[test]
    fn should_find_every_name_when_text_is_made_of_names_and_separators() {
        // given: names of every order against each other, each separator between two of them
        let all = [
            "a", "A", "aa", "aB", "Ab", "_", "_a", "a_", "Z", "z9", "9z", "10", "0xFFfoo", "zz",
            "ZZ",
        ];
        let absent = ["b", "AA", "zZ", "__", "a9", "y"];
        for separator in [" ", "\n", "-", "$", "\u{e9}", "\\-", "."] {
            let text = all.join(separator);
            // when
            let names = names(Reading::Kotlin, &text);
            // then
            assert_eq!(names.size().0, all.len());
            assert!(all.iter().all(|name| names.has(name)), "{text}");
            assert!(!absent.iter().any(|name| names.has(name)), "{text}");
            assert!(names.has("foo") && names.has_in_any_case("FOO"), "{text}");
            assert!(
                names.has_in_any_case("AA") && !names.has_in_any_case("b"),
                "{text}"
            );
        }
    }
}
