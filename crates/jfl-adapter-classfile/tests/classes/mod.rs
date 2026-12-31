//! What is said of a class file in lines, and changes to one.

#[cfg(feature = "long-fuzz")]
pub(crate) mod archives;
#[cfg(feature = "long-fuzz")]
pub(crate) mod compiled;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use jfl_adapter_classfile::JarIndexer;
use jfl_application::library_indexer::{Allowance, JarCaps, LibraryIndexer as _, LibraryType};
use jfl_testkit::contracts::library_indexer::{ClassFile, Member};
use jfl_testkit::fakes::library_files::MemoryFile;
use jfl_testkit::fixtures::jar::{Entry, class, jar};

/// A run's allowance: far more than any class here takes.
pub(crate) const PLENTY: Allowance = Allowance::new(1 << 24, 1 << 28);

/// What the reader says of `bytes` as the class file of the type `name`, as [`said`] has what the JDK says; `None` when it
/// says that the type is unread. With it, what that took.
pub(crate) fn read(name: &str, bytes: Vec<u8>) -> (Option<Vec<String>>, Allowance) {
    let file = MemoryFile::new(&jar(&[Entry::new(&format!("{name}.class"), bytes)]));
    let mut left = PLENTY;
    let wanted = [Box::from(name)].into();
    let read = JarIndexer.types(&file, &wanted, JarCaps::default(), &mut left);
    let read = read.unwrap();
    assert_eq!(read.types.is_empty(), read.unread.contains(name));
    let types = read.types.first_key_value();
    (types.map(|(name, of)| said(name, of)), PLENTY.less(left))
}

/// Reads on through `bytes` from `at`.
struct Cursor<'b> {
    bytes: &'b [u8],
    at: usize,
}

impl<'b> Cursor<'b> {
    fn take(&mut self, len: usize) -> &'b [u8] {
        let from = self.at;
        self.at = from.saturating_add(len);
        &self.bytes[from..self.at]
    }

    /// A number of `len` bytes, the greatest first, as a class file has them.
    fn number(&mut self, len: usize) -> usize {
        let bytes = self.take(len).iter();
        bytes.fold(0, |n, &byte| (n << 8) | usize::from(byte))
    }
}

const fn open(name: &'static str) -> Member {
    let private = false;
    Member { name, private }
}

const fn private(name: &'static str) -> Member {
    let private = true;
    Member { name, private }
}

/// A type's name, its supertypes, and its fields, methods and member types.
type Written = (
    &'static str,
    &'static [&'static str],
    [&'static [Member]; 3],
);

/// What [`written`] makes.
const WRITTEN: [Written; 4] = [
    (
        "p/A",
        &["p/B", "p/C", "java/io/Serializable"],
        [
            &[open("field"), private("hidden")],
            &[open("method"), private("own"), open("other")],
            &[open("Inner"), private("Own")],
        ],
    ),
    (
        "p/A$Inner",
        &["java/lang/Object"],
        [&[open("of")], &[], &[]],
    ),
    (
        "p/B",
        &["java/lang/Object"],
        [&[], &[open("method")], &[open("Deep")]],
    ),
    (
        "C",
        &["java/lang/Object", "java/lang/Runnable"],
        [&[private("field")], &[open("run"), open("größe")], &[]],
    ),
];

/// Class files that the gate changes, by their types' names. They are written here and not by `javac`: the gate has no JDK.
pub(crate) fn written() -> BTreeMap<String, Vec<u8>> {
    let of = |(name, supertypes, [fields, methods, types]): Written| {
        let class = class(&ClassFile {
            entry: "",
            name,
            supertypes,
            fields,
            methods,
            types,
        });
        (name.to_owned(), class)
    };
    WRITTEN.map(of).into()
}

/// `name` as `ClassMembers.java` writes one: what is no visible character of ASCII, and a backslash, as `\uXXXX`.
pub(crate) fn plain(name: &str) -> String {
    let mut out = String::new();
    for unit in name.encode_utf16() {
        match u8::try_from(unit) {
            Ok(byte) if byte.is_ascii_graphic() && byte != b'\\' => out.push(byte.into()),
            _ => write!(out, "\\u{unit:04x}").unwrap(),
        }
    }
    out
}

/// What is said of the type `name`, in its lines and their order.
pub(crate) fn said(name: &str, of: &LibraryType) -> Vec<String> {
    let words = [
        ("supertype", &of.supertypes),
        ("method", &of.methods),
        ("field", &of.fields),
        ("private-field", &of.private_fields),
        ("type", &of.member_types),
        ("private-type", &of.private_types),
    ];
    let mut lines = vec![format!("class\t{}", plain(name))];
    for (word, names) in words {
        lines.extend(names.iter().map(|name| format!("{word}\t{}", plain(name))));
    }
    lines.sort();
    lines
}

/// Every text that stands in `bytes` after its own length, as [`said`] writes a name: each name of a class file is one.
pub(crate) fn names_in(bytes: &[u8]) -> BTreeSet<String> {
    let text = |rest: &[u8]| {
        let (len, rest) = rest.split_first_chunk()?;
        let text = rest.get(..usize::from(u16::from_be_bytes(*len)))?;
        Some(plain(std::str::from_utf8(text).ok()?))
    };
    (0..bytes.len())
        .filter_map(|at| text(&bytes[at..]))
        .collect()
}

/// `SplitMix64`, written out: a seed has to mean the same change in every version of `proptest`.
struct Rng(u64);

impl Rng {
    fn below(&mut self, most: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        let most = u64::try_from(most).unwrap();
        usize::try_from((mixed ^ (mixed >> 31)).checked_rem(most).unwrap()).unwrap()
    }

    fn of<T: Copy>(&mut self, all: &[T]) -> T {
        all[self.below(all.len())]
    }
}

/// What a number of two bytes in a class file is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Two {
    Access,
    /// The place of a name in the constant pool.
    Name,
    /// The place of a class there.
    Class,
}

/// A sound class file.
struct Parts {
    /// The places of the names in the constant pool, and those of the classes.
    names: Vec<usize>,
    classes: Vec<usize>,
    /// Where what follows the pool begins.
    end_of_pool: usize,
    /// The numbers that say what the class is, what is above it, and which members it has.
    twos: Vec<(usize, Two)>,
}

fn parts(class: &[u8]) -> Parts {
    let mut read = Cursor {
        bytes: class,
        at: 8,
    };
    let (mut names, mut classes) = (Vec::new(), Vec::new());
    let mut inner_classes = None;
    let count = read.number(2);
    let mut places = 1..count;
    while let Some(place) = places.next() {
        match read.number(1) {
            1 => {
                names.push(place);
                let len = read.number(2);
                if read.take(len) == b"InnerClasses" {
                    inner_classes = Some(place);
                }
            }
            7 => {
                classes.push(place);
                read.take(2);
            }
            8 | 16 | 19 | 20 => _ = read.take(2),
            15 => _ = read.take(3),
            // A number of eight bytes takes two places.
            5 | 6 => {
                read.take(8);
                places.next();
            }
            _ => _ = read.take(4),
        }
    }
    let end_of_pool = read.at;
    let mut twos = Vec::new();
    let mut two = |read: &mut Cursor<'_>, what: Two| {
        twos.push((read.at, what));
        read.number(2)
    };
    for what in [Two::Access, Two::Class, Two::Class] {
        two(&mut read, what);
    }
    for _ in 0..read.number(2) {
        two(&mut read, Two::Class);
    }
    for _members in ["fields", "methods"] {
        for _ in 0..read.number(2) {
            two(&mut read, Two::Access);
            two(&mut read, Two::Name);
            read.take(2);
            for _ in 0..read.number(2) {
                read.take(2);
                let len = read.number(4);
                read.take(len);
            }
        }
    }
    for _ in 0..read.number(2) {
        let name = read.number(2);
        let len = read.number(4);
        let after = read.at.saturating_add(len);
        if inner_classes == Some(name) {
            for _ in 0..read.number(2) {
                two(&mut read, Two::Class);
                two(&mut read, Two::Class);
                two(&mut read, Two::Name);
                two(&mut read, Two::Access);
            }
        }
        read.at = after;
    }
    Parts {
        names,
        classes,
        end_of_pool,
        twos,
    }
}

/// One of `classes` with one to three changes, and its type's name. Half of the changes give the class, or one of its members,
/// another name, another class or another access out of the same file, so that the file is still one and is another. The others
/// break it: a number of two bytes, as most of what is read is, or a piece that goes, or comes in from another file.
pub(crate) fn changed(classes: &BTreeMap<String, Vec<u8>>, seed: u64) -> (String, Vec<u8>) {
    let mut rng = Rng(seed);
    let classes: Vec<_> = classes.iter().collect();
    let other = rng.of(&classes).1;
    let (name, bytes) = rng.of(&classes);
    let (name, mut bytes) = (name.clone(), bytes.clone());
    let parts = parts(&bytes);
    let mut whole = true;
    for _ in 0..=rng.below(3) {
        let kind = rng.below(16);
        // What follows a piece that went or came in is no longer where it was.
        if kind < 8 && whole {
            let (at, what) = rng.of(&parts.twos);
            let place = match what {
                Two::Access => 1 << rng.below(16),
                Two::Name => rng.of(&parts.names),
                Two::Class => rng.of(&parts.classes),
            };
            let mut two = u16::try_from(place).unwrap();
            if what == Two::Access {
                two ^= u16::from_be_bytes([bytes[at], bytes[at.saturating_add(1)]]);
            }
            put(&mut bytes, at, two);
            continue;
        }
        let from = if rng.below(4) == 0 {
            8
        } else {
            parts.end_of_pool.min(bytes.len().saturating_sub(2))
        };
        let at = rng.below(bytes.len().saturating_sub(from).saturating_sub(1));
        let at = at.saturating_add(from);
        let some = rng.below(12).saturating_add(1);
        match kind {
            0..=11 => {
                let two = rng.below(parts.names.len().saturating_mul(3));
                put(&mut bytes, at, u16::try_from(two).unwrap());
            }
            12 | 13 => {
                let here = u16::from_be_bytes([bytes[at], bytes[at.saturating_add(1)]]);
                let by = if kind == 12 { 1 } else { u16::MAX };
                put(&mut bytes, at, here.wrapping_add(by));
            }
            14 => {
                whole = false;
                if bytes.len() > 64 {
                    bytes.drain(at..at.saturating_add(some).min(bytes.len()));
                }
            }
            _ => {
                whole = false;
                let from = rng.below(other.len().saturating_sub(12));
                let piece = &other[from..from.saturating_add(some)];
                bytes.splice(at..at, piece.iter().copied());
            }
        }
    }
    (name, bytes)
}

fn put(bytes: &mut [u8], at: usize, two: u16) {
    bytes[at..at.saturating_add(2)].copy_from_slice(&two.to_be_bytes());
}
