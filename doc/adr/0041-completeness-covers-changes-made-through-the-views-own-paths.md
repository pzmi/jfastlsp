# 0041. Completeness covers changes made through the view's own paths

Date: 2026-12-22

## Status

Proposed

## Context

ADR 0014 promises that `complete=true` is never wrong, and ADR 0037 says what makes a view fresh:
every change raises an event before the request's cookie, or a stat sees it. inotify reports a write
under the name it was made through. A file can have a name outside the view, and a write in place
through that name raises no event in the view.

LSP-10 stats, before every pin, what it knows can change that way. What it cannot know of stays
unseen, and its review reproduced a wrong `complete=true` from it.

## Decision

**"Fresh" means: every change made through the view's own paths is seen.** A change made in place
through another path is covered where the daemon can know of that path: a file or ignore file with
more than one name when the view read it, an ignore file that is a link, a file mounted alone over
one of the view's.

Not covered:

1. a write through a writable `mmap` (ADR 0037);
2. a write in place through a hard link made after the view last stat'ed the file, an ignore file
   included: making the link raises no event on the directory;
3. for the files known only by their stat, a write whose size, `mtime` and inode are the old ones and
   whose `ctime` comes again because the system clock was set back.

A filesystem that keeps no `ctime` (FAT, exFAT) is never complete.

## Consequences

- `jfl sync` stats every file, so it sees the second case.
- Saving by rename, as `git` and most editors do, breaks a hard link and is not affected.
- `doc/formal-models.md` holds the list of limits; plan §4.3 and the LSP plugin's skill state the
  premise.
- If refused, LSP-06 waits for one of the alternatives.

## Alternatives considered

- **A watch on every file**, which hears a new link: 34,000 watches for one large view, from a limit
  the user's programs share.
- **A stat of every file before every pin:** tens of milliseconds a request on large.
- **A stat audit now and then** (IDX-31): it shortens how long a missed change stands, and proves
  nothing about one request.
