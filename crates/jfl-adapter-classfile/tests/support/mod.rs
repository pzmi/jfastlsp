//! JARs with deflated entries. The archive and the class files are the testkit's own writing, not `rawzip`'s, which is
//! what reads them.

pub(crate) use jfl_testkit::fixtures::jar::{Entry, class, jar};

/// A deflated entry.
pub(crate) fn deflated(name: &str, bytes: Vec<u8>) -> Entry {
    Entry {
        deflated: Some(miniz_oxide::deflate::compress_to_vec(&bytes, 6)),
        ..Entry::new(name, bytes)
    }
}
