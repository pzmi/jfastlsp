//! `LibraryIndexer` over JARs and class files: the packages of a JAR and its types' names, and the names and supertypes of its types
//! (PROJ-11, plan §5.8). Role: adapter.
//!
//! - The archive ([`archive`]) is read with `rawzip`, at positions and through one buffer; `miniz_oxide` opens an
//!   entry into a buffer of the length that was allowed. Bytes and names are taken from the call's allowance before
//!   they are read, opened or kept, but for the lengths of the entries, which the caps bound.
//! - The class file ([`class`]) is read by hand: its constant pool, its supertypes and the names of its members. What
//!   follows a member is stepped over by its length.
//!
//! An Android archive's JARs are unpacked into memory, each as an entry of such a length, and then read as JARs.
//!
//! It is given an open file and never a path, so it can follow no link and log no name of the user's. Nothing is
//! extracted, and an entry's name is compared and never opened.
//!
//! What it does is the `library_indexer` contract suite (`tests/contract.rs`); `tests/hostile.rs` has the broken JARs.

mod archive;
mod class;
mod digest;

use std::collections::BTreeSet;

use jfl_application::library_files::ReadAt;
use jfl_application::library_indexer::{
    Allowance, JarCaps, JarDigest, LibraryError, LibraryIndexer, LibraryTypes,
};

/// [`LibraryIndexer`] over JARs. It holds nothing.
#[derive(Debug, Clone, Copy, Default)]
pub struct JarIndexer;

impl LibraryIndexer for JarIndexer {
    fn has_digest(
        &self,
        jar: &dyn ReadAt,
        digest: &JarDigest,
        left: &mut Allowance,
    ) -> Result<bool, LibraryError> {
        digest::has(jar, digest, left)
    }

    fn jars(
        &self,
        aar: &dyn ReadAt,
        caps: JarCaps,
        left: &mut Allowance,
    ) -> Result<Vec<Vec<u8>>, LibraryError> {
        archive::jars(aar, caps, left)
    }

    fn packages(
        &self,
        jar: &dyn ReadAt,
        caps: JarCaps,
        left: &mut Allowance,
    ) -> Result<BTreeSet<Box<str>>, LibraryError> {
        archive::packages(jar, caps, left)
    }

    fn type_names(
        &self,
        jar: &dyn ReadAt,
        wanted: &BTreeSet<Box<str>>,
        caps: JarCaps,
        left: &mut Allowance,
    ) -> Result<BTreeSet<Box<str>>, LibraryError> {
        archive::type_names(jar, wanted, caps, left)
    }

    fn types(
        &self,
        jar: &dyn ReadAt,
        wanted: &BTreeSet<Box<str>>,
        caps: JarCaps,
        left: &mut Allowance,
    ) -> Result<LibraryTypes, LibraryError> {
        archive::types(jar, wanted, caps, left)
    }
}
