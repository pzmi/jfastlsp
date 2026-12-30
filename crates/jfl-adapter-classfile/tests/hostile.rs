//! JARs that are broken or that lie (plan §11, ver §8): never a panic, never more than the caps allow, and never a name
//! that no class file has. The fuzz targets on the same readers are REL-03's.

#[cfg(test)]
mod support;

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicU64, Ordering};

use jfl_adapter_classfile::JarIndexer;
use jfl_application::library_files::ReadAt;
use jfl_application::library_indexer::{
    Allowance, JarCaps, LibraryError, LibraryIndexer as _, LibraryTypes,
};
use jfl_application::{FileStat, SourceTreeError};
use jfl_testkit::contracts::library_indexer::{ClassFile, Member};
use jfl_testkit::fakes::library_files::MemoryFile;
use proptest::prelude::*;
use support::{Entry, class, deflated, jar};

const A: ClassFile = ClassFile {
    entry: "p/A.class",
    name: "p/A",
    supertypes: &["p/B", "p/C"],
    fields: &[Member {
        name: "field",
        private: false,
    }],
    methods: &[Member {
        name: "method",
        private: false,
    }],
    types: &[Member {
        name: "Own",
        private: true,
    }],
};

fn wanted() -> BTreeSet<Box<str>> {
    [Box::from("p/A")].into()
}

/// More than any honest JAR here takes.
fn plenty() -> Allowance {
    Allowance::new(1 << 24, 1 << 28)
}

fn types(bytes: &[u8], caps: JarCaps) -> Result<LibraryTypes, LibraryError> {
    JarIndexer.types(&MemoryFile::new(bytes), &wanted(), caps, &mut plenty())
}

/// Whether the one type of the JAR is said to be unread, and nothing is said of it.
fn unread(bytes: &[u8]) -> bool {
    types(bytes, JarCaps::default())
        .is_ok_and(|read| read.unread == wanted() && read.types.is_empty())
}

#[test]
fn should_read_no_class_file_when_the_archive_lies_about_it() {
    // given
    let whole = class(&A);
    let entry = || deflated(A.entry, whole.clone());
    let len = u32::try_from(whole.len()).unwrap();
    let zeros = deflated(A.entry, vec![0; 1 << 20]);
    let mut other = jar(&[Entry::new(A.entry, whole.clone())]);
    // a byte of the stored class file, which its checksum then does not fit
    let at = other.windows(6).position(|w| w == b"method").unwrap();
    other[at] = b'M';
    let named_otherwise = ClassFile { name: "p/Z", ..A };
    let cases = [
        (
            "shorter than said",
            jar(&[Entry {
                said: Some(len + 1),
                ..entry()
            }]),
        ),
        (
            "longer than said",
            jar(&[Entry {
                said: Some(len - 1),
                ..entry()
            }]),
        ),
        (
            "said to be nothing",
            jar(&[Entry {
                said: Some(0),
                ..entry()
            }]),
        ),
        (
            "said to be huge",
            jar(&[Entry {
                said: Some(u32::MAX - 1),
                ..entry()
            }]),
        ),
        ("a bomb", jar(&[zeros])),
        ("another checksum", other),
        (
            "another type",
            jar(&[deflated(A.entry, class(&named_otherwise))]),
        ),
    ];
    for (what, bytes) in cases {
        // when
        let refused = unread(&bytes);
        // then
        assert!(refused, "{what}");
    }
    assert_eq!(
        types(&jar(&[entry()]), JarCaps::default())
            .unwrap()
            .types
            .len(),
        1
    );
}

#[test]
fn should_read_no_class_file_when_it_is_cut_or_goes_on() {
    // given
    let whole = class(&A);
    let mut long = whole.clone();
    long.push(0);
    // when
    let cut: Vec<usize> = (0..whole.len())
        .filter(|&len| !unread(&jar(&[deflated(A.entry, whole[..len].to_vec())])))
        .collect();
    // then
    assert_eq!(cut, Vec::<usize>::new());
    assert!(unread(&jar(&[deflated(A.entry, long)])));
}

#[test]
fn should_refuse_the_archive_when_its_directory_is_over_a_cap() {
    // given
    let entries: Vec<Entry> = (0..9)
        .map(|n| deflated(&format!("p/{n}.class"), Vec::new()))
        .collect();
    let mut bytes = jar(&entries);
    let caps = JarCaps {
        entries: 8,
        ..JarCaps::default()
    };
    let directory = JarCaps {
        directory: 99,
        ..JarCaps::default()
    };
    // when
    let honest = types(&bytes, caps);
    let long = types(&bytes, directory);
    // the count that the archive gives, in both of its places
    let end = bytes.len() - 22;
    bytes[end + 8] = 1;
    bytes[end + 10] = 1;
    let lying = types(&bytes, caps);
    // then
    assert_eq!(honest, Err(LibraryError::TooLarge));
    assert_eq!(long, Err(LibraryError::TooLarge));
    assert_eq!(lying, Err(LibraryError::TooLarge));
}

#[test]
fn should_refuse_the_archive_when_two_entries_share_bytes() {
    // given: a second entry, and then its place in the directory is the first one's
    let whole = class(&A);
    let mut bytes = jar(&[
        deflated(A.entry, whole.clone()),
        deflated("p/B.class", whole),
    ]);
    let apart = types(&bytes, JarCaps::default());
    let record = bytes.windows(4).rposition(|w| w == b"PK\x01\x02").unwrap();
    bytes[record + 42..record + 46].fill(0);
    // when
    let shared = types(&bytes, JarCaps::default());
    // then
    assert_eq!(apart.unwrap().types.len(), 1);
    assert_eq!(shared, Err(LibraryError::Malformed));
}

fn type_names(bytes: &[u8]) -> Result<BTreeSet<Box<str>>, LibraryError> {
    let jar = MemoryFile::new(bytes);
    let packages = [Box::from("p")].into();
    JarIndexer.type_names(&jar, &packages, JarCaps::default(), &mut plenty())
}

#[test]
fn should_name_no_types_when_an_entry_or_the_end_of_the_archive_cannot_be_read() {
    // given: `p/B.class` in both of its places as bytes that are no text
    let whole = jar(&[
        deflated(A.entry, class(&A)),
        deflated("p/B.class", Vec::new()),
    ]);
    let mut no_text = whole.clone();
    let places: Vec<usize> = (0..whole.len())
        .filter(|&at| whole[at..].starts_with(b"p/B.class"))
        .collect();
    for &at in &places {
        no_text[at + 2] = 0xff;
    }
    // when
    let named = type_names(&whole);
    let odd = type_names(&no_text);
    let cut: Vec<usize> = (0..whole.len())
        .filter(|&len| type_names(&whole[..len]).is_ok())
        .collect();
    // then: a name less is never an answer
    assert_eq!(places.len(), 2);
    assert_eq!(named, Ok(["p/A".into(), "p/B".into()].into()));
    assert_eq!(odd, Err(LibraryError::Malformed));
    assert_eq!(cut, Vec::<usize>::new());
}

#[test]
fn should_say_that_the_type_is_unread_when_a_member_type_has_no_class_around_it() {
    // given: a class file that ends with the entry of its one member type, in the last of its attributes with four entries
    let whole = class(&A);
    let end = whole.len();
    let [outer, attribute] = [end - 6, end - 4 * 8 - 2 - 4 - 2];
    let this = [whole[outer], whole[outer + 1]];
    let name = [whole[attribute], whole[attribute + 1]];
    assert!(!unread(&jar(&[deflated(A.entry, whole.clone())])));
    for (what, at, index) in [
        ("a number past the pool", outer, [0xFF, 0xFF]),
        ("a text", outer, name),
        ("an attribute named by a class", attribute, this),
    ] {
        let mut broken = whole.clone();
        broken[at..at + 2].copy_from_slice(&index);
        // when
        let is_unread = unread(&jar(&[deflated(A.entry, broken)]));
        // then
        assert!(is_unread, "{what}");
    }
}

/// The bytes of a last record without a comment, and what stands before it.
fn end_of(bytes: &[u8]) -> (&[u8], [u8; 22]) {
    let (before, end) = bytes.split_last_chunk().unwrap_or((bytes, &[0; 22]));
    (before, *end)
}

/// A last record for this number of entries, these bytes of the directory and its place.
fn end(entries: u16, size: u32, place: u32) -> Vec<u8> {
    let mut out = b"PK\x05\x06\0\0\0\0".to_vec();
    out.extend(entries.to_le_bytes());
    out.extend(entries.to_le_bytes());
    out.extend(size.to_le_bytes());
    out.extend(place.to_le_bytes());
    out.extend([0; 2]);
    out
}

/// The three numbers of a last record.
const fn numbers(end: [u8; 22]) -> (u16, u32, u32) {
    let [.., n, m, s, i, z, e, p, l, a, c, _, _] = end;
    (
        u16::from_le_bytes([n, m]),
        u32::from_le_bytes([s, i, z, e]),
        u32::from_le_bytes([p, l, a, c]),
    )
}

/// The archive with its directory said to be `by` bytes further on.
fn moved(bytes: &[u8], by: usize) -> Vec<u8> {
    let (before, last) = end_of(bytes);
    let (entries, size, place) = numbers(last);
    let place = place.saturating_add(u32::try_from(by).unwrap_or(u32::MAX));
    [before, &end(entries, size, place)].concat()
}

/// The archive in the 64-bit form: the locator says that the 64-bit record is `off` bytes from where it is, and the last record that
/// the directory has `size` bytes.
fn in_64_bits(bytes: &[u8], off: u64, size: u32) -> Vec<u8> {
    let (before, last) = end_of(bytes);
    let (entries, directory, place) = numbers(last);
    let mut out = before.to_vec();
    out.extend(b"PK\x06\x06");
    out.extend(44_u64.to_le_bytes());
    out.extend([45, 0, 45, 0]);
    out.extend([0; 8]);
    for n in [
        entries.into(),
        entries.into(),
        directory.into(),
        place.into(),
    ] {
        out.extend(u64::to_le_bytes(n));
    }
    out.extend(b"PK\x06\x07\0\0\0\0");
    let at = u64::try_from(before.len()).map_or(u64::MAX, |at| at.saturating_add(off));
    out.extend(at.to_le_bytes());
    out.extend(1_u32.to_le_bytes());
    out.extend(end(u16::MAX, size, u32::MAX));
    out
}

#[test]
fn should_name_the_types_when_an_ordinary_archive_is_more_than_its_entries() {
    // given: a program before the archive, which its places count or not; a signed JAR, and a block of a signature before the
    // directory; the 64-bit form; a comment
    let sound = jar(&[deflated(A.entry, class(&A))]);
    let program = b"#!/bin/sh\nexec java -jar $0\n";
    let started = [&program[..], &sound].concat();
    let counted = moved(&started, program.len());
    let signed = jar(&[
        Entry::new(
            "META-INF/MANIFEST.MF",
            b"Manifest-Version: 1.0\r\n".to_vec(),
        ),
        Entry::new("META-INF/S.SF", b"Signature-Version: 1.0\r\n".to_vec()),
        Entry::new("META-INF/S.RSA", vec![0x30, 0x82, 1, 2]),
        deflated(A.entry, class(&A)),
    ]);
    let directory = signed.windows(4).position(|w| w == b"PK\x01\x02");
    let (entries, rest) = signed.split_at(directory.unwrap());
    let block = b"APK Sig Block 42";
    let blocked = moved(&[entries, block, rest].concat(), block.len());
    let mut comment = sound.clone();
    let at = comment.len() - 2;
    comment[at] = 5;
    comment.extend(b"hello");
    let cases = [
        ("a program before it", started),
        ("a program that is counted", counted),
        ("signed", signed.clone()),
        ("a block of a signature", blocked),
        ("64 bits", in_64_bits(&sound, 0, u32::MAX)),
        ("a comment", comment),
    ];
    for (what, bytes) in cases {
        // when
        let named = type_names(&bytes);
        // then
        assert_eq!(named, Ok(["p/A".into()].into()), "{what}");
    }
}

#[test]
fn should_refuse_the_archive_when_its_end_is_not_the_one_java_takes() {
    // given
    let sound = jar(&[deflated(A.entry, class(&A))]);
    let last = sound.len() - 22;
    // a last record without entries inside the comment of the real one, and text after it
    let mut within = sound.clone();
    let none = [&b"PK\x05\x06"[..], &[0; 18], b"tail"].concat();
    within[last + 20] = u8::try_from(none.len()).unwrap();
    within.extend(&none);
    // before the archive, at the place that the last record gives, an entry that reaches over the real directory
    let place = u32::from_le_bytes(sound[last + 16..last + 20].try_into().unwrap());
    let place = usize::try_from(place).unwrap();
    let prefix = place + 46 + 60;
    let name = b"q/Z.class";
    let comment = prefix + last - (place + 46 + name.len());
    let mut over = vec![0; place];
    over.extend(b"PK\x01\x02");
    over.extend([0; 24]);
    over.extend(u16::try_from(name.len()).unwrap().to_le_bytes());
    over.extend([0; 2]);
    over.extend(u16::try_from(comment).unwrap().to_le_bytes());
    over.extend([0; 12]);
    over.extend(name);
    over.resize(prefix, 0);
    over.extend(&sound);
    let cases = [
        ("bytes after it", [&sound[..], b"\0"].concat()),
        ("an end within the comment", within),
        ("an entry over the directory", over),
        (
            "a gap before the end",
            [&sound[..last], b"gap", &sound[last..]].concat(),
        ),
        ("a 64-bit record elsewhere", in_64_bits(&sound, 1, u32::MAX)),
        ("two sizes", in_64_bits(&sound, 0, 1)),
    ];
    for (what, bytes) in cases {
        // when
        let named = type_names(&bytes);
        let packages =
            JarIndexer.packages(&MemoryFile::new(&bytes), JarCaps::default(), &mut plenty());
        // then
        assert_eq!(named, Err(LibraryError::Malformed), "{what}");
        assert_eq!(packages, Err(LibraryError::Malformed), "{what}");
    }
}

/// A file that counts what is read of it, and fails after so many bytes.
struct Counted {
    file: MemoryFile,
    read: AtomicU64,
    fails_after: u64,
}

impl ReadAt for Counted {
    fn size(&self) -> u64 {
        self.file.size()
    }

    fn stat(&self) -> Result<FileStat, SourceTreeError> {
        self.file.stat()
    }

    fn read_at(&self, to: &mut [u8], at: u64) -> Result<usize, SourceTreeError> {
        let n = self.file.read_at(to, at)?;
        let read = self
            .read
            .fetch_add(u64::try_from(n).unwrap_or(u64::MAX), Ordering::Relaxed);
        if read >= self.fails_after {
            return Err(SourceTreeError::Io(
                std::io::ErrorKind::StaleNetworkFileHandle,
            ));
        }
        Ok(n)
    }
}

#[test]
fn should_say_that_the_file_failed_when_the_disk_does() {
    // given
    let file = Counted {
        file: MemoryFile::new(&jar(&[deflated(A.entry, class(&A))])),
        read: AtomicU64::new(0),
        fails_after: 0,
    };
    // when
    let failed = JarIndexer.packages(&file, JarCaps::default(), &mut plenty());
    // then
    let kind = std::io::ErrorKind::StaleNetworkFileHandle;
    assert_eq!(
        failed,
        Err(LibraryError::Unreadable(SourceTreeError::Io(kind)))
    );
}

#[test]
fn should_read_the_directory_and_one_class_when_one_is_asked_for() {
    // given: a megabyte of other entries
    let mut entries: Vec<Entry> = (0..16)
        .map(|n| Entry::new(&format!("p/{n}.bin"), vec![7; 1 << 16]))
        .collect();
    entries.insert(8, deflated(A.entry, class(&A)));
    let file = Counted {
        file: MemoryFile::new(&jar(&entries)),
        read: AtomicU64::new(0),
        fails_after: u64::MAX,
    };
    // when
    let read = JarIndexer
        .types(&file, &wanted(), JarCaps::default(), &mut plenty())
        .unwrap();
    // then: the search for the last record fills its buffer, and little else is read
    assert_eq!(read.types.len(), 1);
    let bytes = file.read.load(Ordering::Relaxed);
    assert!(bytes < file.size() / 3, "{bytes} of {}", file.size());
}

/// `n` members, each named `name` and then its own number where `apart`.
fn many(n: usize, name: &str, apart: bool) -> &'static [Member] {
    let member = |at: usize| Member {
        name: if apart {
            format!("{name}{at}")
        } else {
            name.to_owned()
        }
        .leak(),
        private: false,
    };
    (0..n).map(member).collect::<Vec<_>>().leak()
}

/// Whether the one type of a JAR was read, and what that took. Its class file is stored: a name that is written many times
/// packs too well to be opened.
fn took(of: ClassFile, given: Allowance) -> (Result<bool, LibraryError>, Allowance) {
    let bytes = jar(&[Entry::new(A.entry, class(&of))]);
    let mut left = given;
    let read = JarIndexer.types(
        &MemoryFile::new(&bytes),
        &wanted(),
        JarCaps::default(),
        &mut left,
    );
    (read.map(|read| !read.types.is_empty()), given.less(left))
}

#[test]
fn should_read_no_class_file_when_a_name_in_it_is_over_the_cap() {
    // given: a name of the most bytes, and one byte more: alone, given to many methods, and many of them
    let (most, long) = ("a".repeat(1024), "a".repeat(1025));
    let hostile = [
        many(1, &long, false),
        many(3_000, &long, false),
        many(60, &long, true),
    ];
    let methods = many(1, &most, false);
    assert_eq!(took(ClassFile { methods, ..A }, plenty()).0, Ok(true));
    for methods in hostile {
        // when
        let (read, took) = took(ClassFile { methods, ..A }, plenty());
        // then: nothing of the long names is counted, for nothing of them is kept
        assert_eq!(read, Ok(false));
        assert!(took.names() < 2_000, "{took:?}");
    }
}

#[test]
fn should_count_a_name_once_when_many_methods_have_it() {
    // given
    let name = "a".repeat(1000);
    let count = |n| {
        let methods = many(n, &name, false);
        took(ClassFile { methods, ..A }, plenty())
    };
    // when
    let (one, many) = (count(1), count(3_000));
    // then
    assert_eq!((one.0, many.0), (Ok(true), Ok(true)));
    assert_eq!(one.1.names(), many.1.names());
}

#[test]
fn should_stop_at_what_it_was_given_when_a_jar_has_more() {
    // given: names of 2 MB in a class, and packages in thousands of empty entries
    let methods = many(2_000, &"a".repeat(1000), true);
    let entries: Vec<Entry> = (0..5_000)
        .map(|n| Entry::new(&format!("{n}/A.class"), Vec::new()))
        .collect();
    let packages = jar(&entries);
    let little = Allowance::new(100_000, 1 << 24);
    // when
    let of_types = took(ClassFile { methods, ..A }, little);
    let mut left = little;
    let of_packages =
        JarIndexer.packages(&MemoryFile::new(&packages), JarCaps::default(), &mut left);
    // then: all of it is gone, and nothing came of it
    assert_eq!(of_types.0, Err(LibraryError::Spent));
    assert_eq!(of_packages, Err(LibraryError::Spent));
    assert_eq!((of_types.1.names(), left.names()), (100_000, 0));
}

#[test]
fn should_open_nothing_when_the_bytes_that_are_left_do_not_reach() {
    // given: a class file that opens to a good deal more than it is packed in
    let methods = many(4_000, "a", true);
    let bytes = class(&ClassFile { methods, ..A });
    let file = MemoryFile::new(&jar(&[deflated(A.entry, bytes)]));
    let read = |bytes| {
        let mut left = Allowance::new(1 << 24, bytes);
        let read = JarIndexer.types(&file, &wanted(), JarCaps::default(), &mut left);
        read.map(|read| read.types.len())
    };
    // when: all of the file and what is packed in it, but not what that opens to
    let refused = read(file.size() * 3);
    let whole = read(1 << 24);
    // then
    assert_eq!((refused, whole), (Err(LibraryError::Spent), Ok(1)));
}

proptest! {
    #[test]
    fn should_never_panic_when_the_bytes_are_arbitrary(bytes in proptest::collection::vec(any::<u8>(), 0..512)) {
        // given: the bytes as an archive, and as a class file in a sound one
        let inside = jar(&[deflated(A.entry, bytes.clone())]);
        // when
        let archive = types(&bytes, JarCaps::default());
        let class_file = types(&inside, JarCaps::default()).unwrap();
        // then
        prop_assert!(archive.is_err());
        prop_assert_eq!(class_file.unread, wanted());
    }

    #[test]
    fn should_say_only_what_a_class_file_has_when_bytes_of_the_archive_change(
        changes in proptest::collection::vec((any::<prop::sample::Index>(), any::<u8>()), 1..6),
        stored in any::<bool>(),
    ) {
        // given
        let entry = if stored { Entry::new } else { deflated };
        let mut bytes = jar(&[entry(A.entry, class(&A))]);
        for (at, byte) in changes {
            let at = at.index(bytes.len());
            bytes[at] = byte;
        }
        let small = JarCaps { directory: 4096, entries: 16, class: 4096, ..JarCaps::default() };
        // when
        let read = types(&bytes, small);
        let packages = JarIndexer.packages(&MemoryFile::new(&bytes), small, &mut plenty());
        // then: the checksum is over the class file, so what is read is what was written
        if let Ok(read) = read {
            for (name, found) in read.types {
                prop_assert_eq!(&*name, "p/A");
                prop_assert!(found.methods.iter().all(|m| &**m == "method"), "{:?}", found);
            }
        }
        prop_assert!(packages.is_ok_and(|p| p.len() <= 16) || types(&bytes, small).is_err());
    }

    #[test]
    fn should_never_panic_when_bytes_of_the_class_file_change(
        changes in proptest::collection::vec((any::<prop::sample::Index>(), any::<u8>()), 1..6),
    ) {
        // given: a sound archive around it, so the reader of class files gets the bytes
        let mut bytes = class(&A);
        for (at, byte) in changes {
            let at = at.index(bytes.len());
            bytes[at] = byte;
        }
        // when
        let read = types(&jar(&[deflated(A.entry, bytes)]), JarCaps::default()).unwrap();
        // then
        prop_assert!(read.types.is_empty() != read.unread.is_empty());
    }
}

#[test]
fn should_refuse_an_android_archive_when_a_jar_inside_cannot_be_opened() {
    // given: a sound one, and what may be wrong with it
    let inner = jar(&[deflated(A.entry, class(&A))]);
    let sound = jar(&[deflated("classes.jar", inner.clone())]);
    let record = sound.windows(4).rposition(|w| w == b"PK\x01\x02").unwrap();
    // a field of the directory's record, and what it says then
    let with = |at: usize, to: &[u8]| {
        let mut bytes = sound.clone();
        bytes[record + at..record + at + to.len()].copy_from_slice(to);
        bytes
    };
    let short = u32::try_from(inner.len() - 1).unwrap().to_le_bytes();
    let bomb = deflated("classes.jar", vec![0; 1 << 20]);
    let twice = jar(&[
        deflated("classes.jar", inner.clone()),
        deflated("libs/a.jar", inner.clone()),
    ]);
    let second = twice.windows(4).rposition(|w| w == b"PK\x01\x02").unwrap();
    let mut shared = twice;
    shared[second + 42..second + 46].fill(0);
    let cases = [
        ("more bytes than it says", with(24, &short)),
        ("another checksum", with(16, &[0; 4])),
        ("encrypted", with(8, &[1])),
        ("a packing that no JAR uses", with(10, &[12])),
        ("a bomb", jar(&[bomb])),
        ("shared bytes", shared),
    ];
    let ask = |bytes: &[u8]| {
        let file = MemoryFile::new(bytes);
        JarIndexer.jars(&file, JarCaps::default(), &mut plenty())
    };
    assert_eq!(ask(&sound), Ok(vec![inner]));
    for (what, bytes) in cases {
        // when
        let jars = ask(&bytes);
        // then
        assert_eq!(jars, Err(LibraryError::Malformed), "{what}");
    }
}

#[test]
fn should_unpack_each_jar_when_an_android_archive_names_it_oddly() {
    // given: names that some file system or tool may take for a JAR on the class path
    let inner = jar(&[deflated(A.entry, class(&A))]);
    let names = [
        "classes.JAR",
        "./classes.jar",
        "libs\\a.jar",
        "other/lint.jar",
    ];
    let entries = names.map(|name| deflated(name, inner.clone()));
    let file = MemoryFile::new(&jar(&entries));
    // when
    let jars = JarIndexer.jars(&file, JarCaps::default(), &mut plenty());
    // then
    assert_eq!(jars.map(|jars| jars.len()), Ok(names.len()));
}
