//! The `library_indexer` contract suite (`jfl_testkit::contracts::library_indexer`, ver §5) against the reader of JARs.

#[cfg(test)]
mod support;

use jfl_adapter_classfile::JarIndexer;
use jfl_application::library_indexer::{
    Allowance, JarCaps, JarDigest, LibraryIndexer as _, LibraryType,
};
use jfl_application::project_model::Sha256;
use jfl_testkit::contracts::library_indexer::{ClassFile, Fixture, check};
use jfl_testkit::fakes::library_files::MemoryFile;
use sha1::{Digest as _, Sha1};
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

    fn aar(&self, entries: &[(&str, &[u8])]) -> Vec<u8> {
        let entry = |(name, bytes): &(&str, &[u8])| (self.0)(name, bytes.to_vec());
        jar(&entries.iter().map(entry).collect::<Vec<_>>())
    }

    fn digests(&self, bytes: &[u8]) -> [JarDigest; 2] {
        [
            JarDigest::Sha1(Sha1::digest(bytes).into()),
            JarDigest::Sha256(Sha256(sha2::Sha256::digest(bytes).into())),
        ]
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

#[test]
fn should_find_a_known_digest_when_a_file_of_many_pieces_is_read() {
    // given: a million times `a`, whose digests FIPS 180-4's examples give
    let file = MemoryFile::new(&vec![b'a'; 1_000_000]);
    let sha1 = "34aa973cd4c4daa4f61eeb2bdbad27316534016f";
    let sha256 = "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0";
    let sha256 = Sha256(bytes_of(sha256).try_into().unwrap());
    let known = [
        JarDigest::of_cache_directory(sha1).unwrap(),
        JarDigest::Sha256(sha256),
    ];
    // when
    let has = known.map(|digest| {
        let mut left = Allowance::new(0, 1_000_000);
        JarIndexer.has_digest(&file, &digest, &mut left)
    });
    // then
    assert_eq!(has, [Ok(true), Ok(true)]);
}

/// What `javac -g:none` of JDK 21 writes for this class, which has the attributes in its own order and form:
///
/// ```java
/// package lib;
/// public class Mid {
///     private int size;
///     protected int open;
///     private static class Hidden {}
///     protected static class Open {}
///     private void run() {}
///     Object of() {
///         class Local {}
///         return new Object() {};
///     }
/// }
/// ```
const OF_JAVAC: &str = "\
    cafebabe0000004100200a000200030700040c000500060100106a6176612f6c616e672f4f626a6563740100063c696e69743e01000328\
    29560700080100096c69622f4d696424310a0007000a0c0005000b01000c284c6c69622f4d69643b295607000d0100076c69622f4d6964\
    01000473697a65010001490100046f70656e010004436f646501000372756e0100026f6601001428294c6a6176612f6c616e672f4f626a\
    6563743b01000b4e6573744d656d6265727307001701000c6c69622f4d6964244f70656e07001901000e6c69622f4d6964244869646465\
    6e07001b01000e6c69622f4d696424314c6f63616c01000c496e6e6572436c61737365730100044f70656e01000648696464656e010005\
    4c6f63616c0021000c0002000000020002000e000f000000040010000f0000000300010005000600010011000000110001000100000005\
    2ab70001b100000000000200120006000100110000000d0000000100000001b10000000000000013001400010011000000150003000100\
    000009bb0007592ab70009b000000000000200150000000a0004001600180007001a001c00000022000400070000000000000016000c00\
    1d000c0018000c001e000a001a0000001f0000";

fn bytes_of(hex: &str) -> Vec<u8> {
    let byte = |two| u8::from_str_radix(core::str::from_utf8(two).ok()?, 16).ok();
    hex.as_bytes().chunks(2).filter_map(byte).collect()
}

#[test]
fn should_keep_private_fields_and_types_apart_when_javac_wrote_the_class_file() {
    // given
    let file = MemoryFile::new(&jar(&[deflated("lib/Mid.class", bytes_of(OF_JAVAC))]));
    let names = |names: &[&str]| names.iter().map(|&name| name.into()).collect();
    let mut left = Allowance::new(1 << 20, 1 << 20);
    // when
    let wanted = names(&["lib/Mid"]);
    let read = JarIndexer.types(&file, &wanted, JarCaps::default(), &mut left);
    // then: neither the private method, nor the local and the anonymous class
    let want = LibraryType {
        supertypes: names(&["java/lang/Object"]),
        methods: names(&["of"]),
        fields: names(&["open"]),
        member_types: names(&["Open"]),
        private_fields: names(&["size"]),
        private_types: names(&["Hidden"]),
    };
    assert_eq!(read.unwrap().types, [("lib/Mid".into(), want)].into());
}
