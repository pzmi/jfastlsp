//! The names a file of another JVM language holds (IDX-34): such a file is read as text, never
//! parsed, and asked one question, whether it could name a Java declaration. [`read_names`] makes the
//! file's [`OtherNames`] from its bytes; [`OtherNames::mention`] answers for one [`NamedTarget`]:
//! [`Mention::No`], [`Mention::Named`] or [`Mention::May`]. An answer that says `complete` may leave a
//! `No` out and lists each place of a `Named` ([`places`]), so every doubt here falls on `May`
//! (ADR 0014).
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

use std::borrow::Cow;
use std::cell::OnceCell;
use std::collections::HashMap;
use std::ops::Range;

use jfl_domain::{
    ByteOffset, ByteRange, DeclKind, Digest, KeyHasher, RaisedBy, SyntaxInputs, SyntaxKey,
};

use crate::class_tools::{self, ToolSigns};
use crate::groovy_comments;
use crate::kotlin_comments::comments;
use crate::languages::Reading;
use crate::supertypes::Header;
use crate::syntax_indexer::{MAX_SOURCE_BYTES, strip_bom};

/// The card that last changed what [`read_names`] makes of the same bytes, an input of [`names_key`].
const NAMES_VERSION: RaisedBy = RaisedBy::card("PREC-22");

/// The bit of a name's count that says one of its places gives it another name ([`Renames`]).
const RENAMED: u32 = 1 << 31;

/// The bit that says one of its places may be in a type's header, for a supertype or for the type's own name
/// ([`Header`]): a file that declares `Mid` gives a Java class below it `Mid`'s methods.
const HEADER: u32 = 1 << 30;

/// The bit that says one of its places may be where the file declares a type of that name ([`Header`]) or names its own
/// class ([`class_names`]).
const DECLARED: u32 = 1 << 29;

/// The bit that says one of its places may be outside the file's comments, told in Kotlin alone ([`comments`]).
const IN_CODE: u32 = 1 << 28;

/// The bit that says one of its places is seen to be a supertype's ([`Header::extends`]), and in no comment.
const EXTENDED: u32 = 1 << 27;

/// The bit that says one of its places is seen to be the name of a method with a body ([`Header::defines`]), and in no
/// comment.
const DEFINED: u32 = 1 << 26;

/// What of a name's count is no part of the number.
const BITS: u32 = RENAMED | HEADER | DECLARED | IN_CODE | EXTENDED | DEFINED;

/// Whether a file could name a target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mention {
    /// It does not.
    No,
    /// It holds a name the language could reach the target by, and every use it makes of the target
    /// is at one of them ([`places`]).
    Named,
    /// It cannot be told from the names: the file may use the target where no such name is.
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
    /// Whether the file may put an interface on an object at run time, whose calls then reach the object's
    /// methods of the same names ([`FORWARDERS`], [`makes_a_proxy`]).
    forwards: bool,
    /// Whether a `$` that ends a name is there, and whether any character is not ASCII: a name of such alone (`$`,
    /// `高`) is no name here.
    dollar: bool,
    beyond_ascii: bool,
    /// Whether an escape or a reference (`\u00f6`, `&#246;`) may spell a character of a name: then no part of one
    /// need be there.
    spelled: bool,
    /// The names with other characters, whole and sorted ([`odd_names`]).
    odd: Box<[Box<str>]>,
    /// The names, end to end.
    text: Box<str>,
    /// Where each name ends in `text`.
    ends: Box<[u32]>,
    /// How many places hold each name, with [`RENAMED`], [`HEADER`], [`DECLARED`], [`IN_CODE`], [`EXTENDED`] and [`DEFINED`].
    counts: Box<[u32]>,
    /// Whether the file may name its class where the name is not told ([`class_names`]).
    any_class: bool,
    /// The packages that a `package` of the file may name ([`packages_of`]), end to end with a space after each.
    packages: Option<Box<str>>,
    /// What it says of tools that change classes ([`class_tools::signs`]).
    tools: ToolSigns,
}

/// The words by which Groovy makes an object answer to an interface its class does not implement: a proxy
/// whose methods call the object's own of the same names, `private` and `static` ones too.
/// `new Thread(Fac.make() as Runnable)` runs `Base.run()` and names neither `Base` nor `run`; a trait,
/// also one of a library, does the same (`as T`, `asType(T)`, `withTraits(T)`). Each was run on 3.0.24,
/// 5.0.8 and 5.1.3, where a cast and a typed variable are refused. The word `as` of an import or in a string
/// counts too: every doubt does, and only a comment's does not ([`outside_comments`]). So do the words of [`PROXY_MAKERS`].
///
/// Pinned by: `jfl-composition`'s
/// `tests/definitions/lent.rs::should_count_a_groovy_file_when_it_may_put_an_interface_on_an_object`.
const FORWARDERS: [&str; 2] = ["as", "asType"];

/// The names by which any language of the JVM has Groovy's library make such a proxy: its two classes that make one, the
/// methods of theirs that take the object (an instance of either may come from another file), and the two static methods that call
/// them. Each was run on 3.0.24 and 5.0.0, from Groovy and from Java. A library that makes one inside itself (Groovy's own
/// `MockFor`), and a proxy made by reflection, are premises (plan §2.1).
const PROXY_MAKERS: [&str; 7] = [
    "ProxyGenerator",
    "ProxyGeneratorAdapter",
    "delegatingProxy",
    "getAsType",
    "instantiateDelegate",
    "instantiateDelegateWithBaseClass",
    "withTraits",
];

/// Whether `name` is one of the words that [`makes_a_proxy`] asks for: a caller with many names asks each once.
///
/// Pinned by: `tests::should_know_each_word_when_a_proxy_is_asked_for`.
pub const fn is_proxy_word(name: &[u8]) -> bool {
    matches!(
        name,
        b"ProxyGenerator"
            | b"ProxyGeneratorAdapter"
            | b"delegatingProxy"
            | b"getAsType"
            | b"instantiateDelegate"
            | b"instantiateDelegateWithBaseClass"
            | b"withTraits"
            | b"asType"
            | b"groovy"
    )
}

/// Whether a file of a language with no coercion of its own may have Groovy's library put an interface on an object, by the
/// names that it `holds`: one of [`PROXY_MAKERS`], or `asType` in a file that writes `groovy`, as one does that names a class
/// of `org.codehaus.groovy.runtime` with it. Alone that name is common, and says nothing.
///
/// Pinned by: `jfl-composition`'s
/// `tests/definitions/lent.rs::should_count_a_file_when_it_may_have_groovy_s_library_put_an_interface_on_an_object`.
pub fn makes_a_proxy(holds: impl Fn(&str) -> bool) -> bool {
    PROXY_MAKERS.iter().any(|word| holds(word)) || (holds("asType") && holds("groovy"))
}

/// The names of some types, to ask many files whether they could name any of them
/// ([`OtherNames::mention_any`]).
#[derive(Debug, Default)]
pub struct TypeNames<'a> {
    /// Those a name of a file can equal, sorted, each once, with whether a type that is not `private`
    /// has it.
    names: Vec<(&'a str, bool)>,
    /// The lengths of the names, each once: what a run that starts with a digit may end with.
    lengths: Vec<usize>,
    all: Reachable,
    /// Those with a character that no name of a file has: any file may hold one.
    odd: Reachable,
    /// Those that Clojure may write otherwise ([`munged`]).
    munged: Reachable,
}

/// Whether there are types a language reaches ([`Reading::reaches_private`]).
#[derive(Debug, Default, Clone, Copy)]
struct Reachable {
    any: bool,
    /// One of them is not `private`.
    open: bool,
}

impl Reachable {
    const fn add(&mut self, private: bool) {
        self.any = true;
        self.open |= !private;
    }

    const fn by(self, reading: Reading) -> bool {
        self.open || (self.any && reading.reaches_private())
    }
}

impl<'a> TypeNames<'a> {
    /// The names of `types`, each with whether it is `private`.
    #[must_use]
    pub fn new(types: impl IntoIterator<Item = (&'a str, bool)>) -> Self {
        let mut made = Self::default();
        for (name, private) in types {
            made.all.add(private);
            if name.is_empty() || !name.bytes().all(is_name_byte) {
                made.odd.add(private);
                continue;
            }
            if munged(name) {
                made.munged.add(private);
            }
            made.names.push((name, !private));
        }
        // Of two of a name the one that is not `private` comes first, and stays.
        made.names
            .sort_unstable_by(|(a, open_a), (b, open_b)| a.cmp(b).then(open_b.cmp(open_a)));
        made.names.dedup_by_key(|(name, _)| *name);
        made.lengths = made.names.iter().map(|(name, _)| name.len()).collect();
        made.lengths.sort_unstable();
        made.lengths.dedup();
        made
    }

    /// Whether a type that `reading` reaches has `name`.
    #[must_use]
    pub fn has(&self, name: &str, reading: Reading) -> bool {
        self.names
            .binary_search_by(|(n, _)| (*n).cmp(name))
            .ok()
            .and_then(|at| self.names.get(at))
            .is_some_and(|(_, open)| *open || reading.reaches_private())
    }
}

/// The names a language could write for a target.
struct Forms<'a> {
    /// As they are.
    exact: [Option<&'a str>; 2],
    /// Without regard to ASCII case.
    any_case: Vec<String>,
}

impl<'a> Forms<'a> {
    fn of(reading: Reading, target: &NamedTarget<'a>) -> Self {
        let NamedTarget { name, kind, .. } = *target;
        let mut forms = Self {
            exact: [Some(name).filter(|name| !name.is_empty()), None],
            any_case: Vec::new(),
        };
        if !is_method(kind) {
            return forms;
        }
        for prefix in ["get", "set", "is"] {
            let Some(rest) = name.strip_prefix(prefix).filter(|rest| !rest.is_empty()) else {
                continue;
            };
            forms.any_case.push(rest.to_owned());
            if prefix == "set" {
                forms.any_case.push(format!("is{rest}"));
            }
        }
        // `def dispatch foo(…)` calls the superclass's `_foo` from the `foo` it generates.
        if reading == Reading::Xtend {
            forms.exact[1] = name.strip_prefix('_').filter(|rest| !rest.is_empty());
        }
        forms
    }

    /// Where in `name` one of the forms starts: at its start, or at the end of a run that starts with a
    /// digit (`0until`).
    fn start_in(&self, name: &str) -> Option<usize> {
        let number = name.as_bytes().first().is_some_and(u8::is_ascii_digit);
        let at = |form: &str| {
            name.len()
                .checked_sub(form.len())
                .filter(|at| *at == 0 || number)
        };
        let exact = self
            .exact
            .iter()
            .flatten()
            .filter_map(|form| at(form).filter(|at| name.get(*at..) == Some(form)));
        let any_case = self.any_case.iter().filter_map(|form| {
            at(form).filter(|at| {
                name.get(*at..)
                    .is_some_and(|end| end.eq_ignore_ascii_case(form))
            })
        });
        exact.chain(any_case).min()
    }
}

/// A component's accessor and an annotation's element are called as methods.
pub(crate) const fn is_method(kind: DeclKind) -> bool {
    matches!(
        kind,
        DeclKind::Method | DeclKind::RecordComponent | DeclKind::AnnotationElement
    )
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
        Reading::Jsp
        | Reading::AspectJ
        | Reading::BeanShell
        | Reading::Jte
        | Reading::Maven
        | Reading::PluginService => &[],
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
pub(crate) const fn is_name_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// Every name of `text` that has another character than [`each_name`]'s, whole: a run of letters of any language,
/// of any character beyond ASCII, and what stands between two backquotes of a line. Many are no name: the most that a
/// name could be there counts, since a backquote in a literal may turn inside and outside about. What starts in a
/// comment does not.
///
/// Pinned by: `other_names::tests::should_keep_a_name_whole_when_it_has_another_character`.
fn odd_names<'t>(
    reading: Reading,
    text: &'t str,
    commented: impl Fn(usize) -> bool,
) -> Box<[Box<str>]> {
    let mut odd: Vec<&'t str> = Vec::new();
    let mut add = |name: &'t str, at: usize| {
        if !name.bytes().all(is_name_byte) && !commented(at) {
            // A digit starts no name, `$` a template's and a letter after `\\` may be of an escape.
            let bare = name.trim_start_matches(|c: char| c.is_ascii_digit() || c == '$');
            let after_escape = name.get(1..).filter(|_| {
                let before = at.checked_sub(1).and_then(|at| text.as_bytes().get(at));
                before == Some(&b'\\')
            });
            [Some(name), Some(bare), after_escape]
        } else {
            [None; 3]
        }
        .into_iter()
        .flatten()
        .filter(|name| !name.is_empty() && !name.bytes().all(is_name_byte))
        .for_each(|name| odd.push(name));
    };
    let mark = |c: char| c == '_' || c == '$';
    let runs: [&dyn Fn(char) -> bool; 2] = [&|c| c.is_alphanumeric() || mark(c), &|c| {
        c.is_ascii_alphanumeric() || !c.is_ascii() || mark(c)
    }];
    for is_part in runs {
        let mut at = 0_usize;
        for run in text.split_inclusive(|c: char| !is_part(c)) {
            let name = run.trim_end_matches(|c: char| !is_part(c));
            // `"a${b}"` holds no name `a$`.
            let name = if run.ends_with('{') {
                name.trim_end_matches('$')
            } else {
                name
            };
            // Kotlin has a `$` in a name only between backquotes.
            if reading != Reading::Kotlin || !name.is_ascii() {
                add(name, at);
            }
            at = at.saturating_add(run.len());
        }
    }
    let mut start = 0_usize;
    for line in text.split_inclusive('\n') {
        let mut at = start;
        let mut parts = line.split('`').enumerate().peekable();
        while let Some((nth, part)) = parts.next() {
            // The JVM lets no class have the others in its name.
            let forbidden = |c: char| ".;[]/<>:\\".contains(c);
            if nth > 0 && parts.peek().is_some() && !part.contains(forbidden) {
                add(part, at);
            }
            at = at.saturating_add(part.len()).saturating_add(1);
        }
        start = start.saturating_add(line.len());
    }
    odd.sort_unstable();
    odd.dedup();
    odd.into_iter().map(Box::from).collect()
}

/// Whether the `$` at `at` starts neither `$name` nor `${`.
fn ends_a_name(text: &str, at: usize) -> bool {
    let next = at.checked_add(1).and_then(|next| text.as_bytes().get(next));
    next.is_none_or(|&byte| !is_name_byte(byte) && byte != b'{')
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
    if bytes.len() > MAX_SOURCE_BYTES {
        return OtherNames::hidden(reading);
    }
    let tools = class_tools::signs(reading, bytes);
    let text = core::str::from_utf8(bytes).ok();
    let Some(text) = text.filter(|text| !reading.tells_tools_only() && !hides(reading, text))
    else {
        return OtherNames {
            tools,
            ..OtherNames::hidden(reading)
        };
    };
    let mut names: Vec<(Cow<'_, str>, u32)> = Vec::new();
    let header = Header::new(reading, text);
    let mut delegates = false;
    let comments = if reading == Reading::Kotlin {
        comments(text).unwrap_or_default()
    } else {
        Vec::new()
    };
    let commented = |at: usize| holds(&comments, at);
    // A Groovy file's, read when a word is there whose place matters.
    let groovy = OnceCell::new();
    let in_groovy_s = |at: usize| {
        reading == Reading::Groovy
            && holds(groovy.get_or_init(|| groovy_comments::comments(text)), at)
    };
    // `@file:JvmName("T")` names the class that a Kotlin file's functions are in.
    let classes = if reading == Reading::Kotlin {
        class_names(text, commented)
    } else {
        Some(Vec::new())
    };
    let names_a_class = |at: usize| {
        let named = classes.as_deref().unwrap_or_default();
        named.binary_search(&at).is_ok()
    };
    let mut renames = Renames::new(reading, text);
    each_name(reading, text, |at, name| {
        delegates |= name == "by" && header.may_delegate(at);
        let mut bits = 0;
        if renames.after(at.saturating_add(name.len())) && !in_groovy_s(at) {
            bits |= RENAMED | HEADER;
        }
        if header.may_name(at) {
            bits |= HEADER;
        }
        if header.may_declare(at, &name) || names_a_class(at) {
            bits |= HEADER | DECLARED;
        }
        if !commented(at) {
            bits |= IN_CODE;
            let end = at.saturating_add(name.len());
            if header.extends(at, end) && !in_groovy_s(at) {
                bits |= EXTENDED;
            }
            if header.defines(at, end) && !in_groovy_s(at) {
                bits |= DEFINED;
            }
        }
        names.push((name, bits));
    });
    names.sort_unstable_by(|(a, _), (b, _)| order(a, b));
    let mut kept = String::new();
    let mut ends = Vec::new();
    let mut counts = Vec::new();
    for same in names.chunk_by(|(a, _), (b, _)| a == b) {
        let Some((name, _)) = same.first() else {
            continue;
        };
        kept.push_str(name);
        let (Ok(end), Ok(count)) = (u32::try_from(kept.len()), u32::try_from(same.len())) else {
            return OtherNames::hidden(reading);
        };
        ends.push(end);
        // No file has that many: `MAX_SOURCE_BYTES`.
        counts.push(same.iter().fold(count, |sum, (_, bits)| sum | bits));
    }
    let mut names = OtherNames {
        reading,
        // An aspect may use every target whatever it names; its names tell what it declares.
        hidden: reading == Reading::AspectJ,
        sets_any: false,
        uses_any: false,
        forwards: false,
        dollar: text.match_indices('$').any(|(at, _)| ends_a_name(text, at)),
        beyond_ascii: !text.is_ascii()
            && text
                .char_indices()
                .any(|(at, c)| !c.is_ascii() && !commented(at)),
        odd: odd_names(reading, text, commented),
        // Kotlin has no escape outside its literals.
        spelled: reading != Reading::Kotlin && (text.contains("\\u") || text.contains('&')),
        text: kept.into_boxed_str(),
        ends: ends.into_boxed_slice(),
        counts: counts.into_boxed_slice(),
        any_class: classes.is_none(),
        packages: packages_of(reading, text),
        tools,
    };
    names.sets_any = reading == Reading::Jsp
        && names.has("setProperty")
        && (text.contains('*') || text.contains("&#"));
    names.uses_any = generators(reading).iter().any(|word| names.has(word))
        || (reading == Reading::Gsp && GRAILS_GENERATORS.iter().any(|word| names.has(word)));
    names.forwards = makes_a_proxy(|word| names.has(word))
        || (matches!(reading, Reading::Groovy | Reading::Gsp)
            && FORWARDERS.iter().any(|word| names.has(word)));
    if reading == Reading::Groovy && (names.uses_any || names.forwards) {
        (names.uses_any, names.forwards) = outside_comments(text, in_groovy_s);
    }
    // Another name for a type, or members generated from one, need no header that names it.
    if names.may_alias() || names.uses_any || delegates {
        for count in &mut names.counts {
            *count |= HEADER;
        }
    }
    names
}

/// Whether one of `comments`, in order, holds the place `at`.
fn holds(comments: &[Range<usize>], at: usize) -> bool {
    let next = comments.partition_point(|comment| comment.end <= at);
    comments
        .get(next)
        .is_some_and(|comment| comment.contains(&at))
}

/// Whether `text`, a Groovy file, has code generated that uses members it does not name ([`generators`]), and whether it may
/// put an interface on an object ([`FORWARDERS`], [`PROXY_MAKERS`]): by the words outside its comments. A word in a
/// string counts: one may be a class's name or a method's (`o.'asType'(T)`), or code to be.
///
/// Pinned by: `other_names::tests::should_pass_over_a_word_only_when_it_is_in_a_comment_of_a_groovy_file`.
fn outside_comments(text: &str, commented: impl Fn(usize) -> bool) -> (bool, bool) {
    let (mut uses_any, mut forwards) = (false, false);
    each_name(Reading::Groovy, text, |at, name| {
        if commented(at) {
            return;
        }
        // As [`OtherNames::has`] finds one.
        let number = name.starts_with(|c: char| c.is_ascii_digit());
        let is = |word: &&str| name == *word || (number && name.ends_with(word));
        uses_any |= GROOVY_GENERATORS.iter().any(is);
        forwards |= FORWARDERS.iter().chain(&PROXY_MAKERS).any(is);
    });
    (uses_any, forwards)
}

/// The places of `text`, a file of `reading` after a dropped byte-order mark, that hold a name the
/// language could reach `target` by, in no order: as many as [`OtherNames::places`] counts, or `most`.
///
/// Pinned by: `other_names::tests::should_place_every_name_it_counts_when_a_file_names_the_target`.
#[must_use]
pub fn places(
    reading: Reading,
    text: &str,
    target: &NamedTarget<'_>,
    most: usize,
) -> Vec<ByteRange> {
    let forms = Forms::of(reading, target);
    let mut found = Vec::new();
    each_name(reading, text, |at, name| {
        if found.len() >= most {
            return;
        }
        let range = forms.start_in(&name).and_then(|start| {
            let end = u32::try_from(at.checked_add(name.len())?).ok()?;
            let start = u32::try_from(at.checked_add(start)?).ok()?;
            ByteRange::new(ByteOffset::new(start), ByteOffset::new(end)).ok()
        });
        found.extend(range);
    });
    found
}

/// Gives `found` every name of `text` and where it starts: each run of name bytes; the rest of one after
/// a backslash and a letter (`"\nfoo()"` holds `nfoo` as it is written, and `foo` as code made of the
/// string would); and each Clojure symbol with a `-`, as the Java name it calls (`(.foo-bar b)` calls
/// `foo_bar`), with and without the `-` of a field's access (`.-foo`). A name is as long as its text.
fn each_name<'t>(reading: Reading, text: &'t str, mut found: impl FnMut(usize, Cow<'t, str>)) {
    let bytes = text.as_bytes();
    let escaped = |at: usize| at.checked_sub(1).and_then(|at| bytes.get(at)) == Some(&b'\\');
    let rest = |name: &'t str| name.get(1..).filter(|rest| !rest.is_empty());
    for run in runs(text) {
        let at = run.as_ptr().addr().saturating_sub(text.as_ptr().addr());
        found(at, Cow::Borrowed(run));
        if escaped(at)
            && let Some(rest) = rest(run)
        {
            found(at.saturating_add(1), Cow::Borrowed(rest));
        }
    }
    if reading != Reading::Clojure {
        return;
    }
    let mut at = 0_usize;
    for symbol in text.split(|c: char| !(c == '-' || c == '_' || c.is_ascii_alphanumeric())) {
        let start = at;
        // Each separator is one character of the text: the next symbol starts after it.
        at = at.saturating_add(symbol.len());
        at = at.saturating_add(
            text.get(at..)
                .and_then(|rest| rest.chars().next())
                .map_or(0, char::len_utf8),
        );
        let field = symbol.trim_start_matches('-');
        let after_escape = if escaped(start) { rest(symbol) } else { None };
        let mut seen = None;
        for name in [Some(symbol), Some(field), after_escape]
            .into_iter()
            .flatten()
        {
            if name.contains('-') && seen != Some(name) {
                let skipped = symbol.len().saturating_sub(name.len());
                found(
                    start.saturating_add(skipped),
                    Cow::Owned(name.replace('-', "_")),
                );
            }
            seen = Some(name);
        }
    }
}

/// The packages that the file may be of, by what stands behind each `package` of its text, a comment's too, with a
/// space after each: its own is one of them, or it has none. `None` where that is not told: in a language whose
/// packages may be written in parts, and behind a comment, an escape or a character that no name here has.
///
/// Pinned by: `other_names::tests::should_see_a_declaration_only_when_the_file_writes_the_type_and_its_package`.
fn packages_of(reading: Reading, text: &str) -> Option<Box<str>> {
    if !matches!(
        reading,
        Reading::Kotlin | Reading::Groovy | Reading::AspectJ
    ) {
        return None;
    }
    // Kotlin reads an escape only in a literal.
    let escapes = |text: &str| reading != Reading::Kotlin && text.contains("\\u");
    let in_name = |c: char| c == '.' || c == '`' || c == '_' || c.is_ascii_alphanumeric();
    let doubt = |c: char| matches!(c, '/' | '\\' | '$' | '.' | '`') || !c.is_ascii();
    let first = behind_comments(text).unwrap_or("");
    let mut packages = String::new();
    for (at, word) in text.match_indices("package") {
        let rest = text.get(at.saturating_add(word.len())..)?;
        let behind = rest.trim_start();
        // `packages`, `package-info`
        if rest.len() == behind.len() && !rest.starts_with(doubt) {
            continue;
        }
        let end = behind.find(|c| !in_name(c)).unwrap_or(behind.len());
        let (name, after) = behind.split_at_checked(end)?;
        if name.is_empty() && !after.starts_with(doubt) {
            continue;
        }
        let next = behind_comments(after)?;
        if name.is_empty()
            || name.starts_with('.')
            || name.ends_with('.')
            || next.starts_with(doubt)
        {
            return None;
        }
        packages.extend(name.chars().filter(|c| *c != '`'));
        packages.push(' ');
        // The file has one clause. With nothing but comments before it, this is the one, and what follows is
        // another's, as Java in a test's string.
        let clause = text.get(..text.len().checked_sub(next.len())?)?;
        if text.len().checked_sub(first.len()) == Some(at) && !escapes(clause) {
            return Some(packages.into_boxed_str());
        }
    }
    (!escapes(text)).then(|| packages.into_boxed_str())
}

/// Where `text`, a Kotlin file's, names the class that its functions are in (`@file:JvmName("T")`), in order; `None` when
/// it may do so by anything but a plain string beside the annotation: a constant, two strings, a template, an escape, or
/// the annotation by another name. The annotation is read wherever it stands outside the comments, on a function too.
/// One by a name that another file gives it (`typealias`) is not seen.
///
/// Pinned by: `other_names::tests::should_take_a_file_to_declare_any_name_when_its_class_s_is_not_told`.
fn class_names(text: &str, commented: impl Fn(usize) -> bool) -> Option<Vec<usize>> {
    const WORD: &str = "JvmName";
    let in_name = |c: char| c == '_' || c.is_alphanumeric();
    let mut found = Vec::new();
    for (at, _) in text.match_indices(WORD) {
        let before = text.get(..at)?;
        let after = text.get(at.saturating_add(WORD.len())..)?;
        if before.ends_with(in_name) || after.starts_with(in_name) || commented(at) {
            continue;
        }
        let next = behind_comments(after.strip_prefix('`').unwrap_or(after))?;
        if let Some(argument) = next.strip_prefix('(') {
            found.push(text.len().checked_sub(plain_string(argument)?.len())?);
            continue;
        }
        let package = before.strip_suffix("kotlin.jvm.")?;
        let renamed = next
            .strip_prefix("as")
            .is_some_and(|behind| !behind.starts_with(in_name));
        if !package.trim_end().ends_with("import") || renamed {
            return None;
        }
    }
    Some(found)
}

/// `argument`, what stands behind an annotation's `(`, from inside its string on, when up to the `)` it is one string of
/// Kotlin with no template and no escape, by its parameter's name or not.
fn plain_string(argument: &str) -> Option<&str> {
    let mut rest = behind_comments(argument)?;
    if let Some(named) = rest.strip_prefix("name") {
        rest = behind_comments(behind_comments(named)?.strip_prefix('=')?)?;
    }
    let quotes = if rest.starts_with("\"\"\"") {
        "\"\"\""
    } else {
        "\""
    };
    let inside = rest.strip_prefix(quotes)?;
    let (string, after) = inside.split_once(quotes)?;
    let after = behind_comments(after)?;
    let after = after
        .strip_prefix(',')
        .map_or(Some(after), behind_comments)?;
    (!string.contains(['\\', '$', '\n', '\r']) && after.starts_with(')')).then_some(inside)
}

/// `text` from the first that is neither white space nor a comment; `None` where a comment's end is not told: it holds
/// another's start, which Kotlin nests and Groovy does not, or has none.
fn behind_comments(text: &str) -> Option<&str> {
    let mut rest = text.trim_start();
    loop {
        rest = if let Some(line) = rest.strip_prefix("//") {
            line.split_once(['\n', '\r']).map_or("", |(_, next)| next)
        } else if let Some(comment) = rest.strip_prefix("/*") {
            let (inside, next) = comment.split_once("*/")?;
            if inside.contains("/*") {
                return None;
            }
            next
        } else {
            return Some(rest);
        }
        .trim_start();
    }
}

/// Finds the names of `text` whose file gives what they name another name, as an import does: Kotlin's,
/// Groovy's and Scala 3's `import j.Bean.foo as bar`, Scala 2's `{foo => bar}`. The uses are then where the
/// other name is. A cast to a type and a Scala function of one parameter look the same and count too.
///
/// It remembers where comments and lines end, so that asked of every name of a text it reads the text
/// a fixed number of times, whatever is in it. Pinned by:
/// `other_names::tests::should_read_a_large_file_in_linear_time_when_every_name_stands_before_a_comment`.
struct Renames<'t> {
    text: &'t str,
    /// Whether the language has such an import.
    any: bool,
    /// The end of the last line looked for, from where it was looked for.
    line: (usize, usize),
    /// What was found from each comment on.
    from: HashMap<usize, bool>,
}

impl<'t> Renames<'t> {
    fn new(reading: Reading, text: &'t str) -> Self {
        Self {
            text,
            any: matches!(
                reading,
                Reading::Kotlin | Reading::Groovy | Reading::Gsp | Reading::Scala
            ),
            line: (0, 0),
            from: HashMap::new(),
        }
    }

    /// Whether the name that ends at `at` is given another.
    fn after(&mut self, at: usize) -> bool {
        if !self.any {
            return false;
        }
        let mut comments = Vec::new();
        let found = self.walk(at, &mut comments);
        self.from.extend(comments.into_iter().map(|at| (at, found)));
        found
    }

    /// [`Self::after`], with the start of each comment on the way in `comments`.
    fn walk(&mut self, mut at: usize, comments: &mut Vec<usize>) -> bool {
        let text = self.text;
        loop {
            let Some(rest) = text.get(at..) else {
                return true;
            };
            let after = rest.trim_start_matches(|c: char| c.is_whitespace() || c == '`');
            at = at.saturating_add(rest.len().saturating_sub(after.len()));
            if after.starts_with("//") || after.starts_with("/*") {
                if let Some(found) = self.from.get(&at) {
                    return *found;
                }
                comments.push(at);
            }
            if after.starts_with("//") {
                at = self.line_end(at);
            } else if let Some(comment) = after.strip_prefix("/*") {
                // One comment inside another ends at different places by language.
                let mut marks = comment.match_indices(['*', '/']).filter(|(mark, _)| {
                    let mark = comment.get(*mark..).unwrap_or("");
                    mark.starts_with("*/") || mark.starts_with("/*")
                });
                match marks.next() {
                    Some((mark, "*")) => at = at.saturating_add(mark).saturating_add(4),
                    _ => return true,
                }
            } else if let Some(next) = after.strip_prefix('\\') {
                if !next.starts_with(['\n', '\r']) {
                    return unicode_escape(after.as_bytes()).is_some();
                }
                at = at.saturating_add(1);
            } else {
                return after.starts_with("=>")
                    || after.starts_with('\u{21D2}')
                    || after.strip_prefix("as").is_some_and(|next| {
                        !next
                            .bytes()
                            .next()
                            .is_some_and(|b| is_name_byte(b) || b == b'?')
                    });
            }
        }
    }

    /// Where the line that holds `at` ends.
    fn line_end(&mut self, at: usize) -> usize {
        let (from, end) = self.line;
        if !(from..end).contains(&at) {
            let rest = self.text.get(at..).unwrap_or("");
            let end = at.saturating_add(rest.find(['\n', '\r']).unwrap_or(rest.len()));
            self.line = (at, end);
        }
        self.line.1
    }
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
/// - A backslash: [`is_plain_escape`], and one before a letter where [`keeps_backslashes`]. Kotlin has no escape outside its literals, where no name is.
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
                .any(|(at, _)| !is_plain_escape(reading, text.as_bytes(), at)))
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

/// Whether no literal of the language loses a backslash before a letter or a `_`, but for the escapes that
/// [`is_plain_escape`] knows, so that `\p` hides no name: `"fo\oo"` is refused, or it is the text `fo\oo`, and never
/// `foo`. Each printable character after a backslash was given to the language's own reader, in each kind of its
/// literals: a quoted string of Groovy (3.0.24) and of BeanShell (2.0b6) refuses the others, and a slashy or a
/// dollar-slashy string keeps them. After a placeholder Groovy 3.0.24 drops the text from there to the backslash
/// (`"${1}fo\poo"` is `1poo`): what is left begins at the letter, a name that is found. **A premise:** other releases of Groovy, not tried, do the same. Of the other
/// languages nothing is known here, Groovy's server pages included: such a backslash may hide a name there.
const fn keeps_backslashes(reading: Reading) -> bool {
    matches!(reading, Reading::Groovy | Reading::BeanShell)
}

/// Whether the backslash at `at` is known to spell no part of a name: one of the escapes that stand
/// for no name's character, a regular expression's class or an escaped punctuation mark (in a slashy
/// string they stand for themselves), a `\uXXXX` of a plain character that is no name's, or a line
/// continuation after a character that is no name's; and any other letter where [`keeps_backslashes`]. A digit
/// (octal), a letter beyond ASCII and the end of the file are not known.
fn is_plain_escape(reading: Reading, bytes: &[u8], at: usize) -> bool {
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
        Some(b'_' | b'a'..=b'z' | b'A'..=b'Z') => keeps_backslashes(reading),
        None => false,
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
            forwards: false,
            dollar: true,
            beyond_ascii: true,
            odd: Box::default(),
            spelled: true,
            text: Box::default(),
            ends: Box::default(),
            counts: Box::default(),
            any_class: false,
            packages: None,
            tools: ToolSigns::UNKNOWN,
        }
    }

    /// What it says of tools that change classes.
    #[must_use]
    pub const fn tools(&self) -> ToolSigns {
        self.tools
    }

    /// The language it was read as.
    #[must_use]
    pub const fn reading(&self) -> Reading {
        self.reading
    }

    /// How many distinct names it holds, and the bytes they take.
    #[must_use]
    pub fn size(&self) -> (usize, usize) {
        let numbers = size_of_val(&*self.ends)
            .saturating_add(size_of_val(&*self.counts))
            .saturating_add(self.packages.as_ref().map_or(0, |packages| packages.len()));
        (self.ends.len(), self.text.len().saturating_add(numbers))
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

    /// The names with a character that is no name's here (`Höhe`, `高`, `` `-` ``, `A$B`), whole, once each; not all of
    /// them when it [`hides`](Self::hides) some.
    pub(crate) fn odd(&self) -> impl Iterator<Item = &str> {
        self.odd.iter().map(|name| &**name)
    }

    /// Whether the file may hold such a name that is not among them.
    pub(crate) const fn hides(&self) -> bool {
        self.hidden || self.spelled
    }

    /// Whether the file may declare an annotation type, or another name for one: by the word that a language has
    /// for it (`annotation class`, `@interface`, `typealias`).
    pub(crate) fn may_declare_an_annotation(&self) -> bool {
        self.has("annotation")
            || self.has("typealias")
            // Kotlin's `interface` is no annotation type.
            || (self.reading != Reading::Kotlin && self.has("interface"))
    }

    /// Whether the file may hold `name` whole: a name with other characters (`Höhe`, `A$B`) is here in
    /// parts, so one with all of them may, and with a character of the kind that parts them.
    pub(crate) fn may_hold(&self, name: &str) -> bool {
        let mut parts = name
            .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .filter(|part| !part.is_empty())
            .peekable();
        self.hidden
            || (self.spelled && name.bytes().any(|byte| !is_name_byte(byte)))
            || ((self.beyond_ascii || name.is_ascii())
                && (self.dollar || parts.peek().is_some() || !name.contains('$'))
                && parts.all(|part| self.has(part)))
    }

    /// Every name the file holds that may be outside its comments, once each.
    pub(crate) fn words(&self) -> impl Iterator<Item = &str> {
        self.words_with(IN_CODE)
    }

    fn words_with(&self, bit: u32) -> impl Iterator<Item = &str> {
        let held = self.counts.iter().enumerate();
        held.filter(move |(_, count)| *count & bit != 0)
            .filter_map(|(at, _)| self.name(at))
    }

    /// Each of them that may be in a type's header.
    pub(crate) fn in_headers(&self) -> impl Iterator<Item = &str> {
        self.words_with(HEADER)
    }

    /// Each of them by which the file may declare a type; a Groovy script's class has its file's name instead.
    pub(crate) fn declared(&self) -> impl Iterator<Item = &str> {
        self.words_with(DECLARED)
    }

    /// Whether the file holds `name`, on its own or at the end of a run that starts with a digit.
    pub(crate) fn has(&self, name: &str) -> bool {
        self.name(self.first_not(|n| order(n, name).is_lt())) == Some(name)
            || self.numbers().any(|n| n.ends_with(name))
    }

    /// Which of the names, sorted, one of `forms` is found in.
    fn found(&self, forms: &Forms<'_>) -> Vec<usize> {
        let mut found: Vec<usize> = (0..self.ends.len())
            .map_while(|at| self.name(at).map(|name| (at, name)))
            .take_while(|(_, name)| name.as_bytes().first().is_some_and(u8::is_ascii_digit))
            .filter(|(_, name)| forms.start_in(name).is_some())
            .map(|(at, _)| at)
            .collect();
        let any_case = forms.any_case.iter().map(String::as_str);
        for form in forms.exact.iter().flatten().copied().chain(any_case) {
            let first = self.first_not(|name| folded(name, form).is_lt());
            found.extend(
                (first..self.ends.len())
                    .map_while(|at| self.name(at).map(|name| (at, name)))
                    .take_while(|(_, name)| name.eq_ignore_ascii_case(form))
                    .filter(|(_, name)| forms.start_in(name).is_some())
                    .map(|(at, _)| at),
            );
        }
        found.sort_unstable();
        found.dedup();
        found
    }

    /// How many places of the file hold a name the language could reach `target` by ([`places`] finds
    /// them), whatever [`Self::mention`] says of the rest of it.
    #[must_use]
    pub fn places(&self, target: &NamedTarget<'_>) -> u32 {
        if self.hidden || (target.private && !self.reading.reaches_private()) {
            return 0;
        }
        self.found(&Forms::of(self.reading, target))
            .into_iter()
            .filter_map(|at| self.counts.get(at))
            .fold(0, |sum, count| sum.saturating_add(count & !BITS))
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
        // Groovy's proxy calls `private` methods too, whichever language asked for it.
        let forwarded = is_method(kind) && self.forwards;
        if private && !forwarded && !self.reading.reaches_private() {
            return Mention::No;
        }
        let may = self.hidden
            || name.is_empty()
            || !name.bytes().all(is_name_byte)
            || forwarded
            || (is_method(kind) && self.calls_unnamed(name))
            // `b.dim = [1, 2]` calls `Dim(int, int)`.
            || (kind == DeclKind::Constructor
                && matches!(self.reading, Reading::Groovy | Reading::Gsp))
            || (self.reading == Reading::Clojure && munged(name))
            || (self.uses_any && !kind.is_type());
        if may {
            return Mention::May;
        }
        let found = self.found(&Forms::of(self.reading, target));
        let renamed = || {
            found
                .iter()
                .filter_map(|at| self.counts.get(*at))
                .any(|count| count & RENAMED != 0)
        };
        let constructor = kind == DeclKind::Constructor;
        if found.is_empty() {
            Mention::No
        } else if renamed()
            || ((constructor || kind.is_type()) && self.may_alias())
            // A subclass calls it so.
            || (constructor && self.has("super"))
        {
            Mention::May
        } else {
            Mention::Named
        }
    }

    /// Whether the file could name one of `types` where it may declare it or have it for a supertype ([`Header`]), and otherwise as
    /// [`Self::mention`] says of each: the file is read once, however many there are.
    ///
    /// A name at the end of a run that starts with a digit counts wherever it is.
    ///
    /// Pinned by: `other_names::tests::should_say_of_many_types_what_it_says_of_each_when_a_file_is_asked_once`.
    #[must_use]
    pub fn mention_any(&self, types: &TypeNames<'_>) -> bool {
        let reading = self.reading;
        if (self.hidden && types.all.by(reading))
            || types.odd.by(reading)
            || (reading == Reading::Clojure && types.munged.by(reading))
        {
            return true;
        }
        let ends_with_one = |number: &str| {
            types.lengths.iter().any(|len| {
                let end = number.len().checked_sub(*len);
                end.and_then(|at| number.get(at..))
                    .is_some_and(|end| types.has(end, reading))
            })
        };
        if self.numbers().any(ends_with_one) {
            return true;
        }
        let in_header = |at: usize| self.counts.get(at).is_some_and(|count| count & HEADER != 0);
        // The side that has fewer is gone through, the other searched.
        if self.ends.len() < types.names.len() {
            return (0..self.ends.len())
                .filter(|at| in_header(*at))
                .filter_map(|at| self.name(at))
                .any(|name| types.has(name, reading));
        }
        types.names.iter().any(|&(name, open)| {
            (open || reading.reaches_private()) && {
                let at = self.first_not(|n| order(n, name).is_lt());
                self.name(at) == Some(name) && in_header(at)
            }
        })
    }

    /// Whether the file is seen to extend a type named as one of `types` ([`Header::extends`]): evidence, where
    /// [`Self::mention_any`] says that it could. So no doubt counts here, nor a language whose headers are not read.
    ///
    /// Pinned by: `other_names::tests::should_see_a_type_extended_only_when_its_name_is_where_a_supertype_is`.
    #[must_use]
    pub fn extends_any(&self, types: &TypeNames<'_>) -> bool {
        self.words_with(EXTENDED)
            .any(|name| types.has(name, self.reading))
    }

    /// Whether the file is seen to declare a method `name` with a body ([`Header::defines`]), whatever its parameters.
    ///
    /// Pinned by: `other_names::tests::should_see_a_method_defined_only_when_its_body_is_in_no_comment`.
    #[must_use]
    pub fn defines(&self, name: &str) -> bool {
        let at = self.first_not(|n| order(n, name).is_lt());
        let bits = self.counts.get(at).copied().unwrap_or_default();
        self.name(at) == Some(name) && bits & DEFINED != 0
    }

    /// Whether the file is seen to declare the top-level type `name` of `package`, `by_file` when its own name makes one of
    /// that name: where the name is, there may be a declaration ([`Header::may_declare`]), and a `package` of the
    /// file names the package or, where that is not told, the file holds each word of its name. A word that it may write
    /// otherwise is passed over, and so is the type's name when the file may name its class elsewhere. A file that could not be read as names is taken to declare every type.
    ///
    /// Pinned by: `other_names::tests::should_see_a_declaration_only_when_the_file_writes_the_type_and_its_package`.
    pub(crate) fn declares(&self, package: &str, name: &str, by_file: bool) -> bool {
        let clojure = self.reading == Reading::Clojure;
        let written =
            |word: &str| word.bytes().all(is_name_byte) && !(clojure && word.contains('_'));
        let declared = || {
            let at = self.first_not(|n| order(n, name).is_lt());
            self.name(at) == Some(name)
                && self
                    .counts
                    .get(at)
                    .is_some_and(|count| count & DECLARED != 0)
        };
        let inside = || match &self.packages {
            Some(packages) => packages.split(' ').any(|told| told == package),
            None => package
                .split('.')
                .filter(|word| written(word))
                .all(|word| self.has(word)),
        };
        // With no names kept, it may hold any.
        (self.hidden && self.ends.is_empty())
            || (by_file || self.any_class || !written(name) || declared()) && inside()
    }

    /// Whether a type the file names may have another name for the view: `typealias D = Dim` lets
    /// another file call the constructor as `D(3, 4)`, and that file has no name of ours.
    fn may_alias(&self) -> bool {
        match self.reading {
            Reading::Kotlin => self.has("typealias"),
            Reading::Scala => self.has("type") || self.has("export"),
            _ => false,
        }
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
    fn should_know_each_word_when_a_proxy_is_asked_for() {
        // given: every word asked for, with each answer to `asType`
        let asked = std::cell::RefCell::new(Vec::new());
        // when
        for as_type in [false, true] {
            let found = makes_a_proxy(|word| {
                asked.borrow_mut().push(word.to_owned());
                as_type && word == "asType"
            });
            assert!(!found);
        }
        let asked = asked.into_inner();
        // then
        assert!(asked.iter().any(|word| word == "groovy"));
        assert_eq!(
            asked.iter().find(|word| !is_proxy_word(word.as_bytes())),
            None
        );
        assert!(!is_proxy_word(b"asTypes") && !is_proxy_word(b"as"));
    }

    #[test]
    fn should_say_of_many_types_what_it_says_of_each_when_a_file_is_asked_once() {
        // given: every shape of a name, alone and with others, `private` or not
        let shapes = ["Dim", "dim", "Is_LT_One", "Größe", "", "D", "In"];
        let all = [
            Reading::Kotlin,
            Reading::Groovy,
            Reading::Gsp,
            Reading::Scala,
            Reading::Clojure,
            Reading::Xtend,
            Reading::Jsp,
            Reading::AspectJ,
            Reading::BeanShell,
            Reading::Jte,
        ];
        let texts = [
            "",
            "Dim",
            "0untilDim 1In",
            "a b c dim e f g h i",
            "DDim",
            "\\u0061",
            "a, Dim b In",
        ];
        for reading in all {
            for text in texts {
                let file = names(reading, text);
                for mask in 0..1_u32 << shapes.len() {
                    for private in [0, u32::MAX, 0b101_0101] {
                        // but for a language that tells a supertype's place, where only `, Dim` is one
                        let told =
                            matches!(reading, Reading::Kotlin | Reading::Groovy | Reading::Jte);
                        let types: Vec<(&str, bool)> = (0..)
                            .zip(shapes)
                            .filter(|(i, _)| mask >> i & 1 == 1)
                            .map(|(i, name)| (name, private >> i & 1 == 1))
                            .collect();
                        // when
                        let once = file.mention_any(&TypeNames::new(types.iter().copied()));
                        // then
                        let each = types.iter().any(|&(name, private)| {
                            let kind = DeclKind::Class;
                            let plain = !name.is_empty() && name.bytes().all(is_name_byte);
                            if told && !file.is_hidden() && plain && !text.starts_with('0') {
                                return name == "Dim"
                                    && !(private && !reading.reaches_private())
                                    && text.contains(", Dim");
                            }
                            file.mention(&NamedTarget {
                                name,
                                kind,
                                private,
                            }) != Mention::No
                        });
                        assert_eq!(once, each, "{reading:?} {text:?} {types:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn should_see_a_declaration_only_when_the_file_writes_the_type_and_its_package() {
        // given
        for (reading, text, want) in [
            (Reading::Kotlin, "package a.b\nclass T", true),
            (
                Reading::Kotlin,
                "package a.`b`\nopen class /* c */ `T`",
                true,
            ),
            (
                Reading::Kotlin,
                "@file:JvmName(\"T\")\npackage a.b\nfun f() = 1",
                true,
            ),
            (Reading::Groovy, "package a.b\ntrait T {}", true),
            (Reading::Scala, "package a\npackage b\nobject T", true),
            (Reading::Clojure, "(ns a.b)\n(deftype T [])", true),
            // another package, and a name that is a supertype, an annotation, or only used
            (Reading::Kotlin, "package a.c\nclass T", false),
            (Reading::Kotlin, "package a.b.c\nclass T", false),
            (Reading::Kotlin, "package b.a\nimport a.b.X\nclass T", false),
            (Reading::Kotlin, "import a.b.X\nclass T", false),
            (
                Reading::Groovy,
                "// of a package-info, packages\npackage a.c\nclass T { a.b.X x }",
                false,
            ),
            (
                Reading::Kotlin,
                "// the package here\npackage  a.b;\nclass T",
                true,
            ),
            // Java in a string, behind the file's own package, and where that is not told to be the first
            (
                Reading::Groovy,
                "/* c */\npackage a.c\nf('''package a.b; class T {}''')",
                false,
            ),
            (
                Reading::Groovy,
                "f('package a.c')\npackage a.b\nclass T {}",
                true,
            ),
            (
                Reading::Groovy,
                "@Grab('package a.c')\npackage a.b\nclass T {}",
                true,
            ),
            // an escape counts only up to the end of the first clause
            (
                Reading::Groovy,
                "package a.c\nclass T { def s = '\\u0020 a.b' }",
                false,
            ),
            (
                Reading::Groovy,
                "/* \\u0020 */ package a.c\nclass T { def s = 'a.b' }",
                true,
            ),
            (
                Reading::Groovy,
                "package a.c /* \\u0020 */\nclass T { def s = 'a.b' }",
                true,
            ),
            (
                Reading::Groovy,
                "class K {}\npackage a.c\nclass T { def s = '\\u0020 a.b' }",
                true,
            ),
            // a package that is not told: a comment or a space in its name
            (Reading::Kotlin, "package /* c */ a.b\nclass T", true),
            (Reading::Kotlin, "package a/* c */.b\nclass T", true),
            (Reading::Kotlin, "package a // c\n/* d */ .b\nclass T", true),
            (
                Reading::Kotlin,
                "package a /* c /* d */ .b */ .b\nclass T",
                true,
            ),
            (
                Reading::Kotlin,
                "package a.c // b\n\n/** d */\nclass T",
                false,
            ),
            (Reading::Groovy, "package a\n  .b\nclass T {}", true),
            (Reading::Groovy, "package a. b\nclass T {}", true),
            (Reading::Groovy, "package \\\na.b\nclass T {}", true),
            (Reading::Kotlin, "package a.b\nclass K : T()", false),
            (
                Reading::Kotlin,
                "package a.b\n@T class K { val t = T() }",
                false,
            ),
            (Reading::Groovy, "package a.b\nclass K extends T {}", false),
            (
                Reading::Kotlin,
                "package a.b\nimport c.T\n@JvmName(\"g\") fun f() = T()",
                false,
            ),
            // a doubt where a declaration may be: comments, and a Groovy file with an escape
            (Reading::Kotlin, "package a.b\nclass // of // two\nT", true),
            (
                Reading::Groovy,
                "package a.b\ndef f() { \"\\u0020\" + T }",
                true,
            ),
            // a word written by an escape, and a character that may hide one: not told apart
            (Reading::Groovy, "package \\u0061.b\nclass T {}", true),
            (Reading::Groovy, "package a.b\nclass \\u0054 {}", true),
            (Reading::Kotlin, "package c\n// \u{202e}", true),
            // Scala's packages, one inside another, and a package object
            (
                Reading::Scala,
                "package a { package b { class `T` } }",
                true,
            ),
            (
                Reading::Scala,
                "package a\npackage object b { class T }",
                true,
            ),
            (Reading::Scala, "package a { package c { class T } }", false),
            (Reading::AspectJ, "package a.b;\npublic aspect T {}", true),
            (Reading::AspectJ, "package a.b;\naspect K { T t; }", false),
        ] {
            // when
            let says = names(reading, text).declares("a.b", "T", false);
            // then
            assert_eq!(says, want, "{text}");
        }
        // a script's class has the name of its file, and a word with a character that no name here has is passed over
        let script = names(Reading::Groovy, "package a.b\nf()");
        assert!(script.declares("a.b", "T", true));
        assert!(!script.declares("a.c", "T", true));
        assert!(script.declares("a.b", "\u{c9}", false));
        assert!(
            names(Reading::Clojure, "(ns a-b.c)\n(deftype T [])").declares("a_b.c", "T", false)
        );
    }

    #[test]
    fn should_take_a_file_to_declare_any_name_when_its_class_s_is_not_told() {
        // given
        for (text, want) in [
            // one plain string, as Kotlin lets it be written, says the name
            ("@file:JvmName(\"X\")\npackage a.b", false),
            ("@file:JvmName(name = \"X\")\npackage a.b", false),
            ("@file:JvmName(\"\"\"X\"\"\",)\npackage a.b", false),
            (
                "@file:JvmName /* c */ ( // d\n \"X\" /* e */ )\npackage a.b",
                false,
            ),
            (
                "@file:[JvmName(\"X\") JvmMultifileClass]\npackage a.b",
                false,
            ),
            ("package a.b\nimport kotlin.jvm.JvmName\nassert(1)", false),
            (
                "package a.b\n// JvmName(X)\n@JvmName(\"x\") fun f() = 1",
                false,
            ),
            (
                "package a.b\nclass MyJvmName(x: Int)\nclass JvmNames(x: Int)",
                false,
            ),
            // a string that is not the annotation's says nothing, and an annotation's says one name
            ("@file:JvmName(\"X\")\npackage a.b\nval t = \"T\"", false),
            ("@file:JvmName(\"\"\"T\"\"\")\npackage a.b", true),
            (
                "@file:JvmName(\"X\")\npackage a.b\n@JvmName(\"T\") fun f() = 1",
                true,
            ),
            // anything else does not
            ("@file:JvmName(X)\npackage a.b", true),
            ("@file:JvmName(name = X)\npackage a.b", true),
            ("@file:JvmName(\"T\" + \"cat\")\npackage a.b", true),
            ("@file:JvmName(\"T${\"z\"}\")\npackage a.b", true),
            ("@file:JvmName(\"\\u0054u\")\npackage a.b", true),
            ("@file:JvmName(\"\"\"${X}\"\"\")\npackage a.b", true),
            ("@file:`JvmName`(X)\npackage a.b", true),
            ("@file:JvmName(/* /* c */ */ \"X\")\npackage a.b", true),
            ("package a.b\nimport kotlin.jvm.JvmName as JN", true),
            ("package a.b\nimport kotlin.jvm.JvmName as\tJN", true),
            ("package a.b\nimport kotlin.jvm.JvmName as/* c */JN", true),
            ("package a.b\ntypealias JN = JvmName", true),
            // in its own package alone
            ("@file:JvmName(X)\npackage a.c", false),
        ] {
            // when
            let says = names(Reading::Kotlin, text).declares("a.b", "T", false);
            // then
            assert_eq!(says, want, "{text}");
        }
    }

    #[test]
    fn should_count_only_places_when_a_name_has_every_bit() {
        // given: `Big` is declared, in a header, in code and has another name, at three places
        let text = "import a.Big as B\nclass Big : Big()";
        let names = names(Reading::Kotlin, text);
        let bits = names.counts.iter().fold(0, |all, count| all | count);
        let target = NamedTarget {
            name: "Big",
            kind: DeclKind::Class,
            private: false,
        };
        // when
        let places = names.places(&target);
        // then
        assert_eq!(bits >> 28, 0b1111);
        assert_eq!(places, 3);
    }

    #[test]
    fn should_see_a_type_extended_only_when_its_name_is_where_a_supertype_is() {
        // given: the name where a supertype is, and where none is; and languages that do not tell the two apart
        let cases = [
            (Reading::Kotlin, "class K : a.Dim()", true),
            (Reading::Kotlin, "val d = object : Dim {}", true),
            (Reading::Groovy, "class K implements Runnable, Dim {}", true),
            (
                Reading::Kotlin,
                "import a.Dim\nfun f(d: Dim) = Dim()",
                false,
            ),
            (Reading::Kotlin, "class Dim", false),
            (Reading::Groovy, "import a.Dim\nDim d = null", false),
            (Reading::Kotlin, "// class K : Dim()\nclass K", false),
            (
                Reading::Groovy,
                "/* class K extends Dim */ class K {}",
                false,
            ),
            // another name for a type makes every name doubtful, which is no evidence
            (Reading::Kotlin, "typealias T = A\nfun f(d: Dim) = d", false),
            (Reading::Kotlin, "class K : Other()", false),
            (Reading::Scala, "class K extends Dim", false),
            (Reading::Jsp, "<%@ page import=\"a.Dim\" %>", false),
            (Reading::AspectJ, "aspect A extends Dim {}", false),
        ];
        let types = TypeNames::new([("Dim", false), ("Sub", false)]);
        for (reading, text, want) in cases {
            // when
            let extends = names(reading, text).extends_any(&types);
            // then
            assert_eq!(extends, want, "{reading:?} {text}");
        }
    }

    #[test]
    fn should_see_a_method_defined_only_when_its_body_is_in_no_comment() {
        // given: a method with a body, a call, and a body in a comment
        let cases = [
            (Reading::Kotlin, "class K { override fun dim() {} }", true),
            (Reading::Groovy, "class K { void dim() {} }", true),
            (Reading::Kotlin, "fun f() = dim()", false),
            (Reading::Kotlin, "// override fun dim() {}\nclass K", false),
            (Reading::Groovy, "/* void dim() {} */ class K {}", false),
            (Reading::Groovy, "class K { void other() {} }", false),
            (Reading::Scala, "def dim() {}", false),
        ];
        for (reading, text, want) in cases {
            // when
            let defines = names(reading, text).defines("dim");
            // then
            assert_eq!(defines, want, "{reading:?} {text}");
        }
    }

    #[test]
    fn should_take_every_name_for_a_supertype_when_the_file_may_give_a_class_one_elsewhere() {
        // given: each names `Dim` where no supertype is; what comes after lets it be one all the same
        for (reading, text, more) in [
            (
                Reading::Kotlin,
                "val d = Dim()",
                "\ntypealias T = (List<Dim>)",
            ),
            (Reading::Kotlin, "import a.Dim", " as D\nclass K : D()"),
            (
                Reading::Kotlin,
                "fun f(d: Dim) = d",
                "\nclass K(d: Runnable) : Runnable by d",
            ),
            (
                Reading::Groovy,
                "f(Dim)",
                "\nimport groovy.transform.BaseScript",
            ),
            (
                Reading::Groovy,
                "import a.Dim",
                " as D\nclass K extends D {}",
            ),
        ] {
            let types = TypeNames::new([("Dim", false)]);
            // when
            let [plain, given] = [text.to_owned(), format!("{text}{more}")]
                .map(|text| names(reading, &text).mention_any(&types));
            // then
            assert_eq!([plain, given], [false, true], "{text}{more}");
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
            (Clojure, "(.-foo-bar b)", "foo_bar", Named),
            (Clojure, "(. b (-foo))", "_foo", Named),
            (Clojure, "(eval \"\\nfoo-bar\")", "foo_bar", Named),
            (Clojure, "foo bar", "foo_bar", No),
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
    fn should_doubt_every_place_when_a_name_is_given_another_or_a_subclass_calls_a_constructor() {
        // given
        use Reading::{BeanShell, Groovy, Gsp, Kotlin, Scala, Xtend};
        let field = |name| NamedTarget {
            name,
            kind: DeclKind::Field,
            private: false,
        };
        let renamed = [
            (Kotlin, "import j.B.foo as bar"),
            (Kotlin, "import j.B.`foo`as`bar`"),
            (Kotlin, "foo() + foo; import j.B.foo /* a */ // b\n as bar"),
            (Kotlin, "import j.B.foo /* /* a */ */ as bar"),
            (Groovy, "import static j.B.foo \\\n as bar"),
            (Groovy, "import static j.B.foo\\u0020as bar"),
            (Gsp, "<%@ page import=\"j.B.foo as bar\" %>"),
            (Scala, "import j.B.{foo => bar}"),
            (Scala, "import j.B.{foo \u{21d2} bar}"),
            (Scala, "import j.B.{`foo` as bar}"),
        ];
        let plain = [
            (Kotlin, "foo as? T"),
            (Kotlin, "foo assert // as"),
            (Kotlin, "foo /* a */ + 1"),
            (Kotlin, "foo // as bar"),
            (Groovy, "\"foo\\n as\""),
            (Scala, "foo == bar"),
            (Xtend, "foo as T"),
            (BeanShell, "foo as"),
        ];
        // when
        let mention =
            |(reading, text): (Reading, &str)| names(reading, text).mention(&field("foo"));
        // then
        for case in renamed {
            assert_eq!(mention(case), Mention::May, "{case:?}");
        }
        for case in plain {
            assert_eq!(mention(case), Mention::Named, "{case:?}");
        }
        let constructor = NamedTarget {
            name: "Dim",
            kind: DeclKind::Constructor,
            private: false,
        };
        let called = names(Kotlin, "Dim(3, 4)").mention(&constructor);
        let inherited = names(Kotlin, "class D : Dim { constructor() : super(3, 4) }");
        assert_eq!(called, Mention::Named);
        assert_eq!(inherited.mention(&constructor), Mention::May);
    }

    #[test]
    fn should_read_a_large_file_in_linear_time_when_every_name_stands_before_a_comment() {
        // given: texts of 128 KiB, where a walk from each name to the end of what follows it would read
        // thousands of times as much
        let fill = |unit: &str| unit.repeat((1 << 17) / unit.len());
        for unit in [
            "a/*", "//a\n", "a//", "a/**/", "/*a*/\n", "a\\\n", "a `", "a.", "a\n.", "a\r", "a\r.",
            "a:", "a ",
        ] {
            // when: quadratic, one of them does not end within the test's time; linear, all take 4 s
            let names = names(Reading::Kotlin, &fill(unit));
            // then
            assert!(!names.is_hidden() && names.has("a"), "{unit:?}");
        }
        // and what is remembered is right: names in the comments between a name and its other one
        let text = "import j.B.foo // bar\n// baz\n /* qux */ as zap";
        let found = names(Reading::Kotlin, text);
        for name in ["foo", "bar", "baz"] {
            assert_eq!(found.mention(&method(name)), Mention::May, "{name}");
        }
        for name in ["qux", "zap"] {
            assert_eq!(found.mention(&method(name)), Mention::Named, "{name}");
        }
    }

    #[test]
    fn should_place_every_name_it_counts_when_a_file_names_the_target() {
        // given: a text, a method, and what stands at each of its places
        use Reading::{Clojure, Groovy, Kotlin, Xtend};
        let cases: [(Reading, &str, &str, &[&str]); 8] = [
            (Kotlin, "b.foo() // foo, food\n`foo`", "foo", &["foo"; 3]),
            (Kotlin, "0until foo; until", "until", &["until"; 2]),
            (
                Kotlin,
                "b.url = B.URL.getURL",
                "getURL",
                &["url", "URL", "getURL"],
            ),
            (
                Kotlin,
                "isActive; active; setActive",
                "setActive",
                &["isActive", "active", "setActive"],
            ),
            (Groovy, "'\\nfoo \\\\foo'", "foo", &["foo"; 2]),
            (Xtend, "foo(_foo)", "_foo", &["foo", "_foo"]),
            (
                Clojure,
                "\u{e9}(.foo-bar b) foo_bar .-foo-bar x-foo-bar foo bar",
                "foo_bar",
                &["foo-bar", "foo-bar", "foo_bar"],
            ),
            (Clojure, "(.-foo b)", "foo", &["foo"]),
        ];
        for (reading, text, name, want) in cases {
            // when
            let mut found = places(reading, text, &method(name), usize::MAX);
            let counted = names(reading, text).places(&method(name));
            // then
            found.sort_unstable_by_key(|range| range.start());
            let at = |n: ByteOffset| usize::try_from(n.get()).unwrap();
            let mut found: Vec<&str> = found
                .iter()
                .map(|range| &text[at(range.start())..at(range.end())])
                .collect();
            let mut want = want.to_vec();
            found.sort_unstable();
            want.sort_unstable();
            assert_eq!(found, want, "{text}");
            assert_eq!(usize::try_from(counted).unwrap(), want.len(), "{text}");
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
    fn should_pass_over_a_word_only_when_it_is_in_a_comment_of_a_groovy_file() {
        // given
        use Reading::{Groovy, Gsp, Kotlin, Scala};
        let member = |kind| NamedTarget {
            name: "zap",
            kind,
            private: false,
        };
        // a text, and whether it may use any method, and any field
        let cases = [
            (Groovy, "// used as is\nb", false, false),
            (Groovy, "/* as asType Lazy extensions */ b", false, false),
            (Groovy, "// as\nb as C", true, false),
            (Groovy, "// Lazy\n@Lazy b", true, true),
            // only a comment frees one: a string may name a class or a method, or be run, and an import a coercion
            (Groovy, "a 'x as Runnable'", true, false),
            (Groovy, "o.'asType'(R)", true, false),
            (Groovy, "a 'groovy.transform.ToString'", true, true),
            (Groovy, "x.import o as R", true, false),
            (Groovy, "p.extensions.b", true, true),
            // nothing is a comment after a doubt
            (Groovy, "a / b // as", true, false),
            (Groovy, "a / b // Lazy", true, true),
            (Groovy, "// as\na / b", false, false),
            // a name a string's escape spells hides the whole file, before a comment is looked for
            (Groovy, "o.'as\\124ype'(R) // b", true, true),
            (Groovy, "o.'as\\\nType'(R) // b", true, true),
            // a letter after a backslash is of an escape, and what is after it a name
            (Groovy, "// \\nas\nb", false, false),
            (Groovy, "'\\nas'", true, false),
            (Groovy, "1as", true, false),
            // no other language's file
            (Gsp, "// used as is", true, false),
            (Kotlin, "// getAsType", true, false),
        ];
        for (reading, text, method, field) in cases {
            // when
            let names = names(reading, text);
            // then
            let told = [DeclKind::Method, DeclKind::Field]
                .map(|kind| names.mention(&member(kind)) != Mention::No);
            assert_eq!(told, [method, field], "{text}");
        }
        // and nothing gives a comment's name another, as the text of one may seem to
        let set_up = NamedTarget {
            name: "setUp",
            kind: DeclKind::Method,
            private: false,
        };
        assert_eq!(
            names(Groovy, "// picked up as is\nb").mention(&set_up),
            Mention::Named
        );
        for text in ["import a.B.up /* c */ as d", "a / b // up as is"] {
            assert_eq!(names(Groovy, text).mention(&set_up), Mention::May, "{text}");
        }
        // which is not told of another language's
        let dim_type = NamedTarget {
            name: "Dim",
            kind: DeclKind::Class,
            private: false,
        };
        let told =
            [Groovy, Gsp, Scala].map(|reading| names(reading, "// Dim as is").mention(&dim_type));
        assert_eq!(told, [Mention::Named, Mention::May, Mention::May]);
        // a comment's word makes no other name one of a header, while a target of its name is there
        let types = names(Groovy, "// Lazy as\nimport a.Dim");
        let dim = |names: &OtherNames| names.in_headers().any(|name| name == "Dim");
        assert!(!dim(&types));
        assert!(dim(&names(Groovy, "@Lazy import a.Dim")));
        let target = NamedTarget {
            name: "as",
            kind: DeclKind::Method,
            private: false,
        };
        assert_eq!(types.mention(&target), Mention::Named);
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
            [Named, May, No, Named, No, Named, No, No, May, May, May, No]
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
            (Groovy, "'\\\\u0066oo'"),
            (Groovy, "/\\1/"),
            (Scala, "\"\"\"\\p{Lu}\"\"\".r"),
            (Clojure, "#\"\\p{Lu}\""),
            (Jsp, "<a href=\"C:\\x\">y</a>"),
            (Scala, "\"\\146oo\""),
            (Clojure, "\"\\146oo\""),
            (Gsp, "\"a\\x\""),
            (Xtend, "\"a\\x\""),
            (Jte, "\"a\\_\""),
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
            (
                Groovy,
                "'\\\\p{Lu}' + /\\p{Lu}\\_\\x/ + $/\\Q$ \\E/$ + \"a\\x\"",
            ),
            (BeanShell, "\"a\\x\""),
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
        // what Groovy 3.0.24 calls here is `pSize`
        let dropped = names(Groovy, "b.\"${\"\"}get\\pSize\"()");
        assert!(!dropped.hidden);
        assert_eq!(dropped.mention(&method("pSize")), Mention::Named);
        let unread = OtherNames::hidden(Kotlin);
        assert_eq!(unread.mention(&method("foo")), Mention::May);
        let latin = read_names(Kotlin, b"caf\xE9");
        // Its names are not known; a word of a tool would be ASCII, and there is none.
        let named = OtherNames {
            tools: ToolSigns::default(),
            ..OtherNames::hidden(Kotlin)
        };
        assert_eq!(latin, named);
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
            assert!(names.has("foo"), "{text}");
            let is = |name| names.mention(&method(name)) == Mention::Named;
            assert!(is("getFOO") && is("getAA") && !is("getB"), "{text}");
        }
    }

    #[test]
    fn should_keep_a_name_whole_when_it_has_another_character() {
        // given
        let odd = |reading, text: &str| {
            let names = read_names(reading, text.as_bytes());
            names.odd().map(str::to_owned).collect::<Vec<_>>()
        };
        // when
        let kotlin = odd(
            Reading::Kotlin,
            "class Höhe(val a: 高, b: `a b`) // ö\n/* `x y` */ val c = \"$a${b}\" + `-`\n",
        );
        let groovy = odd(Reading::Groovy, "class A$ { String s = \"a${b}\\nÖl\" }\n");
        let forbidden = odd(Reading::Kotlin, "`a.b` `a/b` `a:b` `ab`\n");
        // then: what is between two names in backquotes counts as well
        assert_eq!(kotlin, ["-", "Höhe", "a b", "高"]);
        assert_eq!(groovy, ["A$", "nÖl", "Öl"]);
        assert_eq!(forbidden, [" "]);
    }
}
