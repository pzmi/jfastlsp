//! Whether a JAR is the one that a digest names.

use jfl_application::library_files::ReadAt;
use jfl_application::library_indexer::{Allowance, JarDigest, LibraryError};
use sha1::Digest;

/// How much is read at a time.
const PIECE: usize = 64 << 10;

pub(crate) fn has(
    jar: &dyn ReadAt,
    digest: &JarDigest,
    left: &mut Allowance,
) -> Result<bool, LibraryError> {
    left.take_bytes(jar.size())?;
    Ok(match digest {
        JarDigest::Sha1(want) => of::<sha1::Sha1>(jar)?.is_some_and(|got| got[..] == want[..]),
        JarDigest::Sha256(want) => {
            of::<sha2::Sha256>(jar)?.is_some_and(|got| got[..] == want.0[..])
        }
    })
}

/// The digest of the whole file; `None` when it is not as long any more as it was when it was opened.
fn of<D: Digest>(jar: &dyn ReadAt) -> Result<Option<sha1::digest::Output<D>>, LibraryError> {
    let (mut hasher, mut piece, mut at) = (D::new(), vec![0; PIECE], 0_u64);
    loop {
        let read = jar
            .read_at(&mut piece, at)
            .map_err(LibraryError::Unreadable)?;
        let bytes = piece.get(..read).unwrap_or_default();
        if bytes.is_empty() {
            return Ok((at == jar.size()).then(|| hasher.finalize()));
        }
        at = at.saturating_add(u64::try_from(read).unwrap_or(u64::MAX));
        if at > jar.size() {
            return Ok(None);
        }
        hasher.update(bytes);
    }
}
