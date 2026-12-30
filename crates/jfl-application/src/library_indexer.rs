//! The `LibraryIndexer` port: what a JAR says of its types (PROJ-11, plan §5.8, §11).
//!
//! It is given an open file and no path. A JAR is hostile input: what is over a cap or broken is refused or said to be
//! unread, and never ends anything but its own answer.
//!
//! **Every version together:** a class that a multi-release JAR has more than once is one type with the names and the
//! supertypes of all of them. Which one a build takes depends on its Java release, which nothing here knows, and a name
//! too many only withholds a likely definition.

use std::collections::{BTreeMap, BTreeSet};

use crate::library_files::ReadAt;
use crate::project_model::Sha256;
use crate::source_tree::SourceTreeError;

/// The most that is read of one JAR.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JarCaps {
    /// Bytes of the central directory.
    pub directory: u64,
    /// Entries of the central directory.
    pub entries: u64,
    /// Bytes of a class file, packed or open.
    pub class: u64,
    /// How many times larger than packed a class file may be.
    pub ratio: u64,
    /// Entries read of one type.
    pub versions: usize,
    /// Bytes of a type's or a member's name.
    pub name: usize,
    /// Bytes of a JAR inside an AAR, packed or open.
    pub inner: u64,
    /// JARs inside an AAR.
    pub inners: usize,
}

impl Default for JarCaps {
    /// Of 22 JARs the largest have 5,104 entries, a class file of 1.1 MB and a ratio of 12 (2026-12-29).
    fn default() -> Self {
        Self {
            directory: 64 << 20,
            entries: 200_000,
            class: 4 << 20,
            ratio: 100,
            versions: 64,
            name: 1024,
            inner: 64 << 20,
            inners: 64,
        }
    }
}

/// What a name costs in memory: its bytes, and what the allocator and a set's nodes take around it.
#[must_use]
pub const fn cost_of_name(name: &str) -> usize {
    name.len().saturating_add(64)
}

/// What a type's names cost, with the nodes of its six sets.
#[must_use]
pub fn cost_of_type(name: &str, of: &LibraryType) -> usize {
    of.names().map(|name| cost_of_name(name)).fold(
        cost_of_name(name).saturating_add(1200),
        usize::saturating_add,
    )
}

/// What a call may still take: names, by [their cost](cost_of_name), and bytes, those of the file that it reads and
/// those that it opens. The call takes from it before it does the work, and what is left tells what the work was.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Allowance {
    names: usize,
    bytes: u64,
}

impl Allowance {
    /// So much of each.
    #[must_use]
    pub const fn new(names: usize, bytes: u64) -> Self {
        Self { names, bytes }
    }

    /// The cost of names.
    #[must_use]
    pub const fn names(self) -> usize {
        self.names
    }

    /// The bytes.
    #[must_use]
    pub const fn bytes(self) -> u64 {
        self.bytes
    }

    /// What this has more than `other`.
    #[must_use]
    pub const fn less(self, other: Self) -> Self {
        Self {
            names: self.names.saturating_sub(other.names),
            bytes: self.bytes.saturating_sub(other.bytes),
        }
    }

    /// Takes the cost of names; [`LibraryError::Spent`] when less is left, and then none is.
    pub fn take_names(&mut self, cost: usize) -> Result<(), LibraryError> {
        let left = self.names.checked_sub(cost);
        self.names = left.unwrap_or(0);
        left.map(drop).ok_or(LibraryError::Spent)
    }

    /// Takes bytes; [`LibraryError::Spent`] when less is left, and then none is.
    pub fn take_bytes(&mut self, bytes: u64) -> Result<(), LibraryError> {
        let left = self.bytes.checked_sub(bytes);
        self.bytes = left.unwrap_or(0);
        left.map(drop).ok_or(LibraryError::Spent)
    }
}

/// Why nothing is known of a JAR.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum LibraryError {
    /// It is empty, or nothing in it ends an archive: Java opens no such file, and javac ends with an error where one is on the
    /// class path (21.0.13, tried 2026-12-30: before and behind a JAR with the class asked for).
    #[error("no archive")]
    NoArchive,
    /// It is not a ZIP archive, or its central directory is broken.
    #[error("not a readable archive")]
    Malformed,
    /// Its central directory is over a cap.
    #[error("the archive's directory is over a cap")]
    TooLarge,
    /// It would take more than the call was [given](Allowance).
    #[error("the archive takes more than it was given")]
    Spent,
    /// It could not be read.
    #[error("the archive could not be read: {0}")]
    Unreadable(SourceTreeError),
}

/// What a class file says of a type, and the class files of its other versions. Names are the class file's own: a type's
/// is `java/util/Map$Entry`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LibraryType {
    /// The superclass and the superinterfaces.
    pub supertypes: BTreeSet<Box<str>>,
    /// The methods that are not private, constructors left out.
    pub methods: BTreeSet<Box<str>>,
    /// The fields that are not private.
    pub fields: BTreeSet<Box<str>>,
    /// The member types that are not private, by their simple names.
    pub member_types: BTreeSet<Box<str>>,
    /// The private fields, kept apart: no use below the class can mean one, and yet javac looks no further up than the first
    /// class that has the name, private or not. The name is then the enclosing class's, or an error (JLS 8.2, 8.3), so a proof
    /// may not go past one either. A likely answer may (PROJ-11).
    pub private_fields: BTreeSet<Box<str>>,
    /// The private member types, for the same reason (JLS 8.5). A private method ends no search and is in no set.
    pub private_types: BTreeSet<Box<str>>,
}

impl LibraryType {
    /// Takes in the names of another version.
    pub(crate) fn join(&mut self, mut other: Self) {
        self.supertypes.append(&mut other.supertypes);
        self.methods.append(&mut other.methods);
        self.fields.append(&mut other.fields);
        self.member_types.append(&mut other.member_types);
        self.private_fields.append(&mut other.private_fields);
        self.private_types.append(&mut other.private_types);
    }

    /// Every name, those of all six sets.
    pub fn names(&self) -> impl Iterator<Item = &Box<str>> {
        [
            &self.supertypes,
            &self.methods,
            &self.fields,
            &self.member_types,
            &self.private_fields,
            &self.private_types,
        ]
        .into_iter()
        .flatten()
    }
}

/// The digest by which a project's model names a JAR.
///
/// It says that a file is the one that the build had. SHA-1 is no protection against a JAR that was made to collide.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum JarDigest {
    /// The one in a path of Gradle's cache.
    Sha1([u8; 20]),
    /// The one that our script writes for a JAR that lies elsewhere.
    Sha256(Sha256),
}

impl JarDigest {
    /// The SHA-1 that a directory of Gradle's cache is named by: `files-2.1/<group>/<module>/<version>/<SHA-1>/<file>`. Zeros at
    /// its front may be missing, as Gradle wrote it for years; `None` for anything else.
    #[must_use]
    pub fn of_cache_directory(name: &str) -> Option<Self> {
        let digit = |byte: u8| match byte {
            b'0'..=b'9' => byte.checked_sub(b'0'),
            b'a'..=b'f' => byte.checked_sub(b'a')?.checked_add(10),
            _ => None,
        };
        let mut digits = name.bytes().rev();
        let mut out = [0; 20];
        for byte in out.iter_mut().rev() {
            let low = digits.next().map_or(Some(0), digit)?;
            let high = digits.next().map_or(Some(0), digit)?;
            *byte = high << 4 | low;
        }
        (!name.is_empty() && digits.next().is_none()).then_some(Self::Sha1(out))
    }
}

/// What a JAR says of the types asked for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LibraryTypes {
    /// The types read in every version that the JAR has.
    pub types: BTreeMap<Box<str>, LibraryType>,
    /// The types that the JAR has and of which a version could not be read: nothing is known of them.
    pub unread: BTreeSet<Box<str>>,
}

/// Reads JARs. Every call blocks on the file: call it on a [`BlockingPool`](crate::BlockingPool).
///
/// Pinned by: the `library_indexer` contract suite (`jfl_testkit::contracts::library_indexer`).
pub trait LibraryIndexer: Send + Sync + 'static {
    /// Whether the bytes of the whole file have this digest. It is asked of an open file, and what is read later at the same
    /// path is of that file only while [`ReadAt::stat`] says the same. Its bytes are taken from `left` first.
    fn has_digest(
        &self,
        jar: &dyn ReadAt,
        digest: &JarDigest,
        left: &mut Allowance,
    ) -> Result<bool, LibraryError>;

    /// The JARs inside the Android archive `aar`, unpacked in memory: `classes.jar`, those of `libs/`, and any other but `lint.jar`
    /// at its top, which holds checks for a tool and is on no class path. **It is all of them or an error,** as for
    /// [`Self::type_names`]; class files of the archive itself are asked for as those of a JAR.
    fn jars(
        &self,
        aar: &dyn ReadAt,
        caps: JarCaps,
        left: &mut Allowance,
    ) -> Result<Vec<Vec<u8>>, LibraryError>;

    /// The packages with a class file, as class files write them (`java/util`); the unnamed one is left out, for no
    /// import names a type of it.
    fn packages(
        &self,
        jar: &dyn ReadAt,
        caps: JarCaps,
        left: &mut Allowance,
    ) -> Result<BTreeSet<Box<str>>, LibraryError>;

    /// The types that the JAR has in the packages `wanted`, written as class files write them, by the class files' names for
    /// them (`a/b/C`, a member type `a/b/C$D`); `""` is the unnamed package. It opens no class file: an entry's name is taken at its word, a type for one
    /// release only is named as any other, and a local or anonymous class is too (`a/b/C$1`).
    ///
    /// **It is all of them or an error:** no name in it means that the JAR has no type there, for Java either. A JAR that Java would read
    /// otherwise is [`LibraryError::Malformed`], and nothing is known of it: it is not one without types. A type whose name is over the
    /// cap is [`LibraryError::TooLarge`], where [`Self::packages`] passes it over.
    fn type_names(
        &self,
        jar: &dyn ReadAt,
        wanted: &BTreeSet<Box<str>>,
        caps: JarCaps,
        left: &mut Allowance,
    ) -> Result<BTreeSet<Box<str>>, LibraryError>;

    /// What the JAR says of the types `wanted`, by the class files' names for them. One that it does not have is in
    /// neither part of the answer.
    fn types(
        &self,
        jar: &dyn ReadAt,
        wanted: &BTreeSet<Box<str>>,
        caps: JarCaps,
        left: &mut Allowance,
    ) -> Result<LibraryTypes, LibraryError>;
}

#[cfg(test)]
mod tests {
    use super::JarDigest;

    #[test]
    fn should_read_a_digest_when_the_directory_is_named_as_gradle_names_one() {
        // given
        let whole = "00a1".to_owned() + &"0".repeat(35) + "f";
        let (short, long) = (whole.trim_start_matches('0'), format!("0{whole}"));
        let upper = whole.to_uppercase();
        let mut want = [0; 20];
        want[1] = 0xa1;
        want[19] = 0x0f;
        // when
        let read = [&*whole, short, &long, &upper, "", "1.2.3", "g"];
        let read = read.map(JarDigest::of_cache_directory);
        // then
        let want = Some(JarDigest::Sha1(want));
        assert_eq!(read, [want, want, None, None, None, None, None]);
    }
}
