//! The syntax tree around one reference site (IDX-10's syntax-tree resolver): what
//! `SyntaxIndexer::site_syntax` gives the queries, read from tree-sitter-java-orchard's parse of
//! the request's file at query time.
//!
//! **Every node kind of the grammar is classified once** ([`KINDS`]): a node between the site and
//! the compilation unit is plain code the lookup passes through, a callable, a field, a type
//! declaration, a part of a type's body, the unit, or denied. A kind the table does not list, a
//! listed kind in a position the walk does not know (a class body under `new` or an enum
//! constant, a type declared in a block), or a syntax error anywhere in the file, makes the site [`Around::Denied`] or gives no
//! facts at all. `scopes::tests` fails when the grammar's named kinds and the table differ, so a
//! grammar update cannot add a scope the resolver silently walks through.
//!
//! **What the site is** ([`SiteForm`]) comes from its parent and the field it fills there, from
//! two explicit lists ([`NAME_PLACES`], [`TYPE_PLACES`]) and the call, `this.` and annotation
//! shapes; anything else is [`SiteForm::Other`].
//!
//! **Shadowing** ([`JavaSiteSyntax::shadowed`]): whether the site's name is declared as a variable,
//! parameter, pattern, lambda parameter, local type or type parameter anywhere in a callable
//! or an initializer around it, or as a type parameter of a type around it. Anywhere, not only before the site: a
//! pattern variable's flow scope is not followed, so any binder of the name counts. Names are
//! compared as Java names (identifier-ignorable characters dropped).
//!
//! **The variable before a dot** ([`Qualifier::written`]) is the one whose scope holds the site: the first found
//! walking out from it ([`written`]). A variable is never declared again in another's scope but in a
//! class there (JLS 6.4), never by a lambda's parameter, and the walk passes no class in a callable, so at most one is
//! found in code that compiles.
//!
//! A file with Unicode escapes gives no facts (the offsets of the tree and of the file would
//! differ); nor does one whose parse spends the indexer's work budget.
//!
//! Pinned by: `scopes::tests` (the table against the grammar, each form and frame) and
//! `jfl-composition`'s `tests/definitions/main.rs` (every site of the fixture projects against javac's bindings).

use std::cell::RefCell;
use std::collections::BTreeMap;

use jfl_application::Part;
use jfl_application::scope_facts::java::{
    Around, Chain, ChainStart, ChainedCall, JavaSiteSyntax, Qualifier, SiteForm, WrittenType,
};
use jfl_domain::{ByteOffset, ByteRange};
use tree_sitter::{Node, Point, Range, Tree};

use crate::extract::{Budget, Worker, parse_part};
use crate::grammar::Grammar;
use crate::source::{Translated, java_name};

/// What a node kind is to the walk from a site to the compilation unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Role {
    /// An expression, statement, block or piece of type syntax: it declares no member and opens
    /// no class body, so a lookup passes through it unchanged (its binders count as shadowing).
    Code,
    /// A method or constructor: its `body` field is the callable's body, the rest its header.
    Callable,
    /// A field or interface constant: its type and modifiers are the header, the rest an initializer.
    Field,
    /// A static initializer. An instance initializer is a `block` directly in a type's body.
    Initializer,
    /// A class, interface, enum or record declaration: its `body` field is the type's body, the
    /// rest its header (a record's components are denied).
    Type,
    /// A type body's own node (`class_body`, `interface_body`, `enum_body`,
    /// `enum_body_declarations`), checked against its parent and its child.
    Body,
    /// The compilation unit.
    Unit,
    /// Not handled: the site is never proved.
    Deny,
}

/// Every named, visible node kind of tree-sitter-java-orchard 0.5.25 and its [`Role`], sorted by
/// name. Leaves (identifiers, literals, keywords) are never between a site and the unit; they are
/// denied so that the table is total.
pub(crate) const KINDS: [(&str, Role); 146] = [
    ("annotated_type", Role::Deny),
    ("annotation", Role::Deny),
    ("annotation_argument_list", Role::Deny),
    ("annotation_type_body", Role::Deny),
    ("annotation_type_declaration", Role::Deny),
    ("annotation_type_element_declaration", Role::Deny),
    ("argument_list", Role::Code),
    ("array_access", Role::Code),
    ("array_creation_expression", Role::Code),
    ("array_initializer", Role::Code),
    ("array_type", Role::Code),
    ("assert_statement", Role::Code),
    ("assignment_expression", Role::Code),
    ("asterisk", Role::Deny),
    ("binary_expression", Role::Code),
    ("binary_integer_literal", Role::Deny),
    ("block", Role::Code),
    ("block_comment", Role::Deny),
    ("boolean_type", Role::Deny),
    ("break_statement", Role::Code),
    ("cast_expression", Role::Code),
    ("catch_clause", Role::Code),
    ("catch_formal_parameter", Role::Code),
    ("catch_type", Role::Code),
    ("character_literal", Role::Deny),
    ("class_body", Role::Body),
    ("class_declaration", Role::Type),
    ("class_literal", Role::Code),
    ("compact_constructor_declaration", Role::Deny),
    ("constant_declaration", Role::Field),
    ("constructor_body", Role::Code),
    ("constructor_declaration", Role::Callable),
    ("continue_statement", Role::Code),
    ("decimal_floating_point_literal", Role::Deny),
    ("decimal_integer_literal", Role::Deny),
    ("dimensions", Role::Code),
    ("dimensions_expr", Role::Code),
    ("do_statement", Role::Code),
    ("element_value_array_initializer", Role::Deny),
    ("element_value_pair", Role::Deny),
    ("enhanced_for_statement", Role::Code),
    ("enum_body", Role::Body),
    ("enum_body_declarations", Role::Body),
    ("enum_constant", Role::Deny),
    ("enum_declaration", Role::Type),
    ("explicit_constructor_invocation", Role::Deny),
    ("exports_module_directive", Role::Deny),
    ("expression_statement", Role::Code),
    ("extends_interfaces", Role::Code),
    ("false", Role::Deny),
    ("field_access", Role::Code),
    ("field_declaration", Role::Field),
    ("finally_clause", Role::Code),
    ("floating_point_type", Role::Deny),
    ("for_statement", Role::Code),
    ("formal_parameter", Role::Code),
    ("formal_parameters", Role::Code),
    ("generic_type", Role::Code),
    ("guard", Role::Deny),
    ("hex_floating_point_literal", Role::Deny),
    ("hex_integer_literal", Role::Deny),
    ("identifier", Role::Deny),
    ("if_statement", Role::Code),
    ("import_declaration", Role::Deny),
    ("inferred_parameters", Role::Deny),
    ("instanceof_expression", Role::Code),
    ("integral_type", Role::Deny),
    ("interface_body", Role::Body),
    ("interface_declaration", Role::Type),
    ("labeled_statement", Role::Code),
    ("lambda_expression", Role::Code),
    ("line_comment", Role::Deny),
    ("local_variable_declaration", Role::Code),
    ("marker_annotation", Role::Deny),
    ("method_declaration", Role::Callable),
    ("method_invocation", Role::Code),
    ("method_reference", Role::Deny),
    ("modifier", Role::Deny),
    ("modifiers", Role::Code),
    ("module_body", Role::Deny),
    ("module_declaration", Role::Deny),
    ("null_literal", Role::Deny),
    ("object_creation_expression", Role::Code),
    ("octal_integer_literal", Role::Deny),
    ("opens_module_directive", Role::Deny),
    ("package_declaration", Role::Deny),
    ("parenthesized_expression", Role::Code),
    ("pattern", Role::Code),
    ("permits", Role::Code),
    ("program", Role::Unit),
    ("provides_module_directive", Role::Deny),
    ("receiver_parameter", Role::Deny),
    ("record_declaration", Role::Type),
    ("record_pattern", Role::Code),
    ("record_pattern_body", Role::Code),
    ("record_pattern_component", Role::Code),
    ("requires_modifier", Role::Deny),
    ("requires_module_directive", Role::Deny),
    ("resource", Role::Code),
    ("resource_specification", Role::Code),
    ("return_statement", Role::Code),
    ("scoped_identifier", Role::Deny),
    ("scoped_type_identifier", Role::Code),
    ("spread_parameter", Role::Code),
    ("static_initializer", Role::Initializer),
    ("string_literal", Role::Deny),
    ("string_template_begin", Role::Deny),
    ("string_template_end", Role::Deny),
    ("string_template_mid", Role::Deny),
    ("super", Role::Deny),
    ("super_interfaces", Role::Code),
    ("superclass", Role::Code),
    ("switch_block", Role::Code),
    ("switch_block_statement_group", Role::Code),
    ("switch_expression", Role::Code),
    ("switch_label", Role::Deny),
    ("switch_rule", Role::Code),
    ("synchronized_statement", Role::Code),
    ("template_expression", Role::Deny),
    ("ternary_expression", Role::Code),
    ("text_block_template_begin", Role::Deny),
    ("text_block_template_end", Role::Deny),
    ("text_block_template_mid", Role::Deny),
    ("this", Role::Deny),
    ("throw_statement", Role::Code),
    ("throws", Role::Code),
    ("true", Role::Deny),
    ("try_statement", Role::Code),
    ("try_with_resources_statement", Role::Code),
    ("type_arguments", Role::Code),
    ("type_bound", Role::Code),
    ("type_identifier", Role::Deny),
    ("type_list", Role::Code),
    ("type_parameter", Role::Code),
    ("type_parameters", Role::Code),
    ("type_pattern", Role::Code),
    ("unary_expression", Role::Code),
    ("underscore_pattern", Role::Deny),
    ("update_expression", Role::Code),
    ("uses_module_directive", Role::Deny),
    ("variable_declarator", Role::Code),
    ("visibility", Role::Deny),
    ("void_type", Role::Deny),
    ("while_statement", Role::Code),
    ("wildcard", Role::Code),
    ("yield_statement", Role::Code),
];

/// The role of `kind` and the table's spelling of it; a kind the table does not list is denied.
pub(crate) fn role(kind: &str) -> (Role, &'static str) {
    KINDS
        .binary_search_by(|(k, _)| (*k).cmp(kind))
        .ok()
        .and_then(|at| KINDS.get(at))
        .map_or(
            (Role::Deny, "a kind the table does not list"),
            |&(k, role)| (role, k),
        )
}

/// Where a bare identifier is a name in an expression ([`SiteForm::Name`]): its parent's kind and
/// the field it fills there (`""`: no field).
pub(crate) const NAME_PLACES: [(&str, &str); 27] = [
    ("argument_list", ""),
    ("array_access", "array"),
    ("array_access", "index"),
    ("array_initializer", ""),
    ("assert_statement", ""),
    ("assignment_expression", "left"),
    ("assignment_expression", "right"),
    ("binary_expression", "left"),
    ("binary_expression", "right"),
    ("cast_expression", "value"),
    ("dimensions_expr", ""),
    ("enhanced_for_statement", "value"),
    ("expression_statement", ""),
    ("for_statement", "condition"),
    ("for_statement", "update"),
    ("instanceof_expression", "left"),
    ("lambda_expression", "body"),
    ("parenthesized_expression", ""),
    ("return_statement", ""),
    ("ternary_expression", "alternative"),
    ("ternary_expression", "condition"),
    ("ternary_expression", "consequence"),
    ("throw_statement", ""),
    ("unary_expression", "operand"),
    ("update_expression", ""),
    ("variable_declarator", "value"),
    ("yield_statement", ""),
];

/// Where a simple type name is a type ([`SiteForm::Type`]): its parent's kind and the field it
/// fills there (`""`: no field). A `generic_type` stands for its base name.
pub(crate) const TYPE_PLACES: [(&str, &str); 21] = [
    ("array_creation_expression", "type"),
    ("array_type", "element"),
    ("cast_expression", "type"),
    ("catch_type", ""),
    ("class_literal", ""),
    ("constant_declaration", "type"),
    ("enhanced_for_statement", "type"),
    ("field_declaration", "type"),
    ("formal_parameter", "type"),
    ("instanceof_expression", "right"),
    ("local_variable_declaration", "type"),
    ("method_declaration", "type"),
    ("resource", "type"),
    ("spread_parameter", "type"),
    ("superclass", ""),
    ("throws", ""),
    ("type_arguments", ""),
    ("type_bound", ""),
    ("type_list", ""),
    ("type_pattern", ""),
    ("wildcard", ""),
];

/// What a type body may hold between it and a site: member declarations and initializers.
const MEMBERS: [&str; 11] = [
    "block",
    "class_declaration",
    "constant_declaration",
    "constructor_declaration",
    "enum_body_declarations",
    "enum_declaration",
    "field_declaration",
    "interface_declaration",
    "method_declaration",
    "record_declaration",
    "static_initializer",
];

/// The type bodies a member may be declared in.
const MEMBER_HOLDERS: [&str; 3] = ["class_body", "enum_body_declarations", "interface_body"];

/// The nodes of a `case` label and its guard whose last part an operand may be, down to a lambda in its place.
const RIGHT_OPEN: [&str; 7] = [
    "assignment_expression",
    "binary_expression",
    "cast_expression",
    "guard",
    "switch_label",
    "ternary_expression",
    "unary_expression",
];

/// The lambda that `label`, a `switch_label`, was read to end in, where the grammar went past the rule's own arrow:
/// `case A + B -> y -> y` is the label `A + B` and the lambda `y -> y` (JLS 14.11.1: what is before the arrow is a
/// constant or a boolean, never a lambda), and the tree has the label `A + (B -> y)` and the body `y`, without an
/// error. So does `when !b`, `when a && b`, `when (Boolean) b` and `c ? d : B`. The lambda's parameter is then an
/// expression; what its body and the rule's hold is the rule's own lambda, whose parameter the tree has for a value.
/// A lambda in parentheses or among a call's arguments is one.
///
/// Pinned by: `tests::should_find_only_the_lambda_past_the_arrow_when_a_label_is_read`.
pub(crate) fn past_its_arrow<'t>(label: Node<'t>, budget: &Budget) -> Option<Node<'t>> {
    let mut node = label;
    while RIGHT_OPEN.contains(&node.kind()) {
        budget.scan(node);
        node = node.child(node.child_count().checked_sub(1)?)?;
    }
    (node.kind() == "lambda_expression").then_some(node)
}

/// The deepest site the walk reads: a site further from the compilation unit gives no facts.
/// Real code stays far below it; generated left-deep concatenations go past it (the slice-2
/// review's H3), and so are left unproved rather than walked.
pub(crate) const MAX_SITE_DEPTH: usize = 512;

/// One node on the path from the compilation unit to a site, and the field it fills in the
/// node before it (`""`: none).
#[derive(Debug, Clone, Copy)]
struct Step<'t> {
    node: Node<'t>,
    field: &'t str,
}

/// The byte range of `node`'s `name` field.
fn name_range(node: Node<'_>) -> Option<ByteRange> {
    let name = node.child_by_field_name("name")?;
    let start = u32::try_from(name.start_byte()).ok()?;
    let end = u32::try_from(name.end_byte()).ok()?;
    ByteRange::new(ByteOffset::new(start), ByteOffset::new(end)).ok()
}

/// The largest file whose facts a query reads: its parse must fit in definition's 300 ms
/// deadline (plan §2.7), which no deadline can interrupt. The largest medium file with sites
/// (316 KB) parses in 50 ms (`just bench-queries`); a larger file proves nothing.
pub(crate) const MAX_FACTS_BYTES: usize = 1024 * 1024;

/// The facts about the site whose name is at `name` of `text`, parsed with `grammar` on
/// `worker`; `None` for a file the walk cannot read faithfully (Unicode escapes, a syntax error,
/// a spent work budget, another grammar), a site deeper than [`MAX_SITE_DEPTH`], or a range that
/// is not one identifier.
pub(crate) fn site_syntax(
    grammar: &Grammar,
    worker: &mut Worker,
    text: &str,
    name: ByteRange,
) -> Option<JavaSiteSyntax> {
    if text.len() > MAX_FACTS_BYTES {
        return None;
    }
    sites_syntax(grammar, worker, text, &[name], &Part::default())
        .pop()
        .flatten()
}

/// [`site_syntax`] for each of `names`, over one parse: what facts kept in the summary at index
/// time would cost (the benchmark's measure of that design).
pub(crate) fn sites_syntax(
    grammar: &Grammar,
    worker: &mut Worker,
    text: &str,
    names: &[ByteRange],
    part: &Part,
) -> Vec<Option<JavaSiteSyntax>> {
    facts(grammar, worker, text, names, part).0
}

/// [`sites_syntax`], and the units of work the walks spent after the parse: every step down the
/// path, out along it, and through a binder scan costs one, charged to the parse's budget.
pub(crate) fn facts(
    grammar: &Grammar,
    worker: &mut Worker,
    text: &str,
    names: &[ByteRange],
    part: &Part,
) -> (Vec<Option<JavaSiteSyntax>>, usize) {
    facts_of(&parse_for_facts(grammar, worker, text, part), text, names)
}

/// A file's parse as the facts read it: kept by the indexer's cache of trees ([`crate::trees`])
/// and read again for each later site of the same text.
pub(crate) struct Parsed {
    /// The tree; `None` when the file gives no facts (another grammar, Unicode escapes, a parse
    /// that spent the work budget, a syntax error).
    tree: Option<Tree>,
    /// The units of the file's work budget the parse spent: charged again before each walk, so
    /// a walk over a kept tree runs out of budget exactly where it would after a fresh parse.
    ///
    /// Pinned by: `scopes::tests::should_prove_nothing_when_the_parse_kept_with_a_tree_spent_the_budget`.
    parsed: usize,
    /// How many bytes of the text were parsed: what the budget is of, and what the tree's size follows.
    pub(crate) bytes: usize,
}

/// Parses `part` of `text` with `grammar` on `worker` for [`facts_of`]. Escapes are looked for in all of the text: a
/// range of the summary is then one of the text.
pub(crate) fn parse_for_facts(
    grammar: &Grammar,
    worker: &mut Worker,
    text: &str,
    part: &Part,
) -> Parsed {
    let bytes = part.kept(text.len());
    let nothing = Parsed {
        tree: None,
        parsed: 0,
        bytes,
    };
    if grammar.id.name != "tree-sitter-java-orchard" {
        return nothing;
    }
    let translated = Translated::new(text);
    if !translated.map.is_identity() {
        return nothing;
    }
    let budget = Budget::new(bytes);
    let src = translated.text.as_bytes();
    let Some(kept) = kept_ranges(src, part) else {
        return nothing;
    };
    let Ok(tree) = parse_part(grammar, worker, src, &kept, &budget) else {
        return nothing;
    };
    if tree.root_node().has_error() {
        return nothing;
    }
    Parsed {
        tree: Some(tree),
        parsed: budget.used(),
        bytes,
    }
}

/// What `part` keeps of `src`, as the parser takes it: none for the whole. `None` for a cut that is not of `src`.
fn kept_ranges(src: &[u8], part: &Part) -> Option<Vec<Range>> {
    if part.cuts().is_empty() {
        return Some(Vec::new());
    }
    let mut kept = Vec::with_capacity(part.cuts().len().saturating_add(1));
    // The place reached, which each step moves over the bytes up to the next.
    let (mut at, mut point) = (0_usize, Point::new(0, 0));
    let mut to = |next: usize| {
        let over = src.get(at..next)?;
        let lines = over.iter().filter(|b| **b == b'\n').count();
        let column = match over.iter().rposition(|b| *b == b'\n') {
            Some(line_end) => over.len().saturating_sub(line_end).saturating_sub(1),
            None => point.column.saturating_add(over.len()),
        };
        let from = (at, point);
        (at, point) = (next, Point::new(point.row.saturating_add(lines), column));
        Some((from, (at, point)))
    };
    for cut in part.cuts() {
        kept.push(to(usize::try_from(cut.start().get()).ok()?)?);
        to(usize::try_from(cut.end().get()).ok()?)?;
    }
    kept.push(to(src.len())?);
    let ranges: Vec<Range> = kept
        .into_iter()
        .filter(|((start, _), (end, _))| start < end)
        .map(|((start_byte, start_point), (end_byte, end_point))| Range {
            start_byte,
            end_byte,
            start_point,
            end_point,
        })
        .collect();
    // No range would be the whole again.
    (!ranges.is_empty()).then_some(ranges)
}

/// The facts about each of `names` of `text`, read from its `parsed` tree, and the units of work
/// the walks spent after the parse.
pub(crate) fn facts_of(
    parsed: &Parsed,
    text: &str,
    names: &[ByteRange],
) -> (Vec<Option<JavaSiteSyntax>>, usize) {
    let Some(tree) = &parsed.tree else {
        return (vec![None; names.len()], 0);
    };
    // The tree was parsed from `text` itself: only a text with no escape to translate has one.
    let src = text.as_bytes();
    let budget = Budget::new(parsed.bytes);
    budget.charge(parsed.parsed);
    let root = tree.root_node();
    let bound = Bound::default();
    let found = names
        .iter()
        .map(|&name| {
            let facts = at(root, src, name, &bound, &budget);
            // A walk that spent the file's budget proves nothing.
            facts.filter(|_| budget.check().is_ok())
        })
        .collect();
    (found, budget.used().saturating_sub(parsed.parsed))
}

/// The path from `root` to the identifier at `start..end`, descending once (each level a
/// binary search among the children, O(depth) in all); `None` past [`MAX_SITE_DEPTH`] or when no
/// identifier has exactly that range.
fn path<'t>(root: Node<'t>, start: usize, end: usize, budget: &Budget) -> Option<Vec<Step<'t>>> {
    let mut cursor = root.walk();
    let mut out = vec![Step {
        node: root,
        field: "",
    }];
    loop {
        let node = cursor.node();
        if node.start_byte() == start
            && node.end_byte() == end
            && matches!(node.kind(), "identifier" | "type_identifier")
        {
            return Some(out);
        }
        if out.len() > MAX_SITE_DEPTH {
            return None;
        }
        budget.charge(1);
        cursor.goto_first_child_for_byte(start)?;
        let child = cursor.node();
        if child.start_byte() > start || child.end_byte() < end {
            return None;
        }
        out.push(Step {
            node: child,
            field: cursor.field_name().unwrap_or(""),
        });
    }
}

/// The facts about the identifier at `name` under `root`.
fn at<'t>(
    root: Node<'t>,
    src: &[u8],
    name: ByteRange,
    bound: &Bound,
    budget: &Budget,
) -> Option<JavaSiteSyntax> {
    let start = usize::try_from(name.start().get()).ok()?;
    let end = usize::try_from(name.end().get()).ok()?;
    let path = path(root, start, end, budget)?;
    let site = path.len().checked_sub(1)?;
    let site_name = java_name(core::str::from_utf8(src.get(start..end)?).ok()?).into_owned();
    let (form, from) = form(&path, site);
    let around = around(&path, from, budget);
    // Only a walk that reached the unit can be proved; the binder scan is spent only then, and
    // such a walk passes at most one callable or initializer.
    let placed = around.last() == Some(&Around::Unit);
    let shadowed_by =
        |name: &str| placed && shadowed(&path, name, src, Binders::Any, bound, budget);
    let object = || {
        let parent = site.checked_sub(1).and_then(|up| path.get(up))?.node;
        parent.child_by_field_name("object")
    };
    let (chain, object) = match form {
        SiteForm::MemberName | SiteForm::MemberCall => (None, Some(object()?)),
        // A chain that is not followed is a call that nothing is known of.
        SiteForm::ChainedCall => match chain(object()?, src, budget) {
            Some((chain, first)) => (Some(chain), first),
            None => (None, None),
        },
        _ => (None, None),
    };
    let form = if form == SiteForm::ChainedCall && chain.is_none() {
        SiteForm::Other
    } else {
        form
    };
    let qualifier = if let Some(object) = object {
        if let Some(of) = type_of_value(object) {
            let names = if placed { names_of(of, src) } else { None };
            let written = names.and_then(|names| written_type(&path, names, src, bound, budget));
            // Without a type there is nothing to look up: no name stands here.
            written.map(|written| Qualifier {
                name: "".into(),
                this: false,
                shadowed: false,
                written: Some(written),
            })
        } else {
            let field = of_this(object);
            let name = spelled(field.unwrap_or(object), src)?;
            // A name after `this` is a field's, whatever a variable is called.
            let shadowed_name = field.is_none() && shadowed_by(&name);
            let written = if shadowed_name {
                written(&path, &name, src, bound, budget)
            } else {
                None
            };
            Some(Qualifier {
                this: field.is_some(),
                shadowed: shadowed_name,
                written,
                name: name.into(),
            })
        }
    } else {
        None
    };
    Some(JavaSiteSyntax {
        form,
        around,
        shadowed: shadowed_by(&site_name),
        qualifier,
        chain,
    })
}

/// The most calls before a name that are read: more than any chain of the bench corpora has (64), and few enough that the names of one
/// long chain, each of which reads those before it, cost little.
const MAX_CHAIN: usize = 128;

/// The calls that end with `last`, and what the first is called on where that is [`ChainStart::Qualifier`]. `None` where one is not
/// a call of a method by its name (`super.name()`, a value in parentheses, an array's element), or is behind something else than
/// [`is_simple`] or `this`, and past [`MAX_CHAIN`].
///
/// Pinned by: `tests::should_read_the_calls_before_a_name_when_it_is_behind_a_call`.
fn chain<'t>(last: Node<'t>, src: &[u8], budget: &Budget) -> Option<(Chain, Option<Node<'t>>)> {
    let mut calls = Vec::new();
    let mut at = last;
    let (start, first) = loop {
        budget.charge(1);
        if calls.len() >= MAX_CHAIN || at.kind() != "method_invocation" || has_child(at, &["super"])
        {
            return None;
        }
        let name = spelled(at.child_by_field_name("name")?, src)?;
        calls.push(ChainedCall {
            name: name.into(),
            arguments: arguments_of(at.child_by_field_name("arguments")?, budget)?,
        });
        match at.child_by_field_name("object") {
            None => break (ChainStart::Bare, None),
            Some(object) if object.kind() == "this" => break (ChainStart::This, None),
            Some(object) if is_simple(object) => break (ChainStart::Qualifier, Some(object)),
            Some(object) => at = object,
        }
    };
    calls.reverse();
    Some((Chain { start, calls }, first))
}

/// How many arguments `list` holds, without the comments among them; `None` where it has a syntax error.
fn arguments_of(list: Node<'_>, budget: &Budget) -> Option<u8> {
    if list.has_error() {
        return None;
    }
    let mut cursor = list.walk();
    let named = list.named_children(&mut cursor);
    let count = named
        .inspect(|_| budget.charge(1))
        .filter(|argument| !matches!(argument.kind(), "line_comment" | "block_comment"))
        .count();
    Some(u8::try_from(count).unwrap_or(u8::MAX))
}

/// Whether `node` has a child of one of `kinds` (one pass over its children).
fn has_child(node: Node<'_>, kinds: &[&str]) -> bool {
    let mut cursor = node.walk();
    node.children(&mut cursor)
        .any(|c| kinds.contains(&c.kind()))
}

/// Whether the qualified name that the identifier at `path[site]` is a part of stands before a `this` or a `super`:
/// `X` and `Y` of `X.Y.this`, however long the name is.
///
/// Pinned by: `tests::should_read_a_type_qualifier_when_this_or_super_follows_a_longer_name`.
fn before_this(path: &[Step<'_>], site: usize) -> bool {
    let steps = path.get(..site).unwrap_or(&[]);
    let pairs = steps.iter().zip(steps.iter().skip(1)).rev();
    pairs
        .take_while(|(_, inner)| inner.field == "object" && inner.node.kind() == "field_access")
        .any(|(outer, _)| has_child(outer.node, &["this", "super"]))
}

/// The field that `object` names after `this`: `total` of `this.total`.
fn of_this(object: Node<'_>) -> Option<Node<'_>> {
    let field = object.child_by_field_name("field")?;
    let of = object.child_by_field_name("object")?;
    (object.kind() == "field_access" && of.kind() == "this" && field.kind() == "identifier")
        .then_some(field)
}

/// The type that `made`, an expression, creates: `T` of `new T(…)`. `None` where a body follows, whose class has members
/// of its own, and behind another value (`outer.new T(…)`), which says what `T` is (JLS 15.9.1).
fn type_made(made: Node<'_>) -> Option<Node<'_>> {
    (made.kind() == "object_creation_expression"
        && made.child(0).is_some_and(|first| first.kind() == "new")
        && !has_child(made, &["class_body"]))
    .then(|| made.child_by_field_name("type"))
    .flatten()
}

/// The type that the text of `object` says it has: `T` of `new T(…)` and of `((T) o)`. `None` for a cast to several.
///
/// Pinned by: `tests::should_read_the_type_of_a_value_when_new_or_a_cast_is_before_the_dot`.
fn type_of_value(object: Node<'_>) -> Option<Node<'_>> {
    if object.kind() != "parenthesized_expression" {
        return type_made(object);
    }
    let cast = only_child(object)?;
    if cast.kind() != "cast_expression" {
        return None;
    }
    let mut cursor = cast.walk();
    let mut types = cast.children_by_field_name("type", &mut cursor);
    let one = types.next()?;
    types.next().is_none().then_some(one)
}

/// Whether `object` is a simple name, one after `this`, or a value whose text says its type.
fn is_simple(object: Node<'_>) -> bool {
    object.kind() == "identifier" || of_this(object).is_some() || type_of_value(object).is_some()
}

/// What the identifier at `path[site]` is, and the index of the node the walk outward starts
/// from (the site's own place: the identifier, its `generic_type`, or its annotation).
fn form(path: &[Step<'_>], site: usize) -> (SiteForm, usize) {
    let (Some(at), Some(up)) = (
        path.get(site),
        site.checked_sub(1).and_then(|i| path.get(i)),
    ) else {
        return (SiteForm::Other, site);
    };
    let (node, parent, field) = (at.node, up.node, at.field);
    if node.kind() == "identifier" {
        let form = match (parent.kind(), field) {
            ("marker_annotation" | "annotation", "name") => {
                return (SiteForm::Annotation, site.saturating_sub(1));
            }
            ("method_invocation", "name") => match parent.child_by_field_name("object") {
                None if !has_child(parent, &["super"]) => SiteForm::Call,
                Some(object) if object.kind() == "this" => SiteForm::ThisCall,
                // Not `X.super.name(…)`.
                Some(object) if is_simple(object) && !has_child(parent, &["super"]) => {
                    SiteForm::MemberCall
                }
                Some(object)
                    if object.kind() == "method_invocation" && !has_child(parent, &["super"]) =>
                {
                    SiteForm::ChainedCall
                }
                _ => SiteForm::Other,
            },
            ("field_access", "field") => match parent.child_by_field_name("object") {
                Some(object) if object.kind() == "this" => SiteForm::ThisName,
                // Neither `X.super.name`, nor the `X.name` of `X.name.this` and `X.name.super`,
                // which is a type's.
                Some(object)
                    if is_simple(object)
                        && !has_child(parent, &["super"])
                        && !before_this(path, site) =>
                {
                    SiteForm::MemberName
                }
                _ => SiteForm::Other,
            },
            // `X.this`, `X.Y.this` and `X.super`: each name before it is a type's or a package's, never
            // an ambiguous one (JLS 6.5.1, 15.8.4, 15.11.2, 15.12.1; the slice-2 review's H2).
            ("field_access" | "method_invocation", "object")
                if has_child(parent, &["this", "super"]) || before_this(path, site) =>
            {
                SiteForm::Other
            }
            // `import a.b.T;`, neither static, nor on demand, nor of a module: the walk outward
            // starts from the import.
            ("scoped_identifier", "name") => {
                let import = site.saturating_sub(2);
                let single = path.get(import).is_some_and(|step| {
                    step.node.kind() == "import_declaration"
                        && !has_child(step.node, &["static", "asterisk", "module"])
                });
                if single {
                    return (SiteForm::Import, import);
                }
                SiteForm::Other
            }
            ("field_access" | "method_invocation", "object") => SiteForm::BeforeDot,
            (kind, field) if NAME_PLACES.contains(&(kind, field)) => SiteForm::Name,
            _ => SiteForm::Other,
        };
        return (form, site);
    }
    // A type identifier: a generic type stands for its base name.
    let generic = parent.kind() == "generic_type" && parent.named_child(0) == Some(node);
    let used = if generic {
        site.saturating_sub(1)
    } else {
        site
    };
    let (Some(place), Some(holder)) = (
        path.get(used),
        used.checked_sub(1).and_then(|i| path.get(i)),
    ) else {
        return (SiteForm::Other, used);
    };
    let form = match (holder.node.kind(), place.field) {
        ("object_creation_expression", "type") => {
            // `outer.new Inner()`: a member of the type of what is before `new`, which a type of the
            // name in scope says nothing of (JLS 15.9.1).
            let behind = holder
                .node
                .child(0)
                .is_none_or(|first| first.kind() != "new");
            if behind || has_child(holder.node, &["class_body"]) {
                SiteForm::Other
            } else {
                SiteForm::New
            }
        }
        (kind, field) if TYPE_PLACES.contains(&(kind, field)) => SiteForm::Type,
        _ => SiteForm::Other,
    };
    (form, used)
}

/// The frames out from `path[from]` (exclusive) to the compilation unit, innermost first,
/// consecutive [`Around::Code`] as one, ending at the unit or the first [`Around::Denied`].
fn around(path: &[Step<'_>], from: usize, budget: &Budget) -> Vec<Around> {
    let mut out: Vec<Around> = Vec::new();
    let push = |out: &mut Vec<Around>, frame: Around| {
        if !(frame == Around::Code && out.last() == Some(&Around::Code)) {
            out.push(frame);
        }
    };
    let kind_at = |i: Option<usize>| i.and_then(|i| path.get(i)).map_or("", |s| s.node.kind());
    let mut at = from;
    while let Some(i) = at.checked_sub(1) {
        budget.charge(1);
        let (Some(step), Some(child)) = (path.get(i), path.get(at)) else {
            break;
        };
        let node = step.node;
        let field = child.field;
        let above = kind_at(i.checked_sub(1));
        let (role, kind) = role(node.kind());
        let frame = match role {
            // Its value is the rule's own lambda without the arrow, and the parameter of that is no binder here.
            Role::Code if kind == "switch_rule" && has_past_an_arrow(node, budget) => {
                return deny(out, "switch_rule read past its arrow");
            }
            Role::Code => Around::Code,
            Role::Callable => {
                let Some(name) = name_range(node) else {
                    return deny(out, kind);
                };
                if !MEMBER_HOLDERS.contains(&above) {
                    return deny(out, "callable outside a type body");
                }
                if field == "body" {
                    Around::CallableBody(name)
                } else {
                    Around::CallableHeader(name)
                }
            }
            Role::Field => {
                if field == "declarator" {
                    Around::Initializer
                } else {
                    Around::FieldHeader
                }
            }
            Role::Initializer => Around::Initializer,
            Role::Type => {
                let Some(name) = name_range(node) else {
                    return deny(out, kind);
                };
                if above != "program" && !MEMBER_HOLDERS.contains(&above) {
                    return deny(out, "local type");
                }
                match field {
                    "body" => Around::TypeBody(name),
                    "parameters" => return deny(out, "record header"),
                    _ => Around::TypeHeader(name),
                }
            }
            Role::Body => {
                if !MEMBERS.contains(&child.node.kind()) {
                    return deny(out, "enum constant");
                }
                let placed = match kind {
                    "class_body" => matches!(above, "class_declaration" | "record_declaration"),
                    "interface_body" => above == "interface_declaration",
                    "enum_body" => above == "enum_declaration",
                    "enum_body_declarations" => above == "enum_body",
                    _ => false,
                };
                if !placed {
                    return deny(out, "anonymous or enum constant body");
                }
                if child.node.kind() == "block" {
                    push(&mut out, Around::Initializer);
                }
                at = i;
                continue;
            }
            Role::Unit => {
                push(&mut out, Around::Unit);
                return out;
            }
            Role::Deny => return deny(out, kind),
        };
        push(&mut out, frame);
        at = i;
    }
    // A tree's root is always the unit; a walk that ends elsewhere is not one the table knows.
    deny(out, "detached")
}

fn deny(mut out: Vec<Around>, kind: &'static str) -> Vec<Around> {
    out.push(Around::Denied(kind));
    out
}

/// The type of the local variable or parameter `name`, a lambda's too, whose scope holds the site that `path` ends at, in
/// a callable or an initializer.
fn written(
    path: &[Step<'_>],
    name: &str,
    src: &[u8],
    bound: &Bound,
    budget: &Budget,
) -> Option<WrittenType> {
    let spells = |node: Node<'_>| spelled(node, src).is_some_and(|text| text == name);
    let pairs = path.iter().zip(path.iter().skip(1)).rev();
    for (outer, inner) in pairs {
        let binder = match role(outer.node.kind()).0 {
            Role::Code | Role::Callable => binder(outer.node, *inner, &spells, budget),
            _ => return None,
        };
        if let Some((declarator, holder)) = binder {
            let names = type_names(declarator, holder, src)?;
            return written_type(path, names, src, bound, budget);
        }
        if role(outer.node.kind()).0 == Role::Callable {
            break;
        }
    }
    None
}

/// `names` as the type of a value at the site that `path` ends at.
fn written_type(
    path: &[Step<'_>],
    (names, arguments): Names,
    src: &[u8],
    bound: &Bound,
    budget: &Budget,
) -> Option<WrittenType> {
    let first = names.first()?;
    Some(WrittenType {
        shadowed: shadowed(path, first, src, Binders::Types, bound, budget),
        names,
        arguments,
    })
}

/// The variable that `spells` accepts and `outer` declares with its scope around `inner`, the child that has the
/// site: the node with its name and dimensions, and the one with its type (JLS 6.3, 14.4, 14.11, 14.14, 14.20, 15.27).
/// A pattern's variable is none of them: where it is in scope depends on how the code flows.
///
/// Pinned by: `tests::should_read_a_variable_s_type_when_its_scope_holds_the_site`.
fn binder<'t>(
    outer: Node<'t>,
    inner: Step<'t>,
    spells: &dyn Fn(Node<'_>) -> bool,
    budget: &Budget,
) -> Option<(Node<'t>, Node<'t>)> {
    let named = |node: Node<'t>| node.child_by_field_name("name").is_some_and(spells);
    // Of the declarators of `declaration` that end before `end`; one's own initializer is in its scope.
    let declared = |declaration: Node<'t>, end: usize| {
        let mut cursor = declaration.walk();
        let mut declarators = declaration.children_by_field_name("declarator", &mut cursor);
        declarators
            .find(|d| {
                budget.charge(1);
                d.start_byte() < end && named(*d)
            })
            .map(|d| (d, declaration))
    };
    let start = inner.node.start_byte();
    // Of the statements of `list` that begin before the site's.
    let stated = |list: Node<'t>| {
        let mut cursor = list.walk();
        let statements = list.named_children(&mut cursor);
        let mut before = statements.take_while(|statement| statement.start_byte() < start);
        before.find_map(|statement| {
            budget.charge(1);
            (statement.kind() == "local_variable_declaration")
                .then(|| declared(statement, start))
                .flatten()
        })
    };
    match outer.kind() {
        // The declarator with the site is one of those that begin before the site's end.
        "local_variable_declaration" if inner.field == "declarator" => {
            declared(outer, inner.node.end_byte())
        }
        "block" | "constructor_body" | "switch_block_statement_group" => stated(outer),
        // A local of a group is in scope in the groups after it.
        "switch_block" => {
            let mut cursor = outer.walk();
            let groups = outer.named_children(&mut cursor);
            groups
                .take_while(|group| group.start_byte() < start)
                .filter(|group| group.kind() == "switch_block_statement_group")
                .find_map(stated)
        }
        // Of a parameter without a written type there is no variable to find further out.
        "lambda_expression" if inner.field == "body" => {
            let parameters = outer.child_by_field_name("parameters")?;
            (parameters.kind() == "formal_parameters")
                .then(|| child_named(parameters, spells, start, budget))
                .flatten()
        }
        "for_statement" if inner.field != "init" => {
            let init = outer.child_by_field_name("init")?;
            (init.kind() == "local_variable_declaration")
                .then(|| declared(init, start))
                .flatten()
        }
        "enhanced_for_statement" if inner.field == "body" && named(outer) => Some((outer, outer)),
        "resource" if inner.field == "value" && named(outer) => Some((outer, outer)),
        "resource_specification" => child_named(outer, spells, start, budget),
        // Not its `catch` and `finally`.
        "try_with_resources_statement" if inner.field == "body" => child_named(
            outer.child_by_field_name("resources")?,
            spells,
            start,
            budget,
        ),
        "catch_clause" if inner.field == "body" => child_named(outer, spells, start, budget),
        "method_declaration" | "constructor_declaration" if inner.field == "body" => child_named(
            outer.child_by_field_name("parameters")?,
            spells,
            start,
            budget,
        ),
        _ => None,
    }
}

/// The child of `holder` before `end` whose `name` field `spells` accepts, as [`binder`] gives it.
fn child_named<'t>(
    holder: Node<'t>,
    spells: &dyn Fn(Node<'_>) -> bool,
    end: usize,
    budget: &Budget,
) -> Option<(Node<'t>, Node<'t>)> {
    let mut cursor = holder.walk();
    let children = holder.named_children(&mut cursor);
    children
        .take_while(|child| child.start_byte() < end)
        .find(|child| {
            budget.charge(1);
            child.child_by_field_name("name").is_some_and(spells)
        })
        .map(|child| (child, child))
}

/// A class type as written: [`WrittenType::names`] and [`WrittenType::arguments`].
type Names = (Vec<Box<str>>, Option<usize>);

/// The names of the class type that `holder` writes for the variable of `declarator`, or that `new` makes for a `var`;
/// `None` for an array, a primitive, and each of several types (`catch (A | B e)`).
fn type_names(declarator: Node<'_>, holder: Node<'_>, src: &[u8]) -> Option<Names> {
    if declarator.child_by_field_name("dimensions").is_some() {
        return None;
    }
    let written = match holder.child_by_field_name("type") {
        Some(written) => written,
        None => {
            let mut cursor = holder.walk();
            let caught = holder
                .named_children(&mut cursor)
                .find(|child| child.kind() == "catch_type")?;
            only_child(caught)?
        }
    };
    let names = names_of(written, src)?;
    // `var` is the type of the value. The one after the `:` of a loop is not the variable's.
    let valued = matches!(declarator.kind(), "variable_declarator" | "resource");
    let made = (valued && names.0.iter().map(|name| &**name).eq(["var"]))
        .then(|| type_made(declarator.child_by_field_name("value")?))
        .flatten();
    made.map_or(Some(names), |made| names_of(made, src))
}

/// The names of the class type `written`, outermost first; `None` for any other type.
fn names_of(written: Node<'_>, src: &[u8]) -> Option<Names> {
    let (mut names, mut arguments) = (Vec::new(), None);
    let mut at = Some(written);
    while let Some(node) = at {
        at = match node.kind() {
            "type_identifier" => {
                names.push(spelled(node, src)?.into());
                None
            }
            "generic_type" => {
                let mut cursor = node.walk();
                let list = node
                    .named_children(&mut cursor)
                    .find(|child| child.kind() == "type_arguments")?;
                let mut cursor = list.walk();
                let written = list.named_children(&mut cursor);
                arguments = Some(written.filter(|child| !child.is_extra()).count());
                Some(node.named_child(0)?)
            }
            "scoped_type_identifier" => {
                arguments = None;
                let count = u32::try_from(node.named_child_count()).ok()?;
                let last = node.named_child(count.checked_sub(1)?)?;
                if last.kind() != "type_identifier" {
                    return None;
                }
                names.push(spelled(last, src)?.into());
                Some(node.named_child(0)?)
            }
            _ => return None,
        };
        if names.len() > MAX_SITE_DEPTH {
            return None;
        }
    }
    names.reverse();
    Some((names, arguments))
}

/// The one named child of `node` but for comments: the type of a `catch_type`, what stands in parentheses.
fn only_child(node: Node<'_>) -> Option<Node<'_>> {
    let mut cursor = node.walk();
    let mut children = node
        .named_children(&mut cursor)
        .filter(|child| !child.is_extra());
    let one = children.next()?;
    children.next().is_none().then_some(one)
}

/// The identifier `node` as Java reads it.
fn spelled<'s>(node: Node<'_>, src: &'s [u8]) -> Option<std::borrow::Cow<'s, str>> {
    let text = src.get(node.byte_range())?;
    core::str::from_utf8(text).ok().map(java_name)
}

/// Which declarations of a name count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Binders {
    /// Each that [`declares`] knows.
    Any,
    /// A local type's and a type variable's: what a name in a type's place may be (JLS 6.5.5).
    Types,
}

/// Whether a name that a node of kind `parent` [`declares`] is a type's.
fn declares_type(parent: &str) -> bool {
    parent == "type_parameter" || parent.ends_with("_declaration")
}

/// Whether an identifier (or a type identifier, `type_identifier`) that fills `field` in a node
/// of kind `parent` declares a name there: a variable, parameter, pattern or lambda parameter, a
/// type, or a type parameter.
fn declares(parent: &str, field: &str, type_identifier: bool) -> bool {
    match parent {
        "variable_declarator"
        | "formal_parameter"
        | "catch_formal_parameter"
        | "enhanced_for_statement"
        | "resource"
        | "instanceof_expression"
        | "class_declaration"
        | "interface_declaration"
        | "enum_declaration"
        | "record_declaration"
        | "annotation_type_declaration" => field == "name",
        "lambda_expression" => field == "parameters",
        "inferred_parameters" | "type_pattern" | "record_pattern_component" => !type_identifier,
        "type_parameter" => type_identifier,
        _ => false,
    }
}

/// The names that the binders under a node declare, by the node, and whether one of a name declares a type, each
/// collected at the first question: a file's sites are asked together, and a long body would else be read again for each
/// of its names.
///
/// Pinned by: `tests::should_read_a_long_body_once_when_many_of_its_names_are_asked`.
#[derive(Default)]
struct Bound(RefCell<BTreeMap<usize, BTreeMap<Box<str>, bool>>>);

impl Bound {
    /// Whether one of `binders` of `name` lies anywhere under `root`.
    fn has(
        &self,
        root: Node<'_>,
        name: &str,
        src: &[u8],
        binders: Binders,
        budget: &Budget,
    ) -> bool {
        let mut bound = self.0.borrow_mut();
        budget.charge(1);
        let names = bound
            .entry(root.id())
            .or_insert_with(|| bound_within(root, src, budget));
        names
            .get(name)
            .is_some_and(|of_a_type| *of_a_type || binders == Binders::Any)
    }
}

/// The locals that Lombok declares around a field's initializer, in the method that `@Getter(lazy = true)` makes of it.
/// They are refused in every field's, the annotation not looked at. The second is declared by the initializer itself, so
/// javac refuses most uses of it there, but not one in a place that a constant makes unreachable (`false ? actualValue : 1`,
/// JLS 16.1).
///
/// Pinned by: `jfl-composition`'s `lombok_members::should_refuse_a_name_when_a_lazy_getter_s_local_has_it`.
const LAZY_LOCALS: [&str; 2] = ["$value", "actualValue"];

/// Whether `name` is declared by one of `binders` in a callable or an initializer on `path` (anywhere in it) or as a type
/// parameter of a type on it. A field's initializer is its own value alone: the field, and one declared beside it, is a
/// member and hides nothing.
fn shadowed(
    path: &[Step<'_>],
    name: &str,
    src: &[u8],
    binders: Binders,
    bound: &Bound,
    budget: &Budget,
) -> bool {
    let has = |root: Node<'_>| bound.has(root, name, src, binders, budget);
    let below = |at: usize, by: usize| at.checked_add(by).and_then(|i| path.get(i));
    path.iter()
        .enumerate()
        .any(|(at, step)| match role(step.node.kind()).0 {
            Role::Callable | Role::Initializer => has(step.node),
            Role::Field if below(at, 1).is_some_and(|s| s.field == "declarator") => {
                (binders == Binders::Any && LAZY_LOCALS.contains(&name))
                    || below(at, 2).is_some_and(|value| has(value.node))
            }
            Role::Body => below(at, 1)
                .filter(|member| member.node.kind() == "block")
                .is_some_and(|block| has(block.node)),
            Role::Type => step
                .node
                .child_by_field_name("type_parameters")
                .is_some_and(has),
            _ => false,
        })
}

/// The names of the binders under `root`, as Java reads them, and whether one of the name declares a type: one pre-order pass, each node charged to `budget`, its
/// parent's kind kept on a stack (no walk back up). Cut where the budget is spent: the caller's check then refuses the
/// facts, of this site and of all after it.
fn bound_within(root: Node<'_>, src: &[u8], budget: &Budget) -> BTreeMap<Box<str>, bool> {
    let mut names = BTreeMap::new();
    let mut walk = root.walk();
    let mut kinds: Vec<&str> = Vec::new();
    'visit: loop {
        let node = walk.node();
        budget.charge(1);
        if budget.check().is_err() {
            return names;
        }
        let kind = node.kind();
        let identifier = kind == "identifier";
        let parent = kinds.last().copied().unwrap_or("");
        if (identifier || kind == "type_identifier")
            && declares(parent, walk.field_name().unwrap_or(""), !identifier)
            && let Some(name) = spelled(node, src)
        {
            *names.entry(Box::from(name)).or_insert(false) |= declares_type(parent);
        }
        if walk.goto_first_child() {
            kinds.push(kind);
            continue;
        }
        loop {
            if walk.goto_next_sibling() {
                continue 'visit;
            }
            if !walk.goto_parent() {
                return names;
            }
            kinds.pop();
        }
    }
}

/// Whether the label of `rule`, a `switch_rule`, was read past its arrow ([`past_its_arrow`]).
///
/// Pinned by: `tests::should_deny_a_whole_rule_when_its_label_was_read_past_its_arrow`.
fn has_past_an_arrow(rule: Node<'_>, budget: &Budget) -> bool {
    let label = rule.child(0);
    label.is_some_and(|label| past_its_arrow(label, budget).is_some())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grammar::GrammarSpec;

    /// Every named, visible kind of the orchard grammar, sorted.
    fn grammar_kinds() -> Vec<String> {
        let language: tree_sitter::Language = tree_sitter_java_orchard::LANGUAGE.into();
        let mut kinds: Vec<String> = (0..language.node_kind_count())
            .filter_map(|id| u16::try_from(id).ok())
            .filter(|&id| language.node_kind_is_named(id) && language.node_kind_is_visible(id))
            .filter_map(|id| language.node_kind_for_id(id).map(str::to_owned))
            .collect();
        kinds.sort_unstable();
        kinds.dedup();
        kinds
    }

    #[test]
    fn should_classify_every_kind_once_when_the_grammar_is_read() {
        // given
        let grammar = grammar_kinds();
        // when
        let table: Vec<&str> = KINDS.iter().map(|(k, _)| *k).collect();
        // then: sorted, no duplicate, exactly the grammar's named kinds
        let mut sorted = table.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(
            table, sorted,
            "KINDS must be sorted and hold each kind once"
        );
        let missing: Vec<_> = grammar
            .iter()
            .filter(|k| !table.contains(&k.as_str()))
            .collect();
        let extra: Vec<_> = table
            .iter()
            .filter(|k| !grammar.iter().any(|g| g == *k))
            .collect();
        assert!(
            missing.is_empty() && extra.is_empty(),
            "a grammar kind is neither allowed nor denied: missing {missing:?}, not in the grammar {extra:?}"
        );
    }

    #[test]
    fn should_find_only_the_lambda_past_the_arrow_when_a_label_is_read() {
        for (rule, past) in [
            ("case A + B -> y -> y;", Some("B -> y")),
            ("case A, B + C -> y -> y;", Some("C -> y")),
            ("case A + (B) -> (y) -> y;", Some("(B) -> (y)")),
            ("case -B -> y -> y;", Some("B -> y")),
            ("case c ? d : B -> y -> y;", Some("B -> y")),
            ("case A + B -> y -> z -> y;", Some("B -> y -> z")),
            ("case T t when !!b -> y -> y;", Some("b -> y")),
            ("case T t when a && b -> (F) y -> y;", Some("b -> (F) y")),
            ("case T t when (Boolean) b -> y -> y;", Some("b -> y")),
            ("case T t when z = b -> y -> y;", Some("b -> y")),
            ("case A + B -> z = y -> y;", Some("B -> z = y")),
            (
                "case A + B -> c ? y -> y : z -> z;",
                Some("B -> c ? y -> y : z"),
            ),
            (
                "case T t when p.test(x -> y) && b /* c */ -> y -> y;",
                Some("b /* c */ -> y"),
            ),
            ("case T t when p.test(x -> y) -> y -> y;", None),
            ("case T t when a && p.test(x -> y) -> y;", None),
            ("case A -> y -> y;", None),
            ("case A, (B) -> y -> y;", None),
            ("case A + 1 -> y -> y;", None),
            ("case A + B -> y;", None),
            ("case A + B -> f(y -> y);", None),
            ("case A + B -> { f(y -> y); }", None),
            ("default -> y -> y;", None),
        ] {
            // given
            let text = format!("class C {{ {{ switch (e) {{ {rule} }} }} }}");
            let grammar = Grammar::new(&GrammarSpec::orchard()).unwrap();
            let parsed = parse_for_facts(&grammar, &mut Worker::new(), &text, &Part::default());
            let tree = parsed.tree.unwrap();
            let mut label = tree.root_node();
            assert!(!label.has_error(), "{rule}");
            while label.kind() != "switch_label" {
                let at = text.find(rule).unwrap();
                label = label.first_child_for_byte(at).unwrap();
            }
            // when
            let found = past_its_arrow(label, &Budget::new(text.len()));
            // then
            assert_eq!(
                found.map(|l| text.get(l.byte_range()).unwrap()),
                past,
                "{rule}"
            );
        }
    }

    #[test]
    fn should_name_only_grammar_kinds_when_places_are_listed() {
        // given
        let grammar = grammar_kinds();
        // when
        let places: Vec<&str> = NAME_PLACES
            .iter()
            .chain(TYPE_PLACES.iter())
            .map(|(k, _)| *k)
            .chain(MEMBERS)
            .chain(MEMBER_HOLDERS)
            .chain(RIGHT_OPEN)
            .collect();
        // then
        let unknown: Vec<_> = places
            .iter()
            .filter(|k| !grammar.iter().any(|g| g == *k))
            .collect();
        assert!(unknown.is_empty(), "not kinds of the grammar: {unknown:?}");
    }

    /// The facts at the `nth` occurrence of `needle` in `text`.
    fn facts(text: &str, needle: &str, nth: usize) -> Option<JavaSiteSyntax> {
        let grammar = Grammar::new(&GrammarSpec::orchard()).unwrap();
        let start = text.match_indices(needle).nth(nth).unwrap().0;
        let end = start.saturating_add(needle.len());
        let range = ByteRange::new(
            ByteOffset::new(u32::try_from(start).unwrap()),
            ByteOffset::new(u32::try_from(end).unwrap()),
        )
        .unwrap();
        site_syntax(&grammar, &mut Worker::new(), text, range)
    }

    fn range_of(text: &str, needle: &str, nth: usize) -> ByteRange {
        let start = text.match_indices(needle).nth(nth).unwrap().0;
        ByteRange::new(
            ByteOffset::new(u32::try_from(start).unwrap()),
            ByteOffset::new(u32::try_from(start.saturating_add(needle.len())).unwrap()),
        )
        .unwrap()
    }

    #[test]
    fn should_place_a_bare_name_in_a_method_body_when_its_class_is_top_level() {
        // given
        let text = "class A { int count; class B { int f() { return count + 1; } } }";
        // when
        let found = facts(text, "count", 1).unwrap();
        // then
        assert_eq!(found.form, SiteForm::Name);
        assert_eq!(
            found.around,
            vec![
                Around::Code,
                Around::CallableBody(range_of(text, "f", 0)),
                Around::TypeBody(range_of(text, "B", 0)),
                Around::TypeBody(range_of(text, "A", 0)),
                Around::Unit,
            ]
        );
        assert!(!found.shadowed);
    }

    #[test]
    fn should_tell_each_form_when_names_stand_in_their_places() {
        // given
        let text = "import a.Tag; class A extends Base { @Tag Money mon; void f(Money x) { \
                    this.mon = x; this.gee(); gee(); new Money(); new Money() {}; super.gee(); \
                    mon.hop(); java.util.List<Money> l; } }";
        // when
        let forms: Vec<SiteForm> = [
            ("Base", 0),
            ("Tag", 1),
            ("Money", 0),
            ("Money", 1),
            ("mon", 1),
            ("gee", 0),
            ("gee", 1),
            ("Money", 2),
            ("Money", 3),
            ("gee", 2),
            ("mon", 2),
            ("hop", 0),
            ("util", 0),
            ("Money", 4),
        ]
        .iter()
        .map(|&(needle, nth)| facts(text, needle, nth).map_or(SiteForm::Other, |f| f.form))
        .collect();
        // then
        assert_eq!(
            forms,
            [
                SiteForm::Type,
                SiteForm::Annotation,
                SiteForm::Type,
                SiteForm::Type,
                SiteForm::ThisName,
                SiteForm::ThisCall,
                SiteForm::Call,
                SiteForm::New,
                SiteForm::Other,
                SiteForm::Other,
                SiteForm::BeforeDot,
                SiteForm::MemberCall,
                SiteForm::Other,
                SiteForm::Type,
            ]
        );
    }

    #[test]
    fn should_read_the_simple_name_before_a_member_when_nothing_else_is_there() {
        // given: a type's members; a parameter's; behind `super`, `this`, a call, a longer name
        let text = "class A { int f(P par) { return Q.one + Q.two() + par.three + Q.super.four() \
                    + Q.R.this.five + g().seven + Q.zed.eight + this.nine; } }";
        // when
        let names = [
            "one", "two", "three", "four", "R", "five", "seven", "zed", "eight", "nine",
        ];
        let found = names.map(|name| {
            let start = text.find(&format!(".{name}")).unwrap().saturating_add(1);
            let skip = text.match_indices(name).filter(|(at, _)| *at < start);
            let qualifier = facts(text, name, skip.count())
                .unwrap_or_else(|| panic!("{name}"))
                .qualifier?;
            Some((name, qualifier.name.into_string(), qualifier.shadowed))
        });
        // then
        let found: Vec<(&str, String, bool)> = found.into_iter().flatten().collect();
        let want = [
            ("one", "Q", false),
            ("two", "Q", false),
            ("three", "par", true),
            ("zed", "Q", false),
        ];
        assert_eq!(found, want.map(|(n, q, s)| (n, q.to_owned(), s)));
    }

    /// The type read before `x.at<n>` of `body`, and whether its first name is another thing's there.
    fn written_at(body: &str, n: usize) -> Option<(String, bool)> {
        let text = format!("class K<V> {{ {body} }}");
        let found = facts(&text, &format!("at{n}"), 0).unwrap();
        let written = found.qualifier.unwrap().written?;
        Some((written.names.join("."), written.shadowed))
    }

    #[test]
    fn should_read_the_calls_before_a_name_when_it_is_behind_a_call() {
        // given: arguments that hold calls and comments of their own, and what is behind no chain of named calls
        let text = "class A { void f() { Q.a1() // (\n /* ) */ .b1(1, /* , */ g(2, 3)).c1(x -> { y.d1(); }); \
                    this.a2().b2(); a3(4).b3(); new Q().a4().b4(); this.q.a5().b5(); a6()[0].b6(); \
                    super.a7().b7(); Q.q.r.a8().b8(); (a9()).b9(); Q.<T>a0().b0(); } }";
        // when
        let read = |name: &str| {
            let found = facts(text, name, 0).unwrap();
            let chain = found.chain.map(|chain| {
                let calls = chain.calls.iter();
                let calls: Vec<String> = calls
                    .map(|call| format!("{}/{}", call.name, call.arguments))
                    .collect();
                (chain.start, calls.join(" "))
            });
            (
                found.form,
                chain,
                found.qualifier.map(|q| q.name.into_string()),
            )
        };
        // then
        let chained = |start, calls: &str, before: Option<&str>| {
            let chain = Some((start, calls.to_owned()));
            (SiteForm::ChainedCall, chain, before.map(ToOwned::to_owned))
        };
        let on = ChainStart::Qualifier;
        assert_eq!(read("b1"), chained(on, "a1/0", Some("Q")));
        assert_eq!(read("c1"), chained(on, "a1/0 b1/2", Some("Q")));
        assert_eq!(read("b2"), chained(ChainStart::This, "a2/0", None));
        assert_eq!(read("b3"), chained(ChainStart::Bare, "a3/1", None));
        assert_eq!(read("b4"), chained(on, "a4/0", Some("")));
        assert_eq!(read("b5"), chained(on, "a5/0", Some("q")));
        assert_eq!(read("b0"), chained(on, "a0/0", Some("Q")));
        for name in ["b6", "b7", "b8", "b9"] {
            assert_eq!(read(name), (SiteForm::Other, None, None), "{name}");
        }
    }

    #[test]
    fn should_read_no_chain_when_more_calls_are_before_a_name_than_are_read() {
        // given
        let forms = [MAX_CHAIN, MAX_CHAIN.saturating_add(1)].map(|calls| {
            let text = format!(
                "class A {{ void f() {{ q{}.last(); }} }}",
                ".n()".repeat(calls)
            );
            // when
            facts(&text, "last", 0).map(|found| found.form)
        });
        // then
        assert_eq!(forms, [Some(SiteForm::ChainedCall), Some(SiteForm::Other)]);
    }

    #[test]
    fn should_read_the_field_before_a_member_when_this_is_before_it() {
        // given: behind `this`, with comments too, and the type around; a longer name, `super`, a call
        let text = "class A { P par; int f(P par) { return this.par.one + this.par.two() + \
                    this /* a */ . par /* b */ . three + A.this.par.four + this.par.next.five + \
                    super.par.six + this.par().seven; } }";
        // when
        let names = ["one", "two", "three", "four", "five", "six", "seven"];
        let found = names.map(|name| {
            let facts = facts(text, name, 0).unwrap_or_else(|| panic!("{name}"));
            facts
                .qualifier
                .map(|q| (facts.form, q.name.into_string(), q.this))
        });
        // then
        let behind = |form| Some((form, "par".to_owned(), true));
        let (name, call) = (SiteForm::MemberName, SiteForm::MemberCall);
        assert_eq!(
            found,
            [
                behind(name),
                behind(call),
                behind(name),
                None,
                None,
                None,
                None
            ]
        );
    }

    #[test]
    fn should_read_a_variable_s_type_when_its_scope_holds_the_site() {
        // given: each a member's text and the type of `x` at each `x.at<n>` of it
        let cases: [(&str, &[Option<&str>]); 29] = [
            ("void m(A x) { x.at0(); }", &[Some("A")]),
            ("K(final @N A x) { x.at0(); }", &[Some("A")]),
            (
                "void m() { x.at0(); A x = x.at1(), y = x.at2(); x.at3(); }",
                &[None, Some("A"), Some("A"), Some("A")],
            ),
            (
                "void m() { A y = x.at0(), x = y; x.at1(); }",
                &[None, Some("A")],
            ),
            (
                "void m() { { A x; x.at0(); } { B x; { x.at1(); } } x.at2(); }",
                &[Some("A"), Some("B"), None],
            ),
            (
                "void m() { for (A x = a; x.at0(); x.at1()) x.at2(); x.at3(); }",
                &[Some("A"), Some("A"), Some("A"), None],
            ),
            (
                "void m() { for (A x : x.at0()) { x.at1(); } }",
                &[None, Some("A")],
            ),
            (
                "void m() { try (A x = a; B y = x.at0()) { x.at1(); } catch (E e) { x.at2(); } finally { x.at3(); } }",
                &[Some("A"), Some("A"), None, None],
            ),
            // in scope in its own value too, as a local is, though it has none yet
            ("void m() { try (A x = x.at0()) { } }", &[Some("A")]),
            (
                "void m() { try { } catch (E x) { x.at0(); } catch (E | F x) { x.at1(); } }",
                &[Some("E"), None],
            ),
            ("void m() { do { A x; } while (x.at0()); }", &[None]),
            ("void m() { if (o instanceof A x) { x.at0(); } }", &[None]),
            (
                "void m(A[] x) { x.at0(); } void n(A x[]) { x.at1(); } void o(A... x) { x.at2(); } void p(int x) { x.at3(); }",
                &[None, None, None, None],
            ),
            (
                "void m(A<B[]> x) { x.at0(); } void n(A<B>.@N C x) { x.at1(); } void o(a.b.C x) { x.at2(); }",
                &[Some("A"), Some("A.C"), Some("a.b.C")],
            ),
            ("void m() { var x = a; x.at0(); }", &[Some("var")]),
            // `var` with `new`, in a declarator, a loop's header and a resource
            (
                "void m() { var x = new A.B<C>(1); x.at0(); for (var x = new D(); x.at1(); ) { } try (var x = new @N E()) { x.at2(); } }",
                &[Some("A.B"), Some("D"), Some("E")],
            ),
            // what a loop goes through, a class with a body, one of a value's, an array, and `new` in something else
            (
                "void m() { for (var x : new A()) { x.at0(); } { var x = new A() { }; x.at1(); } { var x = a.new B(); x.at2(); } }",
                &[Some("var"), Some("var"), Some("var")],
            ),
            (
                "void m() { { var x = new A[1]; x.at0(); } { var x = new A().b; x.at1(); } { var x = (new A()); x.at2(); } }",
                &[Some("var"), Some("var"), Some("var")],
            ),
            // a type that is written is the variable's, whatever is made
            ("void m() { A x = new B(); x.at0(); }", &[Some("A")]),
            // a lambda's parameter with a type, in its body alone; without one, and `var`
            (
                "void m() { f((A x) -> x.at0(), x.at1()); f((B y, A.C x) -> { g(() -> x.at2()); }); }",
                &[Some("A"), None, Some("A.C")],
            ),
            (
                "void m() { f(x -> x.at0()); f((y, x) -> x.at1()); f((var x) -> x.at2()); f((A... x) -> x.at3()); }",
                &[None, None, Some("var"), None],
            ),
            (
                "void m(A x) { f(() -> x.at0()); f(y -> { B z; { x.at1(); } }); }",
                &[Some("A"), Some("A")],
            ),
            // a group's local reaches the groups after it, not those before it, the selector or a nested block's end
            (
                "void m() { switch (x.at0()) { case 1: x.at1(); A x; x.at2(); case 2: { x.at3(); } default: x.at4(); } x.at5(); }",
                &[None, None, Some("A"), Some("A"), Some("A"), None],
            ),
            (
                "void m() { switch (e) { case 1: { A x; } case 2: B x; default: x.at0(); } }",
                &[Some("B")],
            ),
            (
                "void m() { switch (e) { case 1 -> { A x; x.at0(); } case 2 -> x.at1(); default -> { B x; x.at2(); } } }",
                &[Some("A"), None, Some("B")],
            ),
            // a pattern's variable of a label, and of one beside a local
            (
                "void m() { switch (e) { case A x -> x.at0(); case B y -> { A x; x.at1(); } } }",
                &[None, Some("A")],
            ),
            // the parameter of a rule's own lambda, whose label was read past its arrow (IDX-75)
            (
                "void m(A x) { switch (e) { case K + B -> x -> x.at0(); case T t when !b -> (x) -> { x.at1(); } default -> x.at2(); } }",
                &[None, None, Some("A")],
            ),
            // an initializer, static or not, and a field's
            (
                "{ x.at0(); A x; x.at1(); } static { B x; f(() -> x.at2()); } { x.at3(); }",
                &[None, Some("A"), Some("B"), None],
            ),
            (
                "F f = (A x) -> x.at0(), g = x.at1(), h = () -> { B x; return x.at2(); };",
                &[Some("A"), None, Some("B")],
            ),
        ];
        for (body, want) in cases {
            // when
            let found: Vec<_> = (0..want.len()).map(|n| written_at(body, n)).collect();
            // then
            let want: Vec<_> = want
                .iter()
                .map(|name| name.map(|name| (name.to_owned(), false)))
                .collect();
            assert_eq!(found, want, "{body}");
        }
    }

    #[test]
    fn should_count_the_type_arguments_of_a_written_type_when_its_first_name_has_some() {
        for (value, want) in [
            ("new A()", None),
            ("new A<>()", Some(0)),
            ("new A<B>()", Some(1)),
            ("((A<B<C, D>, /* c */ ? extends E[]>) o)", Some(2)),
            ("((A<B, C, D>.E<F>) o)", Some(3)),
            ("((a.A<B>) o)", None),
        ] {
            // given
            let text = format!("class K {{ void m() {{ Object r = {value}.at(); }} }}");
            // when
            let found = facts(&text, "at", 0).unwrap();
            // then
            let written = found.qualifier.unwrap().written.unwrap();
            assert_eq!(written.arguments, want, "{text}");
        }
    }

    #[test]
    fn should_read_the_type_of_a_value_when_new_or_a_cast_is_before_the_dot() {
        for (value, want) in [
            ("new A()", Some(("A", false))),
            ("new a.B<C>.@N D(1)", Some(("a.B.D", false))),
            ("new <C> A<>(b)", Some(("A", false))),
            ("((A) o)", Some(("A", false))),
            ("((A<?>.B) /* c */ o)", Some(("A.B", false))),
            ("(/* c */ (A) o /* d */)", Some(("A", false))),
            ("((A) new B() { })", Some(("A", false))),
            ("((A) (B) o)", Some(("A", false))),
            // a type variable's name, the method's or the class's
            ("new T()", Some(("T", true))),
            ("((V) o)", Some(("V", true))),
            // a class with a body, one of a value's, arrays, several types, and what is no cast
            ("new A() { }", None),
            ("o.new A()", None),
            ("new A[1]", None),
            ("((A[]) o)", None),
            ("((A & B) o)", None),
            ("((int) o)", None),
            ("(o)", None),
            ("(new A())", None),
            ("((A) o).b", None),
            ("f()", None),
        ] {
            for (used, form) in [
                ("at", SiteForm::MemberName),
                ("at(1)", SiteForm::MemberCall),
            ] {
                // given
                let text =
                    format!("class K<V> {{ <T> void m() {{ Object r = {value}.{used}; }} }}");
                // when
                let found = facts(&text, "at", 0).unwrap();
                // then
                assert_eq!(found.qualifier.is_some(), want.is_some(), "{text}");
                let written = found.qualifier.and_then(|q| q.written);
                let written = written.map(|w| (w.names.join("."), w.shadowed));
                assert_eq!(written, want.map(|(n, s)| (n.to_owned(), s)), "{text}");
                assert_eq!(
                    found.form == form,
                    want.is_some() || value == "((A[]) o)" || value == "((int) o)",
                    "{text}"
                );
            }
        }
    }

    #[test]
    fn should_say_that_a_type_s_name_is_another_s_only_when_a_type_of_the_callable_has_it() {
        // given: a type variable of the method, of the class, a local class; a variable by the type's name
        let bodies = [
            "<A extends B> void m(A x) { x.at0(); }",
            "void m(V x) { x.at0(); }",
            "void m() { class A {} A x; x.at0(); }",
            "void m() { A A = a; A x; x.at0(); }",
            // in an initializer, a lambda and a `switch`
            "static { class A {} A x; x.at0(); }",
            "{ A x; { interface A {} } x.at0(); }",
            "F f = (A x) -> { record A() {} return x.at0(); };",
            "void m() { f((A x) -> { x.at0(); class A {} }); }",
            "void m() { switch (e) { case 1: enum A {} default: A x; x.at0(); } }",
            "{ F f = A -> 1; A x; x.at0(); }",
            // one of another member
            "{ class A {} } { A x; x.at0(); }",
            "F f = () -> { class A {} }, g = (A x) -> x.at0();",
        ];
        // when
        let shadowed = bodies.map(|body| written_at(body, 0).unwrap().1);
        // then
        let [here, elsewhere] = [true, false];
        let of_callables = [here, here, here, elsewhere];
        let of_places = [
            here, here, here, here, here, elsewhere, elsewhere, elsewhere,
        ];
        assert_eq!(shadowed, [&of_callables[..], &of_places].concat()[..]);
    }

    #[test]
    fn should_place_only_the_last_name_of_a_single_type_import_when_imports_are_read() {
        // given: a type's, with comments; a static one's; two on demand; a module's; a package's
        // name, a qualified name in a body
        let text = "package dee.Tee; import a. /* x */ Bee // y\n; import static a.Bee.cee; \
                    import a.Eff.*; import static a.Gee.*; import module a.Aitch; \
                    class A { int f() { return a.Jay; } }";
        // when
        let found = ["Bee", "cee", "Eff", "Gee", "Aitch", "Tee", "Jay"].map(|name| {
            let facts = facts(text, name, 0).unwrap();
            (facts.form == SiteForm::Import).then_some(facts.around)
        });
        // then
        let mut want = vec![None; 7];
        want[0] = Some(vec![Around::Unit]);
        assert_eq!(found.to_vec(), want);
    }

    #[test]
    fn should_deny_the_site_when_a_construct_around_it_is_not_handled() {
        // given: an anonymous class, one in a lambda, a local class, an enum constant body, a label,
        // an annotation's argument, an enum constant's argument, and a type's own initializer in an anonymous class
        let text = "class A { int x; enum E { K { int g() { return x; } }, L(x) } \
                    @T(v = x) int y; Object z = new Object() { { x++; } }; \
                    void f() { new Object() { int g() { return x; } }; \
                    Runnable r = () -> new Object() { int q() { return x; } }; class L { int g() { return x; } } \
                    switch (1) { case x -> { } } } }";
        // when
        let denied: Vec<Option<&'static str>> = (1..=8)
            .map(|nth| {
                facts(text, "x", nth).and_then(|f| match f.around.last() {
                    Some(Around::Denied(kind)) => Some(*kind),
                    _ => None,
                })
            })
            .collect();
        // then
        assert_eq!(
            denied,
            [
                Some("anonymous or enum constant body"),
                Some("enum_constant"),
                Some("element_value_pair"),
                Some("anonymous or enum constant body"),
                Some("anonymous or enum constant body"),
                Some("anonymous or enum constant body"),
                Some("local type"),
                Some("switch_label"),
            ]
        );
    }

    #[test]
    fn should_place_a_name_in_an_initializer_and_find_only_its_own_variables_when_a_member_is_initialized()
     {
        // given: `x` in the initializer of a field, beside one, in one with a lambda, in an instance and in a static one
        let text = "class A { int x = 0, a = x; F b = x -> x; F c = () -> x; { int d = x; } static { int e = x; } \
                    { int x = 1; e = x; } static { F x = null; g(x); } }";
        // when
        let found: Vec<(Option<Around>, bool)> = [1, 3, 4, 5, 6, 8, 10]
            .into_iter()
            .map(|nth| {
                let facts = facts(text, "x", nth).unwrap();
                assert_eq!(facts.around.last(), Some(&Around::Unit), "{nth}");
                let frame = facts.around.iter().copied().find(|a| *a != Around::Code);
                (frame, facts.shadowed)
            })
            .collect();
        // then
        let hidden = [false, true, false, false, false, true, true];
        assert_eq!(found, hidden.map(|h| (Some(Around::Initializer), h)));
    }

    #[test]
    fn should_shadow_the_name_when_a_callable_or_type_declares_it_anywhere() {
        // given
        let text = "class A<Tee> { int alpha, beta, gamma, eps; Tee t; \
                    void f(int alpha) { beta++; alpha++; } void g() { gamma++; } \
                    void h() { eps++; } void i() { int eps = 0; } }";
        let pattern =
            "class A { int delta; void g() { delta++; if (o instanceof Integer delta) {} } }";
        // when
        let shadowed: Vec<bool> = [
            ("alpha", 2),
            ("beta", 1),
            ("gamma", 1),
            ("Tee", 1),
            ("eps", 1),
        ]
        .iter()
        .map(|&(needle, nth)| facts(text, needle, nth).unwrap().shadowed)
        .collect();
        let by_pattern = facts(pattern, "delta", 1).unwrap().shadowed;
        // then: `alpha` is a parameter, `Tee` the class's type parameter, `delta` a pattern
        // variable; `eps` is declared only in another method
        assert_eq!(shadowed, [true, false, false, true, false]);
        assert!(by_pattern);
    }

    #[test]
    fn should_deny_a_whole_rule_when_its_label_was_read_past_its_arrow() {
        for (rule, denied) in [
            ("case A + B -> y -> y;", true),
            ("case T t when a && (b) -> (y) -> f(y);", true),
            ("case T t when a = b -> y -> y;", true),
            ("case A, B + C -> (F) y -> y;", true),
            ("case T t when !b -> c ? z -> 1 : y -> y;", true),
            ("case T t when !b -> z -> f(() -> y);", true),
            ("case T t when p.test(x -> x) -> z -> y;", false),
            ("case A -> z -> y;", false),
            ("case A + B -> y;", false),
        ] {
            // given: `y`, a field, the last time in the rule, and in the rule after it
            let text = format!(
                "class C {{ int y; Object m() {{ return switch (e) {{ {rule} default -> y; }}; }} }}"
            );
            let last = text.matches('y').count().saturating_sub(1);
            // when
            let [inside, after] = [last.saturating_sub(1), last].map(|nth| {
                let site = facts(&text, "y", nth).unwrap();
                matches!(site.around.last(), Some(Around::Denied(_)))
            });
            // then
            assert_eq!(inside, denied, "{rule}");
            assert!(!after, "{rule}");
        }
    }

    #[test]
    fn should_shadow_the_name_when_a_lambda_s_parameter_has_it_in_any_form() {
        for (binder, hides) in [
            ("size -> 1", true),
            ("(size) -> 1", true),
            ("(a, size) -> 1", true),
            ("(int size) -> 1", true),
            ("(var a, var size) -> 1", true),
            // a Java name without its ignorable characters
            ("(si\u{ad}ze) -> 1", true),
            ("(a) -> size", false),
        ] {
            // given
            let text =
                format!("class A {{ int size; Object f() {{ g({binder}); return size; }} }}");
            let last = text.matches("size").count().saturating_sub(1);
            // when
            let site = facts(&text, "size", last).unwrap();
            // then
            assert_eq!(site.shadowed, hides, "{binder}");
            assert_eq!(site.around.last(), Some(&Around::Unit), "{binder}");
        }
    }

    #[test]
    fn should_read_a_type_qualifier_when_this_or_super_follows_it() {
        // given: a field named like the class (the slice-2 review's H2)
        let text = "class Qual { int Qual; int count; void m() {} class In extends Qual { \
                    int f() { return Qual.this.count; } void g() { Qual.this.m(); \
                    Qual.super.m(); } int h() { return Qual.count; } } }";
        // when
        let forms: Vec<SiteForm> = [("Qual", 3), ("Qual", 4), ("Qual", 5), ("Qual", 6)]
            .iter()
            .map(|&(needle, nth)| facts(text, needle, nth).map_or(SiteForm::Other, |f| f.form))
            .collect();
        // then: a type name before `.this` and `.super`; an ambiguous name before `.count`
        assert_eq!(
            forms,
            [
                SiteForm::Other,
                SiteForm::Other,
                SiteForm::Other,
                SiteForm::BeforeDot
            ]
        );
    }

    #[test]
    fn should_read_a_type_qualifier_when_this_or_super_follows_a_longer_name() {
        // given: fields by the names of the types around, and the same names before a member
        let text = "class Aa { static Aa Aa; Aa Bb; class Bb { Aa Cc; class Cc { Object f() { \
                    g(Aa.Bb.this, Aa.Bb.Cc.this); Aa.Bb.super.hashCode(); \
                    return g(this, Aa.Bb.Aa); } } } }";
        let calls = text.split_once("g(").unwrap();
        let from = calls.0.len();
        // when
        let form = |name: &str, nth: usize| {
            let before = text
                .match_indices(name)
                .filter(|(at, _)| *at < from)
                .count();
            facts(text, name, before.saturating_add(nth)).map(|f| f.form)
        };
        let types = [
            ("Aa", 0),
            ("Bb", 0),
            ("Aa", 1),
            ("Bb", 1),
            ("Cc", 0),
            ("Aa", 2),
            ("Bb", 2),
        ];
        let types = types.map(|(name, nth)| form(name, nth));
        let names = [("Aa", 3), ("Bb", 3)].map(|(name, nth)| form(name, nth));
        // then: `this` as an argument is no part of the name beside it
        assert_eq!(types, [Some(SiteForm::Other); 7]);
        assert_eq!(
            names,
            [Some(SiteForm::BeforeDot), Some(SiteForm::MemberName)]
        );
    }

    #[test]
    fn should_read_no_creation_in_scope_when_an_expression_stands_before_new() {
        // given: the inner class of another object, however it is written, and one in scope
        let text = "class Host { Object f(Host h) { return g(h.new Part(), h.new <String>Part(), \
                    h.new Part<String>(), h.f(h).new Part(), this.new Part(), h./**/new Part(), \
                    new Part(), new <String>Part(), new /**/ Part<String>()); } }";
        // when
        let forms: Vec<Option<SiteForm>> = (0..9)
            .map(|nth| facts(text, "Part", nth).map(|f| f.form))
            .collect();
        // then
        let (behind, in_scope) = forms.split_at(6);
        assert_eq!(behind, [Some(SiteForm::Other); 6]);
        assert_eq!(in_scope, [Some(SiteForm::New); 3]);
    }

    /// The units the walk from the `count` `skip` bytes into the first `needle` spends, and its
    /// facts.
    fn walked(text: &str, needle: &str, skip: u32) -> (Option<JavaSiteSyntax>, usize) {
        let grammar = Grammar::new(&GrammarSpec::orchard()).unwrap();
        let start = range_of(text, needle, 0).start().get().saturating_add(skip);
        let name = ByteRange::new(
            ByteOffset::new(start),
            ByteOffset::new(start.saturating_add(5)),
        )
        .unwrap();
        let (mut found, units) = super::facts(
            &grammar,
            &mut Worker::new(),
            text,
            &[name],
            &Part::default(),
        );
        (found.pop().flatten(), units)
    }

    #[test]
    fn should_walk_in_linear_steps_when_a_site_is_deep_or_its_method_is_long() {
        // given: the review's H3 inputs (60,000 parentheses, a 6,000-term left-deep
        // concatenation), and a method of 6,000 statements around a shallow site
        let parens = format!(
            "class A {{ int count; int f() {{ return {}count{}; }} }}",
            "(".repeat(60_000),
            ")".repeat(60_000)
        );
        let concat = format!(
            "class A {{ int count; String f() {{ return count{}; }} }}",
            " + \"ab\"".repeat(6_000)
        );
        let long = format!(
            "class A {{ int count; int f() {{ int t = count;{} return t; }} }}",
            " t = t + 1;".repeat(6_000)
        );
        // when
        let deep = walked(&parens, "(count)", 1);
        let wide = walked(&concat, "return count", 7);
        let flat = walked(&long, "= count;", 2);
        // then: past the depth cap no facts, at most one step a level; a long method is one
        // scan, about one step a node
        assert_eq!(deep.0, None);
        assert!(
            deep.1 >= MAX_SITE_DEPTH && deep.1 <= MAX_SITE_DEPTH + 1,
            "{} units",
            deep.1
        );
        assert_eq!(wide.0, None);
        assert!(
            wide.1 >= MAX_SITE_DEPTH && wide.1 <= MAX_SITE_DEPTH + 1,
            "{} units",
            wide.1
        );
        assert!(flat.0.is_some());
        assert!(
            flat.1 <= long.len(),
            "{} units for {} bytes",
            flat.1,
            long.len()
        );
    }

    #[test]
    fn should_read_a_long_body_once_when_many_of_its_names_are_asked() {
        // given: a method with a variable and a call of 4,000 names, and a method after it
        let text = format!(
            "class A {{ int x; void g() {{ int y; h(x{}); }} int f() {{ return x; }} }}",
            ", x".repeat(3_999)
        );
        let grammar = Grammar::new(&GrammarSpec::orchard()).unwrap();
        let sites: Vec<ByteRange> = (1..=4_001).map(|nth| range_of(&text, "x", nth)).collect();
        // when
        let (found, units) = super::facts(
            &grammar,
            &mut Worker::new(),
            &text,
            &sites,
            &Part::default(),
        );
        // then: each is placed, the last too, for a few steps each beside the one scan
        assert!(
            found
                .iter()
                .flatten()
                .all(|f| f.around.last() == Some(&Around::Unit))
        );
        assert_eq!(found.iter().flatten().count(), 4_001);
        assert!(units < 30 * sites.len(), "{units} units");
    }

    #[test]
    fn should_give_no_facts_when_the_file_has_escapes_or_errors() {
        // given
        let escaped = "class A { int count; int f() { return count; } } // \\u0041";
        let broken = "class A { int count; int f() { return count } }";
        // when
        let found = [facts(escaped, "count", 1), facts(broken, "count", 1)];
        // then
        assert_eq!(found, [None, None]);
    }

    #[test]
    fn should_prove_nothing_when_the_parse_kept_with_a_tree_spent_the_budget() {
        // given: a file's kept parse, and the same parse recorded as having spent its budget
        let grammar = Grammar::new(&GrammarSpec::orchard()).unwrap();
        let text = "class A { int count; int f() { return count; } }";
        let name = range_of(text, "count", 1);
        let kept = parse_for_facts(&grammar, &mut Worker::new(), text, &Part::default());
        let limit = jfl_application::syntax_indexer::work_budget(text.len()).saturating_mul(100);
        let spent = Parsed {
            tree: kept.tree.clone(),
            parsed: limit,
            bytes: kept.bytes,
        };
        // when
        let fresh = facts_of(&kept, text, &[name]).0;
        let over = facts_of(&spent, text, &[name]).0;
        // then: a walk over a kept tree runs out where it would after the parse
        assert!(fresh.first().is_some_and(Option::is_some));
        assert_eq!(over, [None]);
    }
}
