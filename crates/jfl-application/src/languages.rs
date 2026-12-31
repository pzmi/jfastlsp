//! The language registry (IDX-17): the one place that says what language a file is, by its name
//! alone (no read, no parse).
//!
//! - **Indexed languages** ([`INDEXED_LANGUAGES`]): each has a [`Language`] id and its
//!   extensions. A listing lists their files, the git adapter asks `ls-files` for them, and the
//!   view service hands each file to the indexer composition wired for its language
//!   ([`crate::syntax_indexer::SyntaxIndexers`]); every summary records the language
//!   ([`jfl_domain::FileSummary::language`]).
//! - **Other JVM languages and build scripts** (IDX-16: [`OTHER_JVM_EXTENSIONS`],
//!   [`BUILD_SCRIPT_SUFFIXES`]): not indexed, counted, so an answer they may contradict says so.
//!
//! **What adding a language takes** (Go, Kotlin, Python): a [`Language`] variant in `jfl-domain`
//! (every exhaustive `match` then says what else must decide), a row here with its extensions
//! (taken out of [`OTHER_JVM_EXTENSIONS`] if it was counted there, as Kotlin is), an adapter that
//! implements [`crate::syntax_indexer::SyntaxIndexer`] for it, and composition's wiring
//! (`jfl-composition`'s `languages` module, whose test fails while a registered language has no
//! indexer). Resolution rules per language are the second slice of IDX-17 (`doc/tasks.md`).
//!
//! **A static table, not one injected at run time.** The listing (the fs adapter's walk and the
//! testkit fake), the git adapter's pathspecs, the hint filter and the view service each classify
//! names without a port between them; one `const` table keeps them in agreement by construction,
//! and the contract suites check each implementation against it. Rejected alternative: a
//! registry built by composition and passed to every adapter, which would let two adapters be
//! built with different registries and disagree about what a view holds. Injection is worth it
//! only once a language can be switched off at run time, which nothing asks for.

use jfl_domain::Language;

use crate::class_tools::{MAVEN_BUILD, PLUGIN_SERVICE};

/// An indexed language and the file extensions that are its sources.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IndexedLanguage {
    /// The language.
    pub language: Language,
    /// Its extensions, with their dot, matched case-sensitively as the language's own compiler
    /// does (`javac` reads `.java` and refuses `.JAVA`).
    pub extensions: &'static [&'static str],
}

/// Every indexed language, in [`Language`] code order, with its extensions; no extension belongs to
/// two languages, nor to [`OTHER_JVM_EXTENSIONS`] or [`BUILD_SCRIPT_SUFFIXES`].
///
/// Pinned by: `languages::tests::should_give_each_extension_one_rule_when_the_registry_is_read`.
pub const INDEXED_LANGUAGES: [IndexedLanguage; 1] = [IndexedLanguage {
    language: Language::Java,
    extensions: &[".java"],
}];

/// The indexed language of a file of this name, by its bytes (a name that is not UTF-8 still
/// has an extension, and a listing reports such a file as a gap of its language); `None` when
/// no indexed language reads it. The extension alone is enough ([`source_kind`]).
///
/// Pinned by: `languages::tests::should_classify_a_file_by_its_extension_when_a_listing_meets_it`.
#[must_use]
pub fn indexed_language_of_bytes(name: &[u8]) -> Option<Language> {
    INDEXED_LANGUAGES
        .iter()
        .find(|indexed| {
            let mut extensions = indexed.extensions.iter();
            extensions.any(|extension| name.ends_with(extension.as_bytes()))
        })
        .map(|indexed| indexed.language)
}

/// [`indexed_language_of_bytes`] of a UTF-8 name.
#[must_use]
pub fn indexed_language(name: &str) -> Option<Language> {
    indexed_language_of_bytes(name.as_bytes())
}

/// Whether a file of this name is listed and indexed: it has an indexed language's extension.
#[must_use]
pub fn is_indexed_file_name(name: &str) -> bool {
    indexed_language(name).is_some()
}

/// A JVM language other than Java whose sources can name Java declarations: not indexed in v1
/// (plan §1.4), so a view holding one cannot prove an answer whole (IDX-16, ADR 0014).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OtherLanguage {
    /// Kotlin/JVM.
    Kotlin,
    /// Groovy.
    Groovy,
    /// Scala.
    Scala,
    /// Clojure on the JVM.
    Clojure,
    /// Xtend.
    Xtend,
    /// JavaServer Pages and JSP tag files.
    Jsp,
    /// AspectJ: the one language here whose files can change what a Java name is proved bound
    /// to (inter-type declarations add members, `declare parents` supertypes).
    AspectJ,
    /// BeanShell.
    BeanShell,
    /// Groovy Server Pages (Grails).
    Gsp,
    /// jte templates (`.jte` compiles to Java, `.kte` to Kotlin).
    Jte,
}

/// The allowlist of other JVM languages' file extensions, matched without regard to ASCII case
/// (IDX-16). Each is here because files of that extension name Java declarations directly and
/// are compiled or run on the same classpath as the view's Java:
/// - `.kt`: Kotlin calls Java as its own code; Gradle's Kotlin plugin compiles a source set's
///   Kotlin and Java together, so each sees the other's declarations.
/// - `.kts`: Kotlin scripts other than Gradle's (those are [`BUILD_SCRIPT_SUFFIXES`]): a script's
///   classpath may hold the project's classes.
/// - `.groovy`, `.gvy`, `.gy`, `.gsh`: Groovy sources and scripts (`groovyc` and `groovysh` take
///   all four): Spock specifications under `src/test/groovy`, Groovy beans and the scripts a
///   framework loads at run time (spring-framework's test resources hold some).
/// - `.scala`, `.sc`: Scala sources, and Scala scripts and worksheets (Ammonite, scala-cli, Mill's
///   `build.sc`).
/// - `.clj`, `.cljc`: Clojure on the JVM names Java classes and members by interop; `.cljc`
///   files compile for the JVM too.
/// - `.xtend`: Xtend compiles to Java and calls it.
/// - `.jsp`, `.jspf`, `.jspx`: JSP pages and fragments compile to servlets; their imports and
///   scriptlets are Java. `.tag`, `.tagx`: JSP tag files, compiled the same way.
/// - `.aj`: AspectJ is compiled by `ajc` together with the Java it advises and calls it; its
///   inter-type declarations and `declare parents` also add members and supertypes to Java
///   classes, so even a proved binding can be wrong while one is in the view
///   ([`OtherSources::aspects_seen_from`](crate::source_tree::OtherSources::aspects_seen_from); spring-framework's `spring-aspects` holds some).
/// - `.bsh`: BeanShell scripts implement Java interfaces and call Java (spring-framework's
///   scripting tests load some).
/// - `.gsp`: Groovy Server Pages compile to Groovy classes whose imports and scriptlets call Java.
/// - `.jte`, `.kte`: jte templates compile to Java or Kotlin classes; their `@import` and
///   `@param` lines and expressions name Java declarations (junit-framework's build holds some).
///
/// Left out, each on purpose: `.cljs` (ClojureScript compiles to JavaScript); `.py`, `.rb`, `.js`
/// (Jython, JRuby and the JVM's JavaScript engines can call Java, but such files are almost
/// always CPython, Ruby or browser and Node code, and counting them would withdraw `complete`
/// from every repository with a tool script); `.xml`, `.properties`, `META-INF/services` and
/// other text that names a class in a string (a reflective use, which no language's syntax binds);
/// `.class` and `.jar` (compiled libraries: PROJ-03); templates that reach Java only through
/// reflective property paths (Thymeleaf and FreeMarker `.html`/`.ftl`, Velocity `.vm`,
/// Mustache), the same case as a string.
///
/// Pinned by: `languages::tests::should_classify_a_file_by_its_extension_when_a_listing_meets_it`.
pub const OTHER_JVM_EXTENSIONS: [(&str, OtherLanguage); 21] = [
    (".kt", OtherLanguage::Kotlin),
    (".kts", OtherLanguage::Kotlin),
    (".groovy", OtherLanguage::Groovy),
    (".gvy", OtherLanguage::Groovy),
    (".gy", OtherLanguage::Groovy),
    (".gsh", OtherLanguage::Groovy),
    (".scala", OtherLanguage::Scala),
    (".sc", OtherLanguage::Scala),
    (".clj", OtherLanguage::Clojure),
    (".cljc", OtherLanguage::Clojure),
    (".xtend", OtherLanguage::Xtend),
    (".jsp", OtherLanguage::Jsp),
    (".jspf", OtherLanguage::Jsp),
    (".jspx", OtherLanguage::Jsp),
    (".tag", OtherLanguage::Jsp),
    (".tagx", OtherLanguage::Jsp),
    (".aj", OtherLanguage::AspectJ),
    (".bsh", OtherLanguage::BeanShell),
    (".gsp", OtherLanguage::Gsp),
    (".jte", OtherLanguage::Jte),
    (".kte", OtherLanguage::Jte),
];

/// Gradle build scripts, Groovy (`.gradle`) and Kotlin (`.gradle.kts`) DSL: `build.gradle`,
/// `settings.gradle.kts`, a script plugin applied with `apply from:`, an init script.
///
/// A build script is compiled against the build's own classpath: Gradle's API, its plugins, its
/// `buildscript` dependencies, and the classes of `buildSrc` and of included builds; as a rule not
/// against the source sets of the build it configures, which that build compiles after its
/// scripts ran. So it counts only for a target in build logic
/// ([`OtherSources::in_build_logic`](crate::source_tree::OtherSources::in_build_logic)), by
/// directory.
///
/// **One below a `src` directory is no such script but a source**, a precompiled script plugin, and
/// counts for every target. Gradle compiles every `**/*.gradle` of a plugin project's source set and
/// every `**/*.gradle.kts` of its Kotlin sources, whatever their names, against that project's
/// classes (`PrecompiledGroovyPluginsPlugin` and `PrecompiledScriptPlugins` of 8.14.3 read, the
/// first run).
///
/// **A known limitation until the project model (M3):** build logic can compile sources from
/// elsewhere (`buildSrc` with `srcDir("../src/main/java")`, an included build whose source
/// directories lie outside it, `buildscript { classpath files(...) }` naming a project's output); an
/// included build without a settings file of its own (which Gradle 8 refuses) is not recognised as
/// one; a script can load a class by its name at run time; and a precompiled script plugin may lie in
/// a source directory that is below no `src`. A script's use of such a declaration is then not
/// counted.
pub const BUILD_SCRIPT_SUFFIXES: [&str; 2] = [".gradle", ".gradle.kts"];

/// What a file is to a listing, by its name alone (IDX-16): no read, no parse.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SourceKind {
    /// A file of an indexed language ([`INDEXED_LANGUAGES`]): listed and summarised by that
    /// language's indexer.
    Indexed(Language),
    /// A source file of another JVM language ([`OTHER_JVM_EXTENSIONS`]): counted.
    Other(OtherLanguage),
    /// A Gradle build script ([`BUILD_SCRIPT_SUFFIXES`]): counted for build logic only.
    BuildScript,
    /// A `lombok.config` ([`crate::lombok_config`]): read for what it lets Lombok do, and no source.
    Settings,
    /// Maven's `pom.xml`, or the file by which javac finds a plugin: read for the tools that change classes
    /// ([`crate::class_tools`]), and no source.
    Tools,
}

/// What a file of this name is, `None` when no listing rule reads it. An indexed language's extension wins over
/// every other rule.
///
/// **A name may be an extension and nothing else:** `**/*.java`, by which Gradle and Maven find sources, matches `.java`, and `javac`
/// compiles it. A listing that leaves such a file out says nothing of it, and an answer without what it holds would be called
/// complete. A compiler that would not take one costs no more than a `complete`.
///
/// Pinned by: `languages::tests::should_classify_a_file_by_its_extension_when_a_listing_meets_it`.
#[must_use]
pub fn source_kind(name: &str) -> Option<SourceKind> {
    if let Some(language) = indexed_language(name) {
        return Some(SourceKind::Indexed(language));
    }
    if is_settings_name(name) {
        return Some(SourceKind::Settings);
    }
    if tools_reading(name).is_some() {
        return Some(SourceKind::Tools);
    }
    let has = |suffix: &str| {
        name.len()
            .checked_sub(suffix.len())
            .and_then(|at| name.get(at..))
            .is_some_and(|end| end.eq_ignore_ascii_case(suffix))
    };
    if BUILD_SCRIPT_SUFFIXES.iter().any(|suffix| has(suffix)) {
        return Some(SourceKind::BuildScript);
    }
    OTHER_JVM_EXTENSIONS
        .iter()
        .find(|(extension, _)| has(extension))
        .map(|(_, language)| SourceKind::Other(*language))
}

/// Whether a file of this name is a `lombok.config`. In any case, for a filesystem that ignores it; on another
/// Lombok opens no such file, and one more is read than counts.
#[must_use]
pub fn is_settings_name(name: &str) -> bool {
    name.eq_ignore_ascii_case(crate::lombok_config::CONFIG_FILE)
}

/// How a file of this name is read for the tools that change classes alone ([`SourceKind::Tools`]).
fn tools_reading(name: &str) -> Option<Reading> {
    let is = |other: &str| name.eq_ignore_ascii_case(other);
    if is(MAVEN_BUILD) {
        Some(Reading::Maven)
    } else {
        is(PLUGIN_SERVICE).then_some(Reading::PluginService)
    }
}

/// Whether a listing keeps a file of this name beside those of the indexed languages: another JVM language's
/// source, a build script, a `lombok.config` or another file that tells a tool ([`source_kind`]).
#[must_use]
pub fn is_other_source_name(name: &str) -> bool {
    matches!(
        source_kind(name),
        Some(
            SourceKind::Other(_)
                | SourceKind::BuildScript
                | SourceKind::Settings
                | SourceKind::Tools
        )
    )
}

/// How the text of a counted file ([`is_other_source_name`]) is read for the names it holds
/// (IDX-34, [`crate::other_names`]): by the language of its code, so `.kte` and `.gradle.kts` are
/// Kotlin and `.gradle` is Groovy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Reading {
    /// Kotlin, Gradle's Kotlin scripts and `.kte` templates.
    Kotlin,
    /// Groovy and Gradle's Groovy scripts.
    Groovy,
    /// Groovy Server Pages.
    Gsp,
    /// Scala.
    Scala,
    /// Clojure.
    Clojure,
    /// Xtend.
    Xtend,
    /// JSP pages, documents and tag files.
    Jsp,
    /// AspectJ.
    AspectJ,
    /// BeanShell.
    BeanShell,
    /// `.jte` templates.
    Jte,
    /// Maven's build file, which names nothing that a Java file declares.
    Maven,
    /// The file by which javac finds a plugin.
    PluginService,
}

/// The reading of a file of this name; `None` when it is no source that a listing counts.
///
/// Pinned by: `languages::tests::should_read_a_file_by_the_language_of_its_code_when_a_listing_counts_it`.
#[must_use]
pub fn reading(name: &str) -> Option<Reading> {
    let kotlin = [".kts", ".kte"].iter().any(|end| {
        name.len()
            .checked_sub(end.len())
            .and_then(|at| name.get(at..))
            .is_some_and(|tail| tail.eq_ignore_ascii_case(end))
    });
    Some(match source_kind(name)? {
        SourceKind::Indexed(_) | SourceKind::Settings => return None,
        SourceKind::Tools => return tools_reading(name),
        SourceKind::BuildScript | SourceKind::Other(OtherLanguage::Jte) if kotlin => {
            Reading::Kotlin
        }
        SourceKind::BuildScript | SourceKind::Other(OtherLanguage::Groovy) => Reading::Groovy,
        SourceKind::Other(OtherLanguage::Kotlin) => Reading::Kotlin,
        SourceKind::Other(OtherLanguage::Scala) => Reading::Scala,
        SourceKind::Other(OtherLanguage::Clojure) => Reading::Clojure,
        SourceKind::Other(OtherLanguage::Xtend) => Reading::Xtend,
        SourceKind::Other(OtherLanguage::Jsp) => Reading::Jsp,
        SourceKind::Other(OtherLanguage::AspectJ) => Reading::AspectJ,
        SourceKind::Other(OtherLanguage::BeanShell) => Reading::BeanShell,
        SourceKind::Other(OtherLanguage::Gsp) => Reading::Gsp,
        SourceKind::Other(OtherLanguage::Jte) => Reading::Jte,
    })
}

impl Reading {
    /// Whether a file of this reading is read for the tools that it tells of alone ([`crate::class_tools`]): it names nothing
    /// that a source declares.
    #[must_use]
    pub const fn tells_tools_only(self) -> bool {
        matches!(self, Self::Maven | Self::PluginService)
    }

    /// The name a file's key gives it: two readings of the same bytes are two contents.
    #[must_use]
    pub const fn key_name(self) -> &'static str {
        match self {
            Self::Kotlin => "names/kotlin",
            Self::Groovy => "names/groovy",
            Self::Gsp => "names/gsp",
            Self::Scala => "names/scala",
            Self::Clojure => "names/clojure",
            Self::Xtend => "names/xtend",
            Self::Jsp => "names/jsp",
            Self::AspectJ => "names/aspectj",
            Self::BeanShell => "names/beanshell",
            Self::Jte => "names/jte",
            Self::Maven => "names/maven",
            Self::PluginService => "names/plugin-service",
        }
    }

    /// The language's name, for a person.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Kotlin => "Kotlin",
            Self::Groovy => "Groovy",
            Self::Gsp => "GSP",
            Self::Scala => "Scala",
            Self::Clojure => "Clojure",
            Self::Xtend => "Xtend",
            Self::Jsp => "JSP",
            Self::AspectJ => "AspectJ",
            Self::BeanShell => "BeanShell",
            Self::Jte => "jte",
            Self::Maven => "Maven",
            Self::PluginService => "javac",
        }
    }

    /// Whether code of the language can use a Java `private` member. Groovy, GSP and BeanShell do
    /// (the last with its accessibility on), and a `privileged` aspect; Kotlin 2.3, Scala 2.13 and
    /// 3.3, Clojure 1.12, Xtend 2.38, Jasper 11 (scriptlets and EL) and jte 3.1 refuse. Each was run
    /// (IDX-34, 2026-12-23).
    #[must_use]
    pub const fn reaches_private(self) -> bool {
        matches!(
            self,
            Self::Groovy | Self::Gsp | Self::BeanShell | Self::AspectJ
        )
    }

    /// Whether no class of the language can give an interface a method that it inherits from a Java class
    /// and that is not `public`. `class K : Base(), Runnable` with a `protected` or package-private
    /// `Base.run()`: kotlinc 2.0.21 refuses it; groovyc 5.1.3 does, and what 3.0.24 compiles throws
    /// `IllegalAccessError` when it is called. In the package of `Base` and in another, each run. A class
    /// in a `.jte` template is Java, copied into the Java class that the template becomes, so javac refuses it
    /// (run on such a class; jte itself was not run). The other languages were not looked at, so they are not
    /// here.
    ///
    /// Pinned by: `jfl-composition`'s
    /// `tests/definitions/lent.rs::should_count_a_file_of_another_language_when_it_may_lend_the_method`.
    #[must_use]
    pub const fn lends_only_public(self) -> bool {
        matches!(self, Self::Kotlin | Self::Groovy | Self::Jte)
    }

    /// Whether syntax of the language calls a Java method of this name without writing it: an
    /// operator, a `for`, a pattern, an index, a call of the object itself.
    ///
    /// Each list is the union over the versions the language still ships, and says where it is from.
    /// JSP, jte and BeanShell call no method by such a rule that Java does not.
    ///
    /// Pinned by: `other_names::tests::should_mention_the_target_when_the_language_can_reach_it_by_what_is_written`.
    #[must_use]
    pub fn calls_unnamed(self, method: &str) -> bool {
        let numbered = |prefix: &str| {
            method
                .strip_prefix(prefix)
                .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        };
        match self {
            Self::Kotlin => KOTLIN_CONVENTIONS.contains(&method) || numbered("component"),
            Self::Groovy | Self::Gsp => {
                GROOVY_CONVENTIONS.contains(&method)
                    // `model.actionPerformed = {…}` calls `addActionListener`.
                    || (method.starts_with("add") && method.ends_with("Listener"))
            }
            Self::Scala => SCALA_CONVENTIONS.contains(&method) || numbered("_"),
            Self::Xtend => method.starts_with("operator_"),
            // `with-open`: of the macros and inline functions of clojure.core 1.12 and the namespaces
            // shipped with it, the one that calls a fixed method of the caller's own object. The rest
            // call Clojure's runtime (`amap`), name the method (`memfn`, `proxy-super`,
            // `definterface`) or reflect (`bean`, a premise).
            Self::Clojure => method == "close",
            Self::Jsp | Self::BeanShell | Self::Jte | Self::Maven | Self::PluginService => false,
            Self::AspectJ => true,
        }
    }
}

/// `OperatorNameConventions` of the Kotlin 2.3.20 compiler (`of` is for collection literals), with Kotlin 1's `mod` and `modAssign`, what `use` and a data class call, and `assign`, which the compiler
/// plugin of Gradle's Kotlin DSL calls for `a = b`.
const KOTLIN_CONVENTIONS: [&str; 36] = [
    "unaryPlus",
    "unaryMinus",
    "not",
    "inc",
    "dec",
    "plus",
    "minus",
    "times",
    "div",
    "rem",
    "mod",
    "rangeTo",
    "rangeUntil",
    "contains",
    "get",
    "set",
    "invoke",
    "plusAssign",
    "minusAssign",
    "timesAssign",
    "divAssign",
    "remAssign",
    "modAssign",
    "compareTo",
    "equals",
    "iterator",
    "next",
    "hasNext",
    "getValue",
    "setValue",
    "provideDelegate",
    "of",
    "assign",
    "hashCode",
    "toString",
    "close",
];

/// The operators of `BinaryExpressionHelper` and `UnaryExpressionHelper` in Groovy 2.5.23, 4.0.28 and
/// 6.0.2 (the last calls `plusAssign` and its like first: `groovy.transform.OperatorRename`), and the
/// hooks of its object protocol: `get` and `set` among them since `b.nothing` calls
/// `get(String)`, `doCall` since `b(3)` on a closure's subclass does. From `hashCode` on, what the code calls that
/// Groovy's annotations generate (`other_names::generators` lists them): `@Immutable`'s `clone`,
/// `@EqualsAndHashCode`'s `canEqual`, and the logger behind `@Slf4j` and its like.
const GROOVY_CONVENTIONS: [&str; 75] = [
    "plus",
    "minus",
    "multiply",
    "div",
    "intdiv",
    "mod",
    "remainder",
    "power",
    "or",
    "and",
    "xor",
    "implies",
    "leftShift",
    "rightShift",
    "rightShiftUnsigned",
    "plusAssign",
    "minusAssign",
    "multiplyAssign",
    "divAssign",
    "intdivAssign",
    "modAssign",
    "remainderAssign",
    "powerAssign",
    "leftShiftAssign",
    "rightShiftAssign",
    "rightShiftUnsignedAssign",
    "andAssign",
    "orAssign",
    "xorAssign",
    "doCall",
    "next",
    "previous",
    "positive",
    "negative",
    "bitwiseNegate",
    "getAt",
    "putAt",
    "call",
    "isCase",
    "isNotCase",
    "asType",
    "asBoolean",
    "compareTo",
    "equals",
    "iterator",
    "hasNext",
    "getProperty",
    "setProperty",
    "invokeMethod",
    "methodMissing",
    "propertyMissing",
    "getMetaClass",
    "setMetaClass",
    "get",
    "set",
    "contains",
    "containsKey",
    "toString",
    "close",
    "hashCode",
    "canEqual",
    "clone",
    "getLogger",
    "getLoggerFinder",
    "getLog",
    "isLoggable",
    "isEnabled",
    "isEnabledFor",
    "isFatalEnabled",
    "isErrorEnabled",
    "isWarnEnabled",
    "isInfoEnabled",
    "isDebugEnabled",
    "isTraceEnabled",
    "asImmutable",
];

/// The desugarings of the Scala 2.13 specification (application, assignment, `for`, extractors and
/// `Dynamic`, chapters 6 and 8), and what the compilers' `StdNames` add (2.12.8, 2.13.18 and 3.3.6
/// read): `derived` for `derives`, `canEqual`, `fromProduct`, `fromDigits`, `delayedInit`.
const SCALA_CONVENTIONS: [&str; 32] = [
    "apply",
    "update",
    "unapply",
    "unapplySeq",
    "foreach",
    "map",
    "flatMap",
    "filter",
    "withFilter",
    "isEmpty",
    "get",
    "selectDynamic",
    "applyDynamic",
    "applyDynamicNamed",
    "updateDynamic",
    "length",
    "lengthCompare",
    "drop",
    "toSeq",
    "isDefinedAt",
    "applyOrElse",
    "isDefined",
    "delayedInit",
    "hashCode",
    "derived",
    "canEqual",
    "fromProduct",
    "fromDigits",
    "equals",
    "toString",
    "hasNext",
    "next",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_classify_a_file_by_its_extension_when_a_listing_meets_it() {
        // given
        let named = [
            ("A.java", Some(SourceKind::Indexed(Language::Java))),
            ("Ledger.kt", Some(SourceKind::Other(OtherLanguage::Kotlin))),
            (
                "tool.main.kts",
                Some(SourceKind::Other(OtherLanguage::Kotlin)),
            ),
            (
                "Spec.groovy",
                Some(SourceKind::Other(OtherLanguage::Groovy)),
            ),
            ("run.gsh", Some(SourceKind::Other(OtherLanguage::Groovy))),
            ("Main.scala", Some(SourceKind::Other(OtherLanguage::Scala))),
            ("build.sc", Some(SourceKind::Other(OtherLanguage::Scala))),
            ("core.cljc", Some(SourceKind::Other(OtherLanguage::Clojure))),
            ("Gen.xtend", Some(SourceKind::Other(OtherLanguage::Xtend))),
            ("index.jsp", Some(SourceKind::Other(OtherLanguage::Jsp))),
            ("field.tagx", Some(SourceKind::Other(OtherLanguage::Jsp))),
            ("Audit.aj", Some(SourceKind::Other(OtherLanguage::AspectJ))),
            (
                "Calc.bsh",
                Some(SourceKind::Other(OtherLanguage::BeanShell)),
            ),
            ("list.gsp", Some(SourceKind::Other(OtherLanguage::Gsp))),
            ("page.jte", Some(SourceKind::Other(OtherLanguage::Jte))),
            ("page.kte", Some(SourceKind::Other(OtherLanguage::Jte))),
            ("page.ftl", None),
            ("page.vm", None),
            ("Shout.KT", Some(SourceKind::Other(OtherLanguage::Kotlin))),
            ("build.gradle", Some(SourceKind::BuildScript)),
            ("settings.gradle.kts", Some(SourceKind::BuildScript)),
            ("conventions.gradle", Some(SourceKind::BuildScript)),
            ("lombok.config", Some(SourceKind::Settings)),
            ("Lombok.Config", Some(SourceKind::Settings)),
            ("my-lombok.config", None),
            ("pom.xml", Some(SourceKind::Tools)),
            ("com.sun.source.util.Plugin", Some(SourceKind::Tools)),
            ("my-pom.xml", None),
            // A name that is the extension alone.
            (".java", Some(SourceKind::Indexed(Language::Java))),
            (".JAVA", None),
            (".kt", Some(SourceKind::Other(OtherLanguage::Kotlin))),
            (".kts", Some(SourceKind::Other(OtherLanguage::Kotlin))),
            (".Groovy", Some(SourceKind::Other(OtherLanguage::Groovy))),
            (".gradle", Some(SourceKind::BuildScript)),
            (".gradle.kts", Some(SourceKind::BuildScript)),
            ("java", None),
            ("kt", None),
            ("app.cljs", None),
            ("tool.py", None),
            ("beans.xml", None),
            ("A.class", None),
            ("A.javax", None),
            ("Makefile", None),
            ("é.kt", Some(SourceKind::Other(OtherLanguage::Kotlin))),
        ];
        // when
        let kinds: Vec<Option<SourceKind>> = named.iter().map(|(n, _)| source_kind(n)).collect();
        // then
        let want: Vec<Option<SourceKind>> = named.iter().map(|(_, k)| *k).collect();
        assert_eq!(kinds, want);
        assert!(OTHER_JVM_EXTENSIONS.iter().all(|(e, _)| e.starts_with('.')));
    }

    #[test]
    fn should_read_a_file_by_the_language_of_its_code_when_a_listing_counts_it() {
        // given
        let named = [
            ("A.kt", Reading::Kotlin),
            ("a.main.KTS", Reading::Kotlin),
            ("build.gradle.kts", Reading::Kotlin),
            ("page.kte", Reading::Kotlin),
            ("build.gradle", Reading::Groovy),
            ("A.gsh", Reading::Groovy),
            ("a.gsp", Reading::Gsp),
            ("A.scala", Reading::Scala),
            ("a.cljc", Reading::Clojure),
            ("A.xtend", Reading::Xtend),
            ("a.tagx", Reading::Jsp),
            ("W.aj", Reading::AspectJ),
            ("a.bsh", Reading::BeanShell),
            ("page.jte", Reading::Jte),
        ];
        // when
        let readings: Vec<Option<Reading>> = named.iter().map(|(n, _)| reading(n)).collect();
        // then
        let want: Vec<Option<Reading>> = named.iter().map(|(_, r)| Some(*r)).collect();
        assert_eq!(readings, want);
        assert_eq!([reading("A.java"), reading("a.xml")], [None, None]);
        let every = OTHER_JVM_EXTENSIONS.iter().map(|(extension, _)| *extension);
        let mut every = every.chain(BUILD_SCRIPT_SUFFIXES);
        assert!(every.all(|extension| {
            let named = reading(&format!("a{extension}"));
            named.is_some() && reading(extension) == named
        }));
    }

    #[test]
    fn should_give_each_extension_one_rule_when_the_registry_is_read() {
        // given
        let indexed = INDEXED_LANGUAGES
            .iter()
            .flat_map(|indexed| indexed.extensions.iter().copied());
        let counted = OTHER_JVM_EXTENSIONS
            .iter()
            .map(|(extension, _)| *extension)
            .chain(BUILD_SCRIPT_SUFFIXES);
        // when
        let mut all: Vec<String> = indexed
            .chain(counted)
            .map(str::to_ascii_lowercase)
            .collect();
        let before = all.len();
        all.sort_unstable();
        all.dedup();
        // then
        assert_eq!(all.len(), before, "an extension belongs to two rules");
        let codes: Vec<u8> = INDEXED_LANGUAGES
            .iter()
            .map(|i| i.language.code())
            .collect();
        let mut sorted = codes.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(
            codes, sorted,
            "languages out of code order, or one listed twice"
        );
        assert!(
            INDEXED_LANGUAGES.iter().all(
                |i| !i.extensions.is_empty() && i.extensions.iter().all(|e| e.starts_with('.'))
            )
        );
    }
}
