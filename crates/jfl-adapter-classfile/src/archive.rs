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
        // An archive that says it goes on past the file's end is broken; the disk is not.
        ErrorKind::IO(e) if e.kind() != io::ErrorKind::UnexpectedEof => {
            LibraryError::Unreadable(SourceTreeError::Io(e.kind()))
        }
        _ => LibraryError::Malformed,
    }
}

/// Opens the archive and shows every entry of its central directory to `each`, within the caps.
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
    left.take_bytes(length)?;
    let mut entries = archive.entries(&mut buffer);
    let mut read = 0_u64;
    while let Some(entry) = entries.next_entry().map_err(|error| refused(&error))? {
        read = read.saturating_add(1);
        if read > caps.entries {
            // The archive's own count may be false.
            return Err(LibraryError::TooLarge);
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

/// Where a class file is, and how it is packed.
#[derive(Clone, Copy)]
struct Packed {
    at: ZipArchiveEntryWayfinder,
    method: CompressionMethod,
    crc: u32,
    encrypted: bool,
    packed: u64,
    open: u64,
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
        versions.push(Packed {
            at: entry.wayfinder(),
            method: entry.compression_method(),
            crc: entry.crc32(),
            encrypted: entry.flags().is_encrypted(),
            packed: entry.compressed_size_hint(),
            open: entry.uncompressed_size_hint(),
        });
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

/// The bytes of a class file; `None` when they are over a cap, packed in a way that no JAR uses, or not what the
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
