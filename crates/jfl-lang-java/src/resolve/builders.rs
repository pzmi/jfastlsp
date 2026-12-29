//! What a chain of calls on a builder of Lombok's leads to (PROJ-10): in `Order.builder().total(1).build()`, `total` to the field
//! that it sets, and `builder` and `build` to the class, though no source writes the methods.
//!
//! **It proves nothing,** as [`super::accessed`] does not: what is found is a likely definition and a `possible` reference. The proofs
//! are as they were, and refuse every name that `@Builder` may add.
//!
//! **What a chain is followed through.** It starts with `builder()` or `toBuilder()` on a class, a record or a value of one, whose type
//! is proved as before the dot of any call. The nearest type up from there that has the method decides: a class below inherits its parent's.
//! Then each call has to be known: one that sets a field and one that is written in the builder's class and gives the builder
//! again go on, `build()` gives the class, and any other ends the chain. So nothing is led to behind a call that is not understood.
//!
//! **A method that is written wins.** Lombok adds none beside one of the same name in the builder's class, however many arguments that
//! takes, nor a `builder()` beside one in the class itself. So the call leads to the written method where one alone takes its arguments,
//! and else nowhere; the chain goes on behind several that all give the builder.
//!
//! **The builder is worked out only where** the annotation is Lombok's, stands on the type itself and has no argument but `toBuilder` and
//! a literal `builderClassName`; no other `@Builder` stands on the type or on a method or constructor of it, which would share its names; no
//! `lombok.config` changes a name; and a builder's class that the source writes extends nothing and asks Lombok for no methods of its own. A field is set by its own
//! name, with one argument: neither a static one nor one that starts with `$`, none with `@Singular`, and none that is
//! `final` with a value, unless that is its `@Builder.Default`.
//!
//! Pinned by: `jfl-composition`'s `tests/definitions/lombok_builders.rs`, each case held against javac with Lombok.

use jfl_application::queries::snapshot::Hit;
use jfl_application::scope_facts::java::{Chain, ChainStart, JavaSiteSyntax};
use jfl_domain::{DeclKind, Declaration, Evidence, Modifiers, last_segment};

use super::accessed::{Found, Level, Passed, Site, is_fluent};
use super::prove::{Placed, Wanted};
use super::{MAX_DEPTH, Member, Resolver};
use crate::scan;

/// The methods that give a builder: of a class, and of a value of it where `toBuilder = true`.
const STARTS: [&str; 2] = ["builder", "toBuilder"];

/// The method that ends a builder's chain.
const BUILD: &str = "build";

/// The annotations of Lombok's by which a class has methods of more names than it writes.
const ADD_METHODS: [&str; 9] = [
    "Accessors",
    "Builder",
    "Data",
    "Delegate",
    "Getter",
    "Setter",
    "SuperBuilder",
    "Value",
    "With",
];

/// The builder of a class or a record.
struct Builder {
    class: Hit,
    /// The name of its own class.
    name: String,
    /// That class, where the source writes it.
    written: Option<Hit>,
    /// Whether the class has `toBuilder()`.
    copies: bool,
    /// Whether an annotation may make the fields `final` that are not written so.
    finals: bool,
    /// Whether a type above that is not in the view may hold another annotation of the name.
    unread: bool,
}

/// What a call gives that a chain goes on from.
enum Value {
    /// An object of this class.
    Of(Hit),
    A(Builder),
}

/// What a call in a chain is.
enum Step {
    /// Lombok's `builder()` or `toBuilder()`.
    Start(Builder),
    /// One of these that is written, and gives the builder.
    WrittenStart(Builder),
    /// The call that sets this field.
    Sets(Hit, Builder),
    /// Lombok's `build()`.
    Build(Builder),
    /// A method that the builder's class writes.
    Written(Hit, Builder),
    /// One of several that it writes, each of which gives the builder.
    Several(Builder),
}

/// What the arguments of a `@Builder` say.
struct Asked<'a> {
    copies: bool,
    class_name: Option<&'a str>,
}

impl<'a> Asked<'a> {
    /// `None` where they change another name or an access, or are not literals.
    fn of(arguments: &'a str) -> Option<Self> {
        let mut asked = Self {
            copies: false,
            class_name: None,
        };
        for argument in arguments.split(',').map(str::trim) {
            if argument.is_empty() {
                continue;
            }
            let (key, value) = argument.split_once('=')?;
            match (key.trim(), value.trim()) {
                ("toBuilder", "true") => asked.copies = true,
                ("toBuilder", "false") => {}
                ("builderClassName", value) => {
                    let name = value.strip_prefix('"')?.strip_suffix('"')?;
                    let plain = |c: char| c.is_alphanumeric() || c == '_';
                    // Lombok puts the class's name for a `*`, and takes none for its own rule.
                    if name.is_empty() || !name.chars().all(plain) {
                        return None;
                    }
                    asked.class_name = Some(name);
                }
                _ => return None,
            }
        }
        Some(asked)
    }
}

impl Resolver<'_, '_> {
    /// What the call `name` with `arity` arguments, behind the calls of `chain`, leads to.
    pub(super) fn accessed_in_chain(
        &self,
        file: u32,
        placed: &Placed,
        syntax: &JavaSiteSyntax,
        name: &str,
        arity: u8,
    ) -> Option<Found> {
        let Chain { start, calls } = syntax.chain.as_ref()?;
        let (first, rest) = calls.split_first()?;
        let mut passed = Passed::Nothing;
        let mut evidence = Evidence::Language;
        let begun = match start {
            ChainStart::Bare => self.start_around(file, placed, &first.name, first.arguments)?,
            ChainStart::This => {
                let decl = *placed.types.first()?;
                self.start(Hit { file, decl }, &first.name, first.arguments)?
            }
            ChainStart::Qualifier => {
                let (owner, over, rests_on) = self.owner_before(file, placed, syntax)?;
                (passed, evidence) = (over, rests_on);
                self.start(owner, &first.name, first.arguments)?
            }
        };
        let mut at = self.gives(begun)?;
        for call in rest {
            passed = passed.max(at.passed());
            at = self.gives(self.step_on(at, &call.name, call.arguments)?)?;
        }
        passed = passed.max(at.passed());
        let found = match at {
            Value::Of(class) if !is_start(name) => {
                let from = Site {
                    file,
                    types: &placed.types,
                };
                self.accessed_of(class, name, arity, from)?
            }
            at => self.found(self.step_on(at, name, arity)?)?,
        };
        Some(Found {
            passed: found.passed.max(passed),
            evidence,
            ..found
        })
    }

    /// What Lombok's `builder()` or `toBuilder()` leads to where a value of `owner` has it, or `owner` itself.
    pub(super) fn accessed_start(&self, owner: Hit, name: &str, arity: u8) -> Option<Found> {
        self.found(self.start(owner, name, arity)?)
    }

    /// The same of a bare call, for the types around it.
    pub(super) fn accessed_start_around(
        &self,
        file: u32,
        placed: &Placed,
        name: &str,
        arity: u8,
    ) -> Option<Found> {
        self.found(self.start_around(file, placed, name, arity)?)
    }

    /// Whether a call `name` behind another call in `file` may lead to what is `wanted`: `behind_build`, where that one may be
    /// `build()`. Asked before the file is parsed, of its names and the tables alone: the text does not say safely where a chain starts.
    ///
    /// Pinned by: `jfl-composition`'s `tests/definitions/lombok_builders.rs` (each call that leads somewhere passes it).
    pub(crate) fn may_lead_behind_a_call(
        &self,
        file: u32,
        name: &str,
        arity: u8,
        behind_build: bool,
        wanted: Wanted,
    ) -> bool {
        let starts = self.file(file).is_some_and(|f| {
            STARTS
                .iter()
                .any(|start| f.summary.ids_of(start).next().is_some())
        });
        if !wanted.leads() || !starts {
            return false;
        }
        if behind_build && self.may_be_of_a_field(name) {
            return true;
        }
        match wanted {
            Wanted::UsesOf(_) => false,
            Wanted::CallsTo(target) => {
                arity == 1 && self.name(target) == Some(name) && self.is_set_by_a_builder(target)
            }
            Wanted::Any => {
                (arity == 0 && name == BUILD)
                    || is_start(name)
                    || self.declarations_named(name).iter().any(|&hit| {
                        self.step()
                            && ((arity == 1 && self.is_set_by_a_builder(hit))
                                || self.is_written_in_a_builder(hit))
                    })
            }
        }
    }

    /// Whether `field` is set by a method of its name that Lombok writes into a builder.
    pub(super) fn is_set_by_a_builder(&self, field: Hit) -> bool {
        let Some((class, name)) = self.parent(field).zip(self.name(field)) else {
            return false;
        };
        self.builder_of(class).is_some_and(|builder| {
            matches!(self.on_builder(builder, name, 1), Some(Step::Sets(found, _)) if found == field)
        })
    }

    fn is_written_in_a_builder(&self, method: Hit) -> bool {
        let is_method = self
            .decl(method)
            .is_some_and(|d| d.kind == DeclKind::Method);
        let nested = self.parent(method).filter(|_| is_method);
        nested.is_some_and(|nested| {
            let builder = self.parent(nested).and_then(|class| self.builder_of(class));
            builder.is_some_and(|builder| builder.written == Some(nested))
        })
    }

    fn parent(&self, of: Hit) -> Option<Hit> {
        let decl = self.decl(of)?.parent?;
        Some(Hit { decl, ..of })
    }

    fn name(&self, of: Hit) -> Option<&str> {
        Some(self.file(of.file)?.summary.str(self.decl(of)?.name))
    }

    /// The call `name` on what a chain gave.
    fn step_on(&self, at: Value, name: &str, arity: u8) -> Option<Step> {
        match at {
            Value::Of(class) => self.start(class, name, arity),
            Value::A(builder) => self.on_builder(builder, name, arity),
        }
    }

    /// What a chain goes on from behind `step`.
    fn gives(&self, step: Step) -> Option<Value> {
        match step {
            Step::Start(builder)
            | Step::WrittenStart(builder)
            | Step::Sets(_, builder)
            | Step::Several(builder) => Some(Value::A(builder)),
            Step::Build(builder) => Some(Value::Of(builder.class)),
            Step::Written(method, builder) => {
                if self.gives_builder(method, &builder) {
                    return Some(Value::A(builder));
                }
                self.gives_built(method, &builder)
                    .then_some(Value::Of(builder.class))
            }
        }
    }

    /// Where the call `step` leads.
    fn found(&self, step: Step) -> Option<Found> {
        let (field, how, builder) = match step {
            // It is called as any written method is, and led to by the rules for these.
            Step::WrittenStart(_) => return None,
            // Which one takes the arguments is not worked out.
            Step::Several(_) => return None,
            Step::Start(builder) => (builder.class, "Lombok's method for a builder", builder),
            Step::Build(builder) => (builder.class, "Lombok's `build()`", builder),
            Step::Sets(field, builder) => (field, "Lombok's builder method", builder),
            Step::Written(method, builder) => {
                let how = format!(
                    "written in `{}`, which Lombok completes for `@Builder`",
                    builder.name
                );
                return Some(Found {
                    field: method,
                    how,
                    passed: builder.passed(),
                    level: Level::Public,
                    evidence: Evidence::Language,
                });
            }
        };
        let named = self.name(field)?;
        Some(Found {
            field,
            how: format!("{how} of `{named}`, from `@Builder`"),
            passed: builder.passed(),
            level: Level::Public,
            evidence: Evidence::Language,
        })
    }

    /// The start of a chain that a bare call `name` is: the innermost type around it with a method of the name has it (JLS 15.12.1).
    fn start_around(&self, file: u32, placed: &Placed, name: &str, arity: u8) -> Option<Step> {
        for &decl in &placed.types {
            let around = Hit { file, decl };
            if let Some(step) = self.start(around, name, arity) {
                return Some(step);
            }
            let members = self.members(around, name, Member::Method);
            if members.outside || !members.hits.is_empty() {
                return None;
            }
        }
        None
    }

    /// The start of a chain that a call `name` on `owner` is: the nearest type from there up with a method of the name has it.
    fn start(&self, owner: Hit, name: &str, arity: u8) -> Option<Step> {
        if !is_start(name) {
            return None;
        }
        let mut at = owner;
        for _ in 0..=MAX_DEPTH {
            if !self.step() {
                return None;
            }
            let summary = &self.file(at.file)?.summary;
            // Lombok takes no notice of case here.
            let written: Vec<Hit> = self
                .children(at)
                .filter(|&hit| {
                    self.decl(hit).is_some_and(|d| {
                        d.kind == DeclKind::Method && summary.str(d.name).eq_ignore_ascii_case(name)
                    })
                })
                .collect();
            if !written.is_empty() {
                let one = self.one_that_takes(&written, name, arity)?;
                let builder = self.builder_of(at)?;
                return self
                    .gives_builder(one, &builder)
                    .then_some(Step::WrittenStart(builder));
            }
            if let Some(builder) = self.builder_of(at) {
                let has = arity == 0 && (name == "builder" || builder.copies);
                return has.then_some(Step::Start(builder));
            }
            if self.may_add(at, DeclKind::Method, name) {
                return None;
            }
            at = self.superclass(at)?;
        }
        None
    }

    /// The call `name` on `builder`.
    fn on_builder(&self, builder: Builder, name: &str, arity: u8) -> Option<Step> {
        if let Some(nested) = builder.written {
            let written = self.declared(nested, name, Member::Method);
            if !written.is_empty() {
                if let Some(one) = self.one_that_takes(&written, name, arity) {
                    return Some(Step::Written(one, builder));
                }
                let mut fit = written
                    .iter()
                    .filter(|&&hit| self.applicable(hit, arity))
                    .peekable();
                let goes_on =
                    fit.peek().is_some() && fit.all(|&hit| self.gives_builder(hit, &builder));
                return goes_on.then_some(Step::Several(builder));
            }
        }
        match arity {
            0 if name == BUILD => Some(Step::Build(builder)),
            1 => Some(Step::Sets(self.set_by(&builder, name)?, builder)),
            _ => None,
        }
    }

    /// The one of `methods` that is called `name` and takes `arity` arguments; `None` where several may.
    fn one_that_takes(&self, methods: &[Hit], name: &str, arity: u8) -> Option<Hit> {
        let mut fit = methods
            .iter()
            .filter(|&&hit| self.name(hit) == Some(name) && self.applicable(hit, arity));
        match (fit.next(), fit.next()) {
            (Some(&one), None) => Some(one),
            _ => None,
        }
    }

    /// The names of the type that `method` returns.
    fn result_of(&self, method: Hit) -> Option<Vec<&str>> {
        let (summary, d) = (&self.file(method.file)?.summary, self.decl(method)?);
        scan::type_of_result(summary.str(d.signature), summary.str(d.name))
    }

    /// Whether `method`, one of the class or of its builder's, returns the builder by its name.
    fn gives_builder(&self, method: Hit, builder: &Builder) -> bool {
        let Some(named) = self.result_of(method) else {
            return false;
        };
        match named.as_slice() {
            [name] => *name == builder.name,
            [.., outer, name] => *name == builder.name && self.name(builder.class) == Some(outer),
            [] => false,
        }
    }

    /// Whether `method`, one of the builder's class, returns the built class: by its name, or by that behind the name of the type
    /// around it. Another name before it is another class's, or a package, which is not worked out.
    fn gives_built(&self, method: Hit, builder: &Builder) -> bool {
        let (class, named) = (self.name(builder.class), self.result_of(method));
        match named.unwrap_or_default().as_slice() {
            [name] => Some(*name) == class,
            [outer, name] => {
                let around = self.parent(builder.class);
                Some(*name) == class && around.and_then(|of| self.name(of)) == Some(outer)
            }
            _ => false,
        }
    }

    /// The builder that Lombok surely writes for `class`, where it runs.
    fn builder_of(&self, class: Hit) -> Option<Builder> {
        let summary = &self.file(class.file)?.summary;
        let d = self.decl(class)?;
        let asks = |d: &Declaration| summary.str(d.signature).contains("Builder");
        // Most classes have none.
        if !matches!(d.kind, DeclKind::Class | DeclKind::Record)
            || !asks(d)
            || self.may_name_builders()
            || !self.names_accessors_by_custom(class.file)
        {
            return None;
        }
        let around = self.enclosing_of(class);
        let (mut asked, mut finals, mut unread) = (None, false, false);
        for (i, &id) in around.iter().enumerate() {
            let header = summary.str(summary.declaration(id)?.signature);
            let scope = around.get(i..).unwrap_or(&[]);
            for (written, arguments) in scan::annotations(header)? {
                match last_segment(written) {
                    "Accessors" => {
                        unread |= self.is_lomboks(class.file, scope, written, "Accessors")?;
                        // A prefix is taken from the names of the builder's methods too.
                        is_fluent(arguments)?;
                    }
                    "Builder" if i == 0 => {
                        unread |= self.is_lomboks(class.file, scope, written, "Builder")?;
                        let before = asked.replace(Asked::of(arguments)?);
                        if before.is_some() {
                            return None;
                        }
                    }
                    "SuperBuilder" if i == 0 => return None,
                    // Whoever's they are.
                    "FieldDefaults" | "Value" if i == 0 => finals = true,
                    _ => {}
                }
            }
        }
        let asked = asked?;
        let name = asked
            .class_name
            .map_or_else(|| format!("{}Builder", summary.str(d.name)), str::to_owned);
        let mut nested = None;
        for hit in self.children(class) {
            let d = self.decl(hit)?;
            match d.kind {
                DeclKind::Method | DeclKind::Constructor if asks(d) => {
                    let annotations = scan::annotations(summary.str(d.signature))?;
                    let mut names = annotations.iter().map(|(name, _)| last_segment(name));
                    if names.any(|name| name == "Builder") {
                        return None;
                    }
                }
                kind if kind.is_type() && summary.str(d.name) == name => {
                    let annotations = scan::annotations(summary.str(d.signature))?;
                    let mut names = annotations.iter().map(|(name, _)| last_segment(name));
                    let plain = kind == DeclKind::Class
                        && summary.list(d.supertypes).next().is_none()
                        && !names.any(|name| ADD_METHODS.contains(&name));
                    if !plain || nested.is_some() {
                        return None;
                    }
                    nested = Some(hit);
                }
                _ => {}
            }
        }
        Some(Builder {
            class,
            name,
            written: nested,
            copies: asked.copies,
            finals,
            unread,
        })
    }

    /// The field or component that Lombok's method `name` of `builder` sets.
    fn set_by(&self, builder: &Builder, name: &str) -> Option<Hit> {
        let class = builder.class;
        let summary = &self.file(class.file)?.summary;
        let of_record = self.decl(class)?.kind == DeclKind::Record;
        let mut found = None;
        for hit in self.children(class) {
            let d = self.decl(hit)?;
            let counts = match d.kind {
                DeclKind::RecordComponent => true,
                DeclKind::Field => !of_record && !d.modifiers.contains(Modifiers::STATIC),
                _ => false,
            };
            let header = summary.str(d.signature);
            let named = summary.str(d.name);
            if !counts || named.starts_with('$') || !(named == name || header.contains("Singular"))
            {
                continue;
            }
            let annotations = scan::annotations(header)?;
            let singular = annotations
                .iter()
                .find(|(written, _)| last_segment(written) == "Singular");
            if let Some((_, arguments)) = singular {
                if may_be_of_singular(name, named, arguments) {
                    return None;
                }
                continue;
            }
            if named == name && self.is_settable(builder, d, &annotations)? {
                // Two of one name are no Java.
                if found.replace(hit).is_some() {
                    return None;
                }
            }
        }
        found
    }

    /// Whether the builder has a method for the field `d`, by what is written before it and after its name.
    fn is_settable(
        &self,
        builder: &Builder,
        d: &Declaration,
        annotations: &[(&str, &str)],
    ) -> Option<bool> {
        let file = builder.class.file;
        let around = self.enclosing_of(builder.class);
        let mut by_default = false;
        for (written, arguments) in annotations {
            match last_segment(written) {
                "Accessors" => {
                    self.is_lomboks(file, &around, written, "Accessors")?;
                    is_fluent(arguments)?;
                }
                // One that is imported by itself may be another library's.
                "Default" => {
                    by_default |= written.rsplit_once('.').is_some_and(|(of, _)| {
                        self.is_lomboks(file, &around, of, "Builder").is_some()
                    });
                }
                _ => {}
            }
        }
        // More than `;` after the name: a value, or what is read as one here, the next name of the same declaration.
        let has_value = d.kind == DeclKind::Field
            && d.range.end().get() > d.name_range.end().get().saturating_add(1);
        let may_be_final = builder.finals || d.modifiers.contains(Modifiers::FINAL);
        Some(by_default || !(has_value && may_be_final))
    }
}

impl Value {
    const fn passed(&self) -> Passed {
        match self {
            Self::Of(_) => Passed::Nothing,
            Self::A(builder) => builder.passed(),
        }
    }
}

impl Builder {
    const fn passed(&self) -> Passed {
        if self.unread {
            Passed::Unread
        } else {
            Passed::Nothing
        }
    }
}

/// Whether a call `name` may start a chain.
pub(crate) fn is_start(name: &str) -> bool {
    STARTS.contains(&name)
}

/// Whether a method `name` may be one that Lombok writes for the collection `field` with `@Singular(arguments)`: one that adds one of its
/// values, all of them, or clears it. How Lombok makes the singular of a word is not worked out, but it keeps the first letter.
fn may_be_of_singular(name: &str, field: &str, arguments: &str) -> bool {
    let first = |name: &str| name.chars().next();
    let literal = arguments.contains('"') && !arguments.contains(name);
    name == field
        || name.starts_with("clear")
        || (!literal && (!arguments.trim().is_empty() || first(name) == first(field)))
}
