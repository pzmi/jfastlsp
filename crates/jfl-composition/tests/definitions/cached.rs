//! A likely definition where cached JARs tell of the library types above it (PROJ-11): withheld where one has the name,
//! sent where none has, and never a proof.

use std::collections::BTreeSet;
use std::sync::Arc;

use jfl_application::QueryCache;
use jfl_application::library_files::ReadAt;
use jfl_application::library_indexer::{
    Allowance, JarCaps, JarDigest, LibraryError, LibraryIndexer, LibraryType, LibraryTypes,
};
use jfl_application::library_names::{LibraryNames, LibraryReader};
use jfl_domain::FileUri;
use jfl_testkit::contracts::library_indexer::{ClassFile, Member};
use jfl_testkit::exec::{InlinePool, block_on};
use jfl_testkit::fakes::library_files::MemoryLibraryFiles;
use jfl_testkit::fakes::library_indexer::{TextIndexer, text};

use super::given::World;
use super::layout::last;

const PATH: &str = "m/src/main/java/p/U.java";

const OBJECT: &[&str] = &["java/lang/Object"];

const fn member(name: &'static str) -> Member {
    Member {
        name,
        private: false,
    }
}

const fn library(
    entry: &'static str,
    name: &'static str,
    supertypes: &'static [&'static str],
    fields: &'static [Member],
    methods: &'static [Member],
) -> ClassFile {
    ClassFile {
        entry,
        name,
        supertypes,
        fields,
        methods,
        types: &[],
    }
}

/// `lib.Has` has `check` and `size` in one of its two versions, and `size`; `lib.Heir` is below it; `lib.Plain` has neither;
/// `lib.Open` is below a type that no JAR has.
const FIRST: &[ClassFile] = &[
    library("lib/Has.class", "lib/Has", OBJECT, &[], &[]),
    library("lib/Heir.class", "lib/Heir", &["lib/Has"], &[], &[]),
    library(
        "lib/Plain.class",
        "lib/Plain",
        OBJECT,
        &[],
        &[member("other")],
    ),
    library("lib/Open.class", "lib/Open", &["none/At"], &[], &[]),
    library(
        "lib/Plain$In.class",
        "lib/Plain$In",
        OBJECT,
        &[],
        &[member("check")],
    ),
];
const SECOND: &[ClassFile] = &[library(
    "lib/Has.class",
    "lib/Has",
    OBJECT,
    &[member("size")],
    &[member("check")],
)];

/// What the JARs say of `asked`.
fn names(asked: BTreeSet<Box<str>>) -> LibraryNames {
    let root = FileUri::from_path("/cache").unwrap();
    let files = MemoryLibraryFiles::default();
    files.write(&root, "a/1/a.jar", text(FIRST).as_bytes());
    files.write(&root, "a/2/a.jar", text(SECOND).as_bytes());
    let mut reader = LibraryReader::new(files, TextIndexer, vec![root]);
    block_on(reader.read(&InlinePool, asked)).unwrap()
}

/// A cache of queries that knows the JARs, as far as the files of `world` ask for them.
pub(super) fn cache(world: &World) -> QueryCache {
    let cache = QueryCache::new(jfl_composition::languages::resolvers());
    let asked = world.files().iter().flat_map(|(path, _)| {
        let summary = world.summary(path);
        cache.resolvers().library_types(&summary)
    });
    let asked = asked.map(String::into_boxed_str).collect();
    cache.set_libraries(Arc::new(names(asked)));
    cache
}

/// How many places are offered for the last `at` of `text`, with no JAR known and with them.
fn offered(text: &str, at: &str) -> [usize; 2] {
    offered_beside(&[], text, at)
}

/// The same with other files in the view.
fn offered_beside(beside: &[(&str, &str)], text: &str, at: &str) -> [usize; 2] {
    let files = [(PATH, text)].into_iter().chain(beside.iter().copied());
    let files = files.map(|(path, text)| (path.to_owned(), text.as_bytes().to_vec()));
    let mut world = World::new(files.collect());
    let none = QueryCache::new(jfl_composition::languages::resolvers());
    let known = cache(&world);
    [none, known].map(|cache| {
        let offset = last(&world, PATH, at);
        let answer = world.def(PATH, offset, &cache);
        assert_eq!(
            answer.possible().len(),
            answer.likely_definition().len(),
            "{text}"
        );
        answer.possible().len()
    })
}

/// A header and a class body, what is asked at, and the places offered without the JARs and with them.
const CASES: &[(&str, &str, &str, [usize; 2])] = &[
    // the three cases of a call, and a parent's name
    (
        "import lib.Has;\nclass U extends Has",
        CALL,
        "{ check",
        [1, 0],
    ),
    (
        "import lib.Heir;\nclass U extends Heir",
        CALL,
        "{ check",
        [1, 0],
    ),
    (
        "import lib.Plain;\nclass U extends Plain",
        CALL,
        "{ check",
        [1, 1],
    ),
    (
        "import lib.None;\nclass U extends None",
        CALL,
        "{ check",
        [1, 1],
    ),
    (
        "import lib.Open;\nclass U extends Open",
        CALL,
        "{ check",
        [1, 1],
    ),
    // however the type is named
    ("class U extends lib.Has", CALL, "{ check", [1, 0]),
    (
        "import lib.Plain;\nclass U implements Plain.In",
        CALL,
        "{ check",
        [1, 0],
    ),
    (
        "import lib.*;\nclass U extends Has",
        CALL,
        "{ check",
        [1, 1],
    ),
    // a type that is not known is no reason to send what another has
    (
        "import lib.*;\nclass U extends None implements lib.Has",
        CALL,
        "{ check",
        [1, 0],
    ),
    // a call that fits nothing: withheld by its arguments, unless nothing else can be meant
    ("class U extends lib.None", MISFIT, "{ check", [0, 0]),
    ("class U extends lib.Plain", MISFIT, "{ check", [0, 1]),
    // a receiver whose type is given
    (
        "class U extends lib.Has",
        "void check(U a) {}\n  void use(U b) { this.check(b); }",
        "this.check",
        [1, 0],
    ),
    (
        "class U extends lib.Has",
        "static void check(U a) {}\n}\nclass W {\n  void use(U b) { U.check(b); }",
        "U.check",
        [1, 0],
    ),
    // the class around is asked after the one the call is in
    (
        "class U extends lib.Has",
        "class V extends lib.Plain { void check(U a) {}\n  void use(U b) { check(b); } }",
        "{ check",
        [1, 1],
    ),
    (
        "class U",
        "void check(U a) {}\n  class V extends lib.Has {\n  void use(U b) { check(b); } }",
        "{ check",
        [1, 0],
    ),
    // static imports come after every class around
    (
        "import static lib.Has.*;\nclass U extends lib.Plain",
        CALL,
        "{ check",
        [1, 1],
    ),
    (
        "import static lib.Has.check;\nclass U extends lib.Plain",
        CALL,
        "{ check",
        [1, 1],
    ),
    // a call with no argument: the library's method is overridden by one that takes none, in the class or in one above it
    ("class U extends lib.Has", NONE, "{ check", [1, 1]),
    (
        "class U extends lib.Has",
        "void check() {}\n  void use() { this.check(); }",
        "this.check",
        [1, 1],
    ),
    (
        "class A extends lib.Has { void check() {} }\nclass U extends A",
        "void use() { check(); }",
        "{ check",
        [1, 1],
    ),
    // but not by one of an interface, nor by one with parameters, nor by the one of a class around
    (
        "interface I { default void check() {} }\nclass U extends lib.Has implements I",
        "void use() { check(); }",
        "{ check",
        [1, 0],
    ),
    (
        "class U extends lib.Has",
        "void check(U... a) {}\n  void use() { check(); }",
        "{ check",
        [1, 0],
    ),
    (
        "class U",
        "void check() {}\n  class V extends lib.Has {\n  void use() { check(); } }",
        "{ check",
        [1, 0],
    ),
    // nor by the one of a class around that overrides it, when a class further in extends the library's type: a member
    // class, an anonymous one, a local one, and a class inside the anonymous one
    (
        "import lib.Has;\nclass U extends Has",
        "void check() {}\n  class V extends Has {\n  void use() { check(); } }",
        "{ check",
        [1, 0],
    ),
    (
        "import lib.Has;\nclass U extends Has",
        "void check() {}\n  Object of() { return new Has() {\n  void use() { check(); } }; }",
        "{ check",
        [1, 0],
    ),
    (
        "import lib.Has;\nclass U extends Has",
        "void check() {}\n  void of() { class V extends Has {\n  void use() { check(); } } }",
        "{ check",
        [1, 0],
    ),
    (
        "import lib.Has;\nclass U extends Has",
        "void check() {}\n  Object of() { return new Has() { class V {\n  void use() { check(); } } }; }",
        "{ check",
        [1, 0],
    ),
    // a class further in that is known to lack it leaves the one around it meant
    (
        "class U extends lib.Has",
        "void check() {}\n  class V {\n  void use() { check(); } }",
        "{ check",
        [1, 1],
    ),
    // a method of every object is not known of the JDK's
    (
        "class U extends lib.Plain",
        "void notify(U a) {}\n  void use(U b) { notify(b); }",
        "{ notify",
        [1, 1],
    ),
];

const CALL: &str = "void check(U a) {}\n  void use(U b) { check(b); }";
const NONE: &str = "void check() {}\n  void use() { check(); }";
const MISFIT: &str = "void check(U a) {}\n  void use(U b) { check(1); }";

#[test]
fn should_withhold_only_what_a_library_type_above_may_be_meant_by_when_its_jar_is_cached() {
    for (header, body, at, want) in CASES {
        // given
        let text = match header.rsplit_once('\n') {
            Some((imports, class)) => format!("package p;\n{imports}\n{class} {{\n  {body}\n}}\n"),
            None => format!("package p;\n{header} {{\n  {body}\n}}\n"),
        };
        // when
        let got = offered(&text, at);
        // then
        assert_eq!(got, *want, "{text}");
    }
}

/// Another build may be compiled against a published version of the type, which may have the method that the call fits.
#[test]
fn should_take_a_static_import_for_not_known_when_it_leads_into_another_build() {
    // given: a call that the one method of the name cannot take, and which build its class is of
    let library = "package q;\npublic class T {\n  public static void check(String a) {}\n}\n";
    let text = "package p;\nimport static q.T.check;\nclass U extends lib.Plain {\n  void use(U b) { check(1); }\n}\n";
    let library = ("lib/src/main/java/q/T.java", library);
    // when
    let offered = ["settings.gradle", "m/settings.gradle"]
        .map(|settings| offered_beside(&[library, (settings, "")], text, "{ check"));
    // then: offered only where nothing else can be meant
    assert_eq!(offered, [[0, 1], [0, 0]]);
}

#[test]
fn should_ask_no_type_that_a_field_hides_when_the_use_is_of_a_field() {
    // given: a field of the class above the use, and one of the library's further up
    let world = |above: &str| {
        format!(
            "package p;\nclass A {above} {{ int size; }}\nclass B extends A {{ }}\ninterface C {{ }}\nclass U extends B implements C {{\n  int use() {{ return size; }}\n}}\n"
        )
    };
    let beside = "package p;\nimport lib.Has;\nclass A { int size; }\nclass U extends A implements Has {\n  int use() { return size; }\n}\n";
    // when
    let hidden = offered(&world("extends lib.Has"), "return size");
    let other = offered(beside, "return size");
    // then: the library's is hidden in the first, which is proved, and as near as the view's in the second
    assert_eq!((hidden, other), ([0, 0], [1, 0]));
}

#[test]
fn should_take_a_type_above_for_not_known_when_its_file_has_a_syntax_error() {
    // given: a call in a class below `B`, whose file is whole or not: what it seems to have may then be another type's
    const B: &str = "m/src/main/java/p/B.java";
    let below =
        |call: &str| format!("package p;\nclass U extends B {{\n  void use() {{ {call}; }}\n}}\n");
    let of = |parent: &str, body: &str| {
        format!("package p;\nimport lib.{parent};\nclass B extends {parent} {{\n  {body}\n}}\n")
    };
    let cases = [
        // `B` overrides the library's `check()`, while that is known
        ("check()", "Has", "void check() {}", [1, 1]),
        ("check()", "Has", "void check() {} void f( {}", [1, 0]),
        // no type of the JARs has a `check`: the call that fits nothing is sent only while `B` is known
        ("check(1)", "Plain", "void check(U a) {}", [0, 1]),
        ("check(1)", "Plain", "void check(U a) {} void f( {}", [0, 0]),
    ];
    for (call, parent, body, want) in cases {
        // when
        let got = offered_beside(&[(B, &of(parent, body))], &below(call), "{ check");
        // then
        assert_eq!(got, want, "{call}, {parent}: {body}");
    }
}

/// JARs in which every type has every one of `names`.
struct Every {
    packages: BTreeSet<Box<str>>,
    names: BTreeSet<Box<str>>,
}

impl LibraryIndexer for Every {
    /// No question here asks for it.
    fn has_digest(
        &self,
        _: &dyn ReadAt,
        _: &JarDigest,
        _: &mut Allowance,
    ) -> Result<bool, LibraryError> {
        Ok(false)
    }

    /// No question here asks for them.
    fn jars(
        &self,
        _: &dyn ReadAt,
        _: JarCaps,
        _: &mut Allowance,
    ) -> Result<Vec<Vec<u8>>, LibraryError> {
        Err(LibraryError::Malformed)
    }

    fn packages(
        &self,
        _: &dyn ReadAt,
        _: JarCaps,
        _: &mut Allowance,
    ) -> Result<BTreeSet<Box<str>>, LibraryError> {
        Ok(self.packages.clone())
    }

    /// No question here asks for them.
    fn type_names(
        &self,
        _: &dyn ReadAt,
        _: &BTreeSet<Box<str>>,
        _: JarCaps,
        _: &mut Allowance,
    ) -> Result<BTreeSet<Box<str>>, LibraryError> {
        Err(LibraryError::Malformed)
    }

    fn types(
        &self,
        _: &dyn ReadAt,
        wanted: &BTreeSet<Box<str>>,
        _: JarCaps,
        _: &mut Allowance,
    ) -> Result<LibraryTypes, LibraryError> {
        let of = LibraryType {
            supertypes: BTreeSet::new(),
            methods: self.names.clone(),
            fields: self.names.clone(),
            ..LibraryType::default()
        };
        Ok(LibraryTypes {
            types: wanted
                .iter()
                .map(|name| (name.clone(), of.clone()))
                .collect(),
            unread: BTreeSet::new(),
        })
    }
}

#[test]
fn should_change_no_proof_and_no_completeness_when_the_jars_are_known() {
    // given: every use of the project that javac's bindings are recorded for, and JARs in which each library type that
    // it asks for has every name that it writes; and a call that such a JAR withholds
    let mut files = World::shop().files().to_vec();
    let call = format!("package p;\nclass U extends lib.Has {{\n  {CALL}\n}}\n");
    files.push((PATH.to_owned(), call.into_bytes()));
    let mut world = World::new(files);
    let none = QueryCache::new(jfl_composition::languages::resolvers());
    let known = QueryCache::new(jfl_composition::languages::resolvers());
    let summaries = world.files().iter().map(|(path, _)| world.summary(path));
    let summaries: Vec<_> = summaries.collect();
    let asked = summaries
        .iter()
        .flat_map(|s| known.resolvers().library_types(s));
    let asked: BTreeSet<Box<str>> = asked.map(String::into_boxed_str).collect();
    let written = summaries.iter().flat_map(|s| {
        let name = |r: &jfl_domain::ReferenceSite| s.str(r.name).into();
        s.references().iter().map(name).collect::<Vec<Box<str>>>()
    });
    let every = Every {
        packages: asked
            .iter()
            .filter_map(|name| Some(name.rsplit_once('/')?.0.into()))
            .collect(),
        names: written.collect(),
    };
    let root = FileUri::from_path("/cache").unwrap();
    let files = MemoryLibraryFiles::default();
    files.write(&root, "a.jar", b"");
    let mut reader = LibraryReader::new(files, every, vec![root]);
    known.set_libraries(Arc::new(block_on(reader.read(&InlinePool, asked)).unwrap()));
    let sites: Vec<(String, u32)> = world
        .files()
        .iter()
        .filter(|(path, _)| {
            std::path::Path::new(path)
                .extension()
                .is_some_and(|e| e == "java")
        })
        .flat_map(|(path, _)| {
            let summary = world.summary(path);
            let at = |r: &jfl_domain::ReferenceSite| (path.clone(), r.range.start().get());
            summary.references().iter().map(at).collect::<Vec<_>>()
        })
        .collect();
    let mut withheld = 0_usize;
    // when
    let differ: Vec<&(String, u32)> = sites
        .iter()
        .filter(|(path, offset)| {
            let [before, after] = [&none, &known].map(|cache| world.def(path, *offset, cache));
            withheld += usize::from(after.possible().len() < before.possible().len());
            before.exact() != after.exact()
                || before.complete() != after.complete()
                || after
                    .possible()
                    .iter()
                    .any(|hit| !before.possible().contains(hit))
        })
        .collect();
    // then
    assert!(
        sites.len() > 100 && withheld > 0,
        "{} {withheld}",
        sites.len()
    );
    assert_eq!(differ, Vec::<&(String, u32)>::new());
}
