//! Java's scope facts: the payload of [`SiteSyntax::Java`](super::SiteSyntax::Java), written by
//! `jfl-adapter-java`'s `scopes` from the tree-sitter tree and read by `jfl-lang-java`'s prover
//! (`resolve::prove`), the allowlist of `exact` (IDX-10). Moved as they were from
//! `syntax_indexer` (IDX-24).

use jfl_domain::ByteRange;

/// What a reference site's name is, read from the syntax tree at the site.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SiteForm {
    /// A bare name in an expression (`total`): a variable.
    Name,
    /// The first name before a dot (`total` of `total.add(x)`, `Money` of `Money.of(…)`): a variable, or a
    /// type or package when no variable of that name is in scope (JLS 6.5.2).
    BeforeDot,
    /// The name of an unqualified call: `charge(…)`.
    Call,
    /// `this.name`.
    ThisName,
    /// `this.name(…)`.
    ThisCall,
    /// A simple type name where a type is expected: `Money total`, `List<Money>`, `(Money) x`,
    /// `extends Money`, `throws Failure`.
    Type,
    /// The simple name of an annotation: `Tag` of `@Tag` or `@Tag(…)`.
    Annotation,
    /// The simple type name of an instance creation without a class body: `Money` of
    /// `new Money(…)`.
    New,
    /// `Money.ZERO`: a name behind one simple name, which is a type or a variable, `this.total.x`: behind a
    /// field, or behind `new Money(…)` or `((Money) x)` ([`JavaSiteSyntax::qualifier`]).
    MemberName,
    /// `Money.of(…)`, `this.total.add(…)`: a call behind the same.
    MemberCall,
    /// `Money.builder().units(1)`, `this.toBuilder().units(1)`, `builder().units(1)`: a call behind the result of one or more
    /// ([`JavaSiteSyntax::chain`]), the first of which is one of the calls above. Never proved.
    ChainedCall,
    /// The last name of a single-type import: `Money` of `import com.acme.Money;`.
    Import,
    /// Anything else (a qualified name, another import's, `super.`, a method reference, an element key, a `case`
    /// label, ...): never proved.
    Other,
}

/// One node around a site, innermost first, as the resolver reads scopes from it. The indexer
/// classifies every node kind of its grammar into exactly one of these (pinned by
/// `jfl-adapter-java`'s `scopes::tests`), and anything it does not place in a position it
/// knows is [`Around::Denied`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Around {
    /// Expressions, statements, blocks and type syntax between the site and the next frame below:
    /// nodes that declare no member and open no class body (consecutive ones are one entry).
    Code,
    /// The body of a method or constructor, by the callable's name.
    CallableBody(ByteRange),
    /// A method's or constructor's header (modifiers, type parameters, result, parameters,
    /// `throws`), by its name.
    CallableHeader(ByteRange),
    /// A field declaration's modifiers or type (never its initializer).
    FieldHeader,
    /// A field's initializer, or a static or instance initializer of a type.
    Initializer,
    /// The body of a top-level or member type, by the type's name.
    TypeBody(ByteRange),
    /// A top-level or member type's header (modifiers, type parameters, `extends`, `implements`,
    /// `permits`), by its name.
    TypeHeader(ByteRange),
    /// The compilation unit.
    Unit,
    /// A node kind, or a node in a position, the resolver does not handle (an anonymous, local
    /// or enum constant body, a lambda, a `switch`, an annotation's arguments, an initializer,
    /// a syntax error, ...), by its kind: the site is never proved.
    Denied(&'static str),
}

/// The syntax tree's facts about one Java reference site.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct JavaSiteSyntax {
    /// What the site's name is.
    pub form: SiteForm,
    /// The nodes around it, innermost first, ending with [`Around::Unit`] or at the first
    /// [`Around::Denied`].
    pub around: Vec<Around>,
    /// Whether a local variable, parameter, pattern, lambda, catch, `for` or resource variable,
    /// local type or type parameter of the site's name is declared in a callable or type around
    /// it, wherever in that callable or type: such a name may be the one meant.
    pub shadowed: bool,
    /// What is before the site's name of a [`SiteForm::MemberName`] or [`SiteForm::MemberCall`]; `None` for a value
    /// whose own text says no one class type (`((A[]) x)`). Of a [`SiteForm::ChainedCall`] what is before its first call.
    pub qualifier: Option<Qualifier>,
    /// The calls before the site's name of a [`SiteForm::ChainedCall`]; `None` for any other form.
    pub chain: Option<Chain>,
}

/// The calls that a call is behind: `builder()` and `units(1)` of `Money.builder().units(1).build()`, for `build`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Chain {
    /// What the first is called on.
    pub start: ChainStart,
    /// The calls in the order in which they are made. Never empty.
    pub calls: Vec<ChainedCall>,
}

/// What the first call of a [`Chain`] is called on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChainStart {
    /// Nothing is written: a method in scope.
    Bare,
    /// `this`.
    This,
    /// [`JavaSiteSyntax::qualifier`], which is `None` where nothing is known of it.
    Qualifier,
}

/// One call of a [`Chain`].
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ChainedCall {
    /// The method's name.
    pub name: Box<str>,
    /// How many arguments it is given, 255 for that many and more.
    pub arguments: u8,
}

/// What a site's name is behind: `Money` of `Money.of(…)`, `total` of `this.total.add(…)`, or a value whose text says
/// its type, `new Money(…)` or `((Money) x)`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Qualifier {
    /// The name; empty for `new Money(…)` and `((Money) x)`, whose type is [`Self::written`].
    pub name: Box<str>,
    /// Whether it stands after `this`: a field of the innermost type, whatever a variable is called (JLS 15.11.1).
    pub this: bool,
    /// [`JavaSiteSyntax::shadowed`] of this name; never after `this`.
    pub shadowed: bool,
    /// The type written for the local variable or parameter that the name is, when the one whose scope holds the
    /// site (JLS 6.3) is known and has one: `None` for an array, for several types, and where a pattern or a lambda
    /// may have declared the name. For a `var` whose value is `new T(…)` it is `T`, for any other `var` itself.
    pub written: Option<WrittenType>,
}

/// A class or interface type as written before a variable: `Outer.Inner` of `Outer<String>.Inner x`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct WrittenType {
    /// Its names, outermost first, without type arguments and annotations.
    pub names: Vec<Box<str>>,
    /// How many type arguments its first name has: `None` for a raw use, 0 for the `<>` that leaves them out.
    pub arguments: Option<usize>,
    /// Whether a type variable or a local type of its first name is declared in a callable or type around the site.
    pub shadowed: bool,
}
