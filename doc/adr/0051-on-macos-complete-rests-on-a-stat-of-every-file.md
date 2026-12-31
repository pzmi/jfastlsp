# 0051. On macOS `complete` rests on a stat of every file

Date: 2026-12-31

## Status

Proposed

## Context

ADR 0037 lets an answer be `complete` once the request's cookie is back, for every change made before the
cookie has then been told of. That rests on one thing: that the event of a write comes with the write. On inotify it
does. On a Mac, on 2026-12-31, a program appended to a file and kept it open; the cookie's event came back, and none
of the write. So an answer can say `complete` without what a Java file says that a program has written and still holds
open. Whether its event comes only at the close, and what else makes it come, `just bench-open-files` measures.

A build file is not affected: on macOS each is stat'ed for the answer already (`LATE_EVENTS`).

## Decision

1. **Until the stat below exists**, `complete` on macOS holds under a premise that is written down where `complete` is
   explained: no program still holds open a Java file that it has written into. No behaviour changes. **The owner
   decided this part on 2026-12-31**; it ends with part 2.
2. **Then, on macOS, an answer that would say `complete` stats every file of its view first**, once the request's
   cookie is back. A file whose stat is not its summary's makes the answer wait for a new generation, or not `complete`.
   Where the stats do not end within a fixed share of the request's budget, the answer is not `complete`, with a reason
   of its own.

Part 2 supersedes ADR 0037 in part when it is accepted: item 2 of its decision holds of a write that was closed.

## Consequences

- IDX-83 is the card for part 2, by the model first (`formal/sweep.qnt`: a write whose event is held back until the
  close). Its code is not started before the figures of a Mac are known and the owner has decided.
- The stat sees a write through a hard link too, so the second limit of ADR 0041 no longer holds on macOS.
- It costs each such answer a stat of every file of the view. On Linux nothing changes.
- Not seen even then: a write through a writable `mmap` (ADR 0037).

## Alternatives considered

- **Never `complete` on macOS:** honest, and it takes from an agent there the one thing that lets it stop searching.
- **The premise for good:** programs that write a source file and keep it open are rare, but an answer would then be
  wrong with nothing in it to say so.
- **A stat of the files that a program holds open alone:** macOS lists the open files of other processes to their owner
  only, one process at a time, and a file closed between that list and the answer is in neither.
