// The sweep model (IDX-83; plan §4.3; ADR 0037, ADR 0051): when an answer may be `complete` where the event of a
// write may come only once the writer closes the file, as FSEvents does on macOS. The cookie then proves nothing
// of a file that is still open: it comes back, and the write was not told. `pinWithoutSweep` is that system,
// and breaks `CompleteIsHonest`. doc/formal-models.md says why this is apart from `formal/views.qnt`, which has the rest of
// what a complete answer needs, and what is simpler here.
//
// The design it fixes:
// - An answer that would be complete stats every file of its view first, after its cookie is back, against the
//   generation that it is to pin. By git's racy rule a summary taken within the tick of its file's last write is
//   proven by no stat.
// - A file that differs is a change like any other: the view reads it, and the request waits for the generation that
//   has it. At most two sweeps for each request, as there are at most two cookies.
// - A sweep that does not end in time, and one of another generation than the pinned one, prove nothing: the answer is
//   not complete.
// - A sweep is of one request. One that began before the request did says nothing of what was written between them.
// - Files may be written while the sweep goes on, and it need not see it: a file that it finds unchanged was so
//   from its reading to its stat, and the sweep's start is in all of these spans. The answer is of that moment.
module sweep {
  // ---- The world: one worktree with two files, and one request at a time ----

  // The second need not be there: a missing file is a version too, and that one was made or deleted is seen by the stat
  // of its directory, which is part of the sweep.
  pure val PATHS: Set[str] = Set("A", "B")

  // Bounds that keep simulation and Apalache finite.
  pure val MAX_VER = 5
  pure val MAX_GEN = 6
  pure val MAX_SWEEPS = 2
  pure val MAX_COOKIES = 2

  // ---- Types ----

  // A file on disk: `ver` its content, `stat` what a stat sees of it (a racy write keeps that), `recent` written
  // within the current tick of the clock that stamps files. In an index: the same as it was read, where `recent`
  // says that the summary is racy.
  type Entry = { ver: int, stat: int, recent: bool }
  type Index = str -> Entry
  // One watcher event: of the file `path`, or a request's cookie (path ""). Delivered in `seq` order.
  type Event = { seq: int, path: str }
  type Watcher = { events: Set[Event], nextSeq: int }
  // `readAt`: when each summary was read, by the clock of `seq`; -1 for the view's opening.
  type Generation = { gen: int, index: Index, readAt: str -> int }
  type Build = { active: bool, index: Index, readAt: str -> int, pending: Set[str] }
  type View = { dirty: Set[str], build: Build, published: Generation }
  // A sweep under way: the generation it is of (0: none), the files that it has yet to stat, and those that differ.
  type Sweep = { gen: int, left: Set[str], differ: Set[str] }
  // `swept`: the generation that a sweep of this request found to be the disk's (0: none). `history`: ghost, the
  // versions of every state of the files from its start to its pin. `sweptAt`: ghost, those at the start of its latest
  // sweep. `snap`: the versions that it is answered from.
  type Request = { phase: str, needGen: int, cookie: str, cookieAt: int, cookies: int,
    sweep: Sweep, sweeps: int, swept: int, history: Set[str -> int], sweptAt: str -> int,
    snap: str -> int, complete: bool }

  pure val NO_EVENT: Event = { seq: -1, path: "" }
  pure val NO_SWEEP: Sweep = { gen: 0, left: Set(), differ: Set() }
  pure val NO_VERS: str -> int = PATHS.mapBy(_ => 0)
  pure val IDLE: Request = { phase: "idle", needGen: 0, cookie: "none", cookieAt: -1, cookies: 0,
    sweep: NO_SWEEP, sweeps: 0, swept: 0, history: Set(), sweptAt: NO_VERS,
    snap: NO_VERS, complete: false }

  // ---- State ----

  var disk: Index
  // The files that a program has written into and still holds open, with no event of it so far.
  var untold: Set[str]
  var watcher: Watcher
  var view: View
  var request: Request

  // ---- Helpers ----

  pure def versions(index: Index): str -> int = PATHS.mapBy(p => index.get(p).ver)
  pure def first(w: Watcher): Event =
    w.events.fold(NO_EVENT, (best, e) => if (best.seq < 0 or e.seq < best.seq) e else best)
  pure def queue(w: Watcher, path: str): Watcher =
    { events: w.events.union(Set({ seq: w.nextSeq, path: path })), nextSeq: w.nextSeq + 1 }
  // What a stat can tell: the file changed, or its summary is racy and a stat proves nothing.
  pure def differs(indexed: Entry, now: Entry): bool = indexed.recent or indexed.stat != now.stat
  // The published summaries read after `r`'s latest cookie was written (`views`, `lateReads`).
  pure def lateReads(r: Request, v: View): Set[str] =
    PATHS.filter(p => v.published.readAt.get(p) > r.cookieAt)
  // What `views` asks of a complete answer (`completeAt`), of the parts that are here.
  pure def quiet(r: Request, v: View): bool = and {
    r.cookie == "delivered", lateReads(r, v) == Set(), v.dirty == Set(), not(v.build.active),
  }
  // The first generation of a build that starts after now.
  pure def nextBuilt(v: View): int = v.published.gen + (if (v.build.active) 2 else 1)
  pure def recorded(r: Request, files: Index): Request =
    if (r.phase == "waiting") { ...r, history: r.history.union(Set(versions(files))) } else r
  def pinnable: bool = request.phase == "waiting" and view.published.gen >= request.needGen

  // ---- Initial state: the view is open and has read both files ----

  action init = {
    val files = PATHS.mapBy(_ => { ver: 1, stat: 1, recent: false })
    val readAt = PATHS.mapBy(_ => -1)
    all {
      disk' = files,
      untold' = Set(),
      watcher' = { events: Set(), nextSeq: 0 },
      view' = { dirty: Set(), build: { active: false, index: files, readAt: readAt, pending: Set() },
        published: { gen: 1, index: files, readAt: readAt } },
      request' = IDLE,
    }
  }

  // ---- The disk ----

  // A write, `racy` if a stat cannot tell it from the one before (the same tick and size). `told`: its event is raised at
  // once: the writer closed the file, or the system tells of every write, as inotify does.
  action write(path: str, racy: bool, told: bool): bool = {
    val f = disk.get(path)
    val files = disk.set(path, { ver: f.ver + 1, stat: if (racy) f.stat else f.ver + 1, recent: true })
    all {
      f.ver < MAX_VER,
      not(racy) or f.recent,
      disk' = files,
      untold' = if (told) untold.exclude(Set(path)) else untold.union(Set(path)),
      watcher' = if (told) queue(watcher, path) else watcher,
      request' = recorded(request, files),
      view' = view,
    }
  }

  // The writer closes the file, and only now its event is raised.
  action close(path: str): bool = all {
    untold.contains(path),
    untold' = untold.exclude(Set(path)),
    watcher' = queue(watcher, path),
    disk' = disk, view' = view, request' = request,
  }

  // The clock passes the tick of every recent write.
  action tick: bool = all {
    PATHS.exists(p => disk.get(p).recent),
    disk' = PATHS.mapBy(p => { ...disk.get(p), recent: false }),
    untold' = untold, watcher' = watcher, view' = view, request' = request,
  }

  // ---- The watcher ----

  action deliver: bool = {
    val e = first(watcher)
    all {
      e.seq >= 0,
      watcher' = { ...watcher, events: watcher.events.exclude(Set(e)) },
      view' = if (e.path == "") view else { ...view, dirty: view.dirty.union(Set(e.path)) },
      request' = if (e.path == "" and e.seq == request.cookieAt and request.cookie == "queued")
          { ...request, cookie: "delivered" }
        else request,
      disk' = disk, untold' = untold,
    }
  }

  // ---- The view reads what changed, file by file, and publishes that ----

  action reconcile: bool = all {
    not(view.build.active),
    view.dirty != Set(),
    view' = { ...view, dirty: Set(), build: { active: true, index: view.published.index,
      readAt: view.published.readAt, pending: view.dirty } },
    disk' = disk, untold' = untold, watcher' = watcher, request' = request,
  }

  action summarise(path: str): bool = {
    val b = view.build
    all {
      b.active,
      b.pending.contains(path),
      view' = { ...view, build: { ...b, index: b.index.set(path, disk.get(path)),
        readAt: b.readAt.set(path, watcher.nextSeq), pending: b.pending.exclude(Set(path)) } },
      disk' = disk, untold' = untold, watcher' = watcher, request' = request,
    }
  }

  action publish: bool = {
    val b = view.build
    all {
      b.active,
      b.pending == Set(),
      view.published.gen < MAX_GEN,
      view' = { ...view, build: { ...b, active: false },
        published: { gen: view.published.gen + 1, index: b.index, readAt: b.readAt } },
      disk' = disk, untold' = untold, watcher' = watcher, request' = request,
    }
  }

  // ---- The request ----

  pure def started(files: Index, v: View, at: int): Request = { ...IDLE, phase: "waiting",
    needGen: v.published.gen, cookie: "queued", cookieAt: at, cookies: 1, history: Set(versions(files)) }

  // It writes its cookie. That it stats its own file first is left to `views`.
  action requestStart: bool = all {
    request.phase == "idle",
    request' = started(disk, view, watcher.nextSeq),
    watcher' = queue(watcher, ""),
    disk' = disk, untold' = untold, view' = view,
  }

  // Its second cookie: something was read after the first was written.
  action requestRecookie: bool = all {
    request.phase == "waiting",
    request.sweep.gen == 0,
    request.cookie == "delivered",
    request.cookies < MAX_COOKIES,
    lateReads(request, view) != Set(),
    request' = { ...request, cookie: "queued", cookieAt: watcher.nextSeq, cookies: request.cookies + 1 },
    watcher' = queue(watcher, ""),
    disk' = disk, untold' = untold, view' = view,
  }

  // The answer would be complete: the sweep of the published generation begins.
  action sweepStart: bool = all {
    pinnable,
    quiet(request, view),
    request.sweep.gen == 0,
    request.swept != view.published.gen,
    request.sweeps < MAX_SWEEPS,
    request' = { ...request, sweeps: request.sweeps + 1, sweptAt: versions(disk),
      sweep: { gen: view.published.gen, left: PATHS, differ: Set() } },
    disk' = disk, untold' = untold, watcher' = watcher, view' = view,
  }

  pure def stated(r: Request, path: str, differ: bool): Request = { ...r, sweep: { ...r.sweep,
    left: r.sweep.left.exclude(Set(path)),
    differ: if (differ) r.sweep.differ.union(Set(path)) else r.sweep.differ } }

  // The stat of one file, in any order. A new generation ends the sweep of the one before.
  action sweepStat(path: str): bool = all {
    request.sweep.gen == view.published.gen,
    request.sweep.left.contains(path),
    request' = stated(request, path, differs(view.published.index.get(path), disk.get(path))),
    disk' = disk, untold' = untold, watcher' = watcher, view' = view,
  }

  // Every file is stat'ed. What differs is to be read, and the request waits for that.
  action sweepEnd: bool = {
    val s = request.sweep
    all {
      s.gen != 0,
      s.left == Set(),
      request' = { ...request, sweep: NO_SWEEP,
        swept: if (s.differ == Set()) s.gen else request.swept,
        needGen: if (s.differ == Set()) request.needGen else nextBuilt(view) },
      view' = { ...view, dirty: view.dirty.union(s.differ) },
      disk' = disk, untold' = untold, watcher' = watcher,
    }
  }

  // Its share of the budget is used up, or the generation is no longer the published one: it proved nothing.
  action sweepCut: bool = all {
    request.sweep.gen != 0,
    request' = { ...request, sweep: NO_SWEEP },
    disk' = disk, untold' = untold, watcher' = watcher, view' = view,
  }

  pure def pinned(r: Request, v: View, complete: bool): Request =
    { ...r, phase: "pinned", snap: versions(v.published.index), complete: complete }

  action pin(complete: bool): bool = all {
    pinnable,
    request.cookie != "queued",
    request.sweep.gen == 0,
    request' = pinned(request, view, complete),
    disk' = disk, untold' = untold, watcher' = watcher, view' = view,
  }

  action requestPin: bool = pin(quiet(request, view) and request.swept == view.published.gen)

  action finish: bool = all {
    request.phase == "pinned",
    request' = IDLE,
    disk' = disk, untold' = untold, watcher' = watcher, view' = view,
  }

  // ---- Every stimulus ----

  action diskStep = any {
    nondet path = PATHS.oneOf() nondet racy = Set(true, false).oneOf() nondet told = Set(true, false).oneOf()
    write(path, racy, told),
    nondet path = PATHS.oneOf() close(path),
    tick,
  }

  action viewStep = any { deliver, reconcile, nondet path = PATHS.oneOf() summarise(path), publish }

  action sweepStep = any { sweepStart, nondet path = PATHS.oneOf() sweepStat(path), sweepEnd, sweepCut }

  action requestStep = any { requestStart, requestRecookie, requestPin, finish }

  action step = any { diskStep, viewStep, sweepStep, requestStep }

  // ---- Invariants ----

  // `views` has the same: a complete answer is of one state that the files had between the request's start and its
  // pin.
  val CompleteIsHonest =
    (request.phase == "pinned" and request.complete) implies request.history.contains(request.snap)

  // And that state is the one at the start of the sweep.
  val CompleteIsOfTheSweepsStart =
    (request.phase == "pinned" and request.complete) implies request.snap == request.sweptAt

  // While a sweep has found nothing, what it has stat'ed is in the generation as it was when the sweep began. This is
  // why the two above hold.
  val WhatIsSweptHolds =
    (request.sweep.gen != 0 and request.sweep.gen == view.published.gen) implies
      PATHS.exclude(request.sweep.left).exclude(request.sweep.differ).forall(p =>
        view.published.index.get(p).ver == request.sweptAt.get(p))

  val SweepsAreFew = request.sweeps <= MAX_SWEEPS and request.cookies <= MAX_COOKIES

  val allInvariants = and {
    CompleteIsHonest,
    CompleteIsOfTheSweepsStart,
    WhatIsSweptHolds,
    SweepsAreFew,
  }

  // ---- Named scenarios (ver §6.1): scripted steps with one action enabled in each state, for the traces ----

  // A is written into and stays open. The cookie comes back without a word of it, the sweep finds it, and the second
  // sweep finds the generation that has it to be the disk's.
  action openFileFound = any {
    all { disk.get("A").ver == 1, nondet path = Set("A").oneOf() nondet racy = Set(false).oneOf()
          nondet told = Set(false).oneOf() write(path, racy, told) },
    all { disk.get("A").recent, tick },
    all { disk.get("A").ver == 2, not(disk.get("A").recent), watcher.nextSeq == 0, requestStart },
    all { request.cookie == "queued", deliver },
    all { request.cookie == "delivered", request.sweeps == 0, sweepStart },
    all { request.sweep.left.contains("A"), nondet path = Set("A").oneOf() sweepStat(path) },
    all { request.sweep.left == Set("B"), nondet path = Set("B").oneOf() sweepStat(path) },
    all { request.sweep.gen != 0, request.sweep.left == Set(), sweepEnd },
    all { view.dirty == Set("A"), reconcile },
    all { view.build.pending == Set("A"), nondet path = Set("A").oneOf() summarise(path) },
    all { view.build.active, view.build.pending == Set(), publish },
    all { view.published.gen == 2, request.cookie == "delivered", request.cookies == 1, requestRecookie },
    all { request.cookies == 2, request.cookie == "delivered", request.sweeps == 1, sweepStart },
    all { request.phase == "waiting", request.swept == 2, requestPin },
    all { request.phase == "pinned", finish },
  }

  run openFileFoundTest =
    init
      .then(write("A", false, false))
      .then(tick)
      .then(requestStart)
      .then(deliver)
      .then(sweepStart)
      .then(sweepStat("A"))
      .then(sweepStat("B"))
      .then(sweepEnd)
      .expect(view.dirty == Set("A") and request.needGen == 2 and request.swept == 0)
      .then(reconcile)
      .then(summarise("A"))
      .then(publish)
      .then(requestRecookie)
      .then(deliver)
      .then(sweepStart)
      .then(sweepStat("A"))
      .then(sweepStat("B"))
      .then(sweepEnd)
      .then(requestPin)
      .expect(and { allInvariants, request.complete, request.snap.get("A") == 2, untold == Set("A") })

  // A is written into after its stat and before B's. The sweep does not see it, and the answer is of the moment when the
  // sweep began.
  action writtenBehindTheSweep = any {
    all { request.phase == "idle", disk.get("A").ver == 1, requestStart },
    all { request.cookie == "queued", deliver },
    all { request.cookie == "delivered", request.sweeps == 0, sweepStart },
    all { request.sweep.left == PATHS, nondet path = Set("A").oneOf() sweepStat(path) },
    all { request.sweep.left == Set("B"), disk.get("A").ver == 1,
          nondet path = Set("A").oneOf() nondet racy = Set(false).oneOf()
          nondet told = Set(false).oneOf() write(path, racy, told) },
    all { request.sweep.left == Set("B"), disk.get("A").ver == 2,
          nondet path = Set("B").oneOf() sweepStat(path) },
    all { request.sweep.gen != 0, request.sweep.left == Set(), sweepEnd },
    all { request.phase == "waiting", request.swept == 1, requestPin },
    all { request.phase == "pinned", finish },
  }

  run writtenBehindTheSweepTest =
    init
      .then(requestStart)
      .then(deliver)
      .then(sweepStart)
      .then(sweepStat("A"))
      .then(write("A", false, false))
      .then(sweepStat("B"))
      .then(sweepEnd)
      .then(requestPin)
      .expect(and { allInvariants, request.complete, request.snap.get("A") == 1, disk.get("A").ver == 2 })

  // The sweep does not end in time: not complete, though nothing had changed.
  action cutShort = any {
    all { request.phase == "idle", disk.get("A").ver == 1, watcher.nextSeq == 0, requestStart },
    all { request.cookie == "queued", deliver },
    all { request.cookie == "delivered", request.sweeps == 0, sweepStart },
    all { request.sweep.left == PATHS, nondet path = Set("A").oneOf() sweepStat(path) },
    all { request.sweep.left == Set("B"), sweepCut },
    all { request.phase == "waiting", request.sweeps == 1, request.sweep.gen == 0, requestPin },
    all { request.phase == "pinned", finish },
  }

  run cutShortTest =
    init
      .then(requestStart)
      .then(deliver)
      .then(sweepStart)
      .then(sweepStat("A"))
      .then(sweepCut)
      .then(requestPin)
      .expect(allInvariants and not(request.complete))

  // B is written and closed during the sweep, and read: the sweep was of the generation before, and proves nothing of this
  // one. The second does.
  action newGenerationMeanwhile = any {
    all { request.phase == "idle", disk.get("B").ver == 1, requestStart },
    all { request.cookie == "queued", request.cookies == 1, deliver },
    all { request.cookie == "delivered", request.sweeps == 0, sweepStart },
    all { request.sweep.gen == 1, request.sweep.left == PATHS, disk.get("B").ver == 1,
          nondet path = Set("B").oneOf() sweepStat(path) },
    all { request.sweep.left == Set("A"), disk.get("B").ver == 1,
          nondet path = Set("B").oneOf() nondet racy = Set(false).oneOf()
          nondet told = Set(true).oneOf() write(path, racy, told) },
    all { request.sweep.gen == 1, disk.get("B").recent, tick },
    all { request.sweep.gen == 1, disk.get("B").ver == 2, not(disk.get("B").recent), watcher.events != Set(), deliver },
    all { request.sweep.gen == 1, view.dirty == Set("B"), reconcile },
    all { view.build.pending == Set("B"), nondet path = Set("B").oneOf() summarise(path) },
    all { view.build.active, view.build.pending == Set(), publish },
    all { view.published.gen == 2, request.sweep.gen == 1, sweepCut },
    all { view.published.gen == 2, request.sweep.gen == 0, request.cookies == 1, requestRecookie },
    all { request.cookies == 2, request.cookie == "queued", deliver },
    all { request.cookies == 2, request.cookie == "delivered", request.sweeps == 1, sweepStart },
    all { request.sweep.gen == 2, request.sweep.left.contains("A"), nondet path = Set("A").oneOf() sweepStat(path) },
    all { request.sweep.gen == 2, request.sweep.left == Set("B"), nondet path = Set("B").oneOf() sweepStat(path) },
    all { request.sweep.gen == 2, request.sweep.left == Set(), sweepEnd },
    all { request.phase == "waiting", request.swept == 2, requestPin },
    all { request.phase == "pinned", finish },
  }

  run newGenerationMeanwhileTest =
    init
      .then(requestStart)
      .then(deliver)
      .then(sweepStart)
      .then(sweepStat("B"))
      .then(write("B", false, true))
      .then(tick)
      .then(deliver)
      .then(reconcile)
      .then(summarise("B"))
      .then(publish)
      .then(sweepCut)
      .then(requestRecookie)
      .then(deliver)
      .then(sweepStart)
      .then(sweepStat("A"))
      .then(sweepStat("B"))
      .then(sweepEnd)
      .then(requestPin)
      .expect(and { allInvariants, request.complete, request.snap.get("B") == 2 })

  // A write that is told when the file is closed comes before the cookie, as on inotify every write does.
  run closedBeforeTheCookieTest =
    init
      .then(write("A", false, false))
      .then(close("A"))
      .then(requestStart)
      .then(deliver)
      .then(deliver)
      .expect(view.dirty == Set("A") and not(quiet(request, view)))

  // A file that was read within the tick of its write differs until it is read again.
  run racySummaryIsNoProofTest =
    init
      .then(write("A", false, true))
      .then(deliver)
      .then(reconcile)
      .then(summarise("A"))
      .then(publish)
      .then(tick)
      .then(requestStart)
      .then(deliver)
      .then(sweepStart)
      .then(sweepStat("A"))
      .expect(request.sweep.differ == Set("A"))

  // Without a sweep no answer is complete, and one that found a change is no proof.
  run noProofWithoutASweepTest =
    init
      .then(requestStart)
      .then(deliver)
      .then(requestPin)
      .expect(not(request.complete))

  // ---- Broken models: each must break an invariant ----

  // The system without the sweep: the cookie is back, the view is quiet, so the answer is complete.
  action pinWithoutSweep: bool = pin(quiet(request, view))

  run pinWithoutSweepViolatesCompleteIsHonestTest =
    init
      .then(write("A", false, false))
      .then(requestStart)
      .then(deliver)
      .then(pinWithoutSweep)
      .expect(request.complete and not(CompleteIsHonest))

  // The same, where the system tells of every write at once: nothing is wrong.
  run pinWithoutSweepHoldsWhenEveryWriteIsToldTest =
    init
      .then(write("A", false, true))
      .then(requestStart)
      .then(deliver)
      .then(deliver)
      .then(pinWithoutSweep)
      .expect(not(request.complete) and CompleteIsHonest)

  // A stat that believes a racy summary.
  action sweepStatWithoutRacyRule(path: str): bool = all {
    request.sweep.gen == view.published.gen,
    request.sweep.left.contains(path),
    request' = stated(request, path, view.published.index.get(path).stat != disk.get(path).stat),
    disk' = disk, untold' = untold, watcher' = watcher, view' = view,
  }

  run noRacyRuleViolatesCompleteIsHonestTest =
    init
      .then(write("A", false, true))
      .then(deliver)
      .then(reconcile)
      .then(summarise("A"))
      .then(publish)
      .then(write("A", true, false))
      .then(requestStart)
      .then(deliver)
      .then(sweepStart)
      .then(sweepStatWithoutRacyRule("A"))
      .then(sweepStat("B"))
      .then(sweepEnd)
      .then(requestPin)
      .expect(request.complete and not(CompleteIsHonest))

  // A sweep is taken for proof of a later generation.
  action pinOnAnotherGeneration: bool = pin(quiet(request, view) and request.swept != 0)

  run anotherGenerationViolatesCompleteIsHonestTest =
    init
      .then(requestStart)
      .then(deliver)
      .then(sweepStart)
      .then(sweepStat("A"))
      .then(sweepStat("B"))
      .then(sweepEnd)
      .then(write("B", false, false))
      .then(write("A", false, true))
      .then(deliver)
      .then(reconcile)
      .then(summarise("A"))
      .then(publish)
      .then(requestRecookie)
      .then(deliver)
      .then(pinOnAnotherGeneration)
      .expect(request.complete and not(CompleteIsHonest))

  // A request takes the last request's sweep for its own.
  action nextRequestKeepingTheSweep: bool = all {
    request.phase == "pinned",
    request' = { ...started(disk, view, watcher.nextSeq), swept: request.swept, sweptAt: request.sweptAt },
    watcher' = queue(watcher, ""),
    disk' = disk, untold' = untold, view' = view,
  }

  run keptSweepViolatesCompleteIsHonestTest =
    init
      .then(requestStart)
      .then(deliver)
      .then(sweepStart)
      .then(sweepStat("A"))
      .then(sweepStat("B"))
      .then(sweepEnd)
      .then(requestPin)
      .then(write("A", false, false))
      .then(nextRequestKeepingTheSweep)
      .then(deliver)
      .then(requestPin)
      .expect(request.complete and not(CompleteIsHonest))

  // A sweep that ends when its time is up, and says that it found nothing.
  action sweepCutAsProof: bool = all {
    request.sweep.gen != 0,
    request' = { ...request, sweep: NO_SWEEP, swept: request.sweep.gen },
    disk' = disk, untold' = untold, watcher' = watcher, view' = view,
  }

  run cutAsProofViolatesCompleteIsHonestTest =
    init
      .then(write("B", false, false))
      .then(requestStart)
      .then(deliver)
      .then(sweepStart)
      .then(sweepStat("A"))
      .then(sweepCutAsProof)
      .then(requestPin)
      .expect(request.complete and not(CompleteIsHonest))
}
