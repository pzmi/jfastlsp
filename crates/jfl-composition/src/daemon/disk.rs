//! Whether a document's file was written since its client said its text (plan §4.4: then the disk
//! wins over the open document).
//!
//! The session looks at the file when the client's message reaches it, and that goes with the text to
//! every daemon it is sent to. The daemon's own look comes too late: the message may have waited for
//! the daemon's start, or is sent again to another daemon, and a write in between would count as older
//! than the text it replaced.
//!
//! **Compared for equality, never for order.** A file moved into place (`mv`, `cp -p`), one written after
//! the clock was set back: each has an older time than the text it replaced. A client that saves its own
//! text changes the time too; the disk then wins with the same text.
//!
//! What it cannot see: a write in the same tick of the file system's clock, or one between the client's
//! read of the file and its message. The texts then differ under one time, and the request is refused as
//! `ContentModified` until the client says the text again; it is never answered for the wrong text.

use std::fs::{self, Metadata};
use std::time::UNIX_EPOCH;

use jfl_domain::FileUri;
use jfl_protocol::messages::DiskSeen;

/// `file` as it is now: one stat.
#[must_use]
pub fn seen(file: &FileUri) -> DiskSeen {
    fs::metadata(file.path()).map_or_else(|_| DiskSeen::default(), |meta| of(&meta))
}

/// What is seen of a file whose stat is `meta`. A time past what the field holds (the year 2262) is the
/// last one it does.
pub(crate) fn of(meta: &Metadata) -> DiskSeen {
    let ns = |since: std::time::Duration| i64::try_from(since.as_nanos()).unwrap_or(i64::MAX);
    let mtime_ns = meta.modified().ok().map(|time| {
        time.duration_since(UNIX_EPOCH)
            .map_or_else(|before| ns(before.duration()).saturating_neg(), ns)
    });
    DiskSeen { mtime_ns }
}
