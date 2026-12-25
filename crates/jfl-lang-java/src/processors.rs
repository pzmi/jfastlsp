//! What jfl knows of annotation processors, in one place (IDX-11, IDX-52): the packages by which a file uses
//! one, what the code each writes may use ([`PROCESSOR_PACKAGES`]), and what each annotation of Lombok's, which
//! rewrites the class that it stands on, may call beyond what the file writes ([`LOMBOK_FEATURES`]) or add to
//! it ([`generates_members`]). [`facts`] puts them together for one file; the queries decide what an answer says
//! of them (`jfl_application`'s `queries::generators`).
//!
//! A processor's package is known by its name whoever declares it. That a name is *not* a processor's is never
//! taken from how it looks: `javax.*` is a processor's, an API's and the JDK's.

use std::borrow::Cow;
use std::collections::BTreeSet;

use jfl_application::other_names::{is_proxy_word, makes_a_proxy};
use jfl_application::resolver::{Added, FileFacts, Generator, Unwritten};
use jfl_domain::{
    ByteOffset, DeclId, DeclKind, FileSummary, RefShape, ReferenceSite, last_segment,
};

/// The packages of the annotation processors jfl knows (IDX-11, IDX-52): a file that imports from
/// one, or names one of its annotations qualified, may have sources generated from it (a mapper's
/// implementation, a builder, a dependency-injection factory, a benchmark's harness) that use its
/// declarations and are not in the view. One more costs `complete` for the targets that code may
/// use, not for the view (`jfl_application`'s `queries::generators`), so a processor belongs here
/// when the Java it writes calls what the source declares; one that writes only metadata does
/// not. A processor that is not here is not seen, which ADR 0043 says.
///
/// Each with what its code may use. A harness uses only what the annotated file declares: it calls
/// the annotated methods and holds the state classes, whatever else the benchmark names. MapStruct
/// goes on from a type to the types of its properties: it maps a bean inside a bean with no word of it in
/// the source. So does Room for a row's own type, and Immutables may: its builder calls the builder that
/// an attribute's type returns.
///
/// Sorted, and none below another: every name of every file is looked up here when the name
/// tables are built. Pinned by: `processors::tests::should_be_sorted_with_none_below_another_when_processor_packages_are_searched`.
pub(crate) const PROCESSOR_PACKAGES: [(&str, Generator); 20] = [
    ("androidx.room", Generator::Beans),
    ("com.google.auto", Generator::Named),
    ("com.querydsl", Generator::Named),
    ("dagger", Generator::Named),
    ("io.micronaut", Generator::Named),
    ("io.soabase.recordbuilder", Generator::Named),
    ("jakarta.data", Generator::Named),
    ("jakarta.inject", Generator::Named),
    ("jakarta.persistence", Generator::Named),
    ("javax.inject", Generator::Named),
    ("javax.persistence", Generator::Named),
    ("lombok", Generator::Named),
    ("org.hibernate.annotations", Generator::Named),
    ("org.immutables", Generator::Beans),
    ("org.inferred.freebuilder", Generator::Named),
    ("org.jboss.logging.annotations", Generator::Named),
    ("org.mapstruct", Generator::Beans),
    ("org.openjdk.jcstress.annotations", Generator::Own),
    ("org.openjdk.jmh.annotations", Generator::Own),
    ("org.seasar.doma", Generator::Named),
];

/// What the code a feature of Lombok puts into a file may use beyond what the file writes, which is
/// what [`Generator::Named`] guards already.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Beyond {
    /// Nothing.
    Nothing,
    /// Any method that takes no argument.
    NoArguments,
    /// Any static method, and the type it is in.
    Statics,
}

/// What any code of Lombok's may name whichever feature writes it: what it marks its code with, the checks for
/// `@NonNull`, which most features write for a field or a parameter that has it, and the annotations that a
/// `lombok.config` asks for by a word (`lombok.addNullAnnotations = jspecify`, `checkerframework`).
const ANY_FEATURE: &[&str] = &[
    "android.support.annotation.NonNull",
    "android.support.annotation.Nullable",
    "androidx.annotation.NonNull",
    "androidx.annotation.Nullable",
    "com.google.common.base.Preconditions",
    "edu.umd.cs.findbugs.annotations.NonNull",
    "edu.umd.cs.findbugs.annotations.Nullable",
    "edu.umd.cs.findbugs.annotations.SuppressFBWarnings",
    "jakarta.annotation.Generated",
    "jakarta.annotation.Nonnull",
    "jakarta.annotation.Nullable",
    "java.lang.AssertionError",
    "java.lang.Deprecated",
    "java.lang.IllegalArgumentException",
    "java.lang.NullPointerException",
    "java.lang.Object",
    "java.lang.Override",
    "java.lang.String",
    "java.lang.SuppressWarnings",
    "java.util.Objects",
    "javax.annotation.Generated",
    "javax.annotation.Nonnull",
    "javax.annotation.Nullable",
    "lombok.Generated",
    "org.checkerframework.checker.calledmethods.qual.CalledMethods",
    "org.checkerframework.checker.nullness.qual.NonNull",
    "org.checkerframework.checker.nullness.qual.Nullable",
    "org.checkerframework.common.aliasing.qual.Unique",
    "org.checkerframework.common.returnsreceiver.qual.This",
    "org.checkerframework.dataflow.qual.Pure",
    "org.checkerframework.dataflow.qual.SideEffectFree",
    "org.eclipse.jdt.annotation.NonNull",
    "org.eclipse.jdt.annotation.Nullable",
    "org.jetbrains.annotations.NotNull",
    "org.jetbrains.annotations.Nullable",
    "org.jmlspecs.annotation.NonNull",
    "org.jmlspecs.annotation.Nullable",
    "org.jspecify.annotations.NonNull",
    "org.jspecify.annotations.Nullable",
    "org.netbeans.api.annotations.common.NonNull",
    "org.netbeans.api.annotations.common.NullAllowed",
    "org.springframework.lang.NonNull",
    "org.springframework.lang.Nullable",
];

const CONSTRUCTOR: &[&str] = &["java.beans.ConstructorProperties"];

/// `equals`, `hashCode` and `toString`, and a constructor.
const VALUE: &[&str] = &[
    "java.beans.ConstructorProperties",
    "java.lang.Double",
    "java.lang.Float",
    "java.util.Arrays",
];

/// `@Getter(lazy = true)`.
const BOXES: &[&str] = &[
    "java.lang.Boolean",
    "java.lang.Byte",
    "java.lang.Character",
    "java.lang.Double",
    "java.lang.Float",
    "java.lang.Integer",
    "java.lang.Long",
    "java.lang.Short",
    "java.util.concurrent.atomic.AtomicReference",
];

const LOCKS: &[&str] = &[
    "java.util.concurrent.locks.Lock",
    "java.util.concurrent.locks.ReadWriteLock",
    "java.util.concurrent.locks.ReentrantLock",
    "java.util.concurrent.locks.ReentrantReadWriteLock",
];

const JACKSON: &[&str] = &[
    "com.fasterxml.jackson.databind.annotation.JsonDeserialize",
    "com.fasterxml.jackson.databind.annotation.JsonPOJOBuilder",
];

const FUNCTIONS: &[&str] = &[
    "java.lang.Boolean",
    "java.util.function.DoubleUnaryOperator",
    "java.util.function.Function",
    "java.util.function.IntUnaryOperator",
    "java.util.function.LongUnaryOperator",
    "java.util.function.UnaryOperator",
];

/// `@Singular`: Guava's by the field's type, or for the JDK's too with `lombok.singular.useGuava`.
const COLLECTIONS: &[&str] = &[
    "com.google.common.collect.ImmutableBiMap",
    "com.google.common.collect.ImmutableCollection",
    "com.google.common.collect.ImmutableList",
    "com.google.common.collect.ImmutableMap",
    "com.google.common.collect.ImmutableSet",
    "com.google.common.collect.ImmutableSortedMap",
    "com.google.common.collect.ImmutableSortedSet",
    "com.google.common.collect.ImmutableTable",
    "com.google.common.collect.Table",
    "java.lang.Integer",
    "java.lang.Iterable",
    "java.util.ArrayList",
    "java.util.Collection",
    "java.util.Collections",
    "java.util.LinkedHashMap",
    "java.util.LinkedHashSet",
    "java.util.List",
    "java.util.Map",
    "java.util.NavigableMap",
    "java.util.NavigableSet",
    "java.util.Set",
    "java.util.SortedMap",
    "java.util.SortedSet",
    "java.util.TreeMap",
    "java.util.TreeSet",
];

/// Every public type of Lombok 1.18.38 (compared with its published jar) but `ConfigurationKeys`,
/// with the most that its code may use of a type the file does not name. One that is not here may
/// use anything ([`unwritten`]).
///
/// Nothing, since the types they work with are written in the file:
/// - what works on the annotated class's own fields and constructors, and on its superclass's
///   constructors and builder: the accessors, the constructors, the builders, `@With`, `@WithBy`,
///   `@StandardException`, `@Jacksonized`, the field and class settings. The builder is a type nested in
///   the superclass, which the file need not name and [`Generator::Named`] guards with it;
/// - `@Builder.ObtainVia`, which names a member of that class or of its supertypes in a string, and
///   `@Synchronized("lock")`, a field of that class;
/// - `@Delegate`, which calls the methods of the field's type or of `types`, and those types' supertypes',
///   guarded with the type that the file names;
/// - `@ExtensionMethod`, which calls static methods of the classes it lists;
/// - `@ToString` and `@EqualsAndHashCode`, which on other types call only what every object has, an implicit
///   use whether or not Lombok is there;
/// - `val` and `var`, `@NonNull`, `@SneakyThrows`, `@Singular`, `@Generated` and the loggers, which call the
///   JDK's, Lombok's or a library's code or none.
///
/// **Last, the types whose names its code writes** (`org.slf4j.LoggerFactory`), besides [`ANY_FEATURE`]'s, for a
/// view that declares one itself. A type nested in one counts with it. Compared with what `delombok` of 1.18.38
/// writes for a program of each feature, with and without the settings that name a type, and with the names in its
/// handlers' code. A name of `java.*` is listed like any other. Left out: a type that a `lombok.config` names
/// itself (`lombok.addNullAnnotations = CUSTOM:…`), which `jfl_application::lombok_config` reads there (IDX-64);
/// `@CustomLog`'s is covered by [`Beyond::Statics`].
///
/// And the methods it may add to the class it stands on, for what a type below inherits: an accessor for a
/// field; `@Delegate` and a builder (`toBuilder`, and any method in a builder the file declares itself), any. What the
/// others add is no instance method: constructors, fields, types, static methods.
///
/// Sorted. Pinned by: `processors::tests::should_know_what_each_lombok_feature_may_use_when_a_file_imports_it`.
pub(crate) const LOMBOK_FEATURES: [(&str, Beyond, Added, &[&str]); 46] = [
    ("AccessLevel", Beyond::Nothing, Added::Others, &[]),
    ("Accessors", Beyond::Nothing, Added::Others, &[]),
    (
        "AllArgsConstructor",
        Beyond::Nothing,
        Added::Others,
        CONSTRUCTOR,
    ),
    ("Builder", Beyond::Nothing, Added::Any, VALUE),
    // `@Cleanup var r = open()` calls `close()` on what `open` returns; `@Cleanup("free")`, `free()`.
    (
        "Cleanup",
        Beyond::NoArguments,
        Added::Others,
        &["java.util.Collections"],
    ),
    (
        "CommonsLog",
        Beyond::Nothing,
        Added::Others,
        &[
            "org.apache.commons.logging.Log",
            "org.apache.commons.logging.LogFactory",
        ],
    ),
    // `lombok.config` names the factory's static method (`lombok.log.custom.declaration`).
    ("CustomLog", Beyond::Statics, Added::Others, &[]),
    ("Data", Beyond::Nothing, Added::Accessors, VALUE),
    ("Delegate", Beyond::Nothing, Added::Any, &[]),
    (
        "EqualsAndHashCode",
        Beyond::Nothing,
        Added::Accessors,
        VALUE,
    ),
    ("ExtensionMethod", Beyond::Nothing, Added::Others, &[]),
    ("FieldDefaults", Beyond::Nothing, Added::Others, &[]),
    ("FieldNameConstants", Beyond::Nothing, Added::Others, &[]),
    (
        "Flogger",
        Beyond::Nothing,
        Added::Others,
        &["com.google.common.flogger.FluentLogger"],
    ),
    ("Generated", Beyond::Nothing, Added::Others, &[]),
    ("Getter", Beyond::Nothing, Added::Accessors, BOXES),
    ("Helper", Beyond::Nothing, Added::Others, &[]),
    (
        "JBossLog",
        Beyond::Nothing,
        Added::Others,
        &["org.jboss.logging.Logger"],
    ),
    ("Jacksonized", Beyond::Nothing, Added::Others, JACKSON),
    // `@Locked.Read("rw")` calls `lock()` on what the field's own `readLock()` returns.
    ("Locked", Beyond::NoArguments, Added::Others, LOCKS),
    (
        "Log",
        Beyond::Nothing,
        Added::Others,
        &["java.util.logging.Logger"],
    ),
    (
        "Log4j",
        Beyond::Nothing,
        Added::Others,
        &["org.apache.log4j.Logger"],
    ),
    (
        "Log4j2",
        Beyond::Nothing,
        Added::Others,
        &[
            "org.apache.logging.log4j.LogManager",
            "org.apache.logging.log4j.Logger",
        ],
    ),
    ("Lombok", Beyond::Nothing, Added::Others, &[]),
    ("NoArgsConstructor", Beyond::Nothing, Added::Others, &[]),
    ("NonFinal", Beyond::Nothing, Added::Others, &[]),
    ("NonNull", Beyond::Nothing, Added::Others, &[]),
    ("PackagePrivate", Beyond::Nothing, Added::Others, &[]),
    (
        "RequiredArgsConstructor",
        Beyond::Nothing,
        Added::Others,
        CONSTRUCTOR,
    ),
    ("Setter", Beyond::Nothing, Added::Accessors, &[]),
    ("Singular", Beyond::Nothing, Added::Others, COLLECTIONS),
    (
        "Slf4j",
        Beyond::Nothing,
        Added::Others,
        &["org.slf4j.Logger", "org.slf4j.LoggerFactory"],
    ),
    (
        "SneakyThrows",
        Beyond::Nothing,
        Added::Others,
        &["java.lang.Throwable", "lombok.Lombok"],
    ),
    (
        "StandardException",
        Beyond::Nothing,
        Added::Others,
        &["java.beans.ConstructorProperties", "java.lang.Throwable"],
    ),
    ("SuperBuilder", Beyond::Nothing, Added::Any, VALUE),
    ("Synchronized", Beyond::Nothing, Added::Others, &[]),
    ("ToString", Beyond::Nothing, Added::Accessors, VALUE),
    ("Tolerate", Beyond::Nothing, Added::Others, &[]),
    (
        "UtilityClass",
        Beyond::Nothing,
        Added::Others,
        &["java.lang.UnsupportedOperationException"],
    ),
    ("Value", Beyond::Nothing, Added::Accessors, VALUE),
    ("With", Beyond::Nothing, Added::Accessors, &[]),
    ("WithBy", Beyond::Nothing, Added::Accessors, FUNCTIONS),
    ("Wither", Beyond::Nothing, Added::Accessors, &[]),
    (
        "XSlf4j",
        Beyond::Nothing,
        Added::Others,
        &["org.slf4j.ext.XLogger", "org.slf4j.ext.XLoggerFactory"],
    ),
    ("val", Beyond::Nothing, Added::Others, &[]),
    ("var", Beyond::Nothing, Added::Others, &[]),
];

/// One bit for the first six bytes of `name`, the length of the shortest package on the list; none for a
/// shorter name. Two names may share it.
const fn head(name: &str) -> u128 {
    let Some(&[a, b, c, d, e, f]) = name.as_bytes().first_chunk() else {
        return 0;
    };
    // The top seven bits of a product mix all six.
    let mixed = u64::from_le_bytes([a, b, c, d, e, f, 0, 0]).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    1_u128.rotate_left((mixed >> 57) as u32)
}

/// Each of [`PROCESSOR_PACKAGES`]' [`head`]s.
const HEADS: u128 = heads(&PROCESSOR_PACKAGES);

const fn heads(packages: &[(&str, Generator)]) -> u128 {
    match packages {
        [] => 0,
        [(package, _), rest @ ..] => head(package) | heads(rest),
    }
}

/// What a processor's code may use when `name`, dotted, is one of its packages or in one
/// ([`PROCESSOR_PACKAGES`]).
fn processor(name: &str) -> Generator {
    // Most names begin like no package on the list (`Test`, `java.util.List`).
    if HEADS & head(name) == 0 {
        return Generator::None;
    }
    // A package is a prefix of the name, so it sorts last of those not after it.
    let after = PROCESSOR_PACKAGES.partition_point(|(package, _)| *package <= name);
    let nearest = after
        .checked_sub(1)
        .and_then(|at| PROCESSOR_PACKAGES.get(at));
    nearest
        .filter(|(package, _)| {
            name.strip_prefix(package)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
        })
        .map_or(Generator::None, |(_, uses)| *uses)
}

/// The annotations of `summary`'s sites, each as the file writes it when a qualifier stands right
/// before it (`lombok.Cleanup`), else by its simple name. These are all of a file's, those on a local, a
/// parameter or a type use with them, which no declaration holds. A name with white space or a comment inside
/// it is there in parts: [`named_apart`] puts it together.
fn written_annotations(summary: &FileSummary) -> impl Iterator<Item = Cow<'_, str>> {
    let annotated = summary.references().iter().enumerate();
    annotated
        .filter(|(_, site)| site.shape == RefShape::Annotation)
        .map(|(at, site)| written(summary, at, site))
}

/// The annotation at `site`, the file's `at`th, with the qualifier right before it.
fn written<'s>(summary: &'s FileSummary, at: usize, site: &ReferenceSite) -> Cow<'s, str> {
    let mut written = Cow::Borrowed(summary.str(site.name));
    let mut first = site;
    let before = summary.references().get(..at).unwrap_or(&[]);
    for before in before.iter().rev().take_while(|site| {
        let qualifies = qualifies(site, first);
        first = site;
        qualifies
    }) {
        written = Cow::Owned(format!("{}.{written}", summary.str(before.name)));
    }
    written
}

/// The most segments of a qualified name that [`named_apart`] puts together.
const MAX_SEGMENTS: usize = 6;

/// The annotations that `summary`'s sites may name qualified with white space or a comment inside the name, each with
/// its site ([`apart`]).
fn named_apart(summary: &FileSummary) -> impl Iterator<Item = (&ReferenceSite, String)> {
    let annotations = summary.references().iter().enumerate();
    annotations
        .filter(|(_, site)| site.shape == RefShape::Annotation)
        .filter_map(|(at, site)| Some((site, apart(summary, at, site)?)))
}

/// The annotation at `site`, the file's `at`th, if it may be qualified with white space or a comment inside the name
/// (`@lombok /* x */ .Cleanup`): plain names stand before it, as a qualifier's segments do, and it is taken from the
/// first segment of a package on the list on. Two names that only follow one another (`@A(lombok) @B`) make one too,
/// which is then a doubt.
fn apart(summary: &FileSummary, at: usize, site: &ReferenceSite) -> Option<String> {
    let before = summary
        .references()
        .get(at.saturating_sub(MAX_SEGMENTS)..at)?;
    let mut plain = before
        .iter()
        .rev()
        .take_while(|s| s.shape == RefShape::Name);
    let from_end = plain.position(|s| is_root(summary.str(s.name)))?;
    let first = before.len().checked_sub(from_end)?.checked_sub(1)?;
    let mut name = String::new();
    for part in before.get(first..)? {
        name.push_str(summary.str(part.name));
        name.push('.');
    }
    name.push_str(summary.str(site.name));
    Some(name)
}

/// Whether `segment` is the first of a package on the list.
fn is_root(segment: &str) -> bool {
    // By its length first: every name before an annotation is asked.
    match segment.len() {
        2 => segment == "io",
        3 => segment == "com" || segment == "org",
        5 => segment == "javax",
        6 => segment == "dagger" || segment == "lombok",
        7 => segment == "jakarta",
        8 => segment == "androidx",
        _ => false,
    }
}

/// Whether exactly a dot is between `before` and `site`.
fn qualifies(before: &ReferenceSite, site: &ReferenceSite) -> bool {
    before.range.end().get().checked_add(1) == Some(site.range.start().get())
}

/// The processor of the annotation that is the second of `pair`, the file's `at`th site, by its qualifier. Apart
/// from the loop over every site of every file, which is slower with this in it.
#[inline(never)]
fn qualified(summary: &FileSummary, at: usize, pair: &[ReferenceSite]) -> Generator {
    let [before, site] = pair else {
        return Generator::None;
    };
    let next_to = qualifies(before, site).then(|| processor(&written(summary, at, site)));
    let apart = apart(summary, at, site).map(|name| processor(&name));
    next_to.max(apart).unwrap_or_default()
}

/// The known annotation processor `summary` uses ([`PROCESSOR_PACKAGES`]): an import from one of
/// its packages, an annotation named qualified in one, or any annotation in a file of such a package,
/// which needs neither. Of several, the one whose code may use the most.
///
/// Pinned by: `processors::tests::should_see_a_processor_when_a_file_imports_or_names_one`.
pub(crate) fn generator(summary: &FileSummary) -> Generator {
    let imports = summary.imports().iter().map(|i| summary.str(i.name));
    let declared = summary
        .declarations()
        .flat_map(|(_, d)| summary.list(d.annotations));
    let named = imports.chain(declared).map(processor).max();
    let sites = summary.references();
    let own = summary
        .package()
        .map(processor)
        .filter(|_| sites.iter().any(|s| s.shape == RefShape::Annotation));
    // One written plain names no package: a qualifier's last segment, a plain name, stands before the others.
    let elsewhere = (1_usize..)
        .zip(sites.windows(2))
        .filter(|(_, pair)| {
            matches!(pair, [before, site]
                if site.shape == RefShape::Annotation && before.shape == RefShape::Name)
        })
        .map(|(at, pair)| qualified(summary, at, pair))
        .max();
    named.max(own).max(elsewhere).unwrap_or_default()
}

/// Whether `name`, dotted, is Lombok's package or in it.
fn of_lombok(name: &str) -> bool {
    name == "lombok" || name.starts_with("lombok.")
}

/// The feature of Lombok that `name`, dotted, is or is inside (`lombok.Builder.Default`: `Builder`).
fn lombok_feature(name: &str) -> Option<&str> {
    let rest = name.strip_prefix("lombok.")?;
    rest.split('.')
        .find(|s| s.starts_with(|c: char| c.is_uppercase()) || matches!(*s, "val" | "var"))
}

/// What Lombok's code in `summary`'s file may call that the file writes neither by name nor by type, the
/// methods it may add to its classes, and the types it names ([`LOMBOK_FEATURES`]). A file that imports from Lombok
/// and has an annotation of a listed simple name uses that feature, since an on-demand import does not say whose the name is.
///
/// Pinned by: `processors::tests::should_know_what_each_lombok_feature_may_use_when_a_file_imports_it`.
fn unwritten(summary: &FileSummary) -> (Unwritten, Added, Vec<&'static [&'static str]>) {
    let mut unwritten = Unwritten::default();
    let mut writes: BTreeSet<&'static [&'static str]> = BTreeSet::new();
    let mut adds = Added::None;
    let known = |feature: &str| {
        let at = LOMBOK_FEATURES.binary_search_by(|(name, ..)| (*name).cmp(feature));
        at.ok().and_then(|at| LOMBOK_FEATURES.get(at))
    };
    let mut add = |feature: &str| {
        let known = known(feature);
        adds = adds.max(known.map_or(Added::Any, |(_, _, adds, _)| *adds));
        writes.insert(ANY_FEATURE);
        writes.extend(
            known
                .map(|(.., names)| *names)
                .filter(|names| !names.is_empty()),
        );
        match known.map(|(_, beyond, ..)| beyond) {
            Some(Beyond::Nothing) => {}
            Some(Beyond::NoArguments) => unwritten.no_arguments = true,
            Some(Beyond::Statics) => unwritten.statics = true,
            None => unwritten.anything = true,
        }
    };
    for import in summary.imports() {
        if let Some(feature) = lombok_feature(summary.str(import.name)) {
            add(feature);
        }
    }
    let imported = summary
        .imports()
        .iter()
        .any(|i| of_lombok(summary.str(i.name)));
    // One with white space or a comment inside its name is there in parts.
    let apart = named_apart(summary).map(|(_, name)| Cow::Owned(name));
    for written in written_annotations(summary).chain(apart) {
        if let Some(feature) = lombok_feature(&written) {
            add(feature);
        } else if imported {
            // `@Locked.Read`: the feature may be any segment.
            for segment in written.split('.').filter(|name| known(name).is_some()) {
                add(segment);
            }
        }
    }
    (unwritten, adds, writes.into_iter().collect())
}

/// Whether `name`, an annotation as `summary` writes it, may be of a package that `listed` takes: named
/// qualified, imported from one, or one that an on-demand import of such a package, or the file's own
/// package, may name.
fn may_be_of(summary: &FileSummary, name: &str, listed: impl Fn(&str) -> bool) -> bool {
    let imports = summary.imports();
    let on_demand = || {
        let on_demand = imports.iter().filter(|i| i.on_demand);
        on_demand.map(|i| summary.str(i.name))
    };
    let first = name.split('.').next().unwrap_or(name);
    let mut single = imports.iter().filter(|i| !i.on_demand).filter(|i| {
        let imported = summary.str(i.name);
        imported.rsplit('.').next() == Some(first)
    });
    if let Some(import) = single.next() {
        return listed(summary.str(import.name));
    }
    // A package's segment before a dot: qualified, so no on-demand import names it. A name alone may
    // be a type's in lower case.
    if first != name && first.starts_with(|c: char| c.is_ascii_lowercase()) {
        return listed(name);
    }
    if summary.package().is_some_and(&listed) {
        return true;
    }
    // javac refuses a name that two on-demand imports both have, so beside the JDK's no processor's
    // package has it. The name alone says nothing: a processor may have a `Target`.
    let not_a_processor_s = META_ANNOTATIONS.contains(&first)
        && on_demand().any(|package| package == "java.lang.annotation");
    !not_a_processor_s && on_demand().any(listed)
}

/// The annotation types `summary` declares that carry an annotation of a known processor ([`may_be_of`]).
///
/// Pinned by: `processors::tests::should_name_only_the_annotation_types_that_carry_a_processor_s_when_a_file_declares_some`.
fn composed(summary: &FileSummary) -> Vec<DeclId> {
    let of_one = |name: &str| may_be_of(summary, name, |name| processor(name) != Generator::None);
    summary
        .declarations()
        .filter(|(_, d)| d.kind == DeclKind::Annotation && summary.list(d.annotations).any(of_one))
        .map(|(id, _)| id)
        .collect()
}

/// The packages on the list none of whose annotations is `@Inherited`, so that a class says nothing by them of one
/// below it. Any other passes them on, known or not: JMH's `@State` is, and its harness runs the benchmarks of an
/// abstract class for each class below.
///
/// Read with `javap -v`, every annotation type of each: `jakarta.inject-api` 2.0.1, `javax.inject` 1,
/// `jakarta.persistence-api` 3.2.0, `javax.persistence-api` 2.2 and Lombok 1.18.38.
///
/// A processor could treat one as inherited all the same. Two were run with javac and do not: Micronaut 4.7.0 writes
/// no definition for a class below one with `jakarta.inject`'s annotations, and hibernate-jpamodelgen 5.6.15 no
/// metamodel for a class below one with `javax.persistence`'s. **A premise, not shown,** for every other processor,
/// Hibernate with `jakarta.persistence` included.
///
/// Pinned by: `jfl-composition`'s
/// `tests/definitions/generated.rs::should_say_generated_code_beside_when_a_type_above_passes_no_annotation_on`.
pub(crate) const PASS_ON_NONE: [&str; 5] = [
    "jakarta.inject",
    "jakarta.persistence",
    "javax.inject",
    "javax.persistence",
    "lombok",
];

/// The types `summary` declares with an annotation on or in them that a type below may have too, being of a processor
/// that is not in [`PASS_ON_NONE`].
fn passes_on(summary: &FileSummary) -> Vec<DeclId> {
    let listed = |name: &str| {
        let harmless = |package: &str| {
            name.strip_prefix(package)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
        };
        processor(name) != Generator::None && !PASS_ON_NONE.iter().any(|p| harmless(p))
    };
    let mut places: Vec<ByteOffset> = Vec::new();
    for (at, site) in summary.references().iter().enumerate() {
        if site.shape == RefShape::Annotation
            && may_be_of(summary, &written(summary, at, site), listed)
        {
            places.push(site.range.start());
        }
    }
    let apart = named_apart(summary).filter(|(_, name)| listed(name));
    places.extend(apart.map(|(site, _)| site.range.start()));
    if places.is_empty() {
        return Vec::new();
    }
    summary.types_holding(&places)
}

/// Annotations for annotation types that `java.lang.annotation` has in every JDK.
const META_ANNOTATIONS: [&str; 5] = [
    "Documented",
    "Inherited",
    "Repeatable",
    "Retention",
    "Target",
];

/// Whether the types of a file may hold members its source does not declare: Lombok rewrites the
/// classes it annotates inside javac (accessors, constructors, a `log` field, a `Fields` type),
/// so a file that imports it or names one of its annotations qualified is treated as having
/// members outside the index. Other annotation processors write new files, which are not in the
/// view and so are outside anyway.
///
/// Pinned by: `resolve::tests::should_count_members_outside_when_a_file_uses_lombok`.
fn generates_members(summary: &FileSummary) -> bool {
    summary
        .imports()
        .iter()
        .any(|i| of_lombok(summary.str(i.name)))
        || summary
            .declarations()
            .any(|(_, d)| summary.list(d.annotations).any(of_lombok))
}

/// What Java decides about a file when the name tables are built: Lombok may add members to its
/// types ([`generates_members`]) and call what the file does not write ([`unwritten`]), a known annotation
/// processor may generate sources from it ([`generator`]), and its own annotation types may carry one's
/// ([`composed`]), which of its types may pass one's on ([`passes_on`]), and whether the file may put an interface on an
/// object ([`makes_proxies`]).
pub(crate) fn facts(summary: &FileSummary) -> FileFacts {
    let generator = generator(summary);
    // Most files use none, and then have neither, nor members of Lombok's: `generator` asks the same names.
    let ((unwritten, adds, writes), composed, passes_on) = if generator == Generator::None {
        (Default::default(), Vec::new(), Vec::new())
    } else {
        (unwritten(summary), composed(summary), passes_on(summary))
    };
    let some = if generator != Generator::None && generates_members(summary) {
        Added::Others
    } else {
        Added::None
    };
    FileFacts {
        adds: adds.max(some),
        generator,
        unwritten,
        writes,
        composed,
        passes_on,
        makes_proxies: makes_proxies(summary),
    }
}

/// Whether the file may have Groovy's library put an interface on an object ([`makes_a_proxy`]): by the names it writes, a
/// declaration's own included, or by a class below one of the two whose static `asType` does it, which another file may then
/// call by that class. The words are sought among the file's distinct names, not at each of its sites, and by their
/// length first: every name of the view is looked at here.
///
/// Pinned by: `processors::tests::should_count_a_file_when_it_writes_a_word_that_makes_a_proxy` and `jfl-composition`'s
/// `tests/definitions/lent.rs::should_count_a_file_when_it_may_have_groovy_s_library_put_an_interface_on_an_object`.
fn makes_proxies(summary: &FileSummary) -> bool {
    let parts = summary.parts();
    let text = parts.text.as_bytes();
    let words: Vec<&[u8]> = parts
        .strings
        .iter()
        .filter(|span| matches!(span.len, 6 | 9 | 10 | 14 | 15 | 19..=21 | 32))
        .filter_map(|span| {
            let start = usize::try_from(span.start).ok()?;
            let end = start.checked_add(usize::try_from(span.len).ok()?)?;
            text.get(start..end)
                .filter(|name| is_proxy_word(name) || is_with_as_type(name))
        })
        .collect();
    let segment = |word: &str| {
        let imports = summary.imports().iter().map(|i| summary.str(i.name));
        let mut names = imports.chain(summary.package());
        names.any(|name| name.split('.').any(|segment| segment == word))
    };
    makes_a_proxy(|word| words.contains(&word.as_bytes()) || (word == "groovy" && segment(word)))
        || (words.iter().any(|word| is_with_as_type(word))
            && summary.declarations().any(|(_, d)| {
                let above = |name: &str| is_with_as_type(last_segment(name).as_bytes());
                d.kind == DeclKind::Class && summary.list(d.supertypes).any(above)
            }))
}

/// Whether `name` is one of Groovy's classes whose static `asType` puts an interface on an object.
const fn is_with_as_type(name: &[u8]) -> bool {
    matches!(name, b"DefaultGroovyMethods" | b"ScriptBytecodeAdapter")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resolve::tests::{file, range};
    use jfl_application::queries::snapshot::Snapshot;
    use jfl_domain::{Arity, DeclarationInput, Language, Modifiers, SummaryBuilder};

    #[test]
    fn should_be_sorted_with_none_below_another_when_processor_packages_are_searched() {
        // given
        let packages = PROCESSOR_PACKAGES.map(|(package, _)| package);
        // when
        let wrong: Vec<_> = packages
            .windows(2)
            .filter(|w| w[0] >= w[1] || w[1].starts_with(&format!("{}.", w[0])))
            .collect();
        let skipped: Vec<&str> = packages
            .into_iter()
            .filter(|p| processor(p) == Generator::None)
            .collect();
        // then: nor is one of them a name that the search skips
        assert_eq!(wrong, Vec::<&[&str]>::new());
        assert_eq!(skipped, Vec::<&str>::new());
    }

    #[test]
    fn should_find_what_a_search_of_the_whole_list_finds_when_a_name_is_looked_up() {
        // given: of each package the name itself, names in it, and names that only look like one in it
        let mut names: Vec<String> = PROCESSOR_PACKAGES
            .iter()
            .flat_map(|(package, _)| {
                let short = package.get(..package.len() - 1).unwrap();
                ["", ".A", ".a.b.A", ".A.B", "x", "x.A", ".", " .A"]
                    .map(|end| format!("{package}{end}"))
                    .into_iter()
                    .chain([
                        short.to_owned(),
                        format!("{short}.A"),
                        format!("x{package}"),
                    ])
            })
            .collect();
        names.extend(
            ["", "a", "Test", "java.util.List", "javax.injec", "daggé.A"].map(String::from),
        );
        let whole = |name: &str| {
            PROCESSOR_PACKAGES
                .iter()
                .filter(|(package, _)| name == *package || name.starts_with(&format!("{package}.")))
                .map(|(_, uses)| *uses)
                .max()
                .unwrap_or_default()
        };
        // when
        let wrong: Vec<&String> = names
            .iter()
            .filter(|name| processor(name) != whole(name))
            .collect();
        // and in a file: imported by name, on demand, nested, and written qualified
        let unseen: Vec<&str> = PROCESSOR_PACKAGES
            .into_iter()
            .filter(|(package, uses)| {
                let [name, on_demand, nested] =
                    ["A", "*", "A.B"].map(|end| format!("{package}.{end}"));
                [
                    annotated(Some("p"), &[&name], &[], &["A"]),
                    annotated(Some("p"), &[&on_demand], &[], &["A"]),
                    annotated(Some("p"), &[&nested], &[], &["B"]),
                    annotated(Some("p"), &[], &[], &["Test", &name]),
                    annotated(Some("p"), &[], &[], &[&nested]),
                    annotated(Some("p"), &[], &[("T", &[&name])], &[]),
                    annotated(Some(package), &[], &[], &["A"]),
                ]
                .iter()
                .any(|file| generator(file) != *uses)
            })
            .map(|(package, _)| package)
            .collect();
        // then
        assert_eq!(wrong, Vec::<&String>::new());
        assert_eq!(unseen, Vec::<&str>::new());
    }

    #[test]
    fn should_count_a_file_when_it_writes_a_word_that_makes_a_proxy() {
        // given: each word alone, and the words that say nothing alone
        let alone = [
            "ProxyGenerator",
            "ProxyGeneratorAdapter",
            "delegatingProxy",
            "getAsType",
            "instantiateDelegate",
            "instantiateDelegateWithBaseClass",
            "withTraits",
        ];
        let counts = |package: &str, imports: &[&str], names: &[&str]| {
            makes_proxies(&file("p/A.java", Some(package), imports, names).summary)
        };
        // when
        let missed: Vec<&str> = alone
            .into_iter()
            .filter(|word| !counts("p", &[], &["A", word]))
            .collect();
        // then
        assert_eq!(missed, Vec::<&str>::new());
        assert!(counts("p", &[], &["asType", "groovy"]));
        assert!(counts("p", &["org.codehaus.groovy.runtime.X"], &["asType"]));
        assert!(counts("org.codehaus.groovy.runtime", &[], &["asType"]));
        assert!(!counts("p", &["x.groovyish.Y"], &["asType"]));
        assert!(!counts("p", &["groovy.lang.Closure"], &["A"]));
        for name in [
            "DefaultGroovyMethods",
            "ScriptBytecodeAdapter",
            "getAsTypes",
        ] {
            assert!(!counts("p", &[], &[name]), "{name}");
        }
    }

    #[test]
    fn should_see_a_processor_when_a_file_imports_or_names_one() {
        // given: an import of a known processor's package, one of a package that only starts
        // like one, and an on-demand import of a known package
        let files = [
            file("p/A.java", Some("p"), &["org.mapstruct.Mapper"], &["A"]),
            file("p/B.java", Some("p"), &["lombokish.Thing"], &["B"]),
            file("p/C.java", Some("p"), &["jakarta.persistence"], &["C"]),
            file("p/D.java", Some("p"), &[], &["D"]),
            file(
                "p/E.java",
                Some("p"),
                &["org.openjdk.jmh.annotations.Benchmark"],
                &["E"],
            ),
            file(
                "p/F.java",
                Some("p"),
                &["org.openjdk.jmh.annotations", "javax.inject.Inject"],
                &["F"],
            ),
        ];
        // when
        let seen: Vec<Generator> = files.iter().map(|f| generator(&f.summary)).collect();
        let snapshot = Snapshot::new(files.to_vec(), &facts);
        // then: a harness uses only its own file's declarations, unless another processor is there
        assert_eq!(
            seen,
            [
                Generator::Beans,
                Generator::None,
                Generator::Named,
                Generator::None,
                Generator::Own,
                Generator::Named,
            ]
        );
        assert_eq!(snapshot.processor_files(), 4);
    }

    /// A summary of `package` with `imports` (`p.*`: on demand), the annotation types `types`, each with
    /// the annotations it carries, and the sites `written`, each a dotted annotation name of its own.
    fn annotated(
        package: Option<&str>,
        imports: &[&str],
        types: &[(&str, &[&str])],
        written: &[&str],
    ) -> FileSummary {
        let mut builder = SummaryBuilder::new(Language::Java);
        if let Some(package) = package {
            builder.package(package).unwrap();
        }
        for import in imports {
            let on_demand = import.strip_suffix(".*");
            let name = on_demand.unwrap_or(import);
            builder
                .import(name, false, on_demand.is_some(), range(0, 1))
                .unwrap();
        }
        for (name, annotations) in types {
            builder
                .declaration(&DeclarationInput {
                    kind: DeclKind::Annotation,
                    modifiers: Modifiers::PUBLIC,
                    parent: None,
                    name,
                    name_range: range(1, 2),
                    range: range(1, 3),
                    signature: name,
                    params: &[],
                    supertypes: &[],
                    permits: &[],
                    annotations,
                    javadoc: None,
                })
                .unwrap();
        }
        let mut at = 10_u32;
        for name in written {
            let segments: Vec<&str> = name.split('.').collect();
            for (i, segment) in segments.iter().enumerate() {
                let end = at.saturating_add(u32::try_from(segment.len()).unwrap());
                let shape = if i.saturating_add(1) == segments.len() {
                    RefShape::Annotation
                } else {
                    RefShape::Name
                };
                builder
                    .reference(segment, range(at, end), shape, Arity(0))
                    .unwrap();
                at = end.saturating_add(1);
            }
            at = at.saturating_add(10);
        }
        builder.finish()
    }

    #[test]
    fn should_see_a_processor_when_only_a_site_names_it() {
        // given: an annotation that no declaration holds (on a local, a parameter), one in a file of the
        // processor's own package, and three that say nothing
        let files = [
            annotated(Some("p"), &[], &[], &["lombok.Cleanup"]),
            annotated(
                Some("p"),
                &[],
                &[],
                &["Test", "org.immutables.value.Value.Include"],
            ),
            annotated(Some("org.mapstruct"), &[], &[], &["Mapper"]),
            annotated(Some("org.mapstruct"), &[], &[], &[]),
            annotated(Some("p"), &[], &[], &["Cleanup", "Mapper"]),
            annotated(Some("p"), &[], &[], &["lombokish.Cleanup"]),
        ];
        // when
        let seen = files.each_ref().map(generator);
        // then
        assert_eq!(
            seen,
            [
                Generator::Named,
                Generator::Beans,
                Generator::Beans,
                Generator::None,
                Generator::None,
                Generator::None,
            ]
        );
        assert!(facts(&files[0]).unwritten.no_arguments);
    }

    #[test]
    fn should_know_what_each_lombok_feature_may_use_when_a_file_imports_it() {
        // given
        let of = |beyond| Unwritten {
            no_arguments: beyond == Beyond::NoArguments,
            statics: beyond == Beyond::Statics,
            anything: false,
        };
        let names = LOMBOK_FEATURES.map(|(name, ..)| name);
        assert!(names.is_sorted());
        for (feature, beyond, adds, names) in LOMBOK_FEATURES {
            assert!(names.is_sorted(), "{feature}");
            let lists: Vec<_> = [names, ANY_FEATURE]
                .into_iter()
                .filter(|names| !names.is_empty())
                .collect();
            // when: imported, imported on demand, and written qualified
            let import = format!("lombok.{feature}");
            let imported = facts(&annotated(None, &[&import], &[], &[feature]));
            let on_demand = facts(&annotated(None, &["lombok.*"], &[], &[feature]));
            let qualified = facts(&annotated(None, &[], &[], &[&import]));
            // then
            for seen in [imported, on_demand, qualified] {
                assert_eq!(seen.unwritten, of(beyond), "{feature}");
                assert_eq!(seen.adds, adds, "{feature}");
                assert_eq!(seen.writes.len(), lists.len(), "{feature}");
                assert!(
                    lists.iter().all(|names| seen.writes.contains(names)),
                    "{feature}"
                );
                assert_eq!(seen.generator, Generator::Named, "{feature}");
            }
        }
        // and a feature that is not listed may use anything; another's annotation says nothing
        let new = facts(&annotated(None, &["lombok.experimental.Fresh"], &[], &[]));
        let nested = facts(&annotated(None, &["lombok.Builder.Default"], &[], &[]));
        let other = facts(&annotated(None, &["lombok.*"], &[], &["Test"]));
        let mapper = facts(&annotated(None, &["org.mapstruct.*"], &[], &["Cleanup"]));
        assert!(new.unwritten.anything && new.adds == Added::Any);
        assert_eq!(
            (other.adds, mapper.adds, nested.adds),
            (Added::Others, Added::None, Added::Any)
        );
        // and one written with a type inside it, imported on demand
        let inside = facts(&annotated(None, &["lombok.*"], &[], &["Locked.Read"]));
        assert!(inside.unwritten.no_arguments);
        for seen in [nested, other, mapper] {
            assert_eq!(seen.unwritten, Unwritten::default());
        }
    }

    #[test]
    fn should_name_only_the_annotation_types_that_carry_a_processor_s_when_a_file_declares_some() {
        // given: an import by name, on demand, and none; each file with an annotation type that carries
        // only the JDK's own
        let plain: (&str, &[&str]) = ("Plain", &["Retention", "Target", "java.lang.Deprecated"]);
        let named = annotated(
            Some("p"),
            &[
                "java.lang.annotation.Retention",
                "java.lang.annotation.Target",
                "javax.inject.Singleton",
                "q.Other",
            ],
            &[
                plain,
                ("Service", &["Retention", "Singleton"]),
                ("Mine", &["Other"]),
            ],
            &[],
        );
        let on_demand = annotated(
            Some("p"),
            &["java.lang.annotation.*", "javax.inject.*", "q.Other"],
            &[plain, ("Service", &["Singleton"]), ("Mine", &["Other"])],
            &[],
        );
        let qualified = annotated(
            Some("p"),
            &[],
            &[plain, ("Service", &["javax.inject.Singleton"])],
            &[],
        );
        // and one whose `@Target` only a processor's package can have
        let look_alike = annotated(
            Some("p"),
            &["org.mapstruct.*"],
            &[("Service", &["Target"]), ("Lower", &["target"])],
            &[],
        );
        let none = annotated(Some("p"), &[], &[("Service", &["Singleton"])], &[]);
        // when
        let seen =
            [named, on_demand, qualified, look_alike, none].map(|summary| facts(&summary).composed);
        // then
        let service = |at| vec![DeclId(at)];
        assert_eq!(
            seen,
            [
                service(1),
                service(1),
                service(1),
                vec![DeclId(0), DeclId(1)],
                Vec::new()
            ]
        );
    }
}
