// The looks model (PROJ-02; plan §4.3, §4.4; ADR 0048, ADR 0049): when an answer may rest on what a
// background look found of the build. A look reads the files that the build's model rests on and says
// whether the model is current. It takes too long for a request to wait for, so an answer uses the last
// one, and has to know that nothing which the look read has changed since. `formal/views.qnt` has the
// view's own files; this model has the one thing beside them. doc/formal-models.md says why it is apart
// and which event of the registry each action here stands for.
//
// The design it fixes:
// - A view has a mark. Everything that may have changed what a look reads gives it a new one: the event
//   of a build file, an overflow, a lost watch, a changed mount table. No two marks are alike, those of
//   a view opened again at the same path included.
// - A look takes the view's mark before it reads anything, and only while the view is watched and certain.
// - A request takes the view's mark at its pin, and only when its cookie came back and the view is
//   watched and certain. The answer may rest on the last look that ended if the two marks are the same.
//
// Which events are of a build file, and which are known to be harmless, is the view service's to say and
// is not modelled: here every write is of the build file.
module looks {
  // ---- The world: one worktree with one build file ----

  pure val REQS: Set[str] = Set("r1", "r2")

  // Bounds that keep simulation and Apalache finite.
  pure val MAX_VER = 6
  pure val MAX_MARK = 9
  pure val MAX_ROOT = 3

  // ---- Types ----

  // The build file's version (a missing file is a version too), and the directory at the worktree's root:
  // those made there are numbered from 1, and the number is negative once the last one is gone.
  type Disk = { ver: int, root: int }
  // One watcher event: the build file's (`req` ""), or a request's cookie. Delivered in `seq` order.
  type Event = { seq: int, req: str }
  // `mountChanged`: the mount table changed since the watch last read it; no event is handed out until
  // that is noticed (IDX-22).
  type Watcher = { events: Set[Event], nextSeq: int, mountChanged: bool }
  // `root`: the directory it was opened on, 0 when it is closed. `mark`: its latest; a closed view keeps
  // the last one in the record, which nothing reads but the next opening.
  type View = { root: int, watched: bool, certain: bool, mark: int }
  // A look: the mark it took, and the version it read, 0 before it has.
  type Look = { mark: int, read: int }
  // `history`: ghost, every version of the build file from the request's start to its pin.
  // `rests`: the answer rests on the last look; `on`: ghost, the version that look had read.
  type Request = { phase: str, cookie: str, history: Set[int], rests: bool, on: int }

  pure val NO_EVENT: Event = { seq: -1, req: "" }
  pure val NO_LOOK: Look = { mark: 0, read: 0 }
  pure val IDLE: Request = { phase: "idle", cookie: "none", history: Set(), rests: false, on: 0 }

  // ---- State ----

  var disk: Disk
  var watcher: Watcher
  var view: View
  // The look under way, and the last that ended.
  var running: Look
  var found: Look
  var requests: str -> Request

  // ---- Helpers ----

  pure def first(w: Watcher): Event =
    w.events.fold(NO_EVENT, (best, e) => if (best.seq < 0 or e.seq < best.seq) e else best)
  pure def queue(w: Watcher, req: str): Watcher =
    { ...w, events: w.events.union(Set({ seq: w.nextSeq, req: req })), nextSeq: w.nextSeq + 1 }
  // A new mark, for something that a look may have read may be another now.
  pure def moved(v: View): View = { ...v, mark: v.mark + 1 }

  def there: bool = disk.root > 0
  // Whether the open view is of the directory at the root now.
  def current: bool = view.root == disk.root
  def phase(r: str): str = requests.get(r).phase
  def cookieQueued(r: str): bool = watcher.events.exists(e => e.req == r)
  // A change of the build file is heard only on the directory that is watched.
  def raised: Watcher = if (view.watched and current) queue(watcher, "") else watcher
  def recorded(ver: int): str -> Request = requests.keys().mapBy(id => {
    val r = requests.get(id)
    if (r.phase == "waiting") { ...r, history: r.history.union(Set(ver)) } else r
  })
  def cookiesLost(lost: Set[Event]): str -> Request = requests.keys().mapBy(id =>
    if (lost.exists(e => e.req == id)) { ...requests.get(id), cookie: "lost" } else requests.get(id))

  // ---- Initial state: the view is open, and nobody has looked ----

  action init = all {
    disk' = { ver: 1, root: 1 },
    watcher' = { events: Set(), nextSeq: 0, mountChanged: false },
    view' = { root: 1, watched: true, certain: true, mark: 1 },
    running' = NO_LOOK,
    found' = NO_LOOK,
    requests' = REQS.mapBy(_ => IDLE),
  }

  // ---- The disk ----

  // The build file is written, made or deleted.
  action write: bool = all {
    disk.ver < MAX_VER,
    disk' = { ...disk, ver: disk.ver + 1 },
    watcher' = raised,
    requests' = recorded(disk.ver + 1),
    view' = view, running' = running, found' = found,
  }

  // A filesystem is mounted or unmounted over the build file (IDX-22): it is another, and no event says so.
  action mountChange: bool = all {
    disk.ver < MAX_VER,
    disk' = { ...disk, ver: disk.ver + 1 },
    watcher' = if (view.watched) { ...watcher, mountChanged: true } else watcher,
    requests' = recorded(disk.ver + 1),
    view' = view, running' = running, found' = found,
  }

  // The worktree goes, deleted (its watch hears that) or `gone` elsewhere (it hears nothing); or it is made
  // again at its path (IDX-30), of which the old view's watch hears nothing.
  action turnRoot(gone: bool): bool = all {
    disk.ver < MAX_VER,
    there or disk.root > 0 - MAX_ROOT,
    disk' = { ver: disk.ver + 1, root: if (there) 0 - disk.root else 1 - disk.root },
    watcher' = if (there and not(gone)) raised else watcher,
    requests' = recorded(disk.ver + 1),
    view' = view, running' = running, found' = found,
  }

  // ---- The watcher ----

  // Hands out the next event: the build file's gives the view a new mark, a cookie is its request's barrier.
  action deliver: bool = {
    val e = first(watcher)
    all {
      e.seq >= 0,
      not(watcher.mountChanged),
      view.mark < MAX_MARK,
      watcher' = { ...watcher, events: watcher.events.exclude(Set(e)) },
      view' = if (e.req == "") moved(view) else view,
      requests' = if (e.req == "") requests
        else requests.setBy(e.req, r => { ...r, cookie: "delivered" }),
      disk' = disk, running' = running, found' = found,
    }
  }

  // An overflow: an event is lost, and nothing says which.
  action dropEvent(seq: int): bool = {
    val lost = watcher.events.filter(e => e.seq == seq)
    all {
      lost != Set(),
      view.mark < MAX_MARK,
      watcher' = { ...watcher, events: watcher.events.exclude(lost) },
      view' = moved({ ...view, certain: false }),
      requests' = cookiesLost(lost),
      disk' = disk, running' = running, found' = found,
    }
  }

  // The watch is lost: later changes raise no event.
  action watchLost: bool = all {
    view.watched,
    view.mark < MAX_MARK,
    view' = moved({ ...view, watched: false, certain: false }),
    watcher' = { ...watcher, mountChanged: false },
    disk' = disk, running' = running, found' = found, requests' = requests,
  }

  // The watch finds its mount table changed: a lost watch.
  action mountNoticed: bool = all {
    watcher.mountChanged,
    view.watched,
    view.mark < MAX_MARK,
    view' = moved({ ...view, watched: false, certain: false }),
    watcher' = { ...watcher, mountChanged: false },
    disk' = disk, running' = running, found' = found, requests' = requests,
  }

  action watchRestored: bool = all {
    view.root != 0,
    current,
    not(view.watched),
    view' = { ...view, watched: true },
    disk' = disk, watcher' = watcher, running' = running, found' = found, requests' = requests,
  }

  // A full scan that started with the watch up ends, and the view is certain again: one step here, for
  // the look reads by itself and takes nothing from it.
  action scan: bool = all {
    view.watched,
    not(view.certain),
    view' = { ...view, certain: true },
    disk' = disk, watcher' = watcher, running' = running, found' = found, requests' = requests,
  }

  // The view's directory is no longer at its path: it closes, never while a request uses it; closed, it
  // opens on the directory that is there now, with a mark that no view had.
  action turnView: bool = {
    val open = view.root != 0
    all {
      not(current),
      if (open) REQS.forall(r => phase(r) == "idle") else there,
      view.mark < MAX_MARK,
      view' = if (open) { ...view, root: 0, watched: false, certain: false }
        else { root: disk.root, watched: true, certain: true, mark: view.mark + 1 },
      watcher' = { ...watcher, events: Set(), mountChanged: false },
      disk' = disk, running' = running, found' = found, requests' = requests,
    }
  }

  // ---- The look ----

  // One at a time. It outlives the view it started on, for nothing stops a thread.
  action lookStart: bool = all {
    running == NO_LOOK,
    view.watched,
    view.certain,
    running' = { mark: view.mark, read: 0 },
    disk' = disk, watcher' = watcher, view' = view, found' = found, requests' = requests,
  }

  // It reads whatever is at the path.
  action lookRead: bool = all {
    running != NO_LOOK,
    running.read == 0,
    running' = { ...running, read: disk.ver },
    disk' = disk, watcher' = watcher, view' = view, found' = found, requests' = requests,
  }

  action lookEnd: bool = all {
    running.read != 0,
    found' = running,
    running' = NO_LOOK,
    disk' = disk, watcher' = watcher, view' = view, requests' = requests,
  }

  // ---- Requests ----

  // Only on a view of the directory at the root now. It writes a cookie where a watch hears it.
  action requestStart(req: str): bool = all {
    phase(req) == "idle",
    not(cookieQueued(req)),
    view.root != 0,
    current,
    requests' = requests.set(req, { ...IDLE, phase: "waiting",
      cookie: if (view.watched) "queued" else "none", history: Set(disk.ver) }),
    watcher' = if (view.watched) queue(watcher, req) else watcher,
    disk' = disk, view' = view, running' = running, found' = found,
  }

  // The mark that `r` may compare with a look's, 0 for none.
  pure def markAt(r: Request, v: View): int =
    if (r.cookie == "delivered" and v.watched and v.certain) v.mark else 0

  pure def pinned(r: Request, mark: int, look: Look): Request =
    { ...r, phase: "pinned", rests: mark != 0 and mark == look.mark,
      on: if (mark != 0 and mark == look.mark) look.read else 0 }

  action requestPin(req: str): bool = {
    val r = requests.get(req)
    all {
      r.phase == "waiting",
      r.cookie != "queued",
      requests' = requests.set(req, pinned(r, markAt(r, view), found)),
      disk' = disk, watcher' = watcher, view' = view, running' = running, found' = found,
    }
  }

  action finish(req: str): bool = all {
    phase(req) == "pinned",
    requests' = requests.set(req, IDLE),
    disk' = disk, watcher' = watcher, view' = view, running' = running, found' = found,
  }

  // ---- Every stimulus ----

  // Grouped so that the steps of a request and of a look are as likely as what disturbs them.
  action disturbStep = any {
    write,
    mountChange,
    nondet gone = Set(true, false).oneOf() turnRoot(gone),
    all { watcher.events != Set(), nondet seq = watcher.events.map(e => e.seq).oneOf() dropEvent(seq) },
    watchLost,
  }

  action recoverStep = any { mountNoticed, watchRestored, scan, turnView }

  action lookStep = any { lookStart, lookRead, lookEnd }

  action requestStep = any {
    nondet req = REQS.oneOf() requestStart(req),
    nondet req = REQS.oneOf() requestPin(req),
    nondet req = REQS.oneOf() finish(req),
  }

  action step = any { disturbStep, deliver, recoverStep, lookStep, requestStep }

  // ---- Invariants ----

  // An answer that rests on a look rests on what the build file held at some moment between the request's
  // start and its pin.
  val RestsOnWhatIs = REQS.forall(id => {
    val r = requests.get(id)
    r.rests implies r.history.contains(r.on)
  })

  // No look has a mark that its view has yet to get.
  val MarksAreGivenOnce = running.mark <= view.mark and found.mark <= view.mark

  val allInvariants = and { RestsOnWhatIs, MarksAreGivenOnce }

  // ---- Named scenarios: each enables exactly one action in every state of its run ----

  // A look ends and an answer rests on it; the build file is written, and the next answer does not rest on
  // the look any more; a new look, and the next does again.
  action lookThenAWrite = any {
    all { disk.ver == 1, found == NO_LOOK, lookStep },
    all { disk.ver == 1, found != NO_LOOK, phase("r1") == "idle",
          nondet req = Set("r1").oneOf() requestStart(req) },
    all { disk.ver == 1, phase("r1") == "waiting", requests.get("r1").cookie == "queued", deliver },
    all { disk.ver == 1, phase("r1") == "waiting", requests.get("r1").cookie == "delivered",
          nondet req = Set("r1").oneOf() requestPin(req) },
    all { disk.ver == 1, phase("r1") == "pinned", write },
    all { disk.ver == 2, phase("r1") == "pinned", phase("r2") == "idle",
          nondet req = Set("r2").oneOf() requestStart(req) },
    all { disk.ver == 2, phase("r2") == "waiting", requests.get("r2").cookie == "queued", deliver },
    all { disk.ver == 2, phase("r2") == "waiting", requests.get("r2").cookie == "delivered",
          nondet req = Set("r2").oneOf() requestPin(req) },
    all { disk.ver == 2, phase("r1") == "pinned", phase("r2") == "pinned", found.read == 1,
          nondet req = Set("r1").oneOf() finish(req) },
    all { disk.ver == 2, phase("r1") == "idle", phase("r2") == "pinned", found.read == 1, lookStep },
    all { disk.ver == 2, phase("r1") == "idle", found.read == 2,
          nondet req = Set("r1").oneOf() requestStart(req) },
    all { disk.ver == 2, phase("r1") == "waiting", requests.get("r1").cookie == "queued", deliver },
    all { disk.ver == 2, phase("r1") == "waiting", requests.get("r1").cookie == "delivered",
          nondet req = Set("r1").oneOf() requestPin(req) },
  }

  // The build file is written after a request's cookie came back, while its answer is being worked out, and
  // that is heard before the answer is given. The answer rests on the look all the same: it is of a moment
  // between the request's start and its pin.
  action writeAfterTheCookieLeavesTheAnswerOfItsMoment = any {
    all { disk.ver == 1, found == NO_LOOK, lookStep },
    all { disk.ver == 1, found != NO_LOOK, phase("r1") == "idle",
          nondet req = Set("r1").oneOf() requestStart(req) },
    all { disk.ver == 1, phase("r1") == "waiting", requests.get("r1").cookie == "queued", deliver },
    all { disk.ver == 1, phase("r1") == "waiting", requests.get("r1").cookie == "delivered", write },
    all { disk.ver == 2, phase("r1") == "waiting",
          nondet req = Set("r1").oneOf() requestPin(req) },
    all { disk.ver == 2, phase("r1") == "pinned", watcher.events != Set(), deliver },
    all { disk.ver == 2, phase("r1") == "pinned", watcher.events == Set(),
          nondet req = Set("r1").oneOf() finish(req) },
  }

  // The build file is written after a look read it and before it ended. The look's mark is of before.
  action writeDuringALook = any {
    all { disk.ver == 1, running.read == 0, lookStep },
    all { disk.ver == 1, running.read == 1, write },
    all { disk.ver == 2, view.mark == 1, deliver },
    all { disk.ver == 2, view.mark == 2, running.read == 1, lookStep },
    all { found.read == 1, phase("r1") == "idle", nondet req = Set("r1").oneOf() requestStart(req) },
    all { found.read == 1, phase("r1") == "waiting", requests.get("r1").cookie == "queued", deliver },
    all { found.read == 1, phase("r1") == "waiting", requests.get("r1").cookie == "delivered",
          nondet req = Set("r1").oneOf() requestPin(req) },
  }

  // The watch is lost after a look, the build file is written unheard, and the watch is up and the view
  // certain again: the look still holds for nothing.
  action writeWhileUnwatched = any {
    all { disk.ver == 1, found == NO_LOOK, lookStep },
    all { disk.ver == 1, found != NO_LOOK, view.watched, watchLost },
    all { disk.ver == 1, not(view.watched), write },
    all { disk.ver == 2, not(view.watched), watchRestored },
    all { disk.ver == 2, view.watched, not(view.certain), scan },
    all { disk.ver == 2, view.certain, phase("r1") == "idle",
          nondet req = Set("r1").oneOf() requestStart(req) },
    all { disk.ver == 2, phase("r1") == "waiting", requests.get("r1").cookie == "queued", deliver },
    all { disk.ver == 2, phase("r1") == "waiting", requests.get("r1").cookie == "delivered",
          nondet req = Set("r1").oneOf() requestPin(req) },
  }

  // An overflow drops the event of a write: the scan makes the view certain again, and the look holds for
  // nothing.
  action overflowAfterALook = any {
    all { disk.ver == 1, found == NO_LOOK, lookStep },
    all { disk.ver == 1, found != NO_LOOK, write },
    all { disk.ver == 2, view.mark == 1, nondet seq = Set(0).oneOf() dropEvent(seq) },
    all { disk.ver == 2, not(view.certain), scan },
    all { disk.ver == 2, view.mark == 2, view.certain, phase("r1") == "idle",
          nondet req = Set("r1").oneOf() requestStart(req) },
    all { view.mark == 2, phase("r1") == "waiting", requests.get("r1").cookie == "queued", deliver },
    all { phase("r1") == "waiting", requests.get("r1").cookie == "delivered",
          nondet req = Set("r1").oneOf() requestPin(req) },
  }

  // The worktree is moved away and another made at its path, after a look and without an event. Its view is
  // opened afresh, and the look of the old one does not hold for it.
  action replacedAfterALook = any {
    all { disk.root == 1, found == NO_LOOK, lookStep },
    all { disk.root == 1, found != NO_LOOK, nondet gone = Set(true).oneOf() turnRoot(gone) },
    all { disk.root == -1, nondet gone = Set(true).oneOf() turnRoot(gone) },
    all { disk.root == 2, view.root != 2, turnView },
    all { view.root == 2, phase("r1") == "idle", nondet req = Set("r1").oneOf() requestStart(req) },
    all { phase("r1") == "waiting", requests.get("r1").cookie == "queued", deliver },
    all { phase("r1") == "waiting", requests.get("r1").cookie == "delivered",
          nondet req = Set("r1").oneOf() requestPin(req) },
  }

  // A filesystem is mounted over the build file after a look: the cookie waits until the watch has read its
  // mount table, and the watch is then lost.
  action mountAfterALook = any {
    all { disk.ver == 1, found == NO_LOOK, lookStep },
    all { disk.ver == 1, found != NO_LOOK, mountChange },
    all { disk.ver == 2, phase("r1") == "idle", nondet req = Set("r1").oneOf() requestStart(req) },
    all { phase("r1") == "waiting", watcher.mountChanged, mountNoticed },
    all { phase("r1") == "waiting", not(watcher.mountChanged), requests.get("r1").cookie == "queued", deliver },
    all { phase("r1") == "waiting", requests.get("r1").cookie == "delivered",
          nondet req = Set("r1").oneOf() requestPin(req) },
  }

  // ---- The scenarios as named steps, and what is refused ----

  run looked = init.then(lookStart).then(lookRead).then(lookEnd)

  run lookThenAWriteTest =
    looked
      .then(requestStart("r1")).then(deliver).then(requestPin("r1"))
      .expect(and { requests.get("r1").rests, requests.get("r1").on == 1 })
      .then(write)
      .then(requestStart("r2")).then(deliver).then(deliver).then(requestPin("r2"))
      .expect(not(requests.get("r2").rests))
      .then(finish("r1"))
      .then(lookStart).then(lookRead).then(lookEnd)
      .then(requestStart("r1")).then(deliver).then(requestPin("r1"))
      .expect(and { requests.get("r1").rests, requests.get("r1").on == 2 })

  run writeAfterTheCookieLeavesTheAnswerOfItsMomentTest =
    looked.then(requestStart("r1")).then(deliver).then(write).then(requestPin("r1")).then(deliver)
      .expect(and { requests.get("r1").rests, requests.get("r1").on == 1, disk.ver == 2, view.mark == 2 })

  // Heard before the pin, the same write takes the claim: it may, and need not have.
  run writeHeardBeforeThePinEndsALookTest =
    looked.then(requestStart("r1")).then(deliver).then(write).then(deliver).then(requestPin("r1"))
      .expect(not(requests.get("r1").rests))

  run writeDuringALookTest =
    init.then(lookStart).then(lookRead).then(write).then(deliver).then(lookEnd)
      .then(requestStart("r1")).then(deliver).then(requestPin("r1"))
      .expect(not(requests.get("r1").rests))

  // A write whose event has yet to come when the look starts: the look reads the new version, and the event
  // takes the claim from it all the same.
  run lateEventEndsALookTest =
    init.then(write).then(lookStart).then(lookRead).then(lookEnd)
      .then(requestStart("r1")).then(deliver).then(deliver).then(requestPin("r1"))
      .expect(and { found.read == 2, not(requests.get("r1").rests) })

  run writeWhileUnwatchedTest =
    looked.then(watchLost).then(write).then(watchRestored).then(scan)
      .then(requestStart("r1")).then(deliver).then(requestPin("r1"))
      .expect(and { view.certain, not(requests.get("r1").rests) })

  run lookWhileUnwatchedIsRefusedTest = init.then(watchLost).then(lookStart).fail()

  run lookBeforeTheScanIsRefusedTest =
    init.then(watchLost).then(watchRestored).then(lookStart).fail()

  run unwatchedAnswerRestsOnNothingTest =
    looked.then(watchLost).then(requestStart("r1")).then(requestPin("r1"))
      .expect(not(requests.get("r1").rests))

  run overflowAfterALookTest =
    looked.then(write).then(dropEvent(0))
      .then(scan).then(requestStart("r1")).then(deliver).then(requestPin("r1"))
      .expect(and { view.certain, not(requests.get("r1").rests) })

  run replacedAfterALookTest =
    looked.then(turnRoot(true)).then(turnRoot(true)).then(turnView).then(turnView)
      .then(requestStart("r1")).then(deliver).then(requestPin("r1"))
      .expect(and { view.root == 2, not(requests.get("r1").rests) })

  // A look that outlives its view gives nothing to the next one.
  run lookOutlivesItsViewTest =
    init.then(lookStart).then(turnRoot(true)).then(turnRoot(true)).then(turnView).then(turnView)
      .then(lookRead).then(lookEnd)
      .then(requestStart("r1")).then(deliver).then(requestPin("r1"))
      .expect(not(requests.get("r1").rests))

  run mountAfterALookTest =
    looked.then(mountChange).then(requestStart("r1")).then(mountNoticed).then(deliver)
      .then(requestPin("r1"))
      .expect(not(requests.get("r1").rests))

  // ---- Broken-model controls: each must violate `RestsOnWhatIs` ----

  // Takes its mark when it ends.
  action lookEndTakingTheMark: bool = all {
    running.read != 0,
    found' = { ...running, mark: view.mark },
    running' = NO_LOOK,
    disk' = disk, watcher' = watcher, view' = view, requests' = requests,
  }

  run markAtTheEndViolatesRestsOnWhatIsTest =
    init.then(lookStart).then(lookRead).then(write).then(deliver).then(lookEndTakingTheMark)
      .then(requestStart("r1")).then(deliver).then(requestPin("r1"))
      .expect(not(RestsOnWhatIs))

  // Does not wait for its cookie.
  action requestPinTrusting(req: str): bool = {
    val r = requests.get(req)
    all {
      r.phase == "waiting",
      requests' = requests.set(req, pinned(r, view.mark, found)),
      disk' = disk, watcher' = watcher, view' = view, running' = running, found' = found,
    }
  }

  run noCookieViolatesRestsOnWhatIsTest =
    looked.then(write).then(requestStart("r1")).then(requestPinTrusting("r1"))
      .expect(not(RestsOnWhatIs))

  // An overflow that gives no new mark.
  action dropEventQuietly(seq: int): bool = {
    val lost = watcher.events.filter(e => e.seq == seq)
    all {
      lost != Set(),
      watcher' = { ...watcher, events: watcher.events.exclude(lost) },
      view' = { ...view, certain: false },
      requests' = cookiesLost(lost),
      disk' = disk, running' = running, found' = found,
    }
  }

  run quietOverflowViolatesRestsOnWhatIsTest =
    looked.then(write).then(dropEventQuietly(0)).then(scan)
      .then(requestStart("r1")).then(deliver).then(requestPin("r1"))
      .expect(not(RestsOnWhatIs))

  // A lost watch that gives no new mark.
  action watchLostQuietly: bool = all {
    view.watched,
    view' = { ...view, watched: false, certain: false },
    watcher' = { ...watcher, mountChanged: false },
    disk' = disk, running' = running, found' = found, requests' = requests,
  }

  run quietLossViolatesRestsOnWhatIsTest =
    looked.then(watchLostQuietly).then(write).then(watchRestored).then(scan)
      .then(requestStart("r1")).then(deliver).then(requestPin("r1"))
      .expect(not(RestsOnWhatIs))

  // A look that starts while nothing is heard.
  action lookStartUnwatched: bool = all {
    running == NO_LOOK,
    running' = { mark: view.mark, read: 0 },
    disk' = disk, watcher' = watcher, view' = view, found' = found, requests' = requests,
  }

  run unwatchedLookViolatesRestsOnWhatIsTest =
    init.then(watchLost).then(lookStartUnwatched).then(lookRead).then(lookEnd)
      .then(write).then(watchRestored).then(scan)
      .then(requestStart("r1")).then(deliver).then(requestPin("r1"))
      .expect(not(RestsOnWhatIs))

  // A view opened afresh that counts from 1 again.
  action openCountingAgain: bool = all {
    view.root == 0,
    there,
    view' = { root: disk.root, watched: true, certain: true, mark: 1 },
    disk' = disk, watcher' = watcher, running' = running, found' = found, requests' = requests,
  }

  run markGivenTwiceViolatesRestsOnWhatIsTest =
    looked.then(turnRoot(true)).then(turnRoot(true)).then(turnView).then(openCountingAgain)
      .then(requestStart("r1")).then(deliver).then(requestPin("r1"))
      .expect(not(RestsOnWhatIs))

  // Hands out an event without reading the mount table first, and takes a build file's for harmless.
  action deliverQuietly: bool = {
    val e = first(watcher)
    all {
      e.seq >= 0,
      watcher' = { ...watcher, events: watcher.events.exclude(Set(e)) },
      requests' = if (e.req == "") requests
        else requests.setBy(e.req, r => { ...r, cookie: "delivered" }),
      disk' = disk, view' = view, running' = running, found' = found,
    }
  }

  run unheededEventViolatesRestsOnWhatIsTest =
    looked.then(write).then(requestStart("r1")).then(deliverQuietly).then(deliver)
      .then(requestPin("r1"))
      .expect(not(RestsOnWhatIs))

  run missedMountViolatesRestsOnWhatIsTest =
    looked.then(mountChange).then(requestStart("r1")).then(deliverQuietly).then(requestPin("r1"))
      .expect(not(RestsOnWhatIs))
}
