//! One file to its [`Indexed`]: parse, apply our queries' table in one walk, then three passes over
//! what it captured (declarations, reference sites, diagnostics). The extraction rules are the crate
//! documentation's; this module is their implementation.

use core::ops::ControlFlow;
use std::borrow::Cow;
use std::collections::BTreeSet;

use jfl_application::syntax_indexer::{
    GrammarId, Indexed, MAX_DIAGNOSTICS, SyntaxDiagnostic, SyntaxIndexError, SyntaxProblem,
    source_text, work_budget,
};
use jfl_domain::Language;
use jfl_domain::{
    Arity, ByteOffset, ByteRange, DeclId, DeclKind, DeclarationInput, LineIndex, Modifiers,
    Position, PositionEncoding, RefShape, SummaryBuilder, SummaryError, erase_parameter_type_with,
    last_segment, parameter_type_base,
};
use tree_sitter::{Node, ParseOptions, ParseState, Parser, Range, Tree, TreeCursor};

use crate::grammar::Grammar;
use crate::scopes::past_its_arrow;
use crate::source::{Translated, clamp_crlf, holds_escape, java_name};
use crate::strict::{Strict, is_reserved};

/// The work one file may cost, parse and extraction together (plan §11): `work_budget(len)`
/// progress callbacks of 100 parser operations each, as units of one operation, each byte that the
/// parser reads on ([`parse`]), and every step
/// of the extraction (a node walked, a comment or header byte scanned, a site or a local looked
/// at) charged to the same count. A file that spends it is refused as
/// [`SyntaxIndexError::TooMuchWork`]. The extraction is linear in the file: pinned by
/// `extract::tests`, which count these steps (never time) on inputs built to be quadratic.
pub(crate) struct Budget {
    used: core::cell::Cell<usize>,
    limit: usize,
}

/// Units per tree-sitter progress callback (it calls one per 100 parser operations).
const UNITS_PER_CALLBACK: usize = 100;

impl Budget {
    pub(crate) fn new(len: usize) -> Self {
        Self {
            used: core::cell::Cell::new(0),
            limit: work_budget(len).saturating_mul(UNITS_PER_CALLBACK),
        }
    }

    /// The units spent so far.
    pub(crate) fn used(&self) -> usize {
        self.used.get()
    }

    pub(crate) fn charge(&self, units: usize) {
        self.used.set(self.used.get().saturating_add(units));
    }

    /// Charges a scan of `node`'s children: what every child or field lookup of a node costs.
    pub(crate) fn scan(&self, node: Node<'_>) {
        self.charge(
            usize::try_from(node.child_count())
                .unwrap_or(usize::MAX)
                .saturating_add(1),
        );
    }

    pub(crate) fn check(&self) -> Result<(), SyntaxIndexError> {
        if self.used.get() > self.limit {
            Err(SyntaxIndexError::TooMuchWork)
        } else {
            Ok(())
        }
    }
}

/// A parser, reused for every file a thread indexes, with the grammar it was last given.
pub(crate) struct Worker {
    parser: Parser,
    grammar: GrammarId,
}

impl Worker {
    pub(crate) fn new() -> Self {
        Self {
            parser: Parser::new(),
            grammar: GrammarId {
                name: "",
                version: "",
            },
        }
    }
}

/// How a scope of the locals query bounds a local's binding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ScopeKind {
    /// A block, a callable, a lambda, a loop: locals declared in it bind uses in it.
    Local,
    /// A named type's body: a field there may shadow an outer local. Or what an annotation holds.
    Type,
    /// An anonymous class's body: a barrier, and its members have no symbol identity.
    Anonymous,
}

#[derive(Debug, Clone, Copy)]
struct Scope {
    start: usize,
    end: usize,
    kind: ScopeKind,
}

#[derive(Debug, Clone, Copy)]
struct LocalDef {
    start: usize,
    end: usize,
    /// Where its scope begins (JLS 6.3); `None` for one that binds no use: a pattern variable, whose scope follows
    /// flow, and a parameter of a method without a body.
    from: Option<usize>,
}

impl LocalDef {
    /// In scope from its own declarator on, its initializer included.
    fn new(name: Node<'_>) -> Self {
        Self::within(name, Some(name))
    }

    /// In scope from the start of `body` on.
    fn within(name: Node<'_>, body: Option<Node<'_>>) -> Self {
        Self {
            start: name.start_byte(),
            end: name.end_byte(),
            from: body.map(|body| body.start_byte()),
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct DeclCapture<'t> {
    kind: DeclKind,
    node: Node<'t>,
    name: Node<'t>,
    declarator: Option<Node<'t>>,
}

#[derive(Debug, Clone, Copy)]
struct RefCandidate {
    start: usize,
    end: usize,
    rank: u8,
    shape: RefShape,
    arity: Arity,
    /// A place no local can be bound at, whatever locals are in scope: an annotation element's
    /// key, a bare `case` label.
    never_local: bool,
}

/// What the walk captured, in document order.
#[derive(Default)]
struct Captured<'t> {
    /// Whether something stands where Java has no place for it ([`Strict`]).
    misplaced: Option<usize>,
    /// Whether a type stands in a body ([`Strict::has_types_in_bodies`]).
    types_in_bodies: bool,
    decls: Vec<DeclCapture<'t>>,
    package: Option<Node<'t>>,
    imports: Vec<Node<'t>>,
    comments: Vec<(usize, usize)>,
    refs: Vec<RefCandidate>,
    /// The bare names and type names, the commonest candidates by far: each is the captured leaf
    /// itself, so they come in order and need no sort.
    leaves: Vec<RefCandidate>,
    /// The names of the candidates written otherwise (`this(...)`, `super(...)`), by the
    /// candidate's start: apart, so that the many others stay small to sort.
    renamed: Vec<(usize, String)>,
    skips: Vec<usize>,
    templates: Vec<(usize, usize)>,
    scopes: Vec<Scope>,
    locals: Vec<LocalDef>,
    /// The lambdas that are none, by their nodes: what a `case` label was read to end in, past its own arrow. A label is
    /// met before what it holds.
    past_an_arrow: BTreeSet<usize>,
    /// The intersections of several types, each with where it is and its types.
    intersections: Vec<(Node<'t>, Vec<Node<'t>>)>,
}

/// A type the declarations leave out, or an intersection, with its supertypes' names.
struct Unlisted {
    at: ByteOffset,
    name: String,
    supertypes: Vec<String>,
}

impl<'t> Captured<'t> {
    /// Adds the types of `list`, a bound's or a cast's, if they are several.
    fn intersection(&mut self, at: Node<'t>, list: Vec<Node<'t>>) {
        if list.len() > 1 {
            self.intersections.push((at, list));
        }
    }

    /// Adds a leaf's candidate, the walk being in order. At one place (a missing name has no
    /// length) the more specific stays, as between any two candidates.
    ///
    /// Pinned by: `extract::tests::should_keep_the_most_specific_candidate_when_several_stand_at_one_place`.
    fn leaf(&mut self, site: RefCandidate) {
        match self.leaves.last_mut().filter(|l| l.start == site.start) {
            Some(last) if last.rank < site.rank => *last = site,
            Some(_) => {}
            None => self.leaves.push(site),
        }
    }

    /// Every candidate in order, one per place, the most specific.
    fn sites(&mut self) -> Vec<RefCandidate> {
        let mut refs = core::mem::take(&mut self.refs);
        refs.sort_by(|a, b| a.start.cmp(&b.start).then(b.rank.cmp(&a.rank)));
        refs.dedup_by_key(|r| r.start);
        let leaves = core::mem::take(&mut self.leaves);
        let mut out = Vec::with_capacity(refs.len().saturating_add(leaves.len()));
        let mut refs = refs.into_iter().peekable();
        for leaf in leaves {
            while let Some(site) = refs.next_if(|r| r.start < leaf.start) {
                out.push(site);
            }
            // Every shape of `refs` is more specific than a leaf's.
            if refs.peek().is_none_or(|r| r.start != leaf.start) {
                out.push(leaf);
            }
        }
        out.extend(refs);
        out
    }
}

/// What indexing one file spent of its work budget, in units of one parser operation or one
/// extraction step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Work {
    /// Units the extraction (everything after the parse) spent.
    pub extraction: usize,
    /// Units spent in all.
    pub used: usize,
    /// The file's budget.
    pub limit: usize,
}

/// Indexes `bytes` with `grammar` on `worker`, and says what of its budget that spent.
pub(crate) fn index_counted(
    grammar: &Grammar,
    worker: &mut Worker,
    bytes: &[u8],
) -> (Result<Indexed, SyntaxIndexError>, Work) {
    let text = match source_text(bytes) {
        Ok(text) => text,
        Err(e) => return (Err(e), Work::default()),
    };
    let budget = Budget::new(text.len());
    let mut parsed = 0;
    let result = index_within(grammar, worker, text, &budget, &mut parsed);
    let used = budget.used.get();
    let work = Work {
        extraction: used.saturating_sub(parsed),
        used,
        limit: budget.limit,
    };
    (result, work)
}

fn index_within(
    grammar: &Grammar,
    worker: &mut Worker,
    text: &str,
    budget: &Budget,
    parsed: &mut usize,
) -> Result<Indexed, SyntaxIndexError> {
    let translated = Translated::new(text);
    let src = translated.text.as_bytes();
    budget.charge(text.len());
    let tree = parse(grammar, worker, src, budget)?;
    *parsed = budget.used.get();
    let root = tree.root_node();
    let mut captured = read(grammar, root, src, budget)?;
    let comments = core::mem::take(&mut captured.comments);
    let file = File {
        grammar,
        original: text.as_bytes(),
        translated: &translated,
        budget,
        comments: &comments,
    };
    let (diagnostics, diagnostics_dropped) = file.diagnostics(root, &captured.templates)?;
    let broken = root.has_error() || captured.misplaced.is_some();
    let mended = broken.then(|| mended(grammar, worker, text, &translated, root));
    let summary = if let Some(summary) = mended.flatten() {
        summary
    } else {
        let mut builder = SummaryBuilder::new(Language::Java);
        file.package_and_imports(&captured, &comments, &mut builder)?;
        let unlisted = file.declarations(&captured, &comments, &mut builder)?;
        file.local_types(unlisted, &mut builder)?;
        let refs = captured.sites();
        file.references(refs, &captured, &mut builder)?;
        builder.finish()
    };
    budget.check()?;
    let unreported = captured.misplaced.map(|at| line_of(text, at));
    Ok(Indexed {
        summary: summary
            .with_unreported_error(unreported)
            .with_types_in_bodies(captured.types_in_bodies),
        diagnostics,
        diagnostics_dropped,
    })
}

/// The line, from 0, that the byte `at` of `text` is on.
fn line_of(text: &str, at: usize) -> u32 {
    let offset = ByteOffset::new(u32::try_from(at).unwrap_or(u32::MAX));
    LineIndex::new(text)
        .and_then(|lines| lines.position(offset, PositionEncoding::Utf8))
        .map_or(0, Position::line)
}

/// [`run_query`], in the order that the passes read it.
fn read<'t>(
    grammar: &Grammar,
    root: Node<'t>,
    src: &[u8],
    budget: &Budget,
) -> Result<Captured<'t>, SyntaxIndexError> {
    let mut captured = run_query(grammar, root, src, budget)?;
    sort_scopes(&mut captured.scopes);
    captured
        .decls
        .sort_by_key(|d| (d.node.start_byte(), d.name.start_byte()));
    captured.comments.sort_unstable();
    Ok(captured)
}

/// The summary of a file with an error, read by its layout ([`crate::mend`]): what it declares from the one text and its uses
/// from the other. `None` where that reading has more errors than `root`, the file's own, or its budget is spent: each of its
/// parses has the budget of the file, apart from the file's own.
///
/// Pinned by: `mend::tests::should_find_what_the_whole_file_declares_when_one_edit_breaks_it` and
/// `should_read_a_file_as_the_parser_does_when_its_layout_says_less` there.
fn mended(
    grammar: &Grammar,
    worker: &mut Worker,
    text: &str,
    translated: &Translated<'_>,
    root: Node<'_>,
) -> Option<jfl_domain::FileSummary> {
    let budgets = [(); 3].map(|()| Budget::new(text.len()));
    let [first, for_headers, for_code] = &budgets;
    let mended = crate::mend::mend(&translated.text, first)?;
    let as_written = |text: String| Translated {
        text: Cow::Owned(text),
        map: translated.map.clone(),
    };
    let (headers, code) = (as_written(mended.headers), as_written(mended.code));
    let of = |translated, budget, comments| File {
        grammar,
        original: text.as_bytes(),
        translated,
        budget,
        comments,
    };
    let mut builder = SummaryBuilder::new(Language::Java);

    let tree = parse(grammar, worker, headers.text.as_bytes(), for_headers).ok()?;
    if errors(tree.root_node(), first) > errors(root, first) {
        return None;
    }
    let src = headers.text.as_bytes();
    let declared = read(grammar, tree.root_node(), src, for_headers).ok()?;
    let file = of(&headers, for_headers, &declared.comments);
    file.package_and_imports(&declared, &declared.comments, &mut builder)
        .ok()?;
    file.declarations(&declared, &declared.comments, &mut builder)
        .ok()?;

    let tree = parse(grammar, worker, code.text.as_bytes(), for_code).ok()?;
    let src = code.text.as_bytes();
    let mut used = read(grammar, tree.root_node(), src, for_code).ok()?;
    let comments = core::mem::take(&mut used.comments);
    let file = of(&code, for_code, &comments);
    // The types in bodies, which the other text does not have.
    let mut rest = SummaryBuilder::new(Language::Java);
    let unlisted = file.declarations(&used, &comments, &mut rest).ok()?;
    file.local_types(unlisted, &mut builder).ok()?;
    let names = declared.decls.iter().map(|d| d.name.start_byte());
    let refs = used.sites();
    used.skips.extend(names);
    file.references(refs, &used, &mut builder).ok()?;
    Some(builder.finish())
}

/// How many errors the parser found below `root`.
fn errors(root: Node<'_>, budget: &Budget) -> usize {
    let mut count = 0_usize;
    let mut cursor = root.walk();
    loop {
        let node = cursor.node();
        budget.charge(1);
        let is_one = node.is_error() || node.is_missing();
        count = count.saturating_add(usize::from(is_one));
        if !is_one && node.has_error() && cursor.goto_first_child() {
            continue;
        }
        while !cursor.goto_next_sibling() {
            if !cursor.goto_parent() {
                return count;
            }
        }
    }
}

/// The most bytes that the parser is given of a text at once.
const CHUNK: usize = 4096;

/// What the parser reads of `src` from `at`, up to the end of a character.
fn chunk_at(src: &[u8], at: usize) -> &[u8] {
    let rest = src.get(at..).unwrap_or(&[]);
    let begins_one = |end: &usize| rest.get(*end).is_none_or(|byte| byte & 0xC0 != 0x80);
    let end = (1..=CHUNK).rev().take(4).find(begins_one);
    end.and_then(|end| rest.get(..end)).unwrap_or(rest)
}

/// The tree of `src`. **Its operations are not all that a parse costs:** a comment or a text block without its end is one operation that reads the rest
/// of the text, and is read again as other tokens; a text of such beginnings would be read as often as it has them. So each byte that is read
/// on is charged as an operation. Going back is not, for the parser does it a token at a time.
///
/// Pinned by: `extract::tests::should_refuse_a_text_when_its_comments_have_no_end` and `should_read_a_text_in_whole_characters_when_it_is_cut_in_chunks`.
pub(crate) fn parse(
    grammar: &Grammar,
    worker: &mut Worker,
    src: &[u8],
    budget: &Budget,
) -> Result<Tree, SyntaxIndexError> {
    let parser = &mut worker.parser;
    if worker.grammar != grammar.id {
        parser
            .set_language(&grammar.language)
            .map_err(|_| SyntaxIndexError::Interrupted)?;
        worker.grammar = grammar.id;
    }
    let mut progress = |_: &ParseState| {
        budget.charge(UNITS_PER_CALLBACK);
        if budget.check().is_err() {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    };
    let options = ParseOptions::new().progress_callback(&mut progress);
    let mut read_to = 0_usize;
    let mut chunk = |at: usize, _| {
        // Spent within one operation: the text ends here, and with it the token.
        if budget.check().is_err() {
            return &[][..];
        }
        let chunk = chunk_at(src, at);
        if at == read_to {
            budget.charge(chunk.len());
        }
        read_to = at.saturating_add(chunk.len());
        chunk
    };
    let tree = parser.parse_with_options(&mut chunk, None, Some(options));
    let tree = tree.filter(|_| budget.check().is_ok());
    // A cancelled parse leaves the parser mid-way: the next file must start afresh.
    tree.ok_or_else(|| {
        parser.reset();
        SyntaxIndexError::TooMuchWork
    })
}

/// [`parse`] of the bytes of `src` at `kept` alone, each still where it is; no range is all of it. The parser is left
/// for whole files again, however the parse ends.
pub(crate) fn parse_part(
    grammar: &Grammar,
    worker: &mut Worker,
    src: &[u8],
    kept: &[Range],
    budget: &Budget,
) -> Result<Tree, SyntaxIndexError> {
    let set = worker.parser.set_included_ranges(kept);
    let tree = match set {
        Ok(()) => parse(grammar, worker, src, budget),
        Err(_) => Err(SyntaxIndexError::Interrupted),
    };
    // No range is never out of order.
    let _ = worker.parser.set_included_ranges(&[]);
    tree
}

/// Applies the queries' table (kind to captures, `grammar::capture_table`) to every node in one
/// pre-order cursor walk: the same captures tree-sitter's query engine would give single-node
/// patterns, at the cost of the walk alone.
fn run_query<'t>(
    grammar: &Grammar,
    root: Node<'t>,
    src: &[u8],
    budget: &Budget,
) -> Result<Captured<'t>, SyntaxIndexError> {
    let mut out = Captured::default();
    let mut walker = root.walk();
    let mut cursor = root.walk();
    let mut owners = Owners::default();
    let templates = holds_escape(src, b'{');
    let mut strict = Strict::new(grammar, !root.has_error(), src, templates);
    loop {
        let node = cursor.node();
        budget.charge(1);
        let kind = node.kind_id();
        strict.visit(&cursor, node, kind, src, &mut walker, budget);
        // Only named kinds have captures (`grammar::capture_table`).
        for &capture in grammar.by_kind.get(usize::from(kind)).into_iter().flatten() {
            if capture == grammar.captures.ref_name {
                // The commonest capture by far, of a leaf.
                budget.charge(1);
                out.leaf(candidate(node, RANK_NAME, RefShape::Name, Arity(0)));
                continue;
            }
            if is_constructor_owner(grammar, kind) {
                owners.open(node);
            }
            let site = Site {
                node,
                owner: if capture == grammar.captures.ref_constructor {
                    owners.innermost(node.start_byte())
                } else {
                    None
                },
            };
            budget.scan(node);
            capture_node(grammar, capture, site, src, &mut walker, &mut out, budget);
        }
        if !holds_no_capture(grammar, node, kind, src, templates) && cursor.goto_first_child() {
            strict.enter(node, kind);
            continue;
        }
        while !cursor.goto_next_sibling() {
            if !cursor.goto_parent() {
                budget.charge(out.refs.len().saturating_add(out.leaves.len()));
                budget.charge(out.decls.len());
                // `outer.super(...)` is met before the calls its qualifier holds, and stands after.
                out.renamed.sort_unstable_by_key(|&(start, _)| start);
                budget.check()?;
                out.misplaced = strict.misplaced();
                out.types_in_bodies = strict.has_types_in_bodies();
                return Ok(out);
            }
            strict.leave();
        }
        budget.check()?;
    }
}

/// The modifier that `word` is; none for an annotation, or for another word.
pub(crate) fn keyword(word: &str) -> Modifiers {
    match word {
        "public" => Modifiers::PUBLIC,
        "protected" => Modifiers::PROTECTED,
        "private" => Modifiers::PRIVATE,
        "static" => Modifiers::STATIC,
        "final" => Modifiers::FINAL,
        "abstract" => Modifiers::ABSTRACT,
        "default" => Modifiers::DEFAULT,
        "sealed" => Modifiers::SEALED,
        "non-sealed" => Modifiers::NON_SEALED,
        "synchronized" => Modifiers::SYNCHRONIZED,
        "native" => Modifiers::NATIVE,
        "transient" => Modifiers::TRANSIENT,
        "volatile" => Modifiers::VOLATILE,
        "strictfp" => Modifiers::STRICTFP,
        _ => Modifiers::empty(),
    }
}

/// Whether nothing under `node` can matter to the walk, so it steps over its subtree:
///
/// - a character literal: no part of one is captured;
/// - a string literal, in a file without a template (`templates`: the file has a `\{`). This is
///   so of orchard, the production grammar, where the literal's text is one token. Upstream
///   tree-sitter-java, the switch-back grammar, can put a comment node in a text block that has
///   `//` or `/*`: stepped over, that text stays in a signature, where the walk took it out;
/// - an import without a comment: its names are read from the import itself
///   ([`File::import_sites`]), a site the walk found in one was dropped later, and only a comment
///   can put a slash in one.
///
/// A subtree with a syntax error is walked as a precaution: the parser may have put anything in
/// it, though no input is known where it matters.
///
/// Pinned by: `extract::tests::should_find_what_a_literal_or_an_import_holds_when_the_walk_steps_over_others`.
fn holds_no_capture(
    grammar: &Grammar,
    node: Node<'_>,
    kind: u16,
    src: &[u8],
    templates: bool,
) -> bool {
    let k = &grammar.kinds;
    let nothing_inside = if kind == k.string_literal {
        !templates
    } else if kind == k.import_declaration {
        !src.get(node.byte_range()).unwrap_or(&[]).contains(&b'/')
    } else {
        kind == k.character_literal
    };
    nothing_inside && !node.has_error()
}

/// The class, enum and record declarations met so far that may still be open, innermost last:
/// `this(...)` and `super(...)` are named by the innermost (a `parent()` walk would cost a scan of
/// siblings per level). An ended one is let go when the next is opened or asked for, so the other
/// nodes of the walk pay nothing.
#[derive(Default)]
struct Owners<'t>(Vec<Node<'t>>);

impl<'t> Owners<'t> {
    /// The innermost declaration open at `at`, a place at or after every one opened.
    fn innermost(&mut self, at: usize) -> Option<Node<'t>> {
        while self.0.last().is_some_and(|o| o.end_byte() <= at) {
            self.0.pop();
        }
        self.0.last().copied()
    }

    fn open(&mut self, node: Node<'t>) {
        self.innermost(node.start_byte());
        self.0.push(node);
    }
}

/// A captured node and, for a constructor call, the innermost class, enum or record declaration
/// around it.
#[derive(Clone, Copy)]
struct Site<'t> {
    node: Node<'t>,
    owner: Option<Node<'t>>,
}

/// The children of `node` in field `field` (a field or local declaration's declarators).
fn declarators<'t>(node: Node<'t>, field: u16, walker: &mut TreeCursor<'t>) -> Vec<Node<'t>> {
    core::num::NonZero::new(field)
        .map(|field| node.children_by_field_id(field, walker).collect())
        .unwrap_or_default()
}

/// Records what capture `at` of `node` means: the queries' patterns are single nodes, and the
/// names and fields they stand for are read here through the start-up table.
fn capture_node<'t>(
    grammar: &Grammar,
    at: u32,
    site: Site<'t>,
    src: &[u8],
    walker: &mut TreeCursor<'t>,
    out: &mut Captured<'t>,
    budget: &Budget,
) {
    let node = site.node;
    let c = &grammar.captures;
    let f = &grammar.fields;
    let k = &grammar.kinds;
    let span = |n: Node<'_>| (n.start_byte(), n.end_byte());
    if let Some(kind) = decl_kind(c, at) {
        declarations_of(grammar, kind, node, walker, out, budget);
    } else if at == c.package {
        out.package = node
            .named_children(walker)
            .find(|n| n.kind_id() == k.identifier || n.kind_id() == k.scoped_identifier);
    } else if at == c.import {
        out.imports.push(node);
    } else if at == c.comment {
        out.comments.push(span(node));
    } else if at == c.skip_label {
        if let Some(label) = node
            .named_children(walker)
            .find(|n| n.kind_id() == k.identifier)
        {
            out.skips.push(label.start_byte());
        }
    } else if at == c.skip_type_parameter {
        if let Some(name) = node
            .named_children(walker)
            .find(|n| n.kind_id() == k.type_identifier)
        {
            out.skips.push(name.start_byte());
        }
        let bound = node
            .named_children(walker)
            .find(|n| n.kind_id() == k.type_bound);
        if let Some(bound) = bound {
            budget.scan(bound);
            let types = bound
                .named_children(walker)
                .filter(|n| !is_comment(grammar, *n))
                .collect();
            out.intersection(bound, types);
        }
    } else if at == c.cast {
        // One type is by far the commonest, and is no intersection.
        if node.child_count() > 4 {
            out.intersection(node, declarators(node, f.type_, walker));
        }
    } else if at == c.template {
        out.templates.push(span(node));
    } else if at == c.scope || at == c.scope_callable || at == c.scope_type {
        let kind = if at == c.scope_type {
            ScopeKind::Type
        } else {
            ScopeKind::Local
        };
        // A resource is in scope in the block, and in neither `catch` nor `finally` (14.20.3).
        let last = match node.child_by_field_id(f.resources) {
            Some(_) => node.child_by_field_id(f.body).unwrap_or(node),
            None => node,
        };
        out.scopes.push(Scope {
            start: node.start_byte(),
            end: last.end_byte(),
            kind,
        });
        if at == c.scope_callable
            && let Some(params) = node.child_by_field_id(f.parameters)
        {
            // What a label's lambda has for a parameter is the label's last operand, a use like any (IDX-75).
            if out.past_an_arrow.contains(&node.id()) {
                return;
            }
            // From the body on: a lambda's only parameter begins where the lambda does.
            let body = node.child_by_field_id(f.body);
            parameter_names(grammar, params, walker, budget, |_, name| {
                out.locals.push(LocalDef::within(name, body));
            });
        }
    } else if at == c.def_var {
        if node.kind_id() == k.identifier {
            return;
        }
        let declarators = declarators(node, f.declarator, walker);
        if declarators.is_empty()
            && let Some(name) = node.child_by_field_id(f.name)
        {
            // An enhanced `for`'s variable is in scope in its body (14.14.2), a resource from here on.
            let body = node.child_by_field_id(f.body).unwrap_or(name);
            out.locals.push(LocalDef::within(name, Some(body)));
        }
        for declarator in declarators {
            budget.scan(declarator);
            if let Some(name) = declarator.child_by_field_id(f.name) {
                out.locals.push(LocalDef::new(name));
            }
        }
    } else if at == c.def_parameter {
        if let Some(name) = node.child_by_field_id(f.name) {
            out.locals.push(LocalDef::new(name));
        }
    } else if at == c.def_pattern {
        let name = node.child_by_field_id(f.name).or_else(|| {
            let count = u32::try_from(node.named_child_count()).ok()?;
            node.named_child(count.checked_sub(1)?)
        });
        if let Some(name) = name.filter(|n| n.kind_id() == k.identifier) {
            out.locals.push(LocalDef::within(name, None));
        }
    } else {
        if at == c.ref_new
            && let Some(body) = node
                .named_children(walker)
                .find(|n| n.kind_id() == k.class_body)
        {
            out.scopes.push(Scope {
                start: body.start_byte(),
                end: body.end_byte(),
                kind: ScopeKind::Anonymous,
            });
        }
        if at == c.ref_case_label {
            let past = past_its_arrow(node, budget);
            out.past_an_arrow.extend(past.map(|lambda| lambda.id()));
            let labels: Vec<Node<'t>> = node
                .named_children(walker)
                .filter(|n| n.kind_id() == k.identifier)
                .collect();
            for label in labels {
                let mut site = candidate(label, RANK_FIELD, RefShape::Name, Arity(0));
                site.never_local = true;
                out.refs.push(site);
            }
        } else if at == c.ref_constructor {
            let named = site.owner.and_then(|owner| {
                budget.scan(owner);
                constructor_call(grammar, node, owner, src, walker, budget)
            });
            if let Some((candidate, name)) = named {
                out.renamed.push((candidate.start, name));
                out.refs.push(candidate);
            }
        } else if at == c.ref_type {
            // `var` is not a type since Java 10: it names no declaration.
            if src.get(node.byte_range()) != Some(&b"var"[..]) {
                out.leaf(candidate(node, RANK_TYPE, RefShape::TypeUse, Arity(0)));
            }
        } else {
            if let Some(of) = type_in_an_expression(grammar, at, node, src) {
                never_locals(grammar, of, src, &mut out.refs, budget);
            }
            if let Some(candidate) = reference(grammar, at, site, walker, budget) {
                out.refs.push(candidate);
            }
        }
    }
}

/// The names a parameter list declares: a method's or a lambda's `formal_parameters`, a lambda's
/// `inferred_parameters` or its lone identifier. A receiver parameter declares none.
fn parameter_names<'t>(
    grammar: &Grammar,
    params: Node<'t>,
    walker: &mut TreeCursor<'t>,
    budget: &Budget,
    mut found: impl FnMut(Node<'t>, Node<'t>),
) {
    budget.scan(params);
    let k = &grammar.kinds;
    let kind = params.kind_id();
    if kind == k.identifier {
        found(params, params);
        return;
    }
    let children: Vec<Node<'t>> = params.named_children(walker).collect();
    for child in children {
        budget.scan(child);
        let kind = child.kind_id();
        if kind == k.identifier {
            found(child, child);
        } else if kind == k.formal_parameter {
            if let Some(name) = child.child_by_field_id(grammar.fields.name) {
                found(child, name);
            }
        } else if kind == k.spread_parameter {
            let declarator = child
                .named_children(walker)
                .find(|n| n.kind_id() == k.variable_declarator);
            if let Some(name) = declarator.and_then(|d| d.child_by_field_id(grammar.fields.name)) {
                found(child, name);
            }
        }
    }
}

/// The declarations one declaration capture stands for: one per field declarator, and a record
/// with its components.
fn declarations_of<'t>(
    grammar: &Grammar,
    kind: DeclKind,
    node: Node<'t>,
    walker: &mut TreeCursor<'t>,
    out: &mut Captured<'t>,
    budget: &Budget,
) {
    let f = &grammar.fields;
    if kind == DeclKind::Field {
        let declarators = declarators(node, f.declarator, walker);
        for declarator in declarators {
            budget.scan(declarator);
            if let Some(name) = declarator.child_by_field_id(f.name) {
                out.decls.push(DeclCapture {
                    kind,
                    node,
                    name,
                    declarator: Some(declarator),
                });
            }
        }
        return;
    }
    let Some(name) = node.child_by_field_id(f.name) else {
        return;
    };
    out.decls.push(DeclCapture {
        kind,
        node,
        name,
        declarator: None,
    });
    if kind == DeclKind::EnumConstant
        && let Some(body) = node.child_by_field_id(f.body)
    {
        out.scopes.push(Scope {
            start: body.start_byte(),
            end: body.end_byte(),
            kind: ScopeKind::Anonymous,
        });
    }
    if kind == DeclKind::Record
        && let Some(params) = node.child_by_field_id(f.parameters)
    {
        let mut components = Vec::new();
        parameter_names(grammar, params, walker, budget, |component, name| {
            components.push((component, name));
        });
        for (component, name) in components {
            out.decls.push(DeclCapture {
                kind: DeclKind::RecordComponent,
                node: component,
                name,
                declarator: None,
            });
        }
    }
}

fn decl_kind(c: &crate::grammar::Captures, at: u32) -> Option<DeclKind> {
    [
        (c.class, DeclKind::Class),
        (c.interface, DeclKind::Interface),
        (c.enum_, DeclKind::Enum),
        (c.record, DeclKind::Record),
        (c.annotation_type, DeclKind::Annotation),
        (c.method, DeclKind::Method),
        (c.constructor, DeclKind::Constructor),
        (c.field, DeclKind::Field),
        (c.enum_constant, DeclKind::EnumConstant),
        (c.annotation_element, DeclKind::AnnotationElement),
    ]
    .into_iter()
    .find_map(|(index, kind)| (index == at).then_some(kind))
}

/// The ranks of shapes captured on one node: the most specific wins.
const RANK_NAME: u8 = 0;
const RANK_TYPE: u8 = 1;
const RANK_FIELD: u8 = 2;
const RANK_SPECIFIC: u8 = 3;

fn candidate(node: Node<'_>, rank: u8, shape: RefShape, arity: Arity) -> RefCandidate {
    RefCandidate {
        start: node.start_byte(),
        end: node.end_byte(),
        rank,
        shape,
        arity,
        never_local: false,
    }
}

/// Whether `node` is `X.super.name` or `X.super.name(…)`: it has five children at least, and `x.name` three, so most
/// are told by their number.
fn after_super(grammar: &Grammar, node: Node<'_>) -> bool {
    let is = |n: Node<'_>| n.kind_id() == grammar.kinds.super_;
    node.child_count() >= 5 && node.children(&mut node.walk()).skip(1).any(is)
}

/// Whether `node`, a field access, is `X.this`. Its text is looked at first.
fn ends_in_this(grammar: &Grammar, node: Node<'_>, src: &[u8]) -> bool {
    let text = src.get(..node.end_byte());
    text.is_some_and(|text| text.ends_with(b"this"))
        && node
            .child_by_field_id(grammar.fields.field)
            .is_some_and(|field| field.kind_id() == grammar.kinds.this)
}

/// A place that takes a type (or its package), where the grammar has an expression's names or plain
/// ones: the `X` of `X.this`, `X.super.name`, `X.super.name(…)`, `X.Y::new`, `@X.Y`, `case X(…)`. It is no
/// local's, whatever a local in scope is called (JLS 6.5.1, 15.8.4, 15.11.2, 15.12.1, 15.13, 9.7, 14.30.1).
///
/// Pinned by: `extract::tests::should_keep_a_type_s_name_when_a_local_has_it`.
fn type_in_an_expression<'t>(
    grammar: &Grammar,
    at: u32,
    node: Node<'t>,
    src: &[u8],
) -> Option<Node<'t>> {
    let c = &grammar.captures;
    let f = &grammar.fields;
    let k = &grammar.kinds;
    if at == c.ref_call || at == c.ref_field {
        let is =
            after_super(grammar, node) || at == c.ref_field && ends_in_this(grammar, node, src);
        is.then(|| node.child_by_field_id(f.object))?
    } else if at == c.ref_method_ref {
        let of = node.child(0)?;
        let last = node.child(node.child_count().checked_sub(1)?)?;
        (last.kind_id() == k.new_kw).then_some(of)
    } else if at == c.ref_annotation {
        // One of a single name is a site of its own shape.
        let name = node.child_by_field_id(f.name)?;
        (name.kind_id() == k.scoped_identifier).then_some(name)
    } else if at == c.ref_record_pattern {
        node.named_child(0)
    } else {
        None
    }
}

/// Marks the plain names of `of`, a type's written form: the first, and each of an annotation's (`@X.Y.Z`), whose
/// names are all plain. The others of `x.Y` are a field access's, which no local is taken for.
fn never_locals(
    grammar: &Grammar,
    of: Node<'_>,
    src: &[u8],
    refs: &mut Vec<RefCandidate>,
    budget: &Budget,
) {
    let k = &grammar.kinds;
    let f = &grammar.fields;
    let mut keep = |name: Node<'_>| {
        if name.kind_id() == k.identifier {
            let mut site = candidate(name, RANK_FIELD, RefShape::Name, Arity(0));
            site.never_local = true;
            refs.push(site);
        }
    };
    let mut before = Some(of);
    while let Some(of) = before {
        budget.charge(1);
        let kind = of.kind_id();
        before = if kind == k.scoped_identifier {
            of.child_by_field_id(f.name).map(&mut keep);
            of.child(0)
        } else if kind != k.field_access {
            keep(of);
            None
        } else if after_super(grammar, of) || ends_in_this(grammar, of, src) {
            // No type, and its own access goes down from there: once for each name, whatever the chain's length.
            None
        } else {
            of.child_by_field_id(f.object)
        };
    }
}

/// The reference site a reference capture makes, if any.
fn reference<'t>(
    grammar: &Grammar,
    at: u32,
    site: Site<'t>,
    walker: &mut TreeCursor<'t>,
    budget: &Budget,
) -> Option<RefCandidate> {
    let node = site.node;
    let c = &grammar.captures;
    let f = &grammar.fields;
    let k = &grammar.kinds;
    if at == c.ref_call {
        let name = node.child_by_field_id(f.name)?;
        let shape = if node.child_by_field_id(f.object).is_some() {
            RefShape::QualifiedCall
        } else {
            RefShape::Call
        };
        let arity = arity(grammar, node.child_by_field_id(f.arguments), walker, budget);
        Some(candidate(name, RANK_SPECIFIC, shape, arity))
    } else if at == c.ref_new {
        let name = rightmost_type_name(grammar, node.child_by_field_id(f.type_)?)?;
        let arity = arity(grammar, node.child_by_field_id(f.arguments), walker, budget);
        Some(candidate(name, RANK_SPECIFIC, RefShape::New, arity))
    } else if at == c.ref_method_ref {
        let last = node.child(node.child_count().checked_sub(1)?)?;
        let name = if last.kind_id() == k.identifier {
            last
        } else if last.kind_id() == k.new_kw {
            rightmost_type_name(grammar, node.named_child(0)?)?
        } else {
            return None;
        };
        Some(candidate(
            name,
            RANK_SPECIFIC,
            RefShape::MethodRef,
            Arity(0),
        ))
    } else if at == c.ref_field {
        let field = node
            .child_by_field_id(f.field)
            .filter(|n| n.kind_id() == k.identifier)?;
        Some(candidate(
            field,
            RANK_FIELD,
            RefShape::QualifiedName,
            Arity(0),
        ))
    } else if at == c.ref_annotation {
        let name = last_identifier(grammar, node.child_by_field_id(f.name)?)?;
        Some(candidate(
            name,
            RANK_SPECIFIC,
            RefShape::Annotation,
            Arity(0),
        ))
    } else if at == c.ref_element_key {
        let key = node
            .child_by_field_id(f.key)
            .filter(|n| n.kind_id() == k.identifier)?;
        let mut site = candidate(key, RANK_FIELD, RefShape::Name, Arity(0));
        site.never_local = true;
        Some(site)
    } else {
        None
    }
}

/// `this(...)` and `super(...)` name a constructor of the enclosing type or of its superclass:
/// a reference site by that type's name, so a constructor's references include them.
fn constructor_call<'t>(
    grammar: &Grammar,
    node: Node<'t>,
    owner: Node<'t>,
    src: &[u8],
    walker: &mut TreeCursor<'t>,
    budget: &Budget,
) -> Option<(RefCandidate, String)> {
    let f = &grammar.fields;
    let keyword = node.child_by_field_id(f.constructor)?;
    let is_super = keyword.kind_id() == grammar.kinds.super_;
    let named = if is_super {
        let superclass = owner.child_by_field_id(f.superclass)?;
        let ty = first_named(grammar, superclass, walker)?;
        rightmost_type_name(grammar, ty)?
    } else {
        owner.child_by_field_id(f.name)?
    };
    let name = std::str::from_utf8(src.get(named.byte_range())?).ok()?;
    let arity = arity(grammar, node.child_by_field_id(f.arguments), walker, budget);
    let site = candidate(keyword, RANK_SPECIFIC, RefShape::New, arity);
    Some((site, java_name(name).into_owned()))
}

/// A type declaration that may declare a constructor: a class, an enum or a record.
fn is_constructor_owner(grammar: &Grammar, kind: u16) -> bool {
    let k = &grammar.kinds;
    kind == k.class_declaration || kind == k.enum_declaration || kind == k.record_declaration
}

/// The simple name of a type as written: `C` of `a.b.C<T>` and of `@A C` (an annotated type,
/// as in `extends @A C`: a `super(…)` there names `C`, IDX-11's review), and of `a.b.C` before `::new`.
///
/// Pinned by: `extract::tests::should_name_the_superclass_when_super_is_called_on_an_annotated_type`.
fn rightmost_type_name<'t>(grammar: &Grammar, mut node: Node<'t>) -> Option<Node<'t>> {
    let k = &grammar.kinds;
    // Each step goes one level down; a type's nesting is bounded by the file's.
    for _ in 0..1024 {
        let kind = node.kind_id();
        // Each step reads one node's children; the 1024 steps are a fixed bound.
        if kind == k.type_identifier || kind == k.identifier {
            return Some(node);
        }
        node = if kind == k.generic_type {
            node.named_child(0)?
        } else if kind == k.annotated_type {
            // The annotations come first; the type is the last child that is not a comment.
            (0..node.named_child_count())
                .rev()
                .filter_map(|i| node.named_child(u32::try_from(i).ok()?))
                .find(|n| !is_comment(grammar, *n))?
        } else if kind == k.scoped_type_identifier || kind == k.scoped_identifier {
            node.named_child(u32::try_from(node.named_child_count().checked_sub(1)?).ok()?)?
        } else if kind == k.field_access {
            // `X.Y::new`: the grammar has the type for an expression.
            node.child_by_field_id(grammar.fields.field)?
        } else {
            return None;
        };
    }
    None
}

/// The last identifier of a name: `C` of `a.b.C`.
fn last_identifier<'t>(grammar: &Grammar, node: Node<'t>) -> Option<Node<'t>> {
    if node.kind_id() == grammar.kinds.scoped_identifier {
        node.child_by_field_id(grammar.fields.name)
    } else if node.kind_id() == grammar.kinds.identifier {
        Some(node)
    } else {
        None
    }
}

fn is_comment(grammar: &Grammar, node: Node<'_>) -> bool {
    let kind = node.kind_id();
    kind == grammar.kinds.block_comment || kind == grammar.kinds.line_comment
}

fn first_named<'t>(
    grammar: &Grammar,
    node: Node<'t>,
    walker: &mut TreeCursor<'t>,
) -> Option<Node<'t>> {
    node.named_children(walker)
        .find(|n| !is_comment(grammar, *n))
}

/// The arity of a well-formed list from its child counts alone, without a walk of it: `n` arguments
/// have `n - 1` commas and two parentheses, and every other child is a comment. `None` when the
/// counts leave it open (a comment in the list), and for a list with a syntax error as a precaution:
/// no input is known where the count would then be wrong.
///
/// Pinned by: `extract::tests::should_count_the_arguments_when_comments_stand_among_them`.
fn counted_arity(grammar: &Grammar, list: Node<'_>) -> Option<Arity> {
    let named = list.named_child_count();
    let tokens = usize::try_from(list.child_count())
        .ok()?
        .checked_sub(named)?;
    if list.has_error() || tokens < 2 {
        return None;
    }
    match named {
        0 => Some(Arity(0)),
        // Two parentheses: one argument, or none and a comment.
        1 => list
            .named_child(0)
            .map(|only| Arity::of(usize::from(!is_comment(grammar, only)))),
        // As many arguments as the tokens separate: no comment.
        _ if named == tokens.checked_sub(1)? => Some(Arity::of(named)),
        _ => None,
    }
}

/// The number of arguments of an argument list, comments left out.
fn arity<'t>(
    grammar: &Grammar,
    list: Option<Node<'t>>,
    walker: &mut TreeCursor<'t>,
    budget: &Budget,
) -> Arity {
    list.map_or(Arity(0), |list| {
        budget.scan(list);
        if let Some(arity) = counted_arity(grammar, list) {
            return arity;
        }
        Arity::of(
            list.named_children(walker)
                .filter(|n| !is_comment(grammar, *n))
                .count(),
        )
    })
}

/// One file's texts, for the passes.
struct File<'a> {
    grammar: &'a Grammar,
    /// The file as written (after a byte-order mark): the text the ranges are of.
    original: &'a [u8],
    translated: &'a Translated<'a>,
    budget: &'a Budget,
    /// The comments, sorted.
    comments: &'a [(usize, usize)],
}

/// What every declarator of one declaration shares, computed once per declaration node: a field
/// with many declarators must not re-read its annotations, Javadoc and type per declarator.
struct Shared {
    node: usize,
    modifiers: Modifiers,
    annotations: Vec<String>,
    javadoc: Option<ByteRange>,
    /// A field's head (`private final int`), for each declarator's signature.
    head: String,
}

impl File<'_> {
    fn text(&self, start: usize, end: usize) -> &str {
        self.translated.text.get(start..end).unwrap_or("")
    }

    fn node_text(&self, node: Node<'_>) -> &str {
        self.text(node.start_byte(), node.end_byte())
    }

    /// A range of the parsed text as a range of the file as written.
    fn range(&self, start: usize, end: usize) -> Result<ByteRange, SyntaxIndexError> {
        let (start, end) = if self.translated.map.is_identity() {
            (start, end)
        } else {
            (
                self.translated.map.start(start),
                self.translated.map.end(end),
            )
        };
        let (start, end) = clamp_crlf(self.original, start, end);
        // What `mend.rs` ends in a blank ends before it in the file.
        let own = self.original.get(start..end).unwrap_or_default();
        let end = start.saturating_add(own.trim_ascii_end().len());
        let offset = |at: usize| {
            ByteOffset::try_from_usize(at)
                .map_err(|_| SyntaxIndexError::Summary(SummaryError::TooLarge))
        };
        ByteRange::new(offset(start)?, offset(end)?)
            .map_err(|_| SyntaxIndexError::Summary(SummaryError::TooLarge))
    }

    fn node_range(&self, node: Node<'_>) -> Result<ByteRange, SyntaxIndexError> {
        self.range(node.start_byte(), node.end_byte())
    }

    /// `start..end` as written, with the comments of `comments` left out, white space collapsed
    /// and identifier-ignorable characters dropped.
    fn clean(&self, start: usize, end: usize, comments: &[(usize, usize)]) -> String {
        self.budget.charge(end.saturating_sub(start));
        let mut out = String::new();
        let mut at = start;
        let first = comments.partition_point(|&(_, e)| e <= start);
        let pieces = comments
            .get(first..)
            .unwrap_or(&[])
            .iter()
            .take_while(|&&(s, _)| s < end)
            .map(|&(s, e)| {
                self.budget.charge(1);
                (s.max(start), e.min(end))
            })
            .chain(core::iter::once((end, end)));
        for (comment_start, comment_end) in pieces {
            for word in self.text(at, comment_start.max(at)).split_whitespace() {
                if !out.is_empty() {
                    out.push(' ');
                }
                out.push_str(word);
            }
            at = comment_end.max(at);
        }
        java_name(&out).into_owned()
    }

    fn package_and_imports(
        &self,
        captured: &Captured<'_>,
        comments: &[(usize, usize)],
        builder: &mut SummaryBuilder,
    ) -> Result<(), SyntaxIndexError> {
        let k = &self.grammar.kinds;
        if let Some(package) = captured.package {
            let name = self.dotted(package, comments);
            builder.package(&name)?;
        }
        let mut walker = match captured.imports.first() {
            Some(first) => first.walk(),
            None => return Ok(()),
        };
        for &import in &captured.imports {
            self.budget.scan(import);
            let mut is_static = false;
            let mut module = false;
            let mut on_demand = false;
            let mut name = None;
            for child in import.children(&mut walker) {
                let kind = child.kind_id();
                if kind == k.static_kw {
                    is_static = true;
                } else if kind == k.module_kw {
                    module = true;
                } else if kind == k.asterisk {
                    on_demand = true;
                } else if kind == k.identifier || kind == k.scoped_identifier {
                    name = Some(child);
                }
            }
            let Some(name) = name else { continue };
            let dotted = self.dotted(name, comments);
            let range = self.node_range(import)?;
            if module {
                builder.module_import(&dotted, range)?;
            } else {
                builder.import(&dotted, is_static, on_demand, range)?;
            }
        }
        Ok(())
    }

    /// A dotted name as written, without white space or comments.
    fn dotted(&self, node: Node<'_>, comments: &[(usize, usize)]) -> String {
        self.clean(node.start_byte(), node.end_byte(), comments)
            .split_whitespace()
            .collect()
    }

    fn javadoc(&self, start: usize, comments: &[(usize, usize)]) -> Option<(usize, usize)> {
        let mut cursor = start;
        let mut index = comments.partition_point(|&(_, e)| e <= start);
        while let Some(previous) = index.checked_sub(1) {
            let &(s, e) = comments.get(previous)?;
            // From the declaration backwards, so a long gap stops at its first non-blank.
            let mut scanned = 0_usize;
            let blank = self.text(e, cursor).chars().rev().all(|c| {
                scanned = scanned.saturating_add(1);
                c.is_whitespace()
            });
            self.budget.charge(scanned.saturating_add(1));
            if !blank {
                return None;
            }
            let body = self.text(s, e);
            if body.starts_with("/**") && body != "/**/" {
                return Some((s, e));
            }
            cursor = s;
            index = previous;
        }
        None
    }

    fn declarations(
        &self,
        captured: &Captured<'_>,
        comments: &[(usize, usize)],
        builder: &mut SummaryBuilder,
    ) -> Result<Vec<Unlisted>, SyntaxIndexError> {
        let decls = &captured.decls;
        let scopes = &captured.scopes;
        let mut scope_stack: Vec<Scope> = Vec::new();
        let mut next_scope = 0_usize;
        // Enclosing type declarations: (end, kept id, node, type parameters).
        let mut types: Vec<OpenType<'_>> = Vec::new();
        let mut unlisted: Vec<Unlisted> = Vec::new();
        let Some(first) = decls.first() else {
            return Ok(unlisted);
        };
        let mut walker = first.node.walk();
        let mut shared: Option<Shared> = None;
        let mut scope = TypeScope::default();
        for decl in decls {
            self.budget.charge(1);
            self.budget.check()?;
            // `if (a)` where a member belongs, which the parser takes for a constructor.
            if is_reserved(self.node_text(decl.name).as_bytes()) {
                continue;
            }
            let (start, end) = (decl.node.start_byte(), decl.node.end_byte());
            while let Some(scope) = scopes.get(next_scope).copied() {
                if scope.start < start || (scope.start == start && scope.end > end) {
                    pop_ended(&mut scope_stack, scope.start);
                    scope_stack.push(scope);
                    next_scope = next_scope.saturating_add(1);
                } else {
                    break;
                }
            }
            pop_ended(&mut scope_stack, start);
            while let Some(open) = types.pop_if(|t| t.end <= start) {
                scope.pop(open.pushed);
            }
            // A declaration in a block, a lambda or an anonymous body is local: it has no
            // symbol identity, and neither has anything inside it.
            let local = scope_stack
                .last()
                .is_some_and(|s| s.kind != ScopeKind::Type);
            let parent = match types.last() {
                Some(open) => open.id,
                None => None,
            };
            let orphan = types.last().is_some_and(|open| open.id.is_none());
            let skipped = local || orphan;
            if skipped {
                if decl.kind.is_type() {
                    let above = self.supertypes(decl.node, &mut walker);
                    if !above.is_empty() {
                        unlisted.push(Unlisted {
                            at: self.node_range(decl.name)?.start(),
                            name: java_name(self.node_text(decl.name)).into_owned(),
                            supertypes: self.erased(above),
                        });
                    }
                    types.push(OpenType {
                        end,
                        id: None,
                        node: decl.node,
                        pushed: 0,
                    });
                }
                continue;
            }
            if shared.as_ref().is_none_or(|s| s.node != decl.node.id()) {
                shared = Some(self.shared(decl, comments, &mut walker)?);
            }
            let Some(common) = shared.as_ref() else {
                continue;
            };
            // Each declarator stores its own copy of the shared head and annotation names, so a
            // field with many of both is charged for every copy, and cut off when that is too much.
            self.budget
                .charge(common.head.len().saturating_add(common.annotations.len()));
            self.budget.check()?;
            let entry = self.declaration(decl, common, parent, &types, &mut scope, &mut walker)?;
            self.budget.charge(
                entry
                    .params
                    .len()
                    .saturating_add(entry.supertypes.len())
                    .saturating_add(entry.permits.len())
                    .saturating_add(entry.annotations.len()),
            );
            self.budget.check()?;
            let owned = entry.input();
            let id = builder.declaration(&owned.input())?;
            if decl.kind.is_type() {
                // A type's own parameters stay in scope for its members until it closes.
                let pushed = scope.push(&entry.type_params, self.budget);
                types.push(OpenType {
                    end,
                    id: Some(id),
                    node: decl.node,
                    pushed,
                });
            }
        }
        for (at, list) in &captured.intersections {
            unlisted.push(Unlisted {
                at: self.node_range(*at)?.start(),
                name: String::new(),
                supertypes: self.erased(list.clone()),
            });
        }
        Ok(unlisted)
    }

    /// Adds those of `unlisted` that may lend a method: with several supertypes, or the only
    /// supertype's name of another of them ([`jfl_domain::LocalType`]).
    ///
    /// Pinned by: `extract::tests::should_keep_a_local_type_when_it_may_lend_a_method`.
    fn local_types(
        &self,
        mut unlisted: Vec<Unlisted>,
        builder: &mut SummaryBuilder,
    ) -> Result<(), SyntaxIndexError> {
        let names = unlisted.iter().map(|u| u.supertypes.len());
        self.budget.charge(names.fold(0, usize::saturating_add));
        self.budget.check()?;
        let extended: std::collections::HashSet<String> = unlisted
            .iter()
            .flat_map(|u| &u.supertypes)
            .map(|s| last_segment(s).to_owned())
            .collect();
        unlisted.retain(|u| u.supertypes.len() > 1 || extended.contains(&u.name));
        unlisted.sort_by_key(|u| u.at);
        for u in &unlisted {
            let supertypes: Vec<&str> = u.supertypes.iter().map(String::as_str).collect();
            builder.local_type(u.at, &u.name, &supertypes)?;
        }
        Ok(())
    }

    /// The types `node`'s `extends` and `implements` clauses write.
    fn supertypes<'t>(&self, node: Node<'t>, walker: &mut TreeCursor<'t>) -> Vec<Node<'t>> {
        let f = &self.grammar.fields;
        let mut supertypes = Vec::new();
        if let Some(superclass) = node.child_by_field_id(f.superclass)
            && let Some(ty) = first_named(self.grammar, superclass, walker)
        {
            supertypes.push(ty);
        }
        if let Some(list) = node.child_by_field_id(f.interfaces) {
            supertypes.extend(self.type_list(list, walker));
        }
        self.budget.scan(node);
        let extends = node
            .named_children(walker)
            .find(|n| n.kind_id() == self.grammar.kinds.extends_interfaces);
        if let Some(list) = extends {
            supertypes.extend(self.type_list(list, walker));
        }
        supertypes
    }

    /// The types of `list` as written, erased.
    fn erased(&self, list: Vec<Node<'_>>) -> Vec<String> {
        list.into_iter()
            .map(|n| {
                self.erase(
                    n.start_byte(),
                    n.end_byte(),
                    &TypeScope::default(),
                    self.comments,
                )
            })
            .collect()
    }

    /// The parts of `decl` its declaration node's other declarators share.
    fn shared<'t>(
        &self,
        decl: &DeclCapture<'t>,
        comments: &[(usize, usize)],
        walker: &mut TreeCursor<'t>,
    ) -> Result<Shared, SyntaxIndexError> {
        let node = decl.node;
        let (modifiers, annotations) = self.modifiers(node, comments, walker);
        let javadoc = self
            .javadoc(node.start_byte(), comments)
            .map(|(s, e)| self.range(s, e))
            .transpose()?;
        let head = if decl.kind == DeclKind::Field {
            let head_end = node
                .child_by_field_id(self.grammar.fields.type_)
                .map_or(node.start_byte(), |t| t.end_byte());
            self.clean(node.start_byte(), head_end, comments)
        } else {
            String::new()
        };
        Ok(Shared {
            node: node.id(),
            modifiers,
            annotations,
            javadoc,
            head,
        })
    }

    fn declaration<'t>(
        &self,
        decl: &DeclCapture<'t>,
        shared: &Shared,
        parent: Option<DeclId>,
        types: &[OpenType<'t>],
        scope: &mut TypeScope,
        walker: &mut TreeCursor<'t>,
    ) -> Result<Entry, SyntaxIndexError> {
        let comments = self.comments;
        let f = &self.grammar.fields;
        let node = decl.node;
        let modifiers = shared.modifiers;
        let callable = matches!(decl.kind, DeclKind::Method | DeclKind::Constructor);
        let own_params = if decl.kind.is_type() || callable {
            self.type_params(node.child_by_field_id(f.type_parameters), comments, walker)
        } else {
            Vec::new()
        };
        let signature = self.signature(decl, &shared.head, comments)?;
        let (params, varargs) = match decl.kind {
            DeclKind::Method | DeclKind::Constructor => {
                let list = node.child_by_field_id(f.parameters).or_else(|| {
                    // A compact constructor's parameters are its record's components.
                    types
                        .last()
                        .and_then(|open| open.node.child_by_field_id(f.parameters))
                });
                // The callable's own type parameters, innermost, for its parameters only.
                let pushed = scope.push(&own_params, self.budget);
                let erased = self.parameters(list, scope, comments, walker);
                scope.pop(pushed);
                erased
            }
            _ => (Vec::new(), false),
        };
        let modifiers = if varargs {
            modifiers.with(Modifiers::VARARGS)
        } else {
            modifiers
        };
        let mut supertypes = Vec::new();
        let mut permits = Vec::new();
        if decl.kind.is_type() {
            supertypes = self.supertypes(node, walker);
            if let Some(list) = node.child_by_field_id(f.permits) {
                permits.extend(self.type_list(list, walker));
            }
        }
        Ok(Entry {
            kind: decl.kind,
            modifiers,
            parent,
            name: java_name(self.node_text(decl.name)).into_owned(),
            name_range: self.node_range(decl.name)?,
            range: self.node_range(node)?,
            signature,
            params,
            supertypes: self.erased(supertypes),
            permits: self.erased(permits),
            annotations: shared.annotations.clone(),
            javadoc: shared.javadoc,
            type_params: own_params,
        })
    }

    fn type_list<'t>(&self, holder: Node<'t>, walker: &mut TreeCursor<'t>) -> Vec<Node<'t>> {
        let k = &self.grammar.kinds;
        self.budget.scan(holder);
        let list = holder
            .named_children(walker)
            .find(|n| n.kind_id() == k.type_list);
        list.map(|list| {
            self.budget.scan(list);
            list.named_children(walker)
                .filter(|n| !is_comment(self.grammar, *n))
                .collect()
        })
        .unwrap_or_default()
    }

    /// The modifiers as written and the annotations' names. Orchard wraps the keywords in
    /// `visibility` and `modifier` nodes and upstream does not, so a keyword is read by its text.
    fn modifiers<'t>(
        &self,
        node: Node<'t>,
        comments: &[(usize, usize)],
        walker: &mut TreeCursor<'t>,
    ) -> (Modifiers, Vec<String>) {
        let k = &self.grammar.kinds;
        let mut modifiers = Modifiers::empty();
        let mut annotations = Vec::new();
        self.budget.scan(node);
        let Some(list) = node.children(walker).find(|n| n.kind_id() == k.modifiers) else {
            return (modifiers, annotations);
        };
        self.budget.scan(list);
        for child in list.children(walker) {
            let kind = child.kind_id();
            if kind == k.marker_annotation || kind == k.annotation {
                if let Some(name) = child.child_by_field_id(self.grammar.fields.name) {
                    annotations.push(self.dotted(name, comments));
                }
                continue;
            }
            modifiers = modifiers.with(keyword(self.node_text(child).trim()));
        }
        (modifiers, annotations)
    }

    /// The type parameters a declaration introduces: each name and its first bound as written.
    fn type_params<'t>(
        &self,
        list: Option<Node<'t>>,
        comments: &[(usize, usize)],
        walker: &mut TreeCursor<'t>,
    ) -> Vec<(String, Option<String>)> {
        let k = &self.grammar.kinds;
        let Some(list) = list else {
            return Vec::new();
        };
        self.budget.scan(list);
        let params: Vec<Node<'t>> = list
            .named_children(walker)
            .filter(|n| n.kind_id() == k.type_parameter)
            .collect();
        params
            .into_iter()
            .filter_map(|param| {
                self.budget.scan(param);
                let children: Vec<Node<'t>> = param.named_children(walker).collect();
                let name = children.iter().find(|n| n.kind_id() == k.type_identifier)?;
                let bound = children
                    .iter()
                    .find(|n| n.kind_id() == k.type_bound)
                    .and_then(|b| first_named(self.grammar, *b, walker))
                    .map(|b| self.clean(b.start_byte(), b.end_byte(), comments));
                Some((java_name(self.node_text(*name)).into_owned(), bound))
            })
            .collect()
    }

    /// The parameter types, erased with `scope` (innermost first), and whether the last is
    /// variable-arity. A receiver parameter (`Foo this`) is not a parameter.
    fn parameters<'t>(
        &self,
        list: Option<Node<'t>>,
        scope: &TypeScope,
        comments: &[(usize, usize)],
        walker: &mut TreeCursor<'t>,
    ) -> (Vec<String>, bool) {
        let k = &self.grammar.kinds;
        let f = &self.grammar.fields;
        let Some(list) = list else {
            return (Vec::new(), false);
        };
        let mut out = Vec::new();
        let mut varargs = false;
        self.budget.scan(list);
        let params: Vec<Node<'t>> = list.named_children(walker).collect();
        for param in params {
            self.budget.scan(param);
            let kind = param.kind_id();
            if kind == k.formal_parameter {
                let Some(ty) = param.child_by_field_id(f.type_) else {
                    continue;
                };
                let mut text = self.clean(ty.start_byte(), ty.end_byte(), comments);
                if let Some(dims) = param.child_by_field_id(f.dimensions) {
                    text.push_str(&self.clean(dims.start_byte(), dims.end_byte(), comments));
                }
                out.push(self.erase_text(&text, scope));
                varargs = false;
            } else if kind == k.spread_parameter {
                let children: Vec<Node<'t>> = param.children(walker).collect();
                let ty = children.iter().find(|n| {
                    n.is_named() && n.kind_id() != k.modifiers && !is_comment(self.grammar, **n)
                });
                let ellipsis = children.iter().find(|n| n.kind_id() == k.ellipsis);
                if let (Some(ty), Some(ellipsis)) = (ty, ellipsis) {
                    let text = self.clean(ty.start_byte(), ellipsis.end_byte(), comments);
                    out.push(self.erase_text(&text, scope));
                    varargs = true;
                }
            }
        }
        (out, varargs)
    }

    fn erase(
        &self,
        start: usize,
        end: usize,
        scope: &TypeScope,
        comments: &[(usize, usize)],
    ) -> String {
        let text = self.clean(start, end, comments);
        self.erase_text(&text, scope)
    }

    /// `text` erased as a `SymbolId` writes it; as written (white space dropped) when it is not a
    /// type `erase_parameter_type` reads, so the declaration keeps its other parts and only its
    /// symbol identity is refused later.
    fn erase_text(&self, text: &str, scope: &TypeScope) -> String {
        self.budget.charge(text.len().saturating_add(1));
        erase_parameter_type_with(text, |name| scope.erasure(name))
            .unwrap_or_else(|_| text.split_whitespace().collect())
    }

    /// The header as written: from the declaration's start to its body, initializer or
    /// arguments, comments left out and white space collapsed, without a trailing `;`.
    fn signature(
        &self,
        decl: &DeclCapture<'_>,
        head: &str,
        comments: &[(usize, usize)],
    ) -> Result<String, SyntaxIndexError> {
        let f = &self.grammar.fields;
        let node = decl.node;
        let start = node.start_byte();
        let field = |n: u16| node.child_by_field_id(n).map(|c| c.start_byte());
        let text = match decl.kind {
            DeclKind::Field => {
                let declarator = decl.declarator.unwrap_or(decl.name);
                let tail_end = declarator
                    .child_by_field_id(f.dimensions)
                    .map_or(decl.name.end_byte(), |d| d.end_byte());
                let tail = self.clean(declarator.start_byte(), tail_end, comments);
                format!("{head} {tail}")
            }
            DeclKind::EnumConstant => {
                let end = field(f.arguments)
                    .or_else(|| field(f.body))
                    .unwrap_or(node.end_byte());
                self.clean(start, end, comments)
            }
            DeclKind::RecordComponent | DeclKind::AnnotationElement => {
                self.clean(start, node.end_byte(), comments)
            }
            _ => {
                let end = field(f.body).unwrap_or(node.end_byte());
                self.clean(start, end, comments)
            }
        };
        Ok(text.trim_end_matches(';').trim_end().to_owned())
    }

    fn references(
        &self,
        mut refs: Vec<RefCandidate>,
        captured: &Captured<'_>,
        builder: &mut SummaryBuilder,
    ) -> Result<(), SyntaxIndexError> {
        let mut excluded: Vec<usize> = captured
            .decls
            .iter()
            .map(|d| d.name.start_byte())
            .chain(captured.locals.iter().map(|l| l.start))
            .chain(captured.skips.iter().copied())
            .collect();
        excluded.sort_unstable();
        let mut spans: Vec<(usize, usize)> = captured
            .imports
            .iter()
            .chain(captured.package.iter())
            .map(|n| (n.start_byte(), n.end_byte()))
            .collect();
        spans.sort_unstable();
        // Both are in order, so one pass over the excluded places serves every site.
        let mut excluded = excluded.into_iter().peekable();
        refs.retain(|r| {
            while excluded.next_if(|&at| at < r.start).is_some() {}
            excluded.peek() != Some(&r.start) && !in_spans(&spans, r.start)
        });
        let refs = self.drop_locals(refs, captured);
        self.budget.check()?;
        let mut sites = refs;
        sites.extend(self.import_sites(captured));
        sites.sort_by_key(|r| r.start);
        for site in sites {
            self.budget.charge(1);
            let renamed = captured
                .renamed
                .binary_search_by_key(&site.start, |&(start, _)| start)
                .ok()
                .and_then(|at| captured.renamed.get(at));
            let name: Cow<'_, str> = match renamed {
                Some((_, name)) => Cow::Borrowed(name.as_str()),
                None => java_name(self.text(site.start, site.end)),
            };
            if name.is_empty() {
                continue;
            }
            let arity = if site.shape.has_arity() {
                site.arity
            } else {
                Arity(0)
            };
            builder.reference(&name, self.range(site.start, site.end)?, site.shape, arity)?;
        }
        Ok(())
    }

    /// An import names its last segment: a use of that type or member.
    fn import_sites(&self, captured: &Captured<'_>) -> Vec<RefCandidate> {
        let k = &self.grammar.kinds;
        let mut out = Vec::new();
        for &import in &captured.imports {
            self.budget.scan(import);
            let mut walker = import.walk();
            let mut module = false;
            let mut last = None;
            for child in import.children(&mut walker) {
                if child.kind_id() == k.module_kw {
                    module = true;
                } else if let Some(id) = last_identifier(self.grammar, child) {
                    last = Some(id);
                }
            }
            if let (false, Some(id)) = (module, last) {
                out.push(candidate(
                    id,
                    RANK_SPECIFIC,
                    RefShape::QualifiedName,
                    Arity(0),
                ));
            }
        }
        out
    }

    /// Drops the bare names bound to a local variable or a parameter (plan §5.5): a use binds to
    /// the nearest enclosing scope that declares its name before it, unless a type body lies
    /// between them (a field there may shadow the local), and a use whose binding is unclear
    /// stays. A site no local can be bound at (`never_local`) always stays. **Only what is bound for
    /// certain is dropped**: no answer has what is dropped, and one says `complete` all the same
    /// (IDX-73). In a file with a syntax error, which withdraws `complete`, the scopes are the
    /// parser's guess.
    ///
    /// Pinned by: `extract::tests::should_drop_only_what_is_in_a_variable_s_scope_when_a_field_has_its_name`.
    ///
    /// Each name maps to the stack depths that declare it, so a use is one lookup, whatever the
    /// number of locals (a scan of every scope's names was quadratic on a hostile file).
    fn drop_locals(&self, refs: Vec<RefCandidate>, captured: &Captured<'_>) -> Vec<RefCandidate> {
        let scopes = &captured.scopes;
        let locals = captured.locals.iter();
        let mut defs: Vec<(usize, LocalDef)> = locals.filter_map(|d| Some((d.from?, *d))).collect();
        defs.sort_by_key(|&(from, d)| (from, d.start));
        let mut locals = Locals::default();
        let mut next_scope = 0_usize;
        let mut next_def = 0_usize;
        let mut kept = Vec::with_capacity(refs.len());
        for site in refs {
            let at = site.start;
            self.budget.charge(1);
            loop {
                let scope = scopes.get(next_scope).copied().filter(|s| s.start <= at);
                let def = defs.get(next_def).copied().filter(|d| d.0 <= at);
                match (scope, def) {
                    // A scope that begins where the variable's does is inside the variable's.
                    (Some(scope), Some((from, _))) if scope.start < from => {
                        locals.enter(scope);
                        next_scope = next_scope.saturating_add(1);
                    }
                    (_, Some((from, def))) => {
                        locals.leave_ended(from);
                        locals.declare(self.text(def.start, def.end));
                        next_def = next_def.saturating_add(1);
                    }
                    (Some(scope), None) => {
                        locals.enter(scope);
                        next_scope = next_scope.saturating_add(1);
                    }
                    (None, None) => break,
                }
                self.budget.charge(1);
            }
            locals.leave_ended(at);
            if site.shape == RefShape::Name
                && !site.never_local
                && locals.binds(self.text(site.start, site.end))
            {
                continue;
            }
            kept.push(site);
        }
        kept
    }

    fn diagnostics(
        &self,
        root: Node<'_>,
        templates: &[(usize, usize)],
    ) -> Result<(Vec<SyntaxDiagnostic>, u32), SyntaxIndexError> {
        let mut found: Vec<(usize, usize, SyntaxProblem)> = templates
            .iter()
            .map(|&(s, e)| (s, e, SyntaxProblem::StringTemplate))
            .collect();
        if root.has_error() {
            let mut cursor = root.walk();
            'walk: loop {
                let node = cursor.node();
                self.budget.charge(1);
                let descend = if node.is_error() {
                    found.push((
                        node.start_byte(),
                        node.end_byte(),
                        SyntaxProblem::Unexpected,
                    ));
                    false
                } else if node.is_missing() {
                    let what = if node.is_named() {
                        node.kind().replace('_', " ")
                    } else {
                        node.kind().to_owned()
                    };
                    found.push((
                        node.start_byte(),
                        node.start_byte(),
                        SyntaxProblem::Missing(what.into_boxed_str()),
                    ));
                    false
                } else {
                    node.has_error()
                };
                if descend && cursor.goto_first_child() {
                    continue;
                }
                while !cursor.goto_next_sibling() {
                    if !cursor.goto_parent() {
                        break 'walk;
                    }
                }
            }
        }
        found.sort_by_key(|&(s, e, _)| (s, e));
        let dropped =
            u32::try_from(found.len().saturating_sub(MAX_DIAGNOSTICS)).unwrap_or(u32::MAX);
        let diagnostics = found
            .into_iter()
            .take(MAX_DIAGNOSTICS)
            .map(|(s, e, problem)| {
                Ok(SyntaxDiagnostic {
                    range: self.range(s, e)?,
                    problem,
                })
            })
            .collect::<Result<Vec<_>, SyntaxIndexError>>()?;
        Ok((diagnostics, dropped))
    }
}

fn in_spans(spans: &[(usize, usize)], at: usize) -> bool {
    let index = spans.partition_point(|&(s, _)| s <= at);
    index
        .checked_sub(1)
        .and_then(|i| spans.get(i))
        .is_some_and(|&(_, e)| at < e)
}

/// The locals in scope while the reference sites are walked in order.
#[derive(Default)]
struct Locals<'n> {
    /// The open scopes, outermost first, each with the names it declared.
    stack: Vec<(Scope, Vec<&'n str>)>,
    /// For each name, the stack depths that declare it, innermost last.
    depths: std::collections::HashMap<&'n str, Vec<usize>>,
    /// The stack depths of the open type bodies, innermost last.
    barriers: Vec<usize>,
}

impl<'n> Locals<'n> {
    fn enter(&mut self, scope: Scope) {
        self.leave_ended(scope.start);
        if scope.kind != ScopeKind::Local {
            self.barriers.push(self.stack.len());
        }
        self.stack.push((scope, Vec::new()));
    }

    fn leave_ended(&mut self, at: usize) {
        while self.stack.last().is_some_and(|(s, _)| s.end <= at) {
            let Some((scope, names)) = self.stack.pop() else {
                break;
            };
            for name in names {
                if let Some(depths) = self.depths.get_mut(name) {
                    depths.pop();
                }
            }
            if scope.kind != ScopeKind::Local {
                self.barriers.pop();
            }
        }
    }

    /// Declares `name` in the innermost scope, when that is a local one.
    fn declare(&mut self, name: &'n str) {
        let depth = self.stack.len().saturating_sub(1);
        if let Some((scope, names)) = self.stack.last_mut()
            && scope.kind == ScopeKind::Local
        {
            names.push(name);
            self.depths.entry(name).or_default().push(depth);
        }
    }

    /// Whether `name` is bound to a local with no type body between it and here.
    fn binds(&self, name: &str) -> bool {
        let Some(&depth) = self.depths.get(name).and_then(|d| d.last()) else {
            return false;
        };
        self.barriers.last().is_none_or(|&barrier| barrier < depth)
    }
}

/// Outer before inner: by start, then the longer first. One node captured as two kinds of scope
/// (a class body that is also anonymous) is kept once, as its most restrictive kind.
fn sort_scopes(scopes: &mut Vec<Scope>) {
    scopes.sort_by(|a, b| {
        a.start
            .cmp(&b.start)
            .then(b.end.cmp(&a.end))
            .then(rank(b.kind).cmp(&rank(a.kind)))
    });
    scopes.dedup_by_key(|s| (s.start, s.end));
}

const fn rank(kind: ScopeKind) -> u8 {
    match kind {
        ScopeKind::Local => 0,
        ScopeKind::Type => 1,
        ScopeKind::Anonymous => 2,
    }
}

fn pop_ended(stack: &mut Vec<Scope>, at: usize) {
    while stack.last().is_some_and(|s| s.end <= at) {
        stack.pop();
    }
}

/// An enclosing type declaration while the declarations are walked.
struct OpenType<'t> {
    end: usize,
    /// `None` for a local or anonymous one, whose members are skipped too.
    id: Option<DeclId>,
    node: Node<'t>,
    /// How many type parameters it put in the [`TypeScope`].
    pushed: usize,
}

/// The type parameters in scope while the declarations are walked: a stack, each entry's erasure
/// resolved once when it is pushed (its first bound's, followed to the end, as javac erases it;
/// `Object` without a bound or on a cycle), and a map from each name to the stack entries that
/// declare it, innermost last. Erasing a parameter is one lookup, whatever the number of
/// parameters in scope or the length of a bound chain (copying the scope per declaration and
/// following chains per parameter was quadratic on a hostile file). Pinned by `extract::tests`.
#[derive(Default)]
struct TypeScope {
    /// `(name, erasure)`.
    entries: Vec<(String, String)>,
    by_name: std::collections::HashMap<String, Vec<usize>>,
}

impl TypeScope {
    /// The erasure of type variable `name`, if one is in scope.
    fn erasure(&self, name: &str) -> Option<String> {
        let at = *self.by_name.get(name)?.last()?;
        self.entries.get(at).map(|(_, erased)| erased.clone())
    }

    /// Pushes one declaration's type parameters (name and first bound as written) and returns how
    /// many it pushed. `<T, U extends T>` and `<T extends U, U>` both see the whole list: the
    /// bounds are resolved after every name is in, each chain once, iteratively.
    fn push(&mut self, params: &[(String, Option<String>)], budget: &Budget) -> usize {
        let first = self.entries.len();
        let mut bounds: Vec<Option<String>> = Vec::with_capacity(params.len());
        for (name, bound) in params {
            budget.charge(name.len().saturating_add(1));
            let index = self.entries.len();
            self.entries.push((name.clone(), String::new()));
            self.by_name.entry(name.clone()).or_default().push(index);
            bounds.push(bound.as_deref().and_then(|b| {
                budget.charge(b.len());
                parameter_type_base(b).ok().map(|(base, _)| base)
            }));
        }
        // Resolve each new entry by following its chain through the new entries only; an entry
        // already resolved ends a chain, so every entry is visited a bounded number of times.
        let mut done = vec![false; params.len()];
        let mut on_path = vec![false; params.len()];
        for start in 0..params.len() {
            let mut path = Vec::new();
            let mut at = start;
            let erased = loop {
                budget.charge(1);
                if done.get(at).copied().unwrap_or(true) {
                    break self
                        .entries
                        .get(first.saturating_add(at))
                        .map_or_else(|| String::from("Object"), |(_, e)| e.clone());
                }
                if on_path.get(at).copied().unwrap_or(true) {
                    break String::from("Object");
                }
                if let Some(flag) = on_path.get_mut(at) {
                    *flag = true;
                }
                path.push(at);
                let Some(base) = bounds.get(at).cloned().flatten() else {
                    break String::from("Object");
                };
                let Some(&next) = (!base.contains('.'))
                    .then(|| self.by_name.get(&base).and_then(|d| d.last()))
                    .flatten()
                else {
                    break base;
                };
                match next.checked_sub(first) {
                    // A parameter of this same list: follow it.
                    Some(local) => at = local,
                    // An enclosing one, already resolved.
                    None => {
                        break self
                            .entries
                            .get(next)
                            .map_or_else(|| String::from("Object"), |(_, e)| e.clone());
                    }
                }
            };
            for at in path {
                if let Some(entry) = self.entries.get_mut(first.saturating_add(at)) {
                    entry.1.clone_from(&erased);
                }
                if let Some(flag) = done.get_mut(at) {
                    *flag = true;
                }
                if let Some(flag) = on_path.get_mut(at) {
                    *flag = false;
                }
            }
        }
        params.len()
    }

    /// Pops the last `count` entries.
    fn pop(&mut self, count: usize) {
        for _ in 0..count {
            let Some((name, _)) = self.entries.pop() else {
                return;
            };
            if let Some(depths) = self.by_name.get_mut(&name) {
                depths.pop();
                if depths.is_empty() {
                    self.by_name.remove(&name);
                }
            }
        }
    }
}

/// A declaration's parts before the builder interns them.
struct Entry {
    kind: DeclKind,
    modifiers: Modifiers,
    parent: Option<DeclId>,
    name: String,
    name_range: ByteRange,
    range: ByteRange,
    signature: String,
    params: Vec<String>,
    supertypes: Vec<String>,
    permits: Vec<String>,
    annotations: Vec<String>,
    javadoc: Option<ByteRange>,
    type_params: Vec<(String, Option<String>)>,
}

impl Entry {
    fn input(&self) -> OwnedInput<'_> {
        OwnedInput {
            entry: self,
            params: self.params.iter().map(String::as_str).collect(),
            supertypes: self.supertypes.iter().map(String::as_str).collect(),
            permits: self.permits.iter().map(String::as_str).collect(),
            annotations: self.annotations.iter().map(String::as_str).collect(),
        }
    }
}

struct OwnedInput<'e> {
    entry: &'e Entry,
    params: Vec<&'e str>,
    supertypes: Vec<&'e str>,
    permits: Vec<&'e str>,
    annotations: Vec<&'e str>,
}

impl OwnedInput<'_> {
    fn input(&self) -> DeclarationInput<'_> {
        DeclarationInput {
            kind: self.entry.kind,
            modifiers: self.entry.modifiers,
            parent: self.entry.parent,
            name: &self.entry.name,
            name_range: self.entry.name_range,
            range: self.entry.range,
            signature: &self.entry.signature,
            params: &self.params,
            supertypes: &self.supertypes,
            permits: &self.permits,
            annotations: &self.annotations,
            javadoc: self.entry.javadoc,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grammar::GrammarSpec;

    fn grammar() -> std::sync::Arc<Grammar> {
        Grammar::new(&GrammarSpec::orchard()).unwrap()
    }

    /// Indexes `text` and returns the result and the extraction's steps per input byte.
    fn steps_per_byte(text: &str) -> (Result<Indexed, SyntaxIndexError>, usize) {
        let (result, work) = index_counted(&grammar(), &mut Worker::new(), text.as_bytes());
        let steps = work.extraction;
        (result, steps.checked_div(text.len()).unwrap_or(steps))
    }

    /// The most the extraction may spend per byte of a file it indexes: linear, with room.
    const LINEAR: usize = 64;

    #[test]
    fn should_name_the_superclass_when_super_is_called_on_an_annotated_type() {
        // given: `super(…)` in a class whose superclass carries a type-use annotation, and the
        // other places a type's simple name is read from (`new`, `::new`) annotated too
        let text = "class S extends @TA B { S() { super(1); Object o = new @TA B(2); \
                    java.util.function.IntFunction<B> f = @TA B::new; } }";
        // when
        let (result, _) = steps_per_byte(text);
        // then
        let indexed = result.unwrap();
        let summary = &indexed.summary;
        let creations: Vec<(&str, u32, u32)> = summary
            .references()
            .iter()
            .filter(|r| matches!(r.shape, RefShape::New | RefShape::MethodRef))
            .map(|r| (summary.str(r.name), r.range.start().get(), r.arity.0.into()))
            .collect();
        let at = |needle: &str| u32::try_from(text.find(needle).unwrap()).unwrap();
        assert!(
            creations.contains(&("B", at("super(1)"), 1)),
            "{creations:?}"
        );
        assert!(creations.contains(&("B", at("B(2)"), 1)), "{creations:?}");
    }

    #[test]
    fn should_name_the_type_when_a_qualified_name_is_before_new() {
        // given: the grammar reads `X.Y` before `::new` as a field of `X`, as a value before a method's name is one
        let text = "class S { Object[] all = { X.Y::new, a.b.X.Z::new, X.V::<T>new, X.W<T>::new, \
                    X.A[]::new, X.B::made, new X.C(1), x.new D(1) }; }";
        // when
        let sites = sites(text);
        // then: an array's creation runs no constructor, and `B` is an owner, not what is referred to
        let of = |name: &str| -> Vec<RefShape> {
            let named = sites.iter().filter(|(n, ..)| n == name);
            named.map(|(_, _, shape, _)| *shape).collect()
        };
        for name in ["Y", "Z", "V", "W"] {
            assert_eq!(of(name), [RefShape::MethodRef], "{name}: {sites:?}");
        }
        for name in ["C", "D"] {
            assert_eq!(of(name), [RefShape::New], "{name}: {sites:?}");
        }
        assert_eq!(of("made"), [RefShape::MethodRef], "{sites:?}");
        for name in ["A", "B"] {
            assert!(
                !of(name).contains(&RefShape::MethodRef),
                "{name}: {sites:?}"
            );
            assert_eq!(of(name).len(), 1, "{name}: {sites:?}");
        }
    }

    /// The reference sites of `text`: name, start, shape and arity.
    fn sites(text: &str) -> Vec<(String, usize, RefShape, u8)> {
        let indexed = steps_per_byte(text).0.unwrap();
        let summary = &indexed.summary;
        summary
            .references()
            .iter()
            .map(|r| {
                let start = usize::try_from(r.range.start().get()).unwrap();
                (summary.str(r.name).to_owned(), start, r.shape, r.arity.0)
            })
            .collect()
    }

    /// The places of the names `name` that `text`'s summary keeps, bare ones and types'.
    fn kept(text: &str, name: &str) -> Vec<usize> {
        let sites = sites(text).into_iter();
        let named = sites.filter(|(n, _, shape, _)| {
            n == name && matches!(shape, RefShape::Name | RefShape::TypeUse)
        });
        named.map(|(_, at, _, _)| at).collect()
    }

    /// The places of `«name»` in `marked`, and it without the marks.
    fn marked(marked: &str) -> (String, Vec<usize>) {
        let mut text = String::new();
        let mut at = Vec::new();
        for (n, part) in marked.split(['«', '»']).enumerate() {
            if n % 2 == 1 {
                at.push(text.len());
            }
            text.push_str(part);
        }
        (text, at)
    }

    #[test]
    fn should_drop_only_what_is_in_a_variable_s_scope_when_a_field_has_its_name() {
        for (case, body) in [
            (
                "an enhanced for",
                "void m() { for (T x : «x».in(() -> «x»)) x.y(); «x».y(); }",
            ),
            (
                "one in another",
                "void m() { for (T x : «x») for (T z : x) x.y(); }",
            ),
            (
                "a resource",
                "void m() { try (T a = «x»; T x = x; T b = x) { x.y(); } catch (E e) { «x».y(); } finally { «x».y(); } «x».y(); }",
            ),
            (
                "a caught one",
                "void m() { try { «x».y(); } catch (E x) { x.y(); } finally { «x».y(); } }",
            ),
            (
                "a loop's body with a scope of its own",
                "void m() { for (T x : «x») try (T a = x) { x.y(); } finally { x.z(); } }",
            ),
            (
                "a parameter",
                "void m(@A(«x») T x, @A(«x») T... z) { x.y(); }",
            ),
            ("one of no body", "abstract void m(@A(«x») T x);"),
            ("a constructor's", "C(@A(«x») T x, @A(«x») T z) { x.y(); }"),
            (
                "a lambda's",
                "Object o = f((@A(«x») T x, @A(«x») T z) -> x, x -> x, «x»);",
            ),
            (
                "a declarator",
                "void m() { T a = «x», x = a, b = x; { T z = x; } }",
            ),
            (
                "a for",
                "void m() { for (T a = «x», x = a; x.y(); x.z()) x.y(); «x».y(); }",
            ),
            (
                "a pattern",
                "void m() { if (!(o instanceof T x)) return; «x».y(); }",
            ),
            (
                "a record's header",
                "void m(int x) { @A(«x») record R<@A(«x») T extends @A(«x») B>(@A(«x») int y, @A(many = {1, «x»}) int... z) \
                 implements @A(«x») I { R { int q = «x»; } } x++; }",
            ),
            (
                "what is before another type's body",
                "void m() { int x = 1; @A(«x») class L<@A(«x») T> extends @A(«x») B { int y = «x»; } \
                 @A(«x») enum E { Y(«x»), @A(«x») Z } @A(«x») interface J<@A(«x») T> extends @A(«x») I {} \
                 new @A(«x») B<@A(«x») T>(x) { int y = «x»; }; }",
            ),
            (
                "any annotation",
                "void m() { int x = 1; @A(«x» + 1) int y = x; y = (@B(v = {«x», C.x}) int) x; f(@A(«x») int.class); }",
            ),
            (
                "a type's body",
                "void m(T x) { new T(x) { T n = «x»; }; class L { T n = «x»; } x.y(); }",
            ),
        ] {
            // given
            let (text, want) = marked(&format!("class C {{ {body} }}"));
            // when
            let kept = kept(&text, "x");
            // then
            assert_eq!(kept, want, "{case}: {text}");
        }
    }

    #[test]
    fn should_keep_a_type_s_name_when_a_local_has_it() {
        for expression in [
            "«X».this",
            "«X» /* this */ . /* super */ this",
            "«X».Y.this.z",
            "«X».super.z",
            "«X».super.z()",
            "«X» . super /* z */ . <T>z()",
            "«X».super::z",
            "«X».Y::new",
            "o instanceof «X»(int a)",
            "o instanceof Z(«X»(int a), «X» b)",
            "new @«X».«X».Y Z()",
            "new @«X».Y(1) Z()",
            "X.y() + X.y + X.<T>y()",
            "X.<T<? super T>>y()",
            "f(X::y, X.y::z)",
        ] {
            // given
            let (text, want) = marked(&format!(
                "class C {{ void m(int X) {{ f({expression}); }} }}"
            ));
            // when
            let kept = kept(&text, "X");
            // then
            assert_eq!(kept, want, "{text}");
        }
    }

    #[test]
    fn should_keep_a_label_s_last_name_when_its_rule_gives_a_lambda() {
        for (case, body) in [
            (
                "an operand",
                "case A + «x» -> y -> y; case -«x» -> (y) -> y; case A, 1 + «x» -> y -> y;",
            ),
            ("in parentheses", "case A + («x») -> y -> y;"),
            ("the last of three", "case c ? A : «x» -> y -> y;"),
            (
                "a guard's",
                "case T t when !«x» -> y -> y; case T t when A && «x» -> y -> y;",
            ),
            ("a cast", "case T t when (Boolean) «x» -> y -> y;"),
            ("the lambda's own", "case A + «x» -> «x» -> «x»;"),
            ("a lambda that gives one", "case A + «x» -> y -> z -> «x»;"),
            (
                "a use in the rule's own",
                "case T t when !«x» -> «x» ? y -> 1 : z -> 2; case A + «x» -> c ? y -> f(«x») : z -> «x»;",
            ),
            (
                "a rule after it",
                "case A + «x» -> y -> y; case B -> x -> x;",
            ),
            (
                "a guard's own lambda",
                "case T t when p.test(x -> x) -> x -> x;",
            ),
            (
                "one inside a label",
                "case T t when switch (q) { case A + «x» -> y -> y; default -> x -> x; } && «x» -> y -> y;",
            ),
        ] {
            // given: `x` a field, and then a variable
            let (text, want) = marked(&format!(
                "class C {{ int x; Object m() {{ return switch (e) {{ {body} }}; }} }}"
            ));
            let bound = text.replace("m()", "m(int x)");
            // when
            let [of_a_field, of_a_variable] = [&text, &bound].map(|text| kept(text, "x"));
            // then
            assert_eq!(of_a_field, want, "{case}: {text}");
            assert_eq!(of_a_variable, Vec::<usize>::new(), "{case}: {bound}");
        }
    }

    #[test]
    fn should_refuse_a_text_when_its_comments_have_no_end() {
        // given: beginnings that each read on to the end of the text, alone and with a statement between; and in no language's letters
        let line = "\u{105}".repeat(40);
        for of in [
            "/* a\n".to_owned(),
            "/* a\n x;\n".to_owned(),
            format!("/* {line}\n"),
        ] {
            for lines in [5_000, 20_000] {
                let text = format!("class A {{\n{}", of.repeat(lines));
                // when
                let (result, work) = index_counted(&grammar(), &mut Worker::new(), text.as_bytes());
                // then: it ends where the budget does, but for what one look at it takes
                assert_eq!(result.err(), Some(SyntaxIndexError::TooMuchWork), "{of}");
                let over = work.used.saturating_sub(work.limit);
                assert!(over <= 2 * CHUNK, "{of}: {over}");
            }
        }
    }

    #[test]
    fn should_read_a_text_in_whole_characters_when_it_is_cut_in_chunks() {
        // given: names of characters of two, three and four bytes, at every place of a chunk's end
        for (name, before) in ["\u{105}", "\u{4e00}", "\u{20000}"]
            .iter()
            .flat_map(|name| (0..4).map(move |before| (name, before)))
        {
            let line = format!("    int {};\n", name.repeat(50));
            let text = format!("class A {{{}\n{}}}\n", " ".repeat(before), line.repeat(200));
            // when
            let chunks: Vec<&[u8]> =
                core::iter::successors(Some((0, chunk_at(text.as_bytes(), 0))), |(at, chunk)| {
                    let at = at + chunk.len();
                    (at < text.len()).then(|| (at, chunk_at(text.as_bytes(), at)))
                })
                .map(|(_, chunk)| chunk)
                .collect();
            let (result, _) = index_counted(&grammar(), &mut Worker::new(), text.as_bytes());
            // then
            assert!(
                chunks.len() > 2
                    && chunks
                        .iter()
                        .all(|chunk| core::str::from_utf8(chunk).is_ok())
            );
            let summary = result.unwrap().summary;
            assert!(!summary.syntax_errors());
            assert_eq!(summary.declarations().count(), 201);
        }
    }

    #[test]
    fn should_stay_linear_when_this_or_super_is_behind_itself() {
        // given: no Java, but the grammar takes it
        for link in [".this", ".super.x", ".x"] {
            let chain = link.repeat(3_000);
            let text = format!("class A {{ Object o = x{chain}.this; }}");
            // when
            let (result, per_byte) = steps_per_byte(&text);
            // then
            result.unwrap();
            assert!(per_byte <= LINEAR, "{link}: {per_byte} steps per byte");
        }
    }

    #[test]
    fn should_stay_linear_when_what_asks_for_the_node_around_it_is_deep() {
        // given: in the innermost of many classes, what a rule asks about the class or the list around
        const DEEP: usize = 3_000;
        for member in [
            "A(){}",
            "void f(final A this){}",
            "void f(int... a){}",
            "sealed class A permits C{}",
            "void f(){A.this.f();}",
            "char c='c';",
        ] {
            for deep in [0, DEEP] {
                let around = "class A{".repeat(deep.saturating_add(1));
                let end = "}".repeat(deep.saturating_add(1));
                let text = format!("{around}{}{end}", member.repeat(5_000));
                // when
                let (result, per_byte) = steps_per_byte(&text);
                // then
                assert!(!result.unwrap().summary.syntax_errors(), "{member}");
                assert!(per_byte <= LINEAR, "{member} at {deep}: {per_byte}");
            }
        }
    }

    #[test]
    fn should_look_for_no_parent_or_sibling_when_a_node_is_held_to_its_place() {
        // given: the tree finds both from its root, which no step counts
        let rules = include_str!("strict.rs");
        let rules = rules.split("mod tests").next().unwrap();
        for call in [".parent()", "_sibling()"] {
            // when
            let calls = rules.matches(call).count();
            // then
            assert_eq!(calls, 0, "{call}");
        }
    }

    #[test]
    fn should_keep_a_local_type_when_it_may_lend_a_method() {
        // given: in a method, a lambda, an anonymous class and a type inside a local one; one that
        // another extends, and ones that lend nothing; intersections in a bound and a cast
        let text = "class A<T extends B & p.C<T>> extends B implements C {\n\
                    void m() { class L extends B<int[]> implements p.C { class In implements C, D {} }\n\
                    class One extends B {} class Two extends One {} class None {}\n\
                    Runnable r = () -> { record R(int x) implements C, D {} };\n\
                    new B() { interface I extends C, D {} enum E implements C /* , D */ {} };\n\
                    Object o = (B & /* x */ C) null; o = (B) o; }\n\
                    <U extends B> void n() {} }";
        // when
        let indexed = steps_per_byte(text).0.unwrap();
        // then
        let summary = &indexed.summary;
        let kept: Vec<(usize, &str, Vec<&str>)> = summary
            .local_types()
            .iter()
            .map(|l| {
                (
                    usize::try_from(l.at.get()).unwrap(),
                    summary.str(l.name),
                    summary.list(l.supertypes).collect(),
                )
            })
            .collect();
        let at = |needle: &str| text.find(needle).unwrap();
        let named = |needle: &str| {
            at(needle)
                .checked_add(needle.find(' ').unwrap() + 1)
                .unwrap()
        };
        assert_eq!(
            kept,
            vec![
                (at("extends B & p.C"), "", vec!["B", "p.C"]),
                (named("class L"), "L", vec!["B", "p.C"]),
                (named("class In"), "In", vec!["C", "D"]),
                (named("class One"), "One", vec!["B"]),
                (named("record R"), "R", vec!["C", "D"]),
                (named("interface I"), "I", vec!["C", "D"]),
                (at("(B & "), "", vec!["B", "C"]),
            ]
        );
    }

    #[test]
    fn should_find_what_a_literal_or_an_import_holds_when_the_walk_steps_over_others() {
        // given: a template beside plain literals, and a comment in one import of two
        let text = "import a.B; import c. /* why */ D;\n\
                    class A { String s = \"x(\" + '(' + STR.\"v \\{ inner(1) } w\" + after(); }";
        // when
        let (result, _) = steps_per_byte(text);
        let sites = sites(text);
        // then
        let indexed = result.unwrap();
        let imports: Vec<&str> = indexed
            .summary
            .imports()
            .iter()
            .map(|i| indexed.summary.str(i.name))
            .collect();
        assert_eq!(imports, ["a.B", "c.D"]);
        let found: Vec<(&str, usize)> = sites.iter().map(|s| (s.0.as_str(), s.1)).collect();
        for name in ["B", "D", "inner", "after"] {
            assert!(
                found.contains(&(name, text.find(name).unwrap())),
                "{name}: {found:?}"
            );
        }
        assert!(
            indexed
                .diagnostics
                .iter()
                .any(|d| d.problem == SyntaxProblem::StringTemplate)
        );
    }

    #[test]
    fn should_count_the_arguments_when_comments_stand_among_them() {
        // given: each call and its arity
        let calls = [
            ("f()", 0),
            ("f(/* c */)", 0),
            ("f(/* c */ /* d */)", 0),
            ("f(a)", 1),
            ("f(a /* c */)", 1),
            ("f(a, b)", 2),
            ("f(a, /* c */ b)", 2),
            ("f(/* c */ a, b, /* d */ c)", 3),
            ("f(g(1, 2), 3)", 2),
        ];
        for (call, arity) in calls {
            let text = format!("class A {{ void m() {{ {call}; }} }}");
            // when
            let sites = sites(&text);
            // then
            let at = text.find("f(").unwrap();
            assert!(
                sites.contains(&("f".to_owned(), at, RefShape::Call, arity)),
                "{call}: {sites:?}"
            );
        }
    }

    #[test]
    fn should_name_each_superclass_when_a_qualified_super_call_holds_another() {
        // given: the outer `super` stands after the inner one but is met before it
        let text = "class S extends B { S(O o) { o.with(() -> { class L extends M { L() { \
                    super(1); } } }).super(2, 3); } }";
        // when
        let sites = sites(text);
        // then
        for (name, call, arity) in [("M", "super(1)", 1), ("B", "super(2, 3)", 2)] {
            let at = text.find(call).unwrap();
            assert!(
                sites.contains(&(name.to_owned(), at, RefShape::New, arity)),
                "{name}: {sites:?}"
            );
        }
    }

    #[test]
    fn should_keep_the_most_specific_candidate_when_several_stand_at_one_place() {
        // given: a missing name has no length, so the next one starts at its place
        let site = |start, rank, shape| RefCandidate {
            start,
            end: start,
            rank,
            shape,
            arity: Arity(0),
            never_local: false,
        };
        let mut captured = Captured::default();
        captured.leaf(site(1, RANK_NAME, RefShape::Name));
        captured.leaf(site(3, RANK_NAME, RefShape::Name));
        captured.leaf(site(3, RANK_TYPE, RefShape::TypeUse));
        captured.leaf(site(3, RANK_NAME, RefShape::Name));
        captured.leaf(site(5, RANK_NAME, RefShape::Name));
        captured.refs = vec![
            site(7, RANK_FIELD, RefShape::QualifiedName),
            site(5, RANK_FIELD, RefShape::QualifiedName),
            site(5, RANK_SPECIFIC, RefShape::Call),
        ];
        // when
        let sites = captured.sites();
        // then
        let kept: Vec<(usize, RefShape)> = sites.iter().map(|s| (s.start, s.shape)).collect();
        assert_eq!(
            kept,
            [
                (1, RefShape::Name),
                (3, RefShape::TypeUse),
                (5, RefShape::Call),
                (7, RefShape::QualifiedName)
            ]
        );
    }

    #[test]
    fn should_stay_linear_when_a_comment_chain_precedes_a_field_with_many_declarators() {
        // given: the review's first shape, about 1 MB
        let comments = "/**/ ".repeat(100_000);
        let declarators: Vec<String> = (0..50_000).map(|i| format!("a{i}")).collect();
        let text = format!("class A {{ {comments} int {}; }}", declarators.join(", "));
        // when
        let (result, per_byte) = steps_per_byte(&text);
        // then
        let indexed = result.unwrap();
        assert_eq!(indexed.summary.declarations().count(), 50_001);
        assert!(per_byte <= LINEAR, "{per_byte} steps per byte");
    }

    #[test]
    fn should_cut_off_within_the_budget_when_a_long_annotation_heads_many_declarators() {
        // given: the review's second shape; every declarator's signature repeats the head, so
        // the summary itself would be quadratic: the file is refused within its budget
        let annotation = format!("@A({}1)", "1 + ".repeat(125_000));
        let declarators: Vec<String> = (0..50_000).map(|i| format!("a{i}")).collect();
        let text = format!("class A {{ {annotation} int {}; }}", declarators.join(", "));
        // when
        let (result, per_byte) = steps_per_byte(&text);
        // then
        assert_eq!(result.err(), Some(SyntaxIndexError::TooMuchWork));
        assert!(
            per_byte <= UNITS_PER_CALLBACK + 2,
            "{per_byte} steps per byte"
        );
    }

    #[test]
    fn should_stay_linear_when_a_method_has_many_locals_and_uses() {
        // given: the review's third shape, about 1 MB: 50k locals, then a use of each
        let locals: String = (0..50_000).map(|i| format!("int v{i} = 0; ")).collect();
        let uses: Vec<String> = (0..50_000).map(|i| format!("v{i}")).collect();
        let text = format!(
            "class A {{ int v1; void f() {{ {locals} int s = {}; }} }}",
            uses.join(" + ")
        );
        // when
        let (result, per_byte) = steps_per_byte(&text);
        // then
        let indexed = result.unwrap();
        let summary = &indexed.summary;
        assert!(
            summary
                .references()
                .iter()
                .all(|r| !summary.str(r.name).starts_with('v')),
            "a use bound to a local stayed"
        );
        assert!(per_byte <= LINEAR, "{per_byte} steps per byte");
    }

    #[test]
    fn should_stay_linear_when_a_type_has_many_parameters_and_methods() {
        // given: `class A<T0..T19999>` with one method per parameter (the round-2 review's shape)
        let params: Vec<String> = (0..20_000).map(|i| format!("T{i}")).collect();
        let methods: String = (0..20_000)
            .map(|i| format!("void m{i}(T{i} a) {{}} "))
            .collect();
        let text = format!("class A<{}> {{ {methods} }}", params.join(", "));
        // when
        let (result, per_byte) = steps_per_byte(&text);
        // then
        let indexed = result.unwrap();
        assert_eq!(indexed.summary.declarations().count(), 20_001);
        assert!(per_byte <= LINEAR, "{per_byte} steps per byte");
    }

    #[test]
    fn should_stay_linear_when_generic_classes_nest_deeply() {
        // given: 4,000 nested generic classes (the nesting bound), each with a method
        let depth = 4_000;
        let open: String = (0..depth)
            .map(|i| format!("class C{i}<X{i} extends Number> {{ void m(X{i} x) {{}} "))
            .collect();
        let text = format!("{open}{}", "}".repeat(depth));
        // when
        let (result, per_byte) = steps_per_byte(&text);
        // then
        let indexed = result.unwrap();
        let summary = &indexed.summary;
        assert!(
            summary
                .declarations()
                .all(|(_, d)| summary.list(d.params).all(|p| p == "Number"))
        );
        assert!(per_byte <= LINEAR, "{per_byte} steps per byte");
    }

    #[test]
    fn should_stay_linear_when_a_bound_chain_meets_many_parameters() {
        // given: `<T0, T1 extends T0, ..., T1999 extends T1998>` and 8,000 parameters of the last
        let params: Vec<String> = (0_usize..2_000)
            .map(|i| match i.checked_sub(1) {
                Some(p) => format!("T{i} extends T{p}"),
                None => String::from("T0 extends CharSequence"),
            })
            .collect();
        let args: Vec<String> = (0..8_000).map(|i| format!("T1999 a{i}")).collect();
        let text = format!(
            "class A<{}> {{ void m({}) {{}} }}",
            params.join(", "),
            args.join(", ")
        );
        // when
        let (result, per_byte) = steps_per_byte(&text);
        // then
        let indexed = result.unwrap();
        let summary = &indexed.summary;
        let (_, method) = summary.declarations().nth(1).unwrap();
        assert!(summary.list(method.params).all(|p| p == "CharSequence"));
        assert!(per_byte <= LINEAR, "{per_byte} steps per byte");
    }

    /// One piece of a generated file.
    #[derive(Debug, Clone)]
    enum Piece {
        Open {
            params: usize,
            chained: bool,
        },
        Close,
        Field {
            annotations: usize,
            declarators: usize,
            comments: usize,
        },
        Method {
            params: usize,
            args: usize,
            locals: usize,
            uses: usize,
        },
    }

    fn piece() -> impl proptest::strategy::Strategy<Value = Piece> {
        use proptest::prelude::*;
        prop_oneof![
            (0usize..12, any::<bool>())
                .prop_map(|(params, chained)| Piece::Open { params, chained }),
            Just(Piece::Close),
            (0usize..4, 1usize..8, 0usize..6).prop_map(|(annotations, declarators, comments)| {
                Piece::Field {
                    annotations,
                    declarators,
                    comments,
                }
            }),
            (0usize..6, 0usize..12, 0usize..12, 0usize..24).prop_map(
                |(params, args, locals, uses)| Piece::Method {
                    params,
                    args,
                    locals,
                    uses
                }
            ),
        ]
    }

    /// A Java file of `pieces`: generic classes, bounds chained or not, nesting, annotated fields
    /// with several declarators and comments, generic methods with locals and their uses.
    fn render(pieces: &[Piece]) -> String {
        let mut out = String::from("package p;\nclass Root<R extends Comparable<R>> {\n");
        let mut open = 1_usize;
        let mut n = 0_usize;
        for piece in pieces {
            n = n.saturating_add(1);
            match *piece {
                Piece::Open { params, chained } => {
                    let names: Vec<String> = (0..params)
                        .map(|i| match (chained, i.checked_sub(1)) {
                            (true, Some(p)) => format!("T{n}_{i} extends T{n}_{p}"),
                            _ => format!("T{n}_{i} extends Number"),
                        })
                        .collect();
                    let generic = if names.is_empty() {
                        String::new()
                    } else {
                        format!("<{}>", names.join(", "))
                    };
                    out.push_str(&format!(
                        "/** C{n} */ @Deprecated static class C{n}{generic} {{\n"
                    ));
                    open = open.saturating_add(1);
                }
                Piece::Close if open > 1 => {
                    out.push_str("}\n");
                    open = open.saturating_sub(1);
                }
                Piece::Close => {}
                Piece::Field {
                    annotations,
                    declarators,
                    comments,
                } => {
                    out.push_str(&"/* c */ ".repeat(comments));
                    out.push_str(&"@SuppressWarnings(\"x\") ".repeat(annotations));
                    let names: Vec<String> =
                        (0..declarators).map(|i| format!("f{n}_{i}")).collect();
                    out.push_str(&format!("int {};\n", names.join(", ")));
                }
                Piece::Method {
                    params,
                    args,
                    locals,
                    uses,
                } => {
                    let generic: Vec<String> =
                        (0..params).map(|i| format!("M{i} extends R")).collect();
                    let generic = if generic.is_empty() {
                        String::new()
                    } else {
                        format!("<{}> ", generic.join(", "))
                    };
                    let args: Vec<String> = (0..args).map(|i| format!("R a{i}")).collect();
                    out.push_str(&format!("{generic}void m{n}({}) {{ ", args.join(", ")));
                    for i in 0..locals {
                        out.push_str(&format!("int v{i} = {i}; "));
                    }
                    for i in 0..uses {
                        out.push_str(&format!(
                            "g(v{}, a{}); ",
                            i.checked_rem(locals).unwrap_or(0),
                            i.checked_rem(3).unwrap_or(0)
                        ));
                    }
                    out.push_str("}\n");
                }
            }
        }
        out.push_str(&"}\n".repeat(open));
        out
    }

    proptest::proptest! {
        #![proptest_config(proptest::test_runner::Config {
            failure_persistence: None,
            ..proptest::test_runner::Config::default()
        })]

        #[test]
        fn should_spend_linear_steps_when_given_any_mix_of_declarations(
            pieces in proptest::collection::vec(piece(), 0..200),
        ) {
            // given
            let text = render(&pieces);
            // when
            let (result, per_byte) = steps_per_byte(&text);
            // then
            proptest::prop_assert!(result.is_ok(), "{:?}", result.err());
            proptest::prop_assert!(per_byte <= LINEAR, "{} steps per byte", per_byte);
        }
    }
}
