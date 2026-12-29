//! The `library_indexer` contract suite (`jfl_testkit::contracts::library_indexer`, ver §5) against the reader of JARs.

#[cfg(test)]
mod support;

use jfl_adapter_classfile::JarIndexer;
use jfl_testkit::contracts::library_indexer::{ClassFile, Fixture, check};
use support::{Entry, class, deflated, jar};

struct Jars(fn(&str, Vec<u8>) -> Entry);

impl Fixture for Jars {
    type Indexer = JarIndexer;

    fn indexer(&self) -> &JarIndexer {
        &JarIndexer
    }

    fn jar(&self, classes: &[ClassFile]) -> Vec<u8> {
        let entry = |of: &ClassFile| (self.0)(of.entry, class(of));
        jar(&classes.iter().map(entry).collect::<Vec<_>>())
    }
}

#[test]
fn should_keep_the_library_indexer_contract_when_a_jar_is_read() {
    for (how, entry) in [
        ("stored", Entry::new as fn(&str, Vec<u8>) -> Entry),
        ("deflated", deflated),
    ] {
        // given
        let jars = Jars(entry);
        // when
        let violations = check(&jars);
        // then
        assert!(violations.is_empty(), "{how}: {violations:#?}");
    }
}
