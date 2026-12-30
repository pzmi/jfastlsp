//! Class files and JARs made byte by byte, so that a test can say something false in one, and so that what reads them is
//! not what wrote them (PROJ-11).

use crate::contracts::library_indexer::{ClassFile, Member};

/// An entry of a JAR.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Its name.
    pub name: String,
    /// Its open bytes.
    pub bytes: Vec<u8>,
    /// The same, deflated; `None` for an entry that is stored as it is.
    pub deflated: Option<Vec<u8>>,
    /// The length that the archive says the open bytes have, where it is not theirs.
    pub said: Option<u32>,
}

impl Entry {
    /// A stored entry that says what is true of it.
    #[must_use]
    pub fn new(name: &str, bytes: Vec<u8>) -> Self {
        Self {
            name: name.to_owned(),
            bytes,
            deflated: None,
            said: None,
        }
    }
}

/// `n` in two bytes; what does not fit is cut, which no test's JAR comes near.
fn two(n: usize) -> u16 {
    u16::try_from(n).unwrap_or(u16::MAX)
}

fn four(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

fn u2(out: &mut Vec<u8>, n: usize) {
    out.extend(two(n).to_le_bytes());
}

fn u4(out: &mut Vec<u8>, n: usize) {
    out.extend(four(n).to_le_bytes());
}

/// A JAR of these entries.
#[must_use]
pub fn jar(entries: &[Entry]) -> Vec<u8> {
    let (mut out, mut directory) = (Vec::new(), Vec::new());
    for entry in entries {
        let packed = entry.deflated.as_ref().unwrap_or(&entry.bytes);
        // From the version needed to the extra field's length: the same in both headers.
        let mut common = Vec::new();
        u2(&mut common, 20);
        u2(&mut common, 0);
        u2(&mut common, if entry.deflated.is_some() { 8 } else { 0 });
        u4(&mut common, 0);
        common.extend(crc32(&entry.bytes).to_le_bytes());
        u4(&mut common, packed.len());
        let said = entry.said.unwrap_or(four(entry.bytes.len()));
        common.extend(said.to_le_bytes());
        u2(&mut common, entry.name.len());
        u2(&mut common, 0);
        let at = out.len();
        out.extend(b"PK\x03\x04");
        out.extend(&common);
        out.extend(entry.name.as_bytes());
        out.extend(packed);
        directory.extend(b"PK\x01\x02");
        u2(&mut directory, 20);
        directory.extend(&common);
        // No comment, the first disk, no attributes.
        directory.extend([0; 10]);
        u4(&mut directory, at);
        directory.extend(entry.name.as_bytes());
    }
    let at = out.len();
    out.extend(&directory);
    out.extend(b"PK\x05\x06");
    out.extend([0; 4]);
    u2(&mut out, entries.len());
    u2(&mut out, entries.len());
    u4(&mut out, directory.len());
    u4(&mut out, at);
    u2(&mut out, 0);
    out
}

/// Writes a JAR of the class files `classes` at `path`, its directories made: a file of a local cache.
pub fn write(path: &std::path::Path, classes: &[ClassFile]) -> Result<(), String> {
    let entries: Vec<Entry> = classes
        .iter()
        .map(|of| Entry::new(of.entry, class(of)))
        .collect();
    let failed = |e: std::io::Error| format!("{}: {e}", path.display());
    if let Some(directory) = path.parent() {
        std::fs::create_dir_all(directory).map_err(failed)?;
    }
    std::fs::write(path, jar(&entries)).map_err(failed)
}

/// The checksum of a ZIP archive, bit by bit.
fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ if crc & 1 == 1 { 0xEDB8_8320 } else { 0 };
        }
    }
    !crc
}

/// The constant pool of a class file that is being written.
#[derive(Default)]
struct Pool {
    bytes: Vec<u8>,
    count: u16,
}

impl Pool {
    fn utf8(&mut self, text: &str) -> u16 {
        self.bytes.push(1);
        self.bytes.extend(two(text.len()).to_be_bytes());
        self.bytes.extend(text.as_bytes());
        self.count = self.count.saturating_add(1);
        self.count
    }

    fn class(&mut self, name: &str) -> u16 {
        let name = self.utf8(name);
        self.bytes.push(7);
        self.bytes.extend(name.to_be_bytes());
        self.count = self.count.saturating_add(1);
        self.count
    }

    /// A `long`, which takes two places.
    fn long(&mut self) {
        self.bytes.push(5);
        self.bytes.extend([0; 8]);
        self.count = self.count.saturating_add(2);
    }
}

/// A class file, each member with an attribute; bytes that are none for a class with no name.
#[must_use]
pub fn class(class: &ClassFile) -> Vec<u8> {
    if class.name.is_empty() {
        return b"no class file at all".to_vec();
    }
    let mut pool = Pool::default();
    pool.long();
    let this = pool.class(class.name);
    let supertypes: Vec<u16> = class
        .supertypes
        .iter()
        .map(|name| pool.class(name))
        .collect();
    let descriptor = pool.utf8("()V");
    let attribute = pool.utf8("Unread");
    let nested = pool.utf8("InnerClasses");
    let elsewhere = pool.class("elsewhere/Outer");
    // The nested class, the class around it, its simple name, its access: another class's member, a local class and an anonymous
    // one, which are no members of this class, and then its own.
    let mut inner = vec![
        [elsewhere, elsewhere, pool.utf8("Foreign"), 1],
        [elsewhere, 0, pool.utf8("Local"), 0],
        [elsewhere, 0, 0, 0],
    ];
    for member in class.types {
        let whole = pool.class(&format!("{}${}", class.name, member.name));
        let access = if member.private { 2 } else { 1 };
        inner.push([whole, this, pool.utf8(member.name), access]);
    }
    let (superclass, interfaces) = supertypes.split_first().unwrap_or((&0, &[]));
    let mut rest = Vec::new();
    for n in [0x21, this, *superclass, two(interfaces.len())] {
        rest.extend(n.to_be_bytes());
    }
    rest.extend(interfaces.iter().flat_map(|n| n.to_be_bytes()));
    let mut members = |members: &[Member]| {
        rest.extend(two(members.len()).to_be_bytes());
        for member in members {
            let access = if member.private { 2 } else { 1 };
            for n in [access, pool.utf8(member.name), descriptor, 1, attribute] {
                rest.extend(n.to_be_bytes());
            }
            rest.extend(3_u32.to_be_bytes());
            rest.extend([0xFF; 3]);
        }
    };
    members(class.fields);
    members(class.methods);
    rest.extend(2_u16.to_be_bytes());
    for (name, content) in [(attribute, &[][..]), (nested, &inner[..])] {
        rest.extend(name.to_be_bytes());
        rest.extend(four(content.len().saturating_mul(8).saturating_add(2)).to_be_bytes());
        rest.extend(two(content.len()).to_be_bytes());
        rest.extend(content.iter().flatten().flat_map(|n| n.to_be_bytes()));
    }
    let mut out = vec![0xCA, 0xFE, 0xBA, 0xBE, 0, 0, 0, 65];
    out.extend(pool.count.saturating_add(1).to_be_bytes());
    out.extend(pool.bytes);
    out.extend(rest);
    out
}
