//! What the grammar takes and Java does not (PREC-20).
//!
//! The grammar reads more than Java so that an editor can colour a fragment: a statement or a method at the top of a
//! file, `return` and `public` as names, a member's modifiers on a local variable. A brace in the wrong place, or a
//! statement cut in the middle, is then no error of the parser's, and what the file seems to declare is not what is
//! written there. So the walk that reads a file also holds it to the places where Java has each of these ([`Strict`]).
//! **The places are the ones that are allowed**, from the Java grammar (JLS 7.3, 8 and 14) and from what javac 21's
//! parser takes: whatever is anywhere else marks the file as one with a syntax error
//! ([`jfl_domain::FileSummary::syntax_errors`]).
//!
//! It is a mark and no diagnostic: what is read here is what one grammar and one compiler take, and a later Java may
//! take more. Which files are marked so, and from where on, `jfl status` says (PREC-25).
//!
//! **A compact source file** (JEP 512, Java 25) has methods and fields in no class. It is not marked, since one such
//! file would take `complete` from every answer of its view: no package, and a method `main`, or it is none. What it
//! declares is proved by nothing all the same (`Snapshot::may_lack` of `jfl-application`).
//!
//! **A token holds no more than Java's** where the grammar's may run over a declaration: a character literal is one
//! character or one escape, so that of two quotes on a line that lost their partners nothing between them is swallowed;
//! a string has no line end behind a backslash, which only a text block has; and there is no string template (`\{`),
//! which releases 21 and 22 had as a preview and none has since. Comments, text blocks and names are read as Java does,
//! and a number, though `0o7` is one here, holds no sign that a declaration needs. An annotation's arguments have no
//! body with declarations or statements.
//!
//! **No step looks for a node's parent or sibling:** the tree finds one from its root, at the cost of the depth. What a rule
//! asks of the nodes around is kept as the walk goes ([`Around`]). Pinned by:
//! `extract::tests::should_look_for_no_parent_or_sibling_when_a_node_is_held_to_its_place`.
//!
//! **Not marked**, though javac 21 refuses it: a `;` between imports, which every release before it takes and which
//! costs nothing that is declared; and `_` as a name, which releases differ on. What is wrong only later than the
//! parser, as two modifiers that exclude each other, is none of this either, but for a type at the top of the file with
//! a modifier of a nested one, and an annotated local with one of a member: both are what a moved brace leaves.
//!
//! Pinned by: `strict::tests` (each rule, both ways) and `jfl-composition`'s `tests/definitions/broken.rs` (what
//! follows from a mark, and random breaks against javac).

use jfl_domain::Modifiers;
use tree_sitter::{Node, TreeCursor};

use crate::extract::{Budget, keyword};
use crate::grammar::{Grammar, StartupError, kind_id};
use crate::source::{holds_escape, java_name};

/// What a node is to the rules, by its kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Role {
    /// Held to nothing, and no rule asks for it.
    #[default]
    Other,
    File,
    Package,
    Import,
    Module,
    Class,
    Enum,
    Record,
    /// An interface or an annotation type.
    Interface,
    /// What holds members: a class's body, an interface's, an enum's and what is behind its constants.
    Body,
    /// A constant of an enum.
    Constant,
    /// `new T(…)`, with or without a body.
    New,
    Method,
    /// A constructor with parameters, and a record's without.
    Constructor,
    Compact,
    /// A field of a class.
    Field,
    /// A field of an interface.
    InterfaceField,
    Declarator,
    /// What holds statements in a row.
    Statements,
    For,
    /// A local variable's declaration.
    Local,
    Parameter,
    /// The instance that a method is called on, `A this`.
    Receiver,
    /// `T... a`.
    Spread,
    Parameters,
    /// What else declares a variable: a loop, a resource, a `catch`, a pattern, `instanceof`.
    Bound,
    Modifiers,
    /// An expression and its `;`.
    Statement,
    /// What follows `->` in a `switch`.
    Rule,
    /// `case …` or `default` in a `switch`.
    Label,
    /// The word `default`.
    Default,
    /// An expression that may stand as a statement (JLS 14.8), `new T()` and an assignment apart.
    Effect,
    Assignment,
    /// `a = 1` in an annotation.
    Pair,
    Permits,
    TypeArguments,
    Generic,
    This,
    Access,
    Void,
    ClassLiteral,
    /// A name.
    Name,
    Comment,
    Semicolon,
    Comma,
    /// `'a'`.
    Character,
    /// A string literal or a text block.
    Text,
    /// What an annotation has in its parentheses.
    Arguments,
}

/// The kinds that the rules know, by name, with whether each is a named node.
const ROLES: &[(&str, bool, Role)] = &[
    ("program", true, Role::File),
    ("package_declaration", true, Role::Package),
    ("import_declaration", true, Role::Import),
    ("module_declaration", true, Role::Module),
    ("class_declaration", true, Role::Class),
    ("enum_declaration", true, Role::Enum),
    ("record_declaration", true, Role::Record),
    ("interface_declaration", true, Role::Interface),
    ("annotation_type_declaration", true, Role::Interface),
    ("class_body", true, Role::Body),
    ("interface_body", true, Role::Body),
    ("annotation_type_body", true, Role::Body),
    ("enum_body", true, Role::Body),
    ("enum_body_declarations", true, Role::Body),
    ("enum_constant", true, Role::Constant),
    ("object_creation_expression", true, Role::New),
    ("method_declaration", true, Role::Method),
    ("constructor_declaration", true, Role::Constructor),
    ("compact_constructor_declaration", true, Role::Compact),
    ("field_declaration", true, Role::Field),
    ("constant_declaration", true, Role::InterfaceField),
    ("variable_declarator", true, Role::Declarator),
    ("block", true, Role::Statements),
    ("constructor_body", true, Role::Statements),
    ("switch_block_statement_group", true, Role::Statements),
    ("for_statement", true, Role::For),
    ("local_variable_declaration", true, Role::Local),
    ("formal_parameter", true, Role::Parameter),
    ("receiver_parameter", true, Role::Receiver),
    ("spread_parameter", true, Role::Spread),
    ("formal_parameters", true, Role::Parameters),
    ("enhanced_for_statement", true, Role::Bound),
    ("resource", true, Role::Bound),
    ("catch_formal_parameter", true, Role::Bound),
    ("type_pattern", true, Role::Bound),
    ("record_pattern_component", true, Role::Bound),
    ("instanceof_expression", true, Role::Bound),
    ("modifiers", true, Role::Modifiers),
    ("expression_statement", true, Role::Statement),
    ("switch_rule", true, Role::Rule),
    ("switch_label", true, Role::Label),
    ("default", false, Role::Default),
    ("element_value_pair", true, Role::Pair),
    ("assignment_expression", true, Role::Assignment),
    ("update_expression", true, Role::Effect),
    ("method_invocation", true, Role::Effect),
    ("switch_expression", true, Role::Effect),
    ("permits", true, Role::Permits),
    ("type_arguments", true, Role::TypeArguments),
    ("generic_type", true, Role::Generic),
    ("this", true, Role::This),
    ("field_access", true, Role::Access),
    ("void_type", true, Role::Void),
    ("class_literal", true, Role::ClassLiteral),
    ("identifier", true, Role::Name),
    ("type_identifier", true, Role::Name),
    ("block_comment", true, Role::Comment),
    ("line_comment", true, Role::Comment),
    (";", false, Role::Semicolon),
    (",", false, Role::Comma),
    ("character_literal", true, Role::Character),
    ("string_literal", true, Role::Text),
    ("annotation_argument_list", true, Role::Arguments),
];

/// The role of each of the grammar's kinds, by its id; fails on a kind that the grammar lacks.
pub(crate) fn roles(language: &tree_sitter::Language) -> Result<Vec<Role>, StartupError> {
    let mut roles = vec![Role::Other; language.node_kind_count()];
    for &(name, named, role) in ROLES {
        let id = kind_id(language, name, named)?;
        if let Some(slot) = roles.get_mut(usize::from(id)) {
            *slot = role;
        }
    }
    Ok(roles)
}

/// A node around the one that is visited.
#[derive(Clone, Copy)]
struct Around<'t> {
    role: Role,
    node: Node<'t>,
    /// Of a parameter: whether it is the first of the named nodes in its list, comments apart.
    is_first: bool,
    /// Of a list of parameters and a label: what the walk has met in it so far, comments apart: whether a named node,
    /// and the last one's role.
    has_named: bool,
    last: Option<Role>,
}

/// Where the walk is, and whether something stands where Java has no place for it.
pub(crate) struct Strict<'g, 't> {
    grammar: &'g Grammar,
    /// The nodes around, outermost first.
    around: Vec<Around<'t>>,
    /// Of the node in a list of parameters or a label that is visited, what [`Around::is_first`] says, and the role of
    /// the one before it.
    is_first: bool,
    last: Option<Role>,
    /// How many of the nodes around are an annotation's arguments.
    annotations: usize,
    /// Whether the file has a `\{` anywhere, and a backslash before a line end: most have neither, and no string is read.
    templates: bool,
    continued: bool,
    /// What the top of the file has so far: 0 nothing, 1 a package or an import, 2 a type, 3 a module.
    stage: u8,
    /// Whether the file has a package, a method or a field in no type, and a method `main` among those.
    packaged: bool,
    /// Where the first method or field in no type starts.
    loose: Option<usize>,
    launched: bool,
    asked: bool,
    /// Where the first node that is out of its place starts.
    misplaced: Option<usize>,
    types_in_bodies: bool,
}

impl<'g, 't> Strict<'g, 't> {
    /// The rules for one file; `asked`: whether its parse was without an error, which marks the file by itself.
    pub(crate) fn new(grammar: &'g Grammar, asked: bool, src: &[u8], templates: bool) -> Self {
        Self {
            grammar,
            around: Vec::with_capacity(32),
            is_first: false,
            last: None,
            annotations: 0,
            templates,
            continued: asked && (holds_escape(src, b'\n') || holds_escape(src, b'\r')),
            stage: 0,
            packaged: false,
            loose: None,
            launched: false,
            asked,
            misplaced: None,
            types_in_bodies: false,
        }
    }

    /// Where the first thing starts that Java has no place for there, in bytes; `None` for a file that is not marked.
    ///
    /// Pinned by: `strict::tests::should_say_where_a_file_stops_being_java_when_it_is_marked`.
    pub(crate) fn misplaced(&self) -> Option<usize> {
        let loose = self.loose.filter(|_| self.packaged || !self.launched);
        self.misplaced.or(loose)
    }

    /// Whether a type stands where the summary holds none of its members: a type with a name in anything but the file and
    /// another type's body, and a method or a type in the body of `new T()` or of an enum's constant. Said of a file
    /// that is not marked, for a mark takes more.
    ///
    /// Pinned by: `strict::tests::should_say_that_a_type_stands_in_a_body_when_the_summary_lacks_its_members`.
    pub(crate) fn has_types_in_bodies(&self) -> bool {
        self.types_in_bodies
    }

    /// The walk goes from the visited `node`, of `kind`, to its children.
    pub(crate) fn enter(&mut self, node: Node<'t>, kind: u16) {
        let role = self.role(kind);
        self.annotations = self
            .annotations
            .saturating_add(usize::from(role == Role::Arguments));
        self.around.push(Around {
            role,
            node,
            is_first: self.is_first,
            has_named: false,
            last: None,
        });
    }

    /// The walk goes back up.
    pub(crate) fn leave(&mut self) {
        let left = self.around.pop().map(|around| around.role);
        self.annotations = self
            .annotations
            .saturating_sub(usize::from(left == Some(Role::Arguments)));
    }

    /// Notes the visited node, of `role`, as the last one in its parent, where a rule asks for it.
    fn note(&mut self, node: Node<'t>, role: Role) {
        let Some(parent) = self.around.last_mut() else {
            return;
        };
        if !matches!(parent.role, Role::Parameters | Role::Label) || role == Role::Comment {
            return;
        }
        self.is_first = !parent.has_named;
        self.last = parent.last.replace(role);
        parent.has_named |= node.is_named();
    }

    fn role(&self, kind: u16) -> Role {
        let roles = &self.grammar.roles;
        roles.get(usize::from(kind)).copied().unwrap_or_default()
    }

    /// The role of the node `up` levels above the one that is visited: its parent is 0.
    fn above(&self, up: usize) -> Role {
        self.around
            .iter()
            .rev()
            .nth(up)
            .map(|around| around.role)
            .unwrap_or_default()
    }

    /// The parent of the node that is visited.
    fn node_around(&self) -> Option<Node<'t>> {
        self.around.last().map(|around| around.node)
    }

    /// Whether the `switch` whose parent is `up` levels above the node's is a statement: by itself, or with a `;`
    /// behind it that is not the one of an arrow before it.
    fn is_statement(&self, up: usize) -> bool {
        match self.above(up) {
            Role::Statements => true,
            Role::Statement => self.above(up.saturating_add(1)) != Role::Rule,
            _ => false,
        }
    }

    /// Holds the node at `cursor` to its place.
    pub(crate) fn visit(
        &mut self,
        cursor: &TreeCursor<'t>,
        node: Node<'t>,
        kind: u16,
        src: &[u8],
        walker: &mut TreeCursor<'t>,
        budget: &Budget,
    ) {
        if !self.asked || self.misplaced.is_some() {
            return;
        }
        let role = self.role(kind);
        self.note(node, role);
        let parent = self.above(0);
        // The most of a file's nodes: a mark or a word that no rule is about.
        let asks = matches!(parent, Role::File | Role::Statement | Role::For);
        if role == Role::Other && !asks {
            return;
        }
        let is_type = matches!(
            role,
            Role::Class | Role::Enum | Role::Record | Role::Interface
        );
        self.types_in_bodies |= match parent {
            Role::File => false,
            Role::Body => {
                (is_type || role == Role::Method)
                    && matches!(self.above(1), Role::New | Role::Constant)
            }
            _ => is_type,
        };
        let effect = matches!(
            role,
            Role::Effect | Role::Assignment | Role::New | Role::Comment
        );
        let placed = match parent {
            Role::File => {
                self.packaged |= role == Role::Package;
                if matches!(role, Role::Method | Role::Local) {
                    self.loose = self.loose.or(Some(node.start_byte()));
                }
                if role == Role::Method && !self.launched {
                    budget.scan(node);
                    self.launched = node
                        .child_by_field_id(self.grammar.fields.name)
                        .is_some_and(|name| src.get(name.byte_range()) == Some(b"main"));
                }
                self.at_the_top(role)
            }
            // JLS 14.8; behind an arrow it may be the value of a `switch` that is no statement (14.11.1).
            Role::Statement if node.is_named() => {
                effect || self.above(1) == Role::Rule && !self.is_statement(4)
            }
            Role::For if is_in(cursor, self.grammar.fields.update) => effect,
            Role::For if is_in(cursor, self.grammar.fields.init) => effect || role == Role::Local,
            // JLS 8.4.1: a parameter of any number of values is the last one.
            Role::Parameters if role != Role::Comment => {
                self.last != Some(Role::Spread) || !node.is_named() && role != Role::Comma
            }
            // A value is a conditional expression (JLS 9.7.1).
            Role::Pair => role != Role::Assignment,
            // JLS 8.10.2.
            Role::Body if self.above(1) == Role::Record => role != Role::Statements,
            _ => true,
        };
        if !placed || !self.is_in_place(role, cursor, node, src, walker, budget) {
            self.misplaced = Some(node.start_byte());
        }
    }

    /// Whether a node of `role` may come next at the top of the file (JLS 7.3).
    fn at_the_top(&mut self, role: Role) -> bool {
        let (up_to, then) = match role {
            Role::Package => (0, 1),
            Role::Import => (1, 1),
            Role::Module => (1, 3),
            Role::Class | Role::Enum | Role::Record | Role::Interface => (2, 2),
            // Of a compact source file (JLS 25, 7.3), where a field is a local variable to the grammar.
            Role::Method | Role::Local => (2, 2),
            Role::Semicolon => (3, self.stage.max(1)),
            Role::Comment => return true,
            _ => return false,
        };
        let ordered = self.stage <= up_to;
        self.stage = then;
        ordered
    }

    fn is_in_place(
        &self,
        role: Role,
        cursor: &TreeCursor<'t>,
        node: Node<'t>,
        src: &[u8],
        walker: &mut TreeCursor<'t>,
        budget: &Budget,
    ) -> bool {
        let parent = self.above(0);
        let text = |node: Node<'_>| src.get(node.byte_range()).unwrap_or(&[]);
        let has_modifier = |of: Node<'_>, word: &[u8]| {
            of.child(0).is_some_and(|list| {
                budget.charge(list.byte_range().len());
                let mut words = text(list).split(|b| !b.is_ascii_lowercase());
                self.role(list.kind_id()) == Role::Modifiers && words.any(|w| w == word)
            })
        };
        match role {
            // `var` is a local's type (JLS 14.4). Two words are names to the grammar where Java has them: a receiver
            // with a modifier (8.4), and the `super` of `X.super::f` (15.13).
            Role::Name => {
                // The type names, the most of them, are told by their first letter.
                let first = src.get(node.start_byte());
                if first.is_none_or(|b| !b.is_ascii_lowercase()) {
                    return true;
                }
                let name = text(node);
                let after = || {
                    let rest = src.get(node.end_byte()..).unwrap_or(&[]);
                    let after = rest.trim_ascii_start();
                    budget.charge(rest.len().saturating_sub(after.len()));
                    after
                };
                let word = parent == Role::Parameter
                    && name == b"this"
                    && self.around.last().is_some_and(|around| around.is_first)
                    || name == b"super" && after().starts_with(b"::");
                let field =
                    parent == Role::Field || parent == Role::Local && self.above(1) == Role::File;
                let inferred = field && name == b"var";
                (word || !is_reserved(name))
                    && !(inferred && is_in(cursor, self.grammar.fields.type_))
            }
            // The walk steps over an import whose names are read from its text, and into the others.
            Role::Import => {
                // `import a;` names no type of a package.
                let written = text(node);
                budget.charge(written.len());
                parent == Role::File
                    && (written.contains(&b'.')
                        || node
                            .child(1)
                            .is_some_and(|n| n.kind_id() == self.grammar.kinds.module_kw))
                    && !written
                        .split(|b| matches!(b, b'.' | b';') || b.is_ascii_whitespace())
                        .skip(1)
                        .any(|word| word != b"static" && is_reserved(word))
            }
            Role::Package | Role::Module => parent == Role::File,
            Role::Class | Role::Enum | Role::Record | Role::Interface => {
                matches!(parent, Role::File | Role::Body | Role::Statements)
            }
            Role::Local => match parent {
                Role::Statements | Role::File => true,
                Role::For => !is_in(cursor, self.grammar.fields.body),
                _ => false,
            },
            Role::Constructor | Role::Compact => self.constructs(role, node, src, budget),
            Role::Modifiers => self.may_have(node, src, walker, budget),
            Role::TypeArguments => {
                node.named_child_count() > 0
                    || parent == Role::Generic && self.above(1) == Role::New
            }
            // `X.this`: `X` is a type's name.
            Role::This if parent == Role::Access => {
                !is_in(cursor, self.grammar.fields.field) || self.is_behind_a_name(budget)
            }
            // JLS 8.1.6: of a sealed one alone.
            Role::Permits => self
                .node_around()
                .is_some_and(|class| has_modifier(class, b"sealed")),
            // By itself, or behind `case null,` (JLS 14.11.1).
            Role::Default if parent == Role::Label => {
                self.last.is_none_or(|before| before == Role::Comma)
            }
            // JLS 8.10.3: a record has no field of an instance but its components.
            Role::Field if self.above(1) == Role::Record => has_modifier(node, b"static"),
            Role::Void => matches!(parent, Role::Method | Role::ClassLiteral),
            Role::Declarator if parent == Role::InterfaceField => {
                budget.scan(node);
                node.child_by_field_id(self.grammar.fields.value).is_some()
            }
            // JLS 8.4: the first of its list.
            Role::Receiver => self.is_first,
            Role::Body | Role::Statements => self.annotations == 0,
            Role::Character => {
                let literal = text(node);
                budget.charge(literal.len());
                is_one_character(literal)
            }
            Role::Text if self.templates || self.continued => {
                let literal = text(node);
                budget.charge(literal.len());
                let is_block = literal.starts_with(b"\"\"\"");
                !escapes(literal)
                    .any(|next| next == b'{' || !is_block && matches!(next, b'\n' | b'\r'))
            }
            _ => true,
        }
    }

    /// Whether the constructor at `node` is of the class around it: by its name (JLS 8.8), without parameters only in
    /// a record (8.10.4.2), and never in a class without a name (15.9.5). It is a method without a result otherwise.
    fn constructs(&self, role: Role, node: Node<'t>, src: &[u8], budget: &Budget) -> bool {
        let owner = self
            .around
            .iter()
            .rev()
            .find(|around| around.role != Role::Body);
        let owned = match owner.map(|around| around.role) {
            Some(Role::Record) => true,
            Some(Role::Class | Role::Enum) => role == Role::Constructor,
            _ => false,
        };
        let name = self.grammar.fields.name;
        let named = |node: Node<'_>| {
            budget.scan(node);
            let name = node.child_by_field_id(name)?;
            budget.charge(name.byte_range().len());
            core::str::from_utf8(src.get(name.byte_range())?)
                .ok()
                .map(java_name)
        };
        owned && owner.is_some_and(|class| named(class.node) == named(node))
    }

    /// Whether the modifiers at `list` are ones that Java has there, each once (JLS 8.1.1, 14.3, 14.4). A member's are not
    /// told apart: which of them it may have is no matter of the parser.
    fn may_have(
        &self,
        list: Node<'t>,
        src: &[u8],
        walker: &mut TreeCursor<'t>,
        budget: &Budget,
    ) -> bool {
        budget.scan(list);
        let mut seen = Modifiers::empty();
        for child in list.children(walker) {
            let word = src.get(child.byte_range()).unwrap_or(&[]);
            let bit = keyword(core::str::from_utf8(word).unwrap_or(""));
            if bit == Modifiers::empty() {
                continue;
            }
            if seen.contains(bit) {
                return false;
            }
            seen = seen.with(bit);
        }
        let allowed = match (self.above(0), self.above(1)) {
            (Role::Constant, _) => Modifiers::empty(),
            // A record's component (JLS 8.10.1).
            (Role::Parameter | Role::Spread, Role::Parameters) if self.above(2) == Role::Record => {
                Modifiers::empty()
            }
            (Role::Local, Role::File) => return true,
            (Role::Local | Role::Bound | Role::Parameter | Role::Spread, _) => Modifiers::FINAL,
            (Role::Class | Role::Enum | Role::Record | Role::Interface, Role::Statements) => {
                Modifiers::FINAL
                    .with(Modifiers::ABSTRACT)
                    .with(Modifiers::STRICTFP)
            }
            // What a nested type alone has shows a class before it that ended too early (JLS 7.6).
            (Role::Class | Role::Enum | Role::Record | Role::Interface, Role::File) => {
                Modifiers::PUBLIC
                    .with(Modifiers::FINAL)
                    .with(Modifiers::ABSTRACT)
                    .with(Modifiers::STRICTFP)
                    .with(Modifiers::SEALED)
                    .with(Modifiers::NON_SEALED)
            }
            _ => return true,
        };
        allowed.contains(seen)
    }

    /// Whether what is before the dot of `this` is a name, `X` or `a.b.X`.
    fn is_behind_a_name(&self, budget: &Budget) -> bool {
        let object = self.grammar.fields.object;
        let mut at = self.node_around().and_then(|n| n.child_by_field_id(object));
        while let Some(node) = at {
            budget.charge(1);
            match self.role(node.kind_id()) {
                Role::Name => return true,
                Role::Access => {
                    let field = node.child_by_field_id(self.grammar.fields.field);
                    if field.is_none_or(|field| self.role(field.kind_id()) != Role::Name) {
                        return false;
                    }
                    at = node.child_by_field_id(object);
                }
                _ => return false,
            }
        }
        false
    }
}

/// Whether `literal`, a character literal with its quotes, is one character or one escape (JLS 3.10.4, 3.10.7), of which
/// the grammar takes any number. javac takes one outside the basic plane too, written as it is or as two escapes.
fn is_one_character(literal: &[u8]) -> bool {
    let inside = literal
        .strip_prefix(b"'")
        .and_then(|rest| rest.strip_suffix(b"'"));
    let Some(inside) = inside.and_then(|inside| core::str::from_utf8(inside).ok()) else {
        return false;
    };
    let Some(escape) = inside.strip_prefix('\\') else {
        let mut chars = inside.chars();
        return chars.next().is_some_and(|c| c != '\r') && chars.next().is_none();
    };
    let digits = escape.trim_start_matches('u');
    match escape.as_bytes() {
        [b'b' | b's' | b't' | b'n' | b'f' | b'r' | b'"' | b'\'' | b'\\'] => true,
        [b'0'..=b'3', b'0'..=b'7', b'0'..=b'7'] => true,
        [b'0'..=b'7'] | [b'0'..=b'7', b'0'..=b'7'] => true,
        // One that is no character by itself is left as it is written (`source.rs`).
        [b'u', ..] => digits.len() == 4 && digits.bytes().all(|b| b.is_ascii_hexdigit()),
        _ => false,
    }
}

/// What follows each backslash of `text` that is not itself behind one.
fn escapes(text: &[u8]) -> impl Iterator<Item = u8> + '_ {
    let mut rest = text.iter();
    core::iter::from_fn(move || {
        rest.find(|&&b| b == b'\\')?;
        rest.next().copied()
    })
}

/// Whether the node at `cursor` is in the field `field` of its parent.
fn is_in(cursor: &TreeCursor<'_>, field: u16) -> bool {
    cursor.field_id().is_some_and(|of| of.get() == field)
}

/// Whether `word` is one that no Java program has for a name (JLS 3.9), literals included. `_` is a name's place in some
/// releases, and is not held to this.
pub(crate) fn is_reserved(word: &[u8]) -> bool {
    matches!(
        word,
        b"abstract"
            | b"assert"
            | b"boolean"
            | b"break"
            | b"byte"
            | b"case"
            | b"catch"
            | b"char"
            | b"class"
            | b"const"
            | b"continue"
            | b"default"
            | b"do"
            | b"double"
            | b"else"
            | b"enum"
            | b"extends"
            | b"false"
            | b"final"
            | b"finally"
            | b"float"
            | b"for"
            | b"goto"
            | b"if"
            | b"implements"
            | b"import"
            | b"instanceof"
            | b"int"
            | b"interface"
            | b"long"
            | b"native"
            | b"new"
            | b"null"
            | b"package"
            | b"private"
            | b"protected"
            | b"public"
            | b"return"
            | b"short"
            | b"static"
            | b"strictfp"
            | b"super"
            | b"switch"
            | b"synchronized"
            | b"this"
            | b"throw"
            | b"throws"
            | b"transient"
            | b"true"
            | b"try"
            | b"void"
            | b"volatile"
            | b"while"
    )
}

#[cfg(test)]
mod tests {
    use crate::extract::{Worker, index_counted};
    use crate::grammar::{Grammar, GrammarSpec};

    /// What stands where Java has it: javac 21 parses each but the two that say otherwise (2026-12-29). `|` parts the texts of a rule.
    const TAKEN: &[&str] = &[
        // the top of a file
        "package a; import b.C; import static b.C.d; import b.*; class A { } interface B { } enum C { } record D() { } @interface E { }",
        "; | ; class A { } | class A { }; | package a;; class A { } | import a.b;; class A { }",
        "@A package a; | module m { requires a; } | import a.B; @A open module m { }",
        // before release 21, and with no error of the parser's
        "package a;; import b.C; | import a.B;; import c.D; class A { }",
        // a compact source file, which javac 21 knows as a preview
        "import a.B; void main() { } | class A { } static int a = 1; private void f() { } public static void main(String[] a) { }",
        // names
        "class A { int var, yield, record, sealed, permits, when, with, to, module, open, exports; }",
        "class A { void f(final A this) { } } | class A { void f(@B A this, int a) { } } | class A { void f() { g(B.super::h); } }",
        // modifiers
        "public final strictfp class A { public static final int a = 1; protected abstract void f(); } | abstract sealed class A permits B { }",
        "@A @A class B { } | class A { public private int a; }",
        "class A { void f() { final int a = 1; for (final var b : c) { } try (final A d = e) { } catch (final E g) { } } }",
        "class A { void f() { final class B { } abstract class C { } strictfp interface D { } enum E { } record F() { } } }",
        "class A { void f(final int a, final int... b) { } } | record R(@A int a) { } | enum E { @A B }",
        "class A { boolean f() { return a instanceof final B b; } }",
        // locals and statements
        "class A { void f() { int a; switch (a) { case 1: int b; class C { } } for (int i = 0, j = 1; ; ) { } } }",
        "class A { void f() { a = 1; a++; --a; f(); new A(); new A() { }; switch (a) { }; for (a = 1, f(); ; a++, f()) { } } }",
        "class A { int f() { return switch (a) { case 1 -> b; case 2 -> { yield c; } default -> throw d; }; } } | class A { int f() { return switch (a) { default -> switch (b) { default -> c; }; }; } }",
        "class A { void f() { switch (a) { case null, default -> f(); } } }",
        // constructors
        "class A { A() { } class B { B() { } } void f() { class C { C() { } } } } | enum E { A; E() { } } | record R(int a) { R { } R() { this(1); } }",
        // types
        "class A { void f() { new A<>(); new a.A<>() { }; List<A> b; Class<?> c = void.class; } void g() { } }",
        "class A { void f() { A.this.f(); a.b.A.this.f(); this.f(); } } | record R() { static int a; static { } }",
        "interface I { int a = 1, b = 2; void f(); }",
        // comments between
        "class A { void f(/* a */ A this) { } } | class A { void f(/* a */ final A this) { } } | class A { void f(int... a /* b */) { } }",
        "class A { void f() { switch (a) { case null, /* b */ default -> f(); } } }",
        // literals
        r#"class A { char a = 'a', b = '\n', c = '\'', d = '\\', e = '"', f = '\0', g = '\77', h = '\377', i = '\s', j = 'ż'; }"#,
        r"class A { char a = '\u0041', b = '\uD83D', c = '\u0000', d = '\uuuu0041', e = '\u005Cn', f = '\uD83D\uDE00', g = '😀'; }",
        r#"class A { String a = "\\{", b = "'", c = "\"{", d = "\\"; }"#,
        "class A { String a = \"\"\"\n a \\\n b\"\"\"; String c = \"a\\\\\"; }",
        "@A({1, 2}) class B { } | @A(b = @C(c = {D.class, E.class})) class B { }",
    ];

    /// What javac 21 refuses and the grammar takes (2026-12-29); but for the last two, its parser does.
    const REFUSED: &[&str] = &[
        "void f() { } | int a; | return; | { } | f(); | class A { } void f() { }",
        "import a.B; package c; | class A { } import a.B; | package a; package b; | ; package a; | class A { } module m { } | module m { } class A { }",
        "package a; void main() { } | void main() { } f(); | void main() { } import a.B; | var a = 1; void main() { } | int main; void f() { } | module m { } void main() { }",
        "import a; | import a.public; | import static a.if.b;",
        "class A { @\n public void f() { } } | class A { void f() { } return a; } | class A { int if; } | class if { }",
        "class A { void f() { return a; } else b; } | class A { public\n public void f() { } }",
        "class A { final final int a; } | public public class A { } | enum E { public A }",
        "class A { void f() { static int a; } } | class A { void f() { public int a; } } | class A { void f() { private class B { } } }",
        "class A { void f() { static record B() { } } } | class A { void f() { sealed interface B { } } }",
        "class A { void f(public int a) { } } | class A { void f(static int... a) { } } | record R(final int a) { }",
        "class A { void f() { for (static int a : b) { } try { } catch (public E e) { } } } | class A { boolean f() { return a instanceof public B b; } }",
        "class A { void f() { if (a) int b = 1; } } | class A { void f() { for (;;) int b; } } | class A { void f() { while (a) class B { } } } | class A { void f() { a: int b; } }",
        "class A { void f() { a; } } | class A { void f() { a.b; } } | class A { void f() { () -> { }; } } | class A { void f() { (a = 1); } } | class A { void f() { a == b; } }",
        "class A { void f() { for (0; a; ) { } } } | class A { void f() { for (; a; b) { } } }",
        "class A { void f() { import a.b; } } | class A { void f() { package a; } }",
        "class A { public B() { } } | class A { A { } } | record R() { S { } } | enum E { A; F() { } } | class A { void f() { class B { C() { } } } }",
        "class A { void f() { new A() { A() { } }; } } | enum E { A { E() { } } }",
        "class A { List<> a; } | class A { void f() { a.<>f(); } } | class A { void f() { new A<>[1]; } }",
        "class A { void f() { this.a.this.f(); } } | class A { void f() { f().this.f(); } }",
        "class A { void a; } | class A { var a = 1; } | interface I { int a; } | record R() { int a; } | record R() { { } }",
        "class A { void f(int a, A this) { } } | class A { void f(int a, final A this) { } }",
        "class A { void f() { switch (a) { case 1 -> b; default -> f(); } } } | class A { void f() { switch (a) { default -> b; }; } }",
        "class A { void f(int... a, int b) { } } | class A permits B { } | interface I permits C { }",
        "class A { void f() { switch (a) { case default -> f(); } } } | @A(b = c = 1) class A { }",
        "static class A { } | private interface A { } | class A { } protected enum B { }",
        // two literals that lost an end each, on one line, and what else runs over a declaration
        "class A { char a = '; public void f() { } char b = '; } | class A { void t(A a) { f('); a.m(); f('); } }",
        r"class A { char a = 'ab'; } | class A { char a = '\q'; } | class A { char a = '\400'; } | class A { char a = '\\n'; }",
        r#"class A { String a = "\{"; public void f() { } String b = "}"; } | class A { String a = "\{b}"; }"#,
        "class A { String a = \"b\\\n c\"; } | class A { String a = \"b\\\r c\"; } | class A { char a = '\\\n'; }",
        "@A(new B() { void f() { } }) class C { } | @A(b = () -> { f(); }) class C { }",
        "class A { void f(int... a, int... b) { } } | class A { void f(int... a, /* b */ int c) { } }",
        "class A { void f() { @B public int a; } } | class A { void f() { @B static class C { } } }",
    ];

    /// Whether the text is without an error of the parser's, and whether it is marked.
    fn read(grammar: &Grammar, text: &str) -> (bool, bool) {
        let (indexed, _) = index_counted(grammar, &mut Worker::new(), text.as_bytes());
        let indexed = indexed.unwrap();
        let marked = indexed.summary.syntax_errors();
        (indexed.diagnostics.is_empty(), marked)
    }

    #[test]
    fn should_mark_a_file_when_something_stands_where_java_has_no_place_for_it() {
        // given
        let grammar = Grammar::new(&GrammarSpec::orchard()).unwrap();
        for (texts, marked) in [(TAKEN, false), (REFUSED, true)] {
            for text in texts.iter().flat_map(|texts| texts.split(" | ")) {
                // when
                let (parsed, mark) = read(&grammar, text);
                // then: the parser has nothing to say of any
                assert_eq!((parsed, mark), (true, marked), "{text}");
            }
        }
    }

    #[test]
    fn should_say_where_a_file_stops_being_java_when_it_is_marked() {
        // given: a statement in no method, a method in no type of a file with a package, and what only a diagnostic names
        let grammar = Grammar::new(&GrammarSpec::orchard()).unwrap();
        let cases = [
            ("class A {\n}\n\nreturn a;\nreturn b;\n", Some(3)),
            // each kind of line end is one, as an editor counts them
            ("class A {\r\n}\rreturn a;\n", Some(2)),
            (
                "package p;\nclass A {\n}\nvoid f() { }\nvoid g() { }\n",
                Some(3),
            ),
            ("class A {\n  void f( { }\n}\nreturn a;\n", None),
            ("class A {\n}\n", None),
        ];
        for (text, line) in cases {
            // when
            let (indexed, _) = index_counted(&grammar, &mut Worker::new(), text.as_bytes());
            // then
            let summary = indexed.unwrap().summary;
            assert_eq!(summary.unreported_error(), line, "{text}");
            assert_eq!(summary.syntax_errors(), line.is_some(), "{text}");
        }
    }

    #[test]
    fn should_say_that_a_type_stands_in_a_body_when_the_summary_lacks_its_members() {
        // given
        let grammar = Grammar::new(&GrammarSpec::orchard()).unwrap();
        let cases = [
            (
                "class A { class B { void m() { } } interface C { } }",
                false,
            ),
            (
                "enum A { X, Y { int a; }; void m() { } enum B { Z } }",
                false,
            ),
            (
                "class A { Object b = new B() { }; void m() { int m; } }",
                false,
            ),
            ("class A { void m() { class B { } } }", true),
            ("class A { void m() { record B(int c) { } } }", true),
            ("class A { void m() { interface B { } } }", true),
            ("class A { void m() { enum B { X } } }", true),
            (
                "class A { void m() { switch (1) { case 1: class B { } } } }",
                true,
            ),
            (
                "class A { { class B { } } } | class A { A() { class B { } } }",
                true,
            ),
            ("class A { Object b = new B() { void m() { } }; }", true),
            ("class A { Object b = new B() { class C { } }; }", true),
            ("enum A { X { void m() { } } }", true),
            ("void main() { class B { } }", true),
        ];
        for (texts, held) in cases {
            for text in texts.split(" | ") {
                // when
                let (indexed, _) = index_counted(&grammar, &mut Worker::new(), text.as_bytes());
                // then
                let summary = indexed.unwrap().summary;
                assert!(!summary.syntax_errors(), "{text}");
                assert_eq!(summary.types_in_bodies(), held, "{text}");
            }
        }
    }

    #[test]
    fn should_leave_the_mark_to_the_diagnostics_when_the_parser_reports_an_error() {
        // given: a file with an error, and a statement at its top
        let grammar = Grammar::new(&GrammarSpec::orchard()).unwrap();
        // when
        let read = read(&grammar, "class A { void f( { } } return a;");
        // then
        assert_eq!(read, (false, false));
    }
}
