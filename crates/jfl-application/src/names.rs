//! How Git compares the names of files, and the two spellings Unicode has for one name (IDX-43, IDX-46).
//!
//! `É` is one character (composed) or `E` and an accent (decomposed). A Mac's disk keeps the spelling a
//! file was made with and finds the file by either. Git there composes each name it reads from a
//! directory, when `core.precomposeUnicode` is on, before its ignore rules and its index see it
//! (`precompose_utf8_readdir` in `compat/precompose_utf8.c`, by the sources of Git 2.52.0). It does so to
//! nothing it reads from a file: a pattern and an index entry stay as they are written, so a decomposed
//! pattern matches no name at all. An unset setting is off (`precomposed_unicode` is -1 in
//! `environment.c`, and only 1 composes), though `git init` writes one or the other after a try on the
//! disk (`probe_utf8_pathname_composition`). Only macOS's Git has any of it
//! (`Documentation/config/core.adoc`).
//!
//! That Git composes by macOS's `iconv` (`UTF-8-MAC`), which is not Unicode's composed form (NFC) everywhere.
//! It composes a mark only with what is right before it, puts no marks in order, has an old table, and leaves U+2000 to
//! U+2FFF, U+F900 to U+FAFF and U+2F800 to U+2FAFF alone (`unicode_combine` in `utf8mac.h` of Apple's libiconv-61;
//! Technical Q&A QA1173). A newer macOS may differ again. So [`composed`] says what it makes only of names on which
//! the two agree, and that it does not know of any other.

use std::borrow::Cow;

use unicode_normalization::UnicodeNormalization as _;
use unicode_normalization::char::{
    canonical_combining_class, decompose_canonical, is_combining_mark,
};

use crate::source_tree::NameCase;

/// Which spelling of a name Git compares.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NameForm {
    /// The disk's, byte for byte.
    AsIs,
    /// The composed one, whichever the disk has: a Mac's Git with `core.precomposeUnicode` on.
    Composed,
}

/// How a repository's Git compares names with ignore patterns and with its index
/// (`RepoProbe::name_rules`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NameRules {
    /// Whether case counts.
    pub case: NameCase,
    /// Which spelling is compared.
    pub form: NameForm,
}

impl NameRules {
    /// Byte for byte, as Git does where neither setting is on.
    pub const BYTES: Self = Self {
        case: NameCase::Exact,
        form: NameForm::AsIs,
    };

    /// A text that is one for all spellings of `path` that may name the same file under these rules, and
    /// may be one for others: a listed file and an index entry with the same key are the same file only
    /// if the disk says so.
    ///
    /// The composed form is Unicode's, also where [`composed`] does not know Git's: whatever Git makes of a
    /// name, that has the same Unicode form.
    ///
    /// Pinned by: `names::tests::should_give_one_key_when_names_differ_in_what_the_rules_ignore`.
    #[must_use]
    pub fn key(self, path: &str) -> Cow<'_, str> {
        let path = match self.form {
            NameForm::Composed => nfc(path),
            NameForm::AsIs => Cow::Borrowed(path),
        };
        match self.case {
            NameCase::Ignored => Cow::Owned(path.to_ascii_lowercase()),
            NameCase::Exact => path,
        }
    }
}

impl From<NameCase> for NameRules {
    /// The disk's spelling, with `case`.
    fn from(case: NameCase) -> Self {
        Self {
            case,
            form: NameForm::AsIs,
        }
    }
}

/// Unicode's composed form of `text`; an ASCII one, as nearly all are, is only looked at.
#[must_use]
pub fn nfc(text: &str) -> Cow<'_, str> {
    if text.is_ascii() {
        Cow::Borrowed(text)
    } else {
        Cow::Owned(text.nfc().collect())
    }
}

/// What a Mac's Git makes of `name` with `core.precomposeUnicode` on, or `None` where that is not known.
///
/// Known are the names in which nothing composes, and those in which each accent composes with its letter to
/// one of [`COMPOSED`]. Not known, among others: a name with an accent that stays by itself, with
/// accents in another order than Unicode's, or with a character that Unicode's form replaces (the ohm sign).
///
/// Held against `unicode_combine` and its table on 2026-12-25, by a script that is not kept: every character beside
/// a letter, every composed one from its parts, and letters with one mark and with two. Wherever this knows, both give
/// the same.
///
/// Pinned by: `names::tests::should_compose_a_name_only_when_no_table_could_make_another_of_it`.
#[must_use]
pub fn composed(name: &str) -> Option<Cow<'_, str>> {
    if name.is_ascii() {
        return Some(Cow::Borrowed(name));
    }
    let mut before = 0;
    let mut in_order = true;
    for c in name.chars() {
        // An accent that is in the letter already counts: Unicode puts a later one before it.
        decompose_canonical(c, |part| {
            let class = canonical_combining_class(part);
            in_order &= class == 0 || class >= before;
            before = class;
        });
        if !in_order || !c.nfc().eq([c]) {
            return None;
        }
    }
    let made: String = name.nfc().collect();
    let changed = made != name;
    let unknown = |c: char| may_compose(c) || (changed && has_parts(c) && !is_one_of(c, &COMPOSED));
    (!made.chars().any(unknown)).then_some(Cow::Owned(made))
}

/// Whether two names of files are one but for their spelling.
#[must_use]
pub fn alike(a: &str, b: &str) -> bool {
    a == b || (!a.is_ascii() && !b.is_ascii() && nfc(a) == nfc(b))
}

/// Latin, Greek, Cyrillic, Japanese and Korean, all in macOS's table.
const COMPOSED: [(char, char); 6] = [
    ('\u{c0}', '\u{24f}'),
    ('\u{370}', '\u{4ff}'),
    ('\u{1e00}', '\u{1eff}'),
    ('\u{1f00}', '\u{1fff}'),
    ('\u{3040}', '\u{30ff}'),
    ('\u{ac00}', '\u{d7a3}'),
];

/// The parts of Korean syllables, letters by themselves that compose.
const JAMO: [(char, char); 1] = [('\u{1100}', '\u{11ff}')];

/// The marks that choose an emoji's or an ideograph's looks: no composed character holds one.
const VARIATIONS: [(char, char); 1] = [('\u{fe00}', '\u{fe0f}')];

fn is_one_of(c: char, ranges: &[(char, char)]) -> bool {
    ranges.iter().any(|(from, to)| (*from..=*to).contains(&c))
}

/// Whether some table could compose `c` with what is before it.
fn may_compose(c: char) -> bool {
    (is_combining_mark(c) && !is_one_of(c, &VARIATIONS)) || is_one_of(c, &JAMO)
}

/// Whether `c` is a composed character.
fn has_parts(c: char) -> bool {
    let mut first = None;
    decompose_canonical(c, |part| {
        first.get_or_insert(part);
    });
    first != Some(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_compose_a_name_only_when_no_table_could_make_another_of_it() {
        // given: a name as the disk has it, and what Git makes of it when that is known
        let names = [
            ("Plain.java", Some("Plain.java")),
            ("\u{c9}.java", Some("\u{c9}.java")),
            ("E\u{301}.java", Some("\u{c9}.java")),
            // Vietnamese: two accents on one letter, in Unicode's order.
            ("e\u{302}\u{301}", Some("\u{1ebf}")),
            ("a\u{323}\u{302}", Some("\u{1ead}")),
            // Cyrillic, Greek, Japanese and Korean.
            ("\u{438}\u{306}", Some("\u{439}")),
            ("\u{3b1}\u{301}", Some("\u{3ac}")),
            ("\u{30ab}\u{3099}", Some("\u{30ac}")),
            ("\u{1112}\u{1161}\u{11ab}", Some("\u{d55c}")),
            // Composed already, or with nothing to compose, in any script.
            ("\u{ac00}\u{4e2d}\u{644}", Some("\u{ac00}\u{4e2d}\u{644}")),
            ("\u{1f4da}\u{fe0f}", Some("\u{1f4da}\u{fe0f}")),
            // The accents in the other order, one of them in the letter already; one that stays; one at the start.
            ("a\u{302}\u{323}", None),
            ("\u{e2}\u{323}", None),
            ("q\u{301}", None),
            ("\u{301}a", None),
            // The ohm sign, a compatibility ideograph, a letter Unicode never composes.
            ("\u{2126}", None),
            ("\u{f900}", None),
            ("\u{915}\u{93c}", None),
            // Not equal, from its parts; a part of a Korean syllable by itself.
            ("=\u{338}", None),
            ("\u{1100}.java", None),
        ];

        for (name, want) in names {
            // when
            let made = composed(name);

            // then
            assert_eq!(made.as_deref(), want, "{}", name.escape_unicode());
        }
    }

    #[test]
    fn should_give_one_key_when_names_differ_in_what_the_rules_ignore() {
        // given
        let (whole, parts, other_case) = (
            "d\u{e9}/\u{c9}a",
            "de\u{301}/E\u{301}a",
            "De\u{301}/E\u{301}A",
        );
        let rules = |case, form| NameRules { case, form };
        let one = |rules: NameRules, a: &str, b: &str| rules.key(a) == rules.key(b);

        // when
        let of_form = [NameForm::AsIs, NameForm::Composed]
            .map(|form| one(rules(NameCase::Exact, form), whole, parts));
        let of_case = [NameCase::Exact, NameCase::Ignored]
            .map(|case| one(rules(case, NameForm::Composed), whole, other_case));

        // then
        assert_eq!(of_form, [false, true]);
        assert_eq!(of_case, [false, true]);
        assert!(alike(whole, parts) && !alike(whole, other_case) && !alike("a", parts));
    }
}
