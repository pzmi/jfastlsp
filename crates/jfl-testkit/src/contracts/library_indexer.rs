//! The `library_indexer` contract (ver §5, plan §5.8): the packages of a JAR's class files and the types in them; of a type asked for its
//! supertypes and the names of its members, a private field's and member type's apart, never a private method's or a
//! constructor's; whether a file has a digest; every version of a type together;
//! a type that is not there is not named, and one of which a version is broken is said to be unread; a file that is no
//! JAR is refused; caps are kept. Checked the same way against [`crate::fakes::library_indexer::TextIndexer`] and
//! against `jfl-adapter-classfile` (`crates/jfl-adapter-classfile/tests/contract.rs`).

use std::collections::BTreeSet;

use jfl_application::library_indexer::{
    Allowance, JarCaps, JarDigest, LibraryError, LibraryIndexer, LibraryType, LibraryTypes,
};

use crate::fakes::library_files::MemoryFile;

/// A case the implementation failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Violation {
    /// The case's name.
    pub case: &'static str,
    /// What was wrong.
    pub detail: String,
}

/// A member of a class file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Member {
    /// Its name.
    pub name: &'static str,
    /// Whether it is private.
    pub private: bool,
}

/// A class file in a JAR.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClassFile {
    /// The entry's name.
    pub entry: &'static str,
    /// The type's name; no text at all for bytes that are no class file.
    pub name: &'static str,
    /// The superclass, then the superinterfaces.
    pub supertypes: &'static [&'static str],
    /// The fields.
    pub fields: &'static [Member],
    /// The methods.
    pub methods: &'static [Member],
    /// The member types, by their simple names.
    pub types: &'static [Member],
}

/// The indexer under test, and how a JAR that it reads is made.
pub trait Fixture {
    /// The indexer.
    type Indexer: LibraryIndexer;

    /// The indexer.
    fn indexer(&self) -> &Self::Indexer;

    /// The bytes of a JAR of these class files.
    fn jar(&self, classes: &[ClassFile]) -> Vec<u8>;

    /// The bytes of an Android archive with these entries.
    fn aar(&self, entries: &[(&str, &[u8])]) -> Vec<u8>;

    /// The digests that the indexer finds in a file of these bytes.
    fn digests(&self, bytes: &[u8]) -> [JarDigest; 2];
}

const fn open(name: &'static str) -> Member {
    Member {
        name,
        private: false,
    }
}

const fn private(name: &'static str) -> Member {
    Member {
        name,
        private: true,
    }
}

const OBJECT: &str = "java/lang/Object";

const KEPT: ClassFile = ClassFile {
    entry: "lib/Kept.class",
    name: "lib/Kept",
    supertypes: &["lib/Base", "java/lang/Runnable"],
    fields: &[open("size"), private("secret")],
    methods: &[
        open("<init>"),
        open("check"),
        open("check"),
        private("hidden"),
    ],
    types: &[open("In"), private("Own")],
};

const NESTED: ClassFile = ClassFile {
    entry: "lib/Kept$In.class",
    name: "lib/Kept$In",
    supertypes: &[OBJECT],
    fields: &[],
    methods: &[open("inside")],
    types: &[],
};

const LATER: ClassFile = ClassFile {
    entry: "META-INF/versions/11/lib/Kept.class",
    name: "lib/Kept",
    supertypes: &["lib/Base", "java/io/Closeable"],
    fields: &[],
    methods: &[open("close")],
    types: &[],
};

const BROKEN: ClassFile = ClassFile {
    entry: "META-INF/versions/17/lib/Kept.class",
    name: "",
    supertypes: &[],
    fields: &[],
    methods: &[],
    types: &[],
};

const UNNAMED: ClassFile = ClassFile {
    entry: "Top.class",
    name: "Top",
    supertypes: &[OBJECT],
    fields: &[],
    methods: &[],
    types: &[],
};

type Case<F> = fn(&F) -> Result<(), String>;

/// Runs every case; an empty list is a pass.
pub fn check<F: Fixture>(fixture: &F) -> Vec<Violation> {
    let cases: [(&'static str, Case<F>); 12] = [
        ("names_the_packages", names_the_packages),
        ("names_the_types_of_packages", names_the_types_of_packages),
        ("names_no_type_or_refuses", names_no_type_or_refuses),
        ("refuses_an_odd_entry", refuses_an_odd_entry),
        ("reads_a_type_s_names", reads_a_type_s_names),
        ("joins_the_versions_of_a_type", joins_the_versions_of_a_type),
        ("says_what_it_could_not_read", says_what_it_could_not_read),
        ("knows_a_file_by_its_digest", knows_a_file_by_its_digest),
        ("refuses_what_is_no_jar", refuses_what_is_no_jar),
        ("unpacks_the_jars_of_an_aar", unpacks_the_jars_of_an_aar),
        ("keeps_the_caps", keeps_the_caps),
        (
            "takes_no_more_than_it_was_given",
            takes_no_more_than_it_was_given,
        ),
    ];
    cases
        .into_iter()
        .filter_map(|(case, run)| {
            let detail = run(fixture).err()?;
            Some(Violation { case, detail })
        })
        .collect()
}

fn set(names: &[&str]) -> BTreeSet<Box<str>> {
    names.iter().map(|&name| name.into()).collect()
}

/// More than any case takes.
const fn plenty() -> Allowance {
    Allowance::new(1 << 20, 1 << 30)
}

fn ask(
    fx: &impl Fixture,
    classes: &[ClassFile],
    wanted: &[&str],
    caps: JarCaps,
) -> Result<LibraryTypes, LibraryError> {
    let jar = MemoryFile::new(&fx.jar(classes));
    fx.indexer().types(&jar, &set(wanted), caps, &mut plenty())
}

fn want<T: PartialEq + core::fmt::Debug>(what: &str, got: &T, want: &T) -> Result<(), String> {
    if got == want {
        Ok(())
    } else {
        Err(format!("{what}: {got:?}, want {want:?}"))
    }
}

fn one(name: &str, of: LibraryType) -> LibraryTypes {
    LibraryTypes {
        types: [(name.into(), of)].into(),
        unread: BTreeSet::new(),
    }
}

/// Each once, a later version's as any other's; none for a type of the unnamed package.
fn names_the_packages<F: Fixture>(fx: &F) -> Result<(), String> {
    let other = ClassFile {
        entry: "META-INF/versions/9/lib/more/New.class",
        name: "lib/more/New",
        ..NESTED
    };
    let jar = MemoryFile::new(&fx.jar(&[KEPT, NESTED, UNNAMED, other]));
    let packages = fx
        .indexer()
        .packages(&jar, JarCaps::default(), &mut plenty());
    want("packages", &packages, &Ok(set(&["lib", "lib/more"])))
}

/// Those of the packages asked for and of none below them; a member type, a later version's and one whose class file is
/// broken as any other's; none that has no entry of its own, as the type around a member type.
fn names_the_types_of_packages<F: Fixture>(fx: &F) -> Result<(), String> {
    let at = |entry| ClassFile { entry, ..NESTED };
    let broken = |entry| ClassFile { entry, ..BROKEN };
    let jar = MemoryFile::new(&fx.jar(&[
        KEPT,
        NESTED,
        LATER,
        UNNAMED,
        broken("META-INF/versions/9/lib/New.class"),
        at("lib/Around$Member.class"),
        at("lib/more/Below.class"),
        at("library/Other.class"),
    ]));
    let ask = |packages: &[&str]| {
        let caps = JarCaps::default();
        fx.indexer()
            .type_names(&jar, &set(packages), caps, &mut plenty())
    };
    let lib = set(&["lib/Kept", "lib/Kept$In", "lib/New", "lib/Around$Member"]);
    want("a package", &ask(&["lib"]), &Ok(lib))?;
    let two = set(&["lib/more/Below", "library/Other"]);
    want("two packages", &ask(&["lib/more", "library"]), &Ok(two))?;
    want("the unnamed package", &ask(&[""]), &Ok(set(&["Top"])))
}

/// No type there is an answer; a file that is no JAR, one over a cap and a type's name over the cap are none.
fn names_no_type_or_refuses<F: Fixture>(fx: &F) -> Result<(), String> {
    let ask = |bytes: &[u8], package: &str, caps: JarCaps| {
        let jar = MemoryFile::new(bytes);
        fx.indexer()
            .type_names(&jar, &set(&[package]), caps, &mut plenty())
    };
    let (jar, caps) = (fx.jar(&[KEPT, NESTED, UNNAMED]), JarCaps::default());
    let none = Ok(BTreeSet::new());
    want("another package", &ask(&jar, "other", caps), &none)?;
    let named = fx.jar(&[KEPT, NESTED]);
    want("no unnamed package", &ask(&named, "", caps), &none)?;
    want("no class file", &ask(&fx.jar(&[]), "lib", caps), &none)?;
    let refused = Err(LibraryError::NoArchive);
    want("no JAR", &ask(b"no archive", "lib", caps), &refused)?;
    for caps in [JarCaps { entries: 2, ..caps }, JarCaps { name: 8, ..caps }] {
        let refused = ask(&jar, "lib", caps);
        want(&format!("{caps:?}"), &refused, &Err(LibraryError::TooLarge))?;
    }
    Ok(())
}

/// A class file whose entry has an empty segment, a `.` or a `..` refuses the JAR, whatever is asked of it: Java finds the type under another name than the
/// entry's, or opens no such JAR. Another file's name does not.
fn refuses_an_odd_entry<F: Fixture>(fx: &F) -> Result<(), String> {
    let ask = |entry: &'static str| {
        let jar = MemoryFile::new(&fx.jar(&[KEPT, ClassFile { entry, ..NESTED }]));
        let (fx, caps) = (fx.indexer(), JarCaps::default());
        let (lib, kept) = (set(&["lib"]), set(&["lib/Kept"]));
        [
            fx.packages(&jar, caps, &mut plenty()).map(|p| p.len()),
            fx.type_names(&jar, &lib, caps, &mut plenty())
                .map(|t| t.len()),
            fx.types(&jar, &kept, caps, &mut plenty())
                .map(|t| t.types.len()),
        ]
    };
    for entry in [
        "/lib/C.class",
        "lib//C.class",
        "./lib/C.class",
        "q/../lib/C.class",
        "META-INF/versions/9//lib/C.class",
    ] {
        want(entry, &ask(entry), &[Err(LibraryError::Malformed); 3])?;
    }
    want("another file", &ask("lib//C.txt"), &[Ok(1), Ok(1), Ok(1)])
}

/// Supertypes and members by name; private fields and member types apart from the rest; private methods and constructors
/// left out, and nested classes that are no members of it; nothing for a type that the
/// JAR does not have.
fn reads_a_type_s_names<F: Fixture>(fx: &F) -> Result<(), String> {
    let kept = LibraryType {
        supertypes: set(&["lib/Base", "java/lang/Runnable"]),
        methods: set(&["check"]),
        fields: set(&["size"]),
        member_types: set(&["In"]),
        private_fields: set(&["secret"]),
        private_types: set(&["Own"]),
    };
    let caps = JarCaps::default();
    let read = ask(fx, &[KEPT, NESTED], &["lib/Kept", "lib/None"], caps);
    want("a class", &read, &Ok(one("lib/Kept", kept)))?;
    let nested = LibraryType {
        supertypes: set(&[OBJECT]),
        methods: set(&["inside"]),
        ..LibraryType::default()
    };
    let read = ask(fx, &[KEPT, NESTED], &["lib/Kept$In"], caps);
    want("a nested class", &read, &Ok(one("lib/Kept$In", nested)))
}

/// The names of all: which version a build takes is not known here.
fn joins_the_versions_of_a_type<F: Fixture>(fx: &F) -> Result<(), String> {
    let both = LibraryType {
        supertypes: set(&["lib/Base", "java/lang/Runnable", "java/io/Closeable"]),
        methods: set(&["check", "close"]),
        fields: set(&["size"]),
        member_types: set(&["In"]),
        private_fields: set(&["secret"]),
        private_types: set(&["Own"]),
    };
    let read = ask(fx, &[KEPT, LATER], &["lib/Kept"], JarCaps::default());
    want("both versions", &read, &Ok(one("lib/Kept", both)))
}

/// One broken version, and nothing is known of the type; the others of the JAR are read.
fn says_what_it_could_not_read<F: Fixture>(fx: &F) -> Result<(), String> {
    let wanted = ["lib/Kept", "lib/Kept$In"];
    let read =
        ask(fx, &[KEPT, NESTED, BROKEN], &wanted, JarCaps::default()).map_err(|e| e.to_string())?;
    want("unread", &read.unread, &set(&["lib/Kept"]))?;
    let types: Vec<&str> = read.types.keys().map(|name| &**name).collect();
    want("read", &types, &vec!["lib/Kept$In"])
}

/// Its own and no other's, by either kind; a file that is no JAR has one too. A byte more or another byte is another file.
fn knows_a_file_by_its_digest<F: Fixture>(fx: &F) -> Result<(), String> {
    let bytes = fx.jar(&[KEPT, NESTED]);
    let longer = [&bytes[..], b" "].concat();
    let has = |bytes: &[u8], digest: &JarDigest, given: Allowance| {
        let jar = MemoryFile::new(bytes);
        fx.indexer().has_digest(&jar, digest, &mut given.clone())
    };
    for digest in fx.digests(&bytes) {
        want("its own", &has(&bytes, &digest, plenty()), &Ok(true))?;
        want("a byte more", &has(&longer, &digest, plenty()), &Ok(false))?;
        want("nothing", &has(b"", &digest, plenty()), &Ok(false))?;
        let less = Allowance::new(0, 1);
        want(
            "a byte allowed",
            &has(&bytes, &digest, less),
            &Err(LibraryError::Spent),
        )?;
    }
    for digest in fx.digests(b"no archive") {
        want("no JAR", &has(b"no archive", &digest, plenty()), &Ok(true))?;
    }
    Ok(())
}

/// An empty file and one of text.
fn refuses_what_is_no_jar<F: Fixture>(fx: &F) -> Result<(), String> {
    for bytes in [&b""[..], b"no archive, whatever its name says"] {
        let jar = MemoryFile::new(bytes);
        let caps = JarCaps::default();
        let refused = Err(LibraryError::NoArchive);
        want(
            "packages",
            &fx.indexer().packages(&jar, caps, &mut plenty()),
            &refused,
        )?;
        let types = fx
            .indexer()
            .types(&jar, &set(&["lib/Kept"]), caps, &mut plenty());
        want("types", &types, &Err(LibraryError::NoArchive))?;
    }
    Ok(())
}

/// Every JAR inside but the one for a tool, whole, and the archive's own class files as those of a JAR; none where there is none; all refused where one is over a cap, or what is
/// read is no archive.
fn unpacks_the_jars_of_an_aar<F: Fixture>(fx: &F) -> Result<(), String> {
    let (classes, library) = (fx.jar(&[KEPT]), fx.jar(&[UNNAMED]));
    let aar = fx.aar(&[
        ("AndroidManifest.xml", b"<manifest/>"),
        ("classes.jar", &classes),
        ("libs/a.jar", &library),
        ("lint.jar", &fx.jar(&[NESTED])),
        ("top/T.class", b""),
    ]);
    let ask = |bytes: &[u8], caps: JarCaps| {
        fx.indexer()
            .jars(&MemoryFile::new(bytes), caps, &mut plenty())
    };
    let caps = JarCaps::default();
    want("the JARs", &ask(&aar, caps), &Ok(vec![classes, library]))?;
    let own = |bytes: &[u8]| {
        fx.indexer()
            .packages(&MemoryFile::new(bytes), caps, &mut plenty())
    };
    want("its own packages", &own(&aar), &Ok(set(&["top"])))?;
    let bare = fx.aar(&[("AndroidManifest.xml", b"<manifest/>")]);
    want("no JAR inside", &ask(&bare, caps), &Ok(Vec::new()))?;
    want("and no class", &own(&bare), &Ok(set(&[])))?;
    want("no archive", &ask(b"", caps), &Err(LibraryError::NoArchive))?;
    for caps in [JarCaps { inner: 8, ..caps }, JarCaps { inners: 1, ..caps }] {
        let refused = ask(&aar, caps);
        want(&format!("{caps:?}"), &refused, &Err(LibraryError::TooLarge))?;
    }
    let mut little = Allowance::new(1 << 20, 8);
    let spent = fx.indexer().jars(&MemoryFile::new(&aar), caps, &mut little);
    want("more than it was given", &spent, &Err(LibraryError::Spent))
}

/// Too many entries refuse the JAR; too many versions of a type, or one that is too large, leave the type unread.
fn keeps_the_caps<F: Fixture>(fx: &F) -> Result<(), String> {
    let classes = [KEPT, LATER];
    let all = JarCaps {
        entries: 2,
        versions: 2,
        ..JarCaps::default()
    };
    let read = ask(fx, &classes, &["lib/Kept"], all).map_err(|e| e.to_string())?;
    want("at the caps", &read.unread, &BTreeSet::new())?;
    let entries = JarCaps { entries: 1, ..all };
    let refused = ask(fx, &classes, &["lib/Kept"], entries);
    want("entries", &refused, &Err(LibraryError::TooLarge))?;
    for caps in [
        JarCaps { versions: 1, ..all },
        JarCaps { class: 8, ..all },
        JarCaps { name: 8, ..all },
    ] {
        let read = ask(fx, &classes, &["lib/Kept"], caps).map_err(|e| e.to_string())?;
        want(&format!("{caps:?}"), &read.unread, &set(&["lib/Kept"]))?;
        want("no part of it", &read.types.len(), &0)?;
    }
    Ok(())
}

/// What a call says it took is enough for the same call, and less is not: it is then refused, with nothing said.
fn takes_no_more_than_it_was_given<F: Fixture>(fx: &F) -> Result<(), String> {
    let jar = MemoryFile::new(&fx.jar(&[KEPT, NESTED]));
    let (wanted, caps) = (set(&["lib/Kept", "lib/Kept$In"]), JarCaps::default());
    let types = |given: Allowance| {
        let mut left = given;
        let read = fx.indexer().types(&jar, &wanted, caps, &mut left);
        (read.map(|read| read.types.len()), given.less(left))
    };
    let packages = |given: Allowance| {
        let mut left = given;
        let read = fx.indexer().packages(&jar, caps, &mut left);
        (read.map(|read| read.len()), given.less(left))
    };
    let within = set(&["lib"]);
    let type_names = |given: Allowance| {
        let mut left = given;
        let read = fx.indexer().type_names(&jar, &within, caps, &mut left);
        (read.map(|read| read.len()), given.less(left))
    };
    let calls: [(&str, usize, &dyn Fn(Allowance) -> _); 3] = [
        ("types", 2, &types),
        ("packages", 1, &packages),
        ("type_names", 2, &type_names),
    ];
    for (what, count, call) in calls {
        let (read, took) = call(plenty());
        want(what, &read, &Ok(count))?;
        want("the same again", &call(took), &(Ok(count), took))?;
        let less = [
            Allowance::new(took.names().saturating_sub(1), took.bytes()),
            Allowance::new(took.names(), took.bytes().saturating_sub(1)),
        ];
        for given in less {
            want(what, &call(given).0, &Err(LibraryError::Spent))?;
        }
    }
    Ok(())
}
