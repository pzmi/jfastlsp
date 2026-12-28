//! Which part of a file is parsed for the scope facts of some of its names (PREC-14): the text without the
//! members, the types and the imports that hold none of them.
//!
//! The facts of a name ([`crate::scope_facts`]) are read on the path from the file down to it and in the bodies
//! that hold it, never in a member beside them, and the parse of the whole file was most of a definition's time.
//! What to leave out is read from the file's summary, whose ranges the same grammar gave.
//!
//! **Why the part gives the whole's facts.** Each cut is one whole element of a repeated list of the grammar (a
//! member of a body, a type or an import of a file), and nothing that is kept touches it, so the parser meets the tokens of what is
//! kept in the states that it met them in before. That holds of a member that the grammar misreads as well: its range is what the
//! grammar took for it, and whatever it took is cut, or kept, as one. A cut that this is not true of leaves a syntax
//! error, and a tree with one gives no facts.
//!
//! **What is never cut:** an enum's constant and a record's component, which commas part; a member that touches something
//! else than white space, `{`, `}`, `;` or a comment, which its neighbour could grow together with; one that ends in neither `}` nor `;`.
//! Where the summary does not tell the parts (a name outside of the types and imports, ranges that overlap), the whole
//! file is parsed, and a file with a syntax error has no facts either way.
//!
//! Pinned by: `part::tests`, and by [`Part::least`]'s facts against the whole file's, at every place of the fixtures, of the
//! recorded programs and of drawn layouts (`jfl-composition`'s `tests/definitions/parts.rs`), and of the corpus (`just precision`).

use core::cmp::Reverse;
use std::collections::BTreeSet;
use std::sync::Arc;

use jfl_domain::{ByteRange, DeclId, DeclKind, FileSummary};

/// The most cuts of a part, the largest. The parser looks through the ranges it is given from the first on at each token, so its work is the
/// tokens times the ranges, which no budget counts: 100,000 members with a comment after each took 5.4 s for 0.6 s.
/// No name of the pinned small, medium and lombok corpora needs more than 190.
///
/// Pinned by: `jfl-adapter-java`'s `tests/parts.rs::should_cut_the_largest_when_the_cuts_would_be_too_many`.
pub const MAX_CUTS: usize = 256;

/// A file's text without some of it; the default is the whole.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Part {
    /// What is left out: in order, apart from each other, none empty.
    cuts: Arc<[ByteRange]>,
}

impl Part {
    /// The part of `text` to parse for the facts of `names`, by its `summary`: the whole when less than half would
    /// be left out, since the file's other names are then answered from the same tree. `None` when the file has a syntax
    /// error: it has no facts.
    #[must_use]
    pub fn of(summary: &FileSummary, text: &str, names: &[ByteRange]) -> Option<Self> {
        let part = Self::least(summary, text, names)?;
        let kept = part.kept(text.len());
        Some(if kept > text.len().saturating_sub(kept) {
            Self::default()
        } else {
            part
        })
    }

    /// [`Part::of`], however little is left out: what the tests hold against the whole file.
    #[must_use]
    pub fn least(summary: &FileSummary, text: &str, names: &[ByteRange]) -> Option<Self> {
        if summary.syntax_errors() {
            return None;
        }
        let cuts = cuts(summary, text.as_bytes(), names).unwrap_or_default();
        Some(Self { cuts: cuts.into() })
    }

    /// What is left out, in order.
    #[must_use]
    pub fn cuts(&self) -> &[ByteRange] {
        &self.cuts
    }

    /// How many bytes of a text of `len` are left.
    #[must_use]
    pub fn kept(&self, len: usize) -> usize {
        let cut = self.cuts.iter().map(|cut| size(cut.len()));
        len.saturating_sub(cut.fold(0, usize::saturating_add))
    }
}

/// An offset as an index; no text has one that does not fit.
fn size(offset: u32) -> usize {
    usize::try_from(offset).unwrap_or(usize::MAX)
}

/// What to leave out of `text`; `None` when the summary does not tell.
fn cuts(summary: &FileSummary, text: &[u8], names: &[ByteRange]) -> Option<Vec<ByteRange>> {
    let mut names = names.to_vec();
    names.sort_unstable();
    names.dedup();
    // Names overlap no other: the first that ends behind the start is the one to look at.
    let holds = |range: ByteRange| {
        let at = names.partition_point(|name| name.end() <= range.start());
        names.get(at).is_some_and(|name| name.start() < range.end())
    };
    // The types whose members are looked at, what is on the file's own level of the kept, and the elements seen, by what
    // holds them.
    let mut opened: BTreeSet<DeclId> = BTreeSet::new();
    let mut tops: Vec<ByteRange> = Vec::new();
    let mut seen: Vec<(Option<DeclId>, ByteRange)> = Vec::new();
    let mut cuts: Vec<ByteRange> = Vec::new();
    for import in summary.imports() {
        seen.push((None, import.range));
        if holds(import.range) {
            tops.push(import.range);
        } else if stands_alone(text, import.range, &[b";"]) {
            cuts.push(import.range);
        }
    }
    for (id, declared) in summary.declarations() {
        match declared.parent {
            // A method of a file without a class.
            None if !declared.kind.is_type() => return None,
            None => {}
            Some(parent) if opened.contains(&parent) => {
                if !within(declared.range, summary.declaration(parent)?.range) {
                    return None;
                }
            }
            Some(_) => continue,
        }
        seen.push((declared.parent, declared.range));
        if holds(declared.range) {
            if declared.parent.is_none() {
                tops.push(declared.range);
            }
            if declared.kind.is_type() {
                opened.insert(id);
            }
            continue;
        }
        let in_commas = matches!(
            declared.kind,
            DeclKind::EnumConstant | DeclKind::RecordComponent
        );
        if in_commas || !stands_alone(text, declared.range, &[b"}", b";"]) {
            continue;
        }
        cuts.push(declared.range);
        if let Some(comment) = declared.javadoc {
            seen.push((declared.parent, comment));
            if stands_alone(text, comment, &[b"*/"]) {
                cuts.push(comment);
            }
        }
    }
    if !apart(&mut seen) {
        return None;
    }
    // Apart from each other, so the first that ends behind a name's start is the one to hold it.
    tops.sort_unstable();
    let placed = |name: &ByteRange| {
        let at = tops.partition_point(|top| top.end() <= name.start());
        tops.get(at).is_some_and(|top| within(*name, *top))
    };
    if !names.iter().all(placed) {
        return None;
    }
    cuts.sort_unstable();
    let mut cuts = joined(text, &cuts);
    if cuts.len() > MAX_CUTS {
        cuts.sort_unstable_by_key(|cut| (Reverse(cut.len()), cut.start()));
        cuts.truncate(MAX_CUTS);
        cuts.sort_unstable();
    }
    Some(cuts)
}

fn within(inner: ByteRange, outer: ByteRange) -> bool {
    outer.start() <= inner.start() && inner.end() <= outer.end()
}

/// Whether no two elements of one list overlap, other than one range twice: the variables of one field have the same.
fn apart(seen: &mut Vec<(Option<DeclId>, ByteRange)>) -> bool {
    seen.sort_unstable();
    seen.dedup();
    let next = seen.iter().skip(1);
    seen.iter()
        .zip(next)
        .all(|(one, next)| one.0 != next.0 || one.1.end() <= next.1.start())
}

/// `cuts`, sorted, each once, and those with only white space between them as one: the parser looks through all the
/// ranges at each token.
fn joined(text: &[u8], cuts: &[ByteRange]) -> Vec<ByteRange> {
    let mut out: Vec<ByteRange> = Vec::with_capacity(cuts.len());
    for &cut in cuts {
        let before = out.last_mut().filter(|before| {
            let between = text.get(size(before.end().get())..size(cut.start().get()));
            cut.end() <= before.end()
                || between.is_some_and(|between| between.iter().all(u8::is_ascii_whitespace))
        });
        match before {
            Some(before) => {
                if let Ok(both) = ByteRange::new(before.start(), before.end().max(cut.end())) {
                    *before = both;
                }
            }
            None => out.push(cut),
        }
    }
    out
}

/// Whether what is at `range` ends in one of `ends`, and the bytes on both sides of it cannot grow together
/// with another, nor with each other: white space, `{`, `}`, `;`, a comment, or an end of the text.
///
/// A line comment that is still open before `range` would take what follows it, but then `range` is in the comment,
/// and no element of a list.
fn stands_alone(text: &[u8], range: ByteRange, ends: &[&[u8]]) -> bool {
    let (start, end) = (size(range.start().get()), size(range.end().get()));
    let (Some(before), Some(own), Some(after)) =
        (text.get(..start), text.get(start..end), text.get(end..))
    else {
        return false;
    };
    let harmless = |byte: &u8| byte.is_ascii_whitespace() || matches!(byte, b'{' | b'}' | b';');
    ends.iter().any(|&with| own.ends_with(with))
        && (before.last().is_none_or(harmless) || before.ends_with(b"*/"))
        && (after.first().is_none_or(harmless)
            || after.starts_with(b"/*")
            || after.starts_with(b"//"))
}

#[cfg(test)]
mod tests {
    use jfl_domain::{ByteOffset, DeclarationInput, Language, Modifiers, SummaryBuilder};

    use super::*;

    fn range(text: &str, of: &str) -> ByteRange {
        let start = text.find(of).unwrap();
        let end = start.saturating_add(of.len());
        let [start, end] = [start, end].map(|at| ByteOffset::try_from_usize(at).unwrap());
        ByteRange::new(start, end).unwrap()
    }

    /// What is cut of `text` for the name `x1`, by a summary of these declarations: each one's kind, the place of its parent and
    /// its text.
    fn cut(text: &str, declared: &[(DeclKind, Option<usize>, &str)]) -> Vec<ByteRange> {
        let mut builder = SummaryBuilder::new(Language::Java);
        let mut ids = Vec::new();
        for &(kind, parent, of) in declared {
            let range = range(text, of);
            let input = DeclarationInput {
                kind,
                modifiers: Modifiers::default(),
                parent: parent.map(|at| ids[at]),
                name: "n",
                name_range: range,
                range,
                signature: "n",
                params: &[],
                supertypes: &[],
                permits: &[],
                annotations: &[],
                javadoc: None,
            };
            ids.push(builder.declaration(&input).unwrap());
        }
        let part = Part::least(&builder.finish(), text, &[range(text, "x1")]).unwrap();
        part.cuts().to_vec()
    }

    #[test]
    fn should_cut_nothing_when_the_ranges_do_not_tell_the_members() {
        // given: a type with two members, whose ranges are right, reach into each other or leave the type
        let text = "class A { int a; int b; void f() { x1(); } } int c; class B { }";
        let of = |members: &[&str]| {
            let kinds = |of| (DeclKind::Field, Some(0), of);
            let class = "class A { int a; int b; void f() { x1(); } }";
            let mut declared = vec![(DeclKind::Class, None, class)];
            declared.extend(members.iter().copied().map(kinds));
            cut(text, &declared)
        };
        // when
        let right = of(&["int a;", "int b;", "void f() { x1(); }"]);
        let twice = of(&["int a;", "int a;", "int b;", "void f() { x1(); }"]);
        let crossed = of(&["int a; int b;", "int b;", "void f() { x1(); }"]);
        let outside = of(&["int a;", "int c;", "void f() { x1(); }"]);
        // then
        assert_eq!(right, [range(text, "int a; int b;")]);
        assert_eq!(twice, right);
        assert_eq!([crossed, outside], [[], []]);
    }

    #[test]
    fn should_cut_nothing_when_a_method_stands_without_a_class() {
        // given: the same text, by a summary with the method and one without
        let text = "void g() { } class A { int f() { return x1; } }";
        let class = (DeclKind::Class, None, "class A { int f() { return x1; } }");
        let other = |kind| cut(text, &[(kind, None, "void g() { }"), class]);
        // when
        let [method, class] = [DeclKind::Method, DeclKind::Class].map(other);
        // then
        assert_eq!(method, []);
        assert_eq!(class, [range(text, "void g() { }")]);
    }
}
