//! A JAR's central directory and its class files.

use std::collections::{BTreeMap, BTreeSet};
use std::io;

use jfl_application::SourceTreeError;
use jfl_application::library_files::ReadAt;
use jfl_application::library_indexer::{
    Allowance, JarCaps, LibraryError, LibraryTypes, cost_of_name, cost_of_type,
};
use rawzip::{
    CompressionMethod, Error, ErrorKind, MAX_CENTRAL_DIRECTORY_RECORD_SIZE, ReaderAt, ZipArchive,
    ZipArchiveEntryWayfinder, ZipFileHeaderRecord, ZipLocator,
};

use crate::class;

/// How far from its end an archive's last record may start: the record and the longest comment.
const LAST_RECORD: u64 = 22 + 0xFFFF;

/// The length of an entry's own header, without its name and its extra field.
const LOCAL_HEADER: u64 = 30;

/// The length of the 64-bit form's record and of its locator.
const RECORDS_64: u64 = 56 + 20;

/// The port's file as `rawzip` reads one.
struct Positions<'f>(&'f dyn ReadAt);

impl ReaderAt for Positions<'_> {
    fn read_at(&self, to: &mut [u8], at: u64) -> io::Result<usize> {
        self.0.read_at(to, at).map_err(|error| match error {
            SourceTreeError::Io(kind) => kind.into(),
            SourceTreeError::PermissionDenied => io::ErrorKind::PermissionDenied.into(),
            other => io::Error::other(other),
        })
    }
}

fn refused(error: &Error) -> LibraryError {
    match error.kind() {
        ErrorKind::MissingEndOfCentralDirectory => LibraryError::NoArchive,
        // An archive that says it goes on past the file's end is broken; the disk is not.
        ErrorKind::IO(e) if e.kind() != io::ErrorKind::UnexpectedEof => {
            LibraryError::Unreadable(SourceTreeError::Io(e.kind()))
        }
        _ => LibraryError::Malformed,
    }
}

/// A number as an archive writes it, the least byte first; `None` past the end of `from`.
fn number(from: &[u8], at: usize, len: usize) -> Option<u64> {
    let bytes = from.get(at..at.checked_add(len)?)?;
    Some(
        bytes
            .iter()
            .rev()
            .fold(0, |sum, &byte| sum << 8 | u64::from(byte)),
    )
}

/// The bytes of the file from `at` on, `len` of them.
fn piece(jar: &dyn ReadAt, at: u64, len: usize) -> Result<Vec<u8>, LibraryError> {
    let mut bytes = vec![0; len];
    Positions(jar)
        .read_exact_at(&mut bytes, at)
        .map_err(|error| match error.kind() {
            io::ErrorKind::UnexpectedEof => LibraryError::Malformed,
            kind => LibraryError::Unreadable(SourceTreeError::Io(kind)),
        })?;
    Ok(bytes)
}

/// Whether the archive ends in the one way that every reader takes alike: its last record, the comment included, reaches to the end
/// of the file, and the directory, of the size that the record gives, stands right before it, or before the two records of the
/// 64-bit form. Java counts the directory back from there and `rawzip` takes the place that the record names, so an archive for which the
/// two are not the same place would show each of them other entries.
///
/// What stands before the archive may be anything: a program that starts it, or a signature.
///
/// Pinned by: `crates/jfl-adapter-classfile/tests/hostile.rs::should_refuse_the_archive_when_its_end_is_not_the_one_java_takes`.
fn ends_as_java_reads_it(
    jar: &dyn ReadAt,
    archive: &ZipArchive<Positions<'_>>,
) -> Result<bool, LibraryError> {
    let at = archive.eocd_offset();
    if archive.end_offset() != jar.size() {
        return Ok(false);
    }
    let end = piece(jar, at, 22)?;
    let before = at.min(RECORDS_64);
    let records = piece(
        jar,
        at.saturating_sub(before),
        usize::try_from(before).unwrap_or_default(),
    )?;
    // The locator of the 64-bit record stands right before the last record, whatever else says that there is one.
    let locator = records.len().checked_sub(20);
    let is_64 = locator.is_some_and(|at| {
        records
            .get(at..)
            .is_some_and(|r| r.starts_with(b"PK\x06\x07"))
    });
    let directory = if is_64 {
        let start = at.checked_sub(RECORDS_64);
        // The number of entries, the directory's size and its place: in the last record or, where that has no room, in this one.
        let agree =
            [(10, 2, 32), (12, 4, 40), (16, 4, 48)]
                .into_iter()
                .all(|(place, len, place_64)| {
                    let short = number(&end, place, len);
                    let full = if len == 2 { 0xFFFF } else { 0xFFFF_FFFF };
                    short == Some(full) || short == number(&records, place_64, 8)
                });
        let whole = records.starts_with(b"PK\x06\x06") && number(&records, 64, 8) == start;
        start
            .filter(|_| agree && whole)
            .and_then(|start| start.checked_sub(number(&records, 40, 8)?))
    } else {
        number(&end, 12, 4).and_then(|size| at.checked_sub(size))
    };
    Ok(directory == Some(archive.directory_offset()))
}

/// Whether Java finds a class file under this name of its entry as it stands. With an empty segment it finds `p/C` in `//p/C`, and with `.` or
/// `..` it opens no such archive; and one that is no text is no type's.
fn is_plain(entry: &[u8]) -> bool {
    let name = entry.strip_suffix(b".class").unwrap_or(entry);
    core::str::from_utf8(name).is_ok_and(|name| {
        name.split('/')
            .all(|segment| !matches!(segment, "" | "." | ".."))
    })
}

/// Opens the archive and shows every entry of its central directory to `each`, within the caps. It refuses one that Java reads otherwise, for
/// a type that it has would then be taken not to be there: by its [end](ends_as_java_reads_it), or by a class file's [name](is_plain).
fn walk<'f>(
    jar: &'f dyn ReadAt,
    caps: JarCaps,
    left: &mut Allowance,
    mut each: impl FnMut(&ZipFileHeaderRecord<'_>, &mut Allowance) -> Result<(), LibraryError>,
) -> Result<ZipArchive<Positions<'f>>, LibraryError> {
    left.take_bytes(jar.size().min(LAST_RECORD))?;
    // The longest record fits, so none is refused for its length.
    let mut buffer = vec![0; MAX_CENTRAL_DIRECTORY_RECORD_SIZE];
    let archive = ZipLocator::new()
        .max_search_space(LAST_RECORD)
        .locate_in_reader(Positions(jar), &mut buffer, jar.size())
        .map_err(|(_, error)| refused(&error))?;
    let length = archive
        .eocd_offset()
        .checked_sub(archive.directory_offset())
        .ok_or(LibraryError::Malformed)?;
    if length > caps.directory || archive.entries_hint() > caps.entries {
        return Err(LibraryError::TooLarge);
    }
    if !ends_as_java_reads_it(jar, &archive)? {
        return Err(LibraryError::Malformed);
    }
    left.take_bytes(length)?;
    let mut entries = archive.entries(&mut buffer);
    let mut read = 0_u64;
    while let Some(entry) = entries.next_entry().map_err(|error| refused(&error))? {
        read = read.saturating_add(1);
        if read > caps.entries {
            // The archive's own count may be false.
            return Err(LibraryError::TooLarge);
        }
        let path = entry.file_path();
        if path.as_ref().ends_with(b".class") && !is_plain(path.as_ref()) {
            return Err(LibraryError::Malformed);
        }
        each(&entry, left)?;
    }
    if read < archive.entries_hint() {
        return Err(LibraryError::Malformed);
    }
    Ok(archive)
}

/// The type whose class file has this name in an archive, whichever release it is for; `None` for anything else.
fn type_of(entry: &[u8]) -> Option<&str> {
    let name = core::str::from_utf8(entry).ok()?.strip_suffix(".class")?;
    let Some(versioned) = name.strip_prefix("META-INF/versions/") else {
        return Some(name);
    };
    let (release, name) = versioned.split_once('/')?;
    release.bytes().all(|b| b.is_ascii_digit()).then_some(name)
}

/// The packages of the archive's class files.
pub(crate) fn packages(
    jar: &dyn ReadAt,
    caps: JarCaps,
    left: &mut Allowance,
) -> Result<BTreeSet<Box<str>>, LibraryError> {
    let mut out: BTreeSet<Box<str>> = BTreeSet::new();
    walk(jar, caps, left, |entry, left| {
        let path = entry.file_path();
        // No type whose name is over the cap is read.
        let name = type_of(path.as_ref()).filter(|name| name.len() <= caps.name);
        let package = name.and_then(|name| name.rsplit_once('/'));
        if let Some((package, _)) = package
            && !out.contains(package)
        {
            left.take_names(cost_of_name(package))?;
            out.insert(package.into());
        }
        Ok(())
    })?;
    Ok(out)
}

/// The types of the archive in the packages `wanted`, by the names of its entries.
pub(crate) fn type_names(
    jar: &dyn ReadAt,
    wanted: &BTreeSet<Box<str>>,
    caps: JarCaps,
    left: &mut Allowance,
) -> Result<BTreeSet<Box<str>>, LibraryError> {
    let mut out: BTreeSet<Box<str>> = BTreeSet::new();
    walk(jar, caps, left, |entry, left| {
        let path = entry.file_path();
        let path = path.as_ref();
        let Some(name) = type_of(path).filter(|name| {
            let package = name.rsplit_once('/').map_or("", |(package, _)| package);
            wanted.contains(package)
        }) else {
            return Ok(());
        };
        if name.len() > caps.name {
            return Err(LibraryError::TooLarge);
        }
        if !out.contains(name) {
            left.take_names(cost_of_name(name))?;
            out.insert(name.into());
        }
        Ok(())
    })?;
    Ok(out)
}

/// Where an entry starts, and the least that it ends at: its own header's extra field is not read here.
fn span(entry: &ZipFileHeaderRecord<'_>, name: usize) -> (u64, u64) {
    let start = entry.local_header_offset();
    let header = u64::try_from(name).map_or(u64::MAX, |name| name.saturating_add(LOCAL_HEADER));
    let end = start.saturating_add(header);
    (start, end.saturating_add(entry.compressed_size_hint()))
}

/// Whether two entries share bytes, as in an archive that is made to be opened many times over.
fn overlap(mut spans: Vec<(u64, u64)>) -> bool {
    spans.sort_unstable();
    spans
        .windows(2)
        .any(|pair| matches!(pair, [(_, end), (start, _)] if start < end))
}

/// Where an entry's bytes are, and how they are packed.
#[derive(Clone, Copy)]
struct Packed {
    at: ZipArchiveEntryWayfinder,
    method: CompressionMethod,
    crc: u32,
    encrypted: bool,
    packed: u64,
    open: u64,
}

impl Packed {
    fn of(entry: &ZipFileHeaderRecord<'_>) -> Self {
        Self {
            at: entry.wayfinder(),
            method: entry.compression_method(),
            crc: entry.crc32(),
            encrypted: entry.flags().is_encrypted(),
            packed: entry.compressed_size_hint(),
            open: entry.uncompressed_size_hint(),
        }
    }
}

/// Whether an entry of an Android archive is a JAR that may be on a class path. `lint.jar` is on none.
fn is_inner(entry: &[u8]) -> bool {
    let end = entry.len().checked_sub(4).and_then(|at| entry.get(at..));
    end.is_some_and(|end| end.eq_ignore_ascii_case(b".jar")) && entry != b"lint.jar"
}

/// The JARs inside an Android archive, open. One that cannot be opened refuses them all, for it may have any class.
pub(crate) fn jars(
    aar: &dyn ReadAt,
    caps: JarCaps,
    left: &mut Allowance,
) -> Result<Vec<Vec<u8>>, LibraryError> {
    let (mut found, mut spans) = (Vec::new(), Vec::new());
    let archive = walk(aar, caps, left, |entry, _| {
        let path = entry.file_path();
        spans.push(span(entry, path.as_ref().len()));
        if is_inner(path.as_ref()) {
            if found.len() >= caps.inners {
                return Err(LibraryError::TooLarge);
            }
            found.push(Packed::of(entry));
        }
        Ok(())
    })?;
    if overlap(spans) {
        return Err(LibraryError::Malformed);
    }
    let caps = JarCaps {
        class: caps.inner,
        ..caps
    };
    let mut out = Vec::new();
    for entry in found {
        if entry.packed > caps.class || entry.open > caps.class {
            return Err(LibraryError::TooLarge);
        }
        out.push(open(&archive, entry, caps, left)?.ok_or(LibraryError::Malformed)?);
    }
    Ok(out)
}

/// What the class files of the types `wanted` say.
pub(crate) fn types(
    jar: &dyn ReadAt,
    wanted: &BTreeSet<Box<str>>,
    caps: JarCaps,
    left: &mut Allowance,
) -> Result<LibraryTypes, LibraryError> {
    let mut found: BTreeMap<Box<str>, Vec<Packed>> = BTreeMap::new();
    let mut out = LibraryTypes::default();
    let mut spans = Vec::new();
    let archive = walk(jar, caps, left, |entry, _| {
        let path = entry.file_path();
        spans.push(span(entry, path.as_ref().len()));
        let Some(name) = type_of(path.as_ref()).filter(|&name| wanted.contains(name)) else {
            return Ok(());
        };
        let versions = found.entry(name.into()).or_default();
        if versions.len() >= caps.versions {
            out.unread.insert(name.into());
            return Ok(());
        }
        versions.push(Packed::of(entry));
        Ok(())
    })?;
    if overlap(spans) {
        return Err(LibraryError::Malformed);
    }
    for (name, versions) in found {
        if out.unread.contains(&name) {
            continue;
        }
        let mut all = jfl_application::library_indexer::LibraryType::default();
        left.take_names(cost_of_type(&name, &all))?;
        let mut whole = name.len() <= caps.name;
        for version in versions {
            let read = match open(&archive, version, caps, left)? {
                Some(bytes) if whole => {
                    class::read_into(&bytes, (&name, caps.name), &mut all, left)?
                }
                _ => None,
            };
            whole = read.is_some();
            if !whole {
                break;
            }
        }
        if whole {
            out.types.insert(name, all);
        } else {
            out.unread.insert(name);
        }
    }
    Ok(out)
}

/// The bytes of a class file, or of a JAR in an Android archive; `None` when they are over a cap, packed in a way that no JAR uses, or not what the
/// central directory says of them.
fn open(
    archive: &ZipArchive<Positions<'_>>,
    entry: Packed,
    caps: JarCaps,
    left: &mut Allowance,
) -> Result<Option<Vec<u8>>, LibraryError> {
    let small = entry.packed <= caps.class && entry.open <= caps.class;
    if !small || entry.encrypted || entry.open > entry.packed.saturating_mul(caps.ratio) {
        return Ok(None);
    }
    left.take_bytes(entry.packed.saturating_add(entry.open))?;
    Ok(inflate(archive, entry))
}

/// The same, of an entry whose lengths are allowed.
fn inflate(archive: &ZipArchive<Positions<'_>>, entry: Packed) -> Option<Vec<u8>> {
    let (start, end) = archive.get_entry(entry.at).ok()?.compressed_data_range();
    let mut packed = vec![0; usize::try_from(end.checked_sub(start)?).ok()?];
    archive.get_ref().read_exact_at(&mut packed, start).ok()?;
    let bytes = match entry.method {
        CompressionMethod::STORE => packed,
        CompressionMethod::DEFLATE => {
            // It cannot grow past the length that was allowed.
            let mut open = vec![0; usize::try_from(entry.open).ok()?];
            let input = core::iter::once(packed.as_slice());
            let len =
                miniz_oxide::inflate::decompress_slice_iter_to_slice(&mut open, input, false, true)
                    .ok()?;
            open.truncate(len);
            open
        }
        _ => return None,
    };
    let whole = u64::try_from(bytes.len()).ok()? == entry.open;
    (whole && rawzip::crc32(&bytes) == entry.crc).then_some(bytes)
}

#[cfg(test)]
mod tests {
    use super::type_of;

    #[test]
    fn should_name_the_type_when_an_entry_is_a_class_file() {
        // given
        let entries: [&[u8]; 8] = [
            b"a/b/C.class",
            b"a/b/C$D.class",
            b"C.class",
            b"META-INF/versions/11/a/b/C.class",
            b"META-INF/versions/x/a/b/C.class",
            b"META-INF/versions/11.class",
            b"a/b/C.java",
            b"a/\xff.class",
        ];
        // when
        let named = entries.map(type_of);
        // then
        let same = Some("a/b/C");
        assert_eq!(
            named,
            [
                same,
                Some("a/b/C$D"),
                Some("C"),
                same,
                None,
                None,
                None,
                None
            ]
        );
    }
}
