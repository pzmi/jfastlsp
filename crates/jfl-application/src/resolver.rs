//! The `NameResolver` port (IDX-17's second slice; plan §5.6, §6.4): a language's rules for what
//! a name binds to, over a pinned generation's name tables. **One resolver per language**, as
//! with the indexers ([`crate::syntax_indexer::SyntaxIndexers`]): each names its [`Language`]
//! ([`NameResolver::language`]), and the queries reach them through [`NameResolvers`], which
//! routes a file to its summary's language. One resolver is the set of its one language;
//! composition wires the set (`jfl-composition`'s `languages` module) beside the indexers, and
//! Java's is `jfl-lang-java` (the owner's option (a), 2026-12-21, on the IDX-17 card).
//!
//! **What stays here, and why.** The queries (definition, hover, references, symbols), the
//! envelope, the allowlist of `exact` (`queries::admit`) and every completeness rule that is not
//! a language's own read only the neutral vocabulary of [`crate::queries::snapshot`]: a
//! declaration ([`Hit`]), what a name binds to ([`Outcome`]) and why it is not proved, the name
//! tables and one query's budget and deadline ([`Lookup`]). A resolver never builds an envelope.
//!
//! **What the queries check, and what they trust (ADR 0014).** What
//! [`NameResolver::resolve_site`] binds is never `exact` by itself: `queries::admit` demotes its
//! `Exact` and `Overloads` to `possible`. Twelve methods are trusted, since the queries cannot
//! re-derive a language's rules, so `exact` and `complete=true` are exactly as sound as these:
//! - [`NameResolver::prove`]: its hit is admitted as `exact` (in a definition, in a references
//!   scan, and as a chain edge of an implementations answer). The queries check only that it is
//!   a declaration of the tables declaring the site's name; `admit` (and, for implementations,
//!   `header_proof`) drops any other.
//! - [`NameResolver::reach`] and [`NameResolver::may_use`]: what a references scan leaves out, so
//!   a wrong one drops a real use from an answer that may then say `complete`.
//! - [`NameResolver::implicit_uses`]: whether `complete` is withdrawn for uses without the name.
//! - [`NameResolver::heirs`]: which files of other languages withdraw it for the same.
//! - [`NameResolver::facts`]: whether `complete` is withdrawn for members a generator adds, or for
//!   a target that generated code may use (`queries::generators`).
//! - [`NameResolver::generators`]: which files of other languages count as using a generator.
//! - [`NameResolver::same_parameters`]: an override the implementations query (LSP-03) admits as
//!   `exact` when its type is.
//! - [`NameResolver::opens_class_body`] and [`NameResolver::type_uses`] (its
//!   [`TypeUses::supertype_clause`], [`TypeUses::declared_names`] and [`TypeUses::opens_brace`]):
//!   what an implementations answer leaves out of its superset (a creation with no class body, a
//!   use plainly outside every supertype clause or in a found type's header, the local classes of
//!   a file), so a wrong one drops a real implementation from an answer that may then say
//!   `complete`.
//! - [`NameResolver::in_type_header`]: whether a site's proof is taken for a chain edge of an
//!   implementations answer (and so may make a type `exact`).
//! - [`NameResolver::imports_naming`]: what a references scan for a type reads in imports, so a
//!   wrong one drops a real use. A file of a language with no resolver has no import read, which
//!   is sound only because its facts are [`FileFacts::UNKNOWN`]: its [`Generator::Unknown`]
//!   withholds `complete` from every references and implementations answer of the view (pinned by
//!   `queries::tests::should_withhold_complete_from_every_answer_when_a_file_s_language_has_no_resolver`).
//!
//! [`NameResolver::imports_type`] is not trusted: it only orders `possible`.
//!
//! The `name_resolver` contract suite checks what holds whatever the language. A proof names a
//! declaration of the site's name, is deterministic, and a references scan for it keeps it. A
//! spent budget claims nothing a full one does not. An unseen target may be used implicitly, and its heirs are not known.
//! Facts depend on the summary alone. A use the summary records in a type's supertype clause is
//! read as that type's clause or as unsure (and so is a local class's, in a literal text), the
//! names a file declares include every type its summary holds and its local classes, a block a
//! literal text opens is seen (one an escape opens included), a creation with a class body is
//! never read as one without, and methods proved to take the same parameters list the same
//! parameter types. No site whose syntax shows no type header is placed in one, a file importing
//! a type or something inside it by its qualified name has that import among those naming the
//! type (and nothing but imports is named), and a file importing the type is ranked as such.
//! Whether the rules are the language's own is that language's tests' job: for Java,
//! `jfl-lang-java`'s tests and `jfl-composition`'s javac differential (`tests/definitions/`).
//!
//! **Synchronous and object-safe**: a resolver reads tables already in memory (no port of its
//! own to await), so the set is held as `dyn` by the [`crate::QueryCache`] and no query's
//! signature names a language. The scope facts a proof reads ([`SiteSyntax`]) are the indexer's,
//! fetched by the query before it asks the resolver and handed over unopened: no query reads a
//! language's scope facts or its imports' flags; it asks the resolver
//! ([`NameResolver::in_type_header`], [`NameResolver::imports_naming`],
//! [`NameResolver::imports_type`]; IDX-24).
//!
//! The `name_resolver` contract suite (`jfl_testkit::contracts::name_resolver`) checks every
//! implementation against the same cases: the testkit's by-name fake and `jfl-lang-java`'s
//! `JavaResolver`.

use core::fmt;
use std::collections::BTreeSet;

use jfl_domain::{ByteRange, DeclId, Evidence, FileSummary, Language, ReferenceSite};

use crate::library_names::LibraryNames;
use crate::queries::snapshot::{Hit, Lookup, Outcome, Subtype};
use crate::scope_facts::SiteSyntax;

/// What a file's language decides about it when the name tables are built: kept per file, so a
/// generation's update asks again only for the files that changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileFacts {
    /// The members its types may hold that its summary lacks (Java: Lombok rewrites the classes it
    /// annotates), of the whole file: what code outside the view may call on one below them.
    pub adds: Added,
    /// The same by type and by kind of member, for a lookup of one name in one type (Java: Lombok).
    pub members: AddedMembers,
    /// The source generator it uses, whose output is not in the view.
    pub generator: Generator,
    /// What code put into this file may call though the file writes neither its name nor its type's.
    pub unwritten: Unwritten,
    /// The types that code put into this file names though the file may not, by qualified name (Java: Lombok's
    /// `@Slf4j` writes `org.slf4j.LoggerFactory.getLogger(…)`). A list for each feature that has one, so that a file
    /// holds no names of its own. Only a view that declares such a type has a use of it that no file shows.
    pub writes: Vec<&'static [&'static str]>,
    /// The annotation types it declares that themselves carry a generator's annotation (Java: a
    /// `@Service` that is a `@Singleton`): a file that uses one uses the generator.
    pub composed: Vec<DeclId>,
    /// The types it declares that may pass a generator's annotation on to a type below them, which the generator then
    /// takes for annotated itself (Java: `@Inherited`): every one of those with a generator's annotation on or in
    /// them, but for what is known to pass on none.
    pub passes_on: Vec<DeclId>,
    /// Whether it may have a library put an interface on an object at run time, whose calls then reach the object's methods of
    /// the same names, `private` and static ones too (Java: Groovy's `ProxyGenerator`): any method may then be
    /// called with neither its name nor its type written.
    pub makes_proxies: bool,
    /// What it says of a tool that changes the classes of other files.
    pub changes: ClassChange,
}

/// What a file of an indexed language says of a tool, besides those known as a [`Generator`], that changes classes while they
/// are compiled ([`crate::class_tools`]). In order, so of several the greatest stands for all.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClassChange {
    /// Nothing.
    #[default]
    None,
    /// It adds to the classes of others by an aspect, if a compiler of aspects compiles it (Java: AspectJ's
    /// `@DeclareParents`, or a syntax error, which AspectJ's own syntax is to Java's parser).
    Aspect,
    /// It is written for a plugin of the compiler that may change any class (Java: Manifold).
    Plugin,
}

/// What a generator's code may call of a type it was not told of by name, since the source has the
/// type inferred or a setting outside it names one (Java: Lombok's `@Cleanup var r = open()` closes
/// whatever `open` returns).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Unwritten {
    /// Any method that can be called with no argument.
    pub no_arguments: bool,
    /// Any static method, and the type it is in.
    pub statics: bool,
    /// Anything: a feature of the generator that the language does not know.
    pub anything: bool,
}

/// The members that a generator may add to a file's own types, which no summary holds. In order, so of several
/// the greatest stands for all.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Added {
    /// None.
    #[default]
    None,
    /// Some, but no method that is called on an object (Java: a constructor, a `log` field).
    Others,
    /// Those a class has for each of its fields, with at most one argument, and `equals`, `hashCode` and
    /// `toString`.
    Accessors,
    /// Any method.
    Any,
}

/// The members that code put into a file may have added to its own types, which no summary holds, type by type: the most
/// that may be there, whether the generator runs or not. A lookup of a member that may be one says "outside the index".
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum AddedMembers {
    /// None: the file uses no generator that adds one.
    #[default]
    None,
    /// To these types alone, sorted, each once. As far as the generator's settings say no more.
    To(Vec<(DeclId, AddedTo)>),
    /// Any, to any type of the file.
    Unknown,
}

/// What a type may have been given ([`AddedMembers::To`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddedTo {
    /// No member of a kind that is not here.
    Kinds {
        /// A logger: a field of one of the names that the generator's settings give it.
        logger: bool,
        /// Constructors.
        constructors: bool,
        /// Methods, of any name.
        methods: bool,
        /// Methods that read or set its fields, and how they may be named after them.
        accessors: Accessors,
        /// The methods that every object has, one that they need beside them, and a field to keep a result in.
        object: bool,
        /// No member, but another access for the fields that are written with none: narrower or wider.
        access: bool,
    },
    /// Any member.
    Any,
}

/// How a generator may name the methods that read or set a type's fields, the widest last.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Accessors {
    /// It writes none.
    #[default]
    None,
    /// By the language's custom (Java: `getName`, `isName`, `setName`).
    Custom,
    /// As the file or a setting asks for, by the field's name alone or by a part of it too.
    Styled,
}

/// What a file says about the code a build generates from it (Java: by annotation processors).
///
/// In the order of how far that code goes, so of several the greatest stands for all.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Generator {
    /// It uses no generator its language knows.
    #[default]
    None,
    /// The code generated from it uses only what this file declares (a benchmark harness calls the
    /// annotated methods), and the constants of the enums it names (a harness runs each of them).
    Own,
    /// The code generated from it may also use the members of the types it names (an injected
    /// constructor's parameters, a builder's supertype).
    Named,
    /// And those of the types their members write, and so on: a mapper maps a bean's beans.
    Beans,
    /// No resolver reads its language, so what it uses is not known: no references or
    /// implementations answer of the view is `complete`.
    Unknown,
}

/// A generator a language knows by name ([`NameResolver::generators`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KnownGenerator {
    /// The dotted name.
    pub name: &'static str,
    /// What its code may use.
    pub uses: Generator,
    /// Whether an annotation of it on a type may count for one below ([`NameResolver::pass_on_none`]).
    pub passes_on: bool,
}

impl FileFacts {
    /// What a file of a language with no resolver is taken to be, so that every answer of its
    /// view is less complete, never more.
    pub const UNKNOWN: Self = Self {
        adds: Added::Any,
        members: AddedMembers::Unknown,
        generator: Generator::Unknown,
        unwritten: Unwritten {
            no_arguments: true,
            statics: true,
            anything: true,
        },
        writes: Vec::new(),
        composed: Vec::new(),
        passes_on: Vec::new(),
        makes_proxies: true,
        changes: ClassChange::None,
    };
}

/// Where the uses of a target can be, by its language's access rules alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    /// Any file of the view.
    View,
    /// Only the target's own file (Java: a `private` member, JLS 6.6.1).
    File,
    /// Only files of the target's package (Java: package-private access, JLS 6.6.1).
    Package,
}

/// Where a use of a type's name stands, by its file's code alone ([`TypeUses::supertype_clause`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Clause {
    /// Plainly in no supertype clause: the implementations query leaves the use out.
    No,
    /// In the supertype clause of the type whose name spans this range.
    Of(ByteRange),
    /// The code does not show it plainly: the use stays a candidate.
    Unsure,
}

/// One file's code, read once, for the implementations query's pass over the classes a summary
/// leaves out (local classes, IDX-07): built by [`NameResolver::type_uses`], then asked once per
/// use of a found type's name, so a file is lexed once however many uses it has.
pub trait TypeUses: Send {
    /// Where the use of a type name starting at byte `start` stands ([`Clause`]).
    fn supertype_clause(&self, start: usize) -> Clause;

    /// The name of every type the file declares, local ones included; `None` when the code does
    /// not show them plainly (Java: a Unicode escape may spell one).
    fn declared_names(&self) -> Option<Vec<ByteRange>>;

    /// Whether the code between bytes `from` and `to` opens a block (Java: a `{`). When the code
    /// does not show it plainly, it says yes: a Java file with a Unicode escape in its code opens
    /// a block everywhere (`\u007b` is a brace once decoded).
    fn opens_brace(&self, from: usize, to: usize) -> bool;
}

/// What [`NameResolver::prove`] finds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Proof {
    /// The declaration.
    pub hit: Hit,
    /// What it rests on. What that is worth, the view says ([`Snapshot::unconfirmed`](crate::queries::snapshot::Snapshot::unconfirmed)).
    pub evidence: Evidence,
}

/// Ends what an answer says of a hit that is not known to override the method that was asked.
pub const OVERRIDE_NOT_PROVED: &str = "; the override is not proved";

/// What [`NameResolver::accessed`] finds: the declaration that generated code makes a member from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Accessed {
    /// The declaration: Lombok's getter's field.
    pub field: Hit,
    /// What the member is, in words, for the answer's reason.
    pub how: String,
    /// What the type of the value before the call rests on.
    pub evidence: Evidence,
}

/// What [`NameResolver::accessors`] finds: how the calls that only lead to a declaration are written.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AccessorNames {
    /// Whether it may have any, by what its own file writes. Which it has, and what calls them, is known of a view that is read
    /// whole: until then `members` may lack one.
    pub possible: bool,
    /// Each generated member that reads or sets it. None: no call leads to it.
    pub members: Vec<Accessor>,
    /// The simple names of the types that have the members, where they are known: a file that names none of them is not
    /// looked at. It may call one all the same, on a value that another file gives its type.
    pub owners: Option<BTreeSet<String>>,
}

/// A generated member that reads or sets a declaration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Accessor {
    /// Its name.
    pub name: String,
    /// How many arguments it takes.
    pub arity: u8,
    /// Where it can be called.
    pub reach: Reach,
}

/// What [`NameResolver::of_value`] finds: the members of the value's type that may be meant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OfValue {
    /// The members, never none.
    pub hits: Vec<Hit>,
    /// Whether a type above that is not read, or a generator, may have another.
    pub outside: bool,
    /// What the type of the value rests on.
    pub evidence: Evidence,
}

/// What [`NameResolver::heirs`] finds.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Heirs {
    /// The types.
    pub types: Vec<Hit>,
    /// Whether an interface's caller can only reach the target where a language lets a method of its access
    /// implement an interface's, which Java does not (Java: a class's method that is not `public`).
    pub closed: bool,
}

/// One language's name resolution. Every method is a pure function of its arguments: a lookup
/// that spends the [`Lookup`]'s budget, or a reading of a file's text.
pub trait NameResolver: Send + Sync + fmt::Debug {
    /// The language whose names it resolves.
    fn language(&self) -> Language;

    /// What the language decides about the file `summary` summarises ([`FileFacts`]).
    fn facts(&self, summary: &FileSummary) -> FileFacts;

    /// The dotted names (Java: packages) by which a file uses each generator the language knows, with
    /// what its code may use. A file of another language that writes every segment of one may run it
    /// too, on declarations that no summary holds.
    fn generators(&self) -> &'static [(&'static str, Generator)];

    /// Those of [`NameResolver::generators`] by whose annotations a type says nothing of one below it
    /// ([`FileFacts::passes_on`]).
    fn pass_on_none(&self) -> &'static [&'static str];

    /// Whether [`NameResolver::prove`] could prove each of `sites`, which are in `file`, whose text is `text`, by
    /// its shape and the tables: a filter before the indexer's parse, never evidence. One answer a site, in their order.
    /// `lookup`'s budget and deadline are for all of them together: the sites left when it is spent are said to be
    /// provable, since their proofs say what was cut and a site left out here says nothing.
    ///
    /// Without a `target`, a site that [`NameResolver::accessed`] or [`NameResolver::of_value`] may say something of counts too.
    ///
    /// With a `target`, whose uses are asked for, a site may be left out that is proved another declaration's: that
    /// tells the query no use of the target, and may cost a parse. So may a use of the target whose value has its type
    /// written in another file.
    fn provable(
        &self,
        lookup: &Lookup<'_>,
        file: u32,
        sites: &[ReferenceSite],
        text: &str,
        target: Option<Hit>,
    ) -> Vec<bool>;

    /// What the name at `site` of `file` binds to by the language's scope rules, which rank
    /// candidates: the queries admit an `Exact` or `Overloads` from here only as `possible`
    /// (`queries::admit`). At most `cap` candidates of an unknown receiver are listed.
    fn resolve_site(
        &self,
        lookup: &Lookup<'_>,
        file: u32,
        text: &str,
        site: &ReferenceSite,
        cap: usize,
    ) -> Outcome;

    /// Whether the use at `site` of `file`, whose text is `text`, may be of one of the candidates of `outcome`, which
    /// [`NameResolver::resolve_site`] gave for it. Only `false` says anything, and only where a type that no file of the
    /// view declares may hold the name: by `libraries` it does, or no candidate can take what the use passes. The
    /// likely definition alone asks it. What lists a name's uses does not: a use left out there for a wrong `false`
    /// would be lost.
    ///
    /// Nothing but this and [`NameResolver::of_value`] is given `libraries`, so no proof rests on a cached JAR.
    fn may_fit(
        &self,
        _lookup: &Lookup<'_>,
        _libraries: &LibraryNames,
        (_file, _text): (u32, &str),
        _site: &ReferenceSite,
        _outcome: &Outcome,
    ) -> bool {
        true
    }

    /// The binary names of the types that `summary`'s file imports and whose members its own types may inherit or use by
    /// a bare name: what is looked for in the cached JARs. One that the view declares may be among them.
    fn library_types(&self, _summary: &FileSummary) -> Vec<String> {
        Vec::new()
    }

    /// The declaration `site` of `file` binds to, proved from the syntax tree around it
    /// (`syntax`) and the tables; `None` when it is not proved. What the queries answer `exact`.
    fn prove(
        &self,
        lookup: &Lookup<'_>,
        file: u32,
        site: &ReferenceSite,
        syntax: &SiteSyntax,
    ) -> Option<Proof>;

    /// What the member that `site` of `file` calls is made from, where the member itself is generated and written nowhere:
    /// asked where [`NameResolver::prove`] proves nothing. The site does not bind to it, so it is only ever `possible`.
    fn accessed(
        &self,
        _lookup: &Lookup<'_>,
        _file: u32,
        _site: &ReferenceSite,
        _syntax: &SiteSyntax,
    ) -> Option<Accessed> {
        None
    }

    /// The members that the name at `site` of `file`, whose text is `text`, may be, where the type of the value before it is
    /// proved and the member is not: asked where [`NameResolver::prove`] and [`NameResolver::accessed`] say nothing, and only
    /// ever `possible`. As in [`NameResolver::may_fit`], `libraries` may withhold them and proves nothing.
    fn of_value(
        &self,
        _lookup: &Lookup<'_>,
        _libraries: &LibraryNames,
        (_file, _text): (u32, &str),
        _site: &ReferenceSite,
        _syntax: &SiteSyntax,
    ) -> Option<OfValue> {
        None
    }

    /// How the calls are written that [`NameResolver::accessed`] may lead to `target` from.
    fn accessors(&self, _lookup: &Lookup<'_>, _target: Hit) -> AccessorNames {
        AccessorNames::default()
    }

    /// What the generated member is made from that implements or overrides `method` in `class`, a type below the method's: its own, or one that
    /// it inherits. Like [`NameResolver::accessed`], only ever `possible`: the declaration found is no method.
    fn implemented_by(&self, _lookup: &Lookup<'_>, _class: Hit, _method: Hit) -> Option<Accessed> {
        None
    }

    /// For each of `sites`, calls in `file`, whose text is `text`, whether [`NameResolver::accessed`] may lead from it to
    /// `target`: asked before the file is parsed, so only `false` says anything. As in [`NameResolver::provable`], all is `true`
    /// where `lookup` is cut.
    fn may_lead(
        &self,
        _lookup: &Lookup<'_>,
        _file: u32,
        sites: &[ReferenceSite],
        _text: &str,
        _target: Hit,
    ) -> Vec<bool> {
        vec![false; sites.len()]
    }

    /// Where the uses of `target` can be ([`Reach`]).
    fn reach(&self, lookup: &Lookup<'_>, target: Hit) -> Reach;

    /// Whether `site` may use `target` as far as its shape and argument count tell, with no name
    /// resolution: `false` only when the language cannot bind it there.
    fn may_use(&self, lookup: &Lookup<'_>, target: Hit, site: &ReferenceSite) -> bool;

    /// Whether `target` may be used without its name being written (an implicit call), which no
    /// list of sites can hold.
    fn implicit_uses(&self, lookup: &Lookup<'_>, target: Hit) -> bool;

    /// The types through which a type of another language may inherit `target` and so have it used
    /// without its name (Java: a method called through another supertype of a Kotlin class): the file
    /// that declares such a type names one of these. Empty when nothing can; `None` when not all are known.
    fn heirs(&self, lookup: &Lookup<'_>, target: Hit) -> Option<Heirs>;

    /// Whether `written`, a name in the supertype clause of `below`, is proved to name a type that no generator of
    /// the view writes: one of the view, or one of the platform (Java: the JDK's). `false` for every doubt.
    fn names_a_known_type(&self, lookup: &Lookup<'_>, below: Subtype, written: &str) -> bool;

    /// Whether the qualified name or call starting at byte `start` of `text` has `this` as its
    /// receiver.
    fn receiver_is_this(&self, text: &str, start: usize) -> bool;

    /// The ranges within `range` of `text` that spell the identifier `name` (outside comments).
    fn identifiers(&self, text: &str, range: ByteRange, name: &str) -> Vec<ByteRange>;

    /// The words of a documentation comment (`comment`, markers included), as hover shows them.
    fn documentation(&self, comment: &str) -> String;

    /// Whether the instance creation whose type name ends at byte `name_end` of `text` opens a
    /// class body (an anonymous class): `Some(false)` only when its text plainly opens none, so
    /// the implementations query leaves it out; `None` when it cannot tell.
    fn opens_class_body(&self, text: &str, name_end: usize) -> Option<bool>;

    /// `text`'s code, read once for the uses of type names in it ([`TypeUses`]).
    fn type_uses(&self, text: &str) -> Box<dyn TypeUses>;

    /// Whether methods `a` and `b` are proved to take the same parameter types, so that one
    /// overrides the other; `false` when it is not proved.
    fn same_parameters(&self, lookup: &Lookup<'_>, a: Hit, b: Hit) -> bool;

    /// Whether the site whose scope facts are `syntax` stands in the header of the type whose
    /// name spans `header` (its supertype clauses, IDX-24), so that the implementations query may
    /// take its proof for a chain edge; `false` when the facts do not show it, or are another
    /// language's.
    fn in_type_header(&self, syntax: &SiteSyntax, header: ByteRange) -> bool;

    /// The ranges of `summary`'s file where its imports may name a type called `name` where no
    /// reference site does, one for each time (Java: a segment before the last of a single-type,
    /// on-demand or static import, javac binding each qualifier), each searched by its text
    /// ([`NameResolver::identifiers`]) for the name. A references scan for a type reads these besides
    /// the reference sites (IDX-24).
    fn imports_naming(&self, summary: &FileSummary, name: &str) -> Vec<ByteRange>;

    /// Whether `summary`'s file imports the type whose qualified name is `declaring`'s first, a
    /// type around it (the rest, innermost first), something inside one of them, or every type
    /// of their `package` on demand: a references answer ranks such a file's candidates nearer
    /// (LSP-07's proximity). Only an order, never a filter.
    fn imports_type(&self, summary: &FileSummary, declaring: &[String], package: &str) -> bool;
}

/// The resolvers of every language the view indexes: what the queries hold.
pub trait NameResolvers: Send + Sync + fmt::Debug {
    /// `language`'s resolver, `None` when none is wired.
    fn resolver(&self, language: Language) -> Option<&dyn NameResolver>;

    /// [`NameResolver::facts`] by the resolver of `summary`'s language; [`FileFacts::UNKNOWN`]
    /// when none is wired.
    fn facts(&self, summary: &FileSummary) -> FileFacts {
        self.resolver(summary.language())
            .map_or(FileFacts::UNKNOWN, |r| r.facts(summary))
    }

    /// [`NameResolver::library_types`] by the resolver of `summary`'s language.
    fn library_types(&self, summary: &FileSummary) -> Vec<String> {
        self.resolver(summary.language())
            .map_or_else(Vec::new, |r| r.library_types(summary))
    }

    /// [`NameResolver::generators`] of every language that has a resolver.
    fn generators(&self) -> Vec<KnownGenerator> {
        let rules = Language::ALL.into_iter().filter_map(|l| self.resolver(l));
        rules
            .flat_map(|rules| {
                let known = rules.generators().iter();
                known.map(|&(name, uses)| KnownGenerator {
                    name,
                    uses,
                    passes_on: !rules.pass_on_none().contains(&name),
                })
            })
            .collect()
    }
}

/// One resolver is the set of its one language.
///
/// Pinned by: `resolver::tests::should_route_a_language_to_its_resolver_when_one_resolver_is_the_set`.
impl<R: NameResolver> NameResolvers for R {
    fn resolver(&self, language: Language) -> Option<&dyn NameResolver> {
        (language == self.language()).then_some(self as &dyn NameResolver)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jfl_domain::SummaryBuilder;

    /// A Java resolver that only says what a file is.
    #[derive(Debug)]
    struct Facts;

    impl NameResolver for Facts {
        fn language(&self) -> Language {
            Language::Java
        }

        fn facts(&self, _: &FileSummary) -> FileFacts {
            FileFacts {
                adds: Added::None,
                members: AddedMembers::None,
                generator: Generator::Own,
                unwritten: Unwritten::default(),
                writes: Vec::new(),
                composed: Vec::new(),
                passes_on: Vec::new(),
                makes_proxies: false,
                changes: ClassChange::None,
            }
        }

        fn generators(&self) -> &'static [(&'static str, Generator)] {
            &[("bench", Generator::Own)]
        }

        fn pass_on_none(&self) -> &'static [&'static str] {
            &["bench"]
        }

        fn provable(
            &self,
            _: &Lookup<'_>,
            _: u32,
            sites: &[ReferenceSite],
            _: &str,
            _: Option<Hit>,
        ) -> Vec<bool> {
            vec![false; sites.len()]
        }

        fn names_a_known_type(&self, _: &Lookup<'_>, _: Subtype, _: &str) -> bool {
            false
        }

        fn resolve_site(
            &self,
            _: &Lookup<'_>,
            _: u32,
            _: &str,
            _: &ReferenceSite,
            _: usize,
        ) -> Outcome {
            Outcome::Unknown
        }

        fn prove(
            &self,
            _: &Lookup<'_>,
            _: u32,
            _: &ReferenceSite,
            _: &SiteSyntax,
        ) -> Option<Proof> {
            None
        }

        fn reach(&self, _: &Lookup<'_>, _: Hit) -> Reach {
            Reach::View
        }

        fn may_use(&self, _: &Lookup<'_>, _: Hit, _: &ReferenceSite) -> bool {
            true
        }

        fn implicit_uses(&self, _: &Lookup<'_>, _: Hit) -> bool {
            true
        }

        fn heirs(&self, _: &Lookup<'_>, _: Hit) -> Option<Heirs> {
            None
        }

        fn receiver_is_this(&self, _: &str, _: usize) -> bool {
            false
        }

        fn identifiers(&self, _: &str, _: ByteRange, _: &str) -> Vec<ByteRange> {
            Vec::new()
        }

        fn documentation(&self, comment: &str) -> String {
            comment.to_owned()
        }

        fn opens_class_body(&self, _: &str, _: usize) -> Option<bool> {
            None
        }

        fn type_uses(&self, _: &str) -> Box<dyn TypeUses> {
            Box::new(Unsure)
        }

        fn same_parameters(&self, _: &Lookup<'_>, _: Hit, _: Hit) -> bool {
            false
        }

        fn in_type_header(&self, _: &SiteSyntax, _: ByteRange) -> bool {
            false
        }

        fn imports_naming(&self, _: &FileSummary, _: &str) -> Vec<ByteRange> {
            Vec::new()
        }

        fn imports_type(&self, _: &FileSummary, _: &[String], _: &str) -> bool {
            false
        }
    }

    /// A reading that shows nothing plainly.
    struct Unsure;

    impl TypeUses for Unsure {
        fn supertype_clause(&self, _: usize) -> Clause {
            Clause::Unsure
        }

        fn declared_names(&self) -> Option<Vec<ByteRange>> {
            None
        }

        fn opens_brace(&self, _: usize, _: usize) -> bool {
            true
        }
    }

    #[test]
    fn should_route_a_language_to_its_resolver_when_one_resolver_is_the_set() {
        // given
        let set = Facts;
        let summary = SummaryBuilder::new(Language::Java).finish();
        // when
        let facts = NameResolvers::facts(&set, &summary);
        // then
        assert_eq!(
            facts,
            FileFacts {
                adds: Added::None,
                members: AddedMembers::None,
                generator: Generator::Own,
                unwritten: Unwritten::default(),
                writes: Vec::new(),
                composed: Vec::new(),
                passes_on: Vec::new(),
                makes_proxies: false,
                changes: ClassChange::None,
            }
        );
        let known = KnownGenerator {
            name: "bench",
            uses: Generator::Own,
            passes_on: false,
        };
        assert_eq!(NameResolvers::generators(&set), [known]);
        assert!(Language::ALL.iter().all(|language| {
            set.resolver(*language)
                .is_some_and(|r| r.language() == *language)
                == (*language == Language::Java)
        }));
    }
}
