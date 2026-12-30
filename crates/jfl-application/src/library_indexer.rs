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
        }
    }
}

/// What a name costs in memory: its bytes, and what the allocator and a set's nodes take around it.
#[must_use]
pub const fn cost_of_name(name: &str) -> usize {
    name.len().saturating_add(64)
}

/// What a type's names cost, with the nodes of its three sets.
#[must_use]
pub fn cost_of_type(name: &str, of: &LibraryType) -> usize {
    [&of.supertypes, &of.methods, &of.fields]
        .into_iter()
        .flatten()
        .map(|name| cost_of_name(name))
        .fold(
            cost_of_name(name).saturating_add(600),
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
