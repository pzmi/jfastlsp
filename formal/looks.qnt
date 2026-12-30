// The looks model (PROJ-02; plan §4.3, §4.4; ADR 0048, ADR 0049): when an answer may rest on what a
// background look found of the build. A look reads the files that the build's model rests on and says
// whether the model is current. It takes too long for a request to wait for, so an answer uses the last
// one, and has to know that nothing which the look read has changed since, and that the sources it is worked
// out from are of the same moment. `formal/views.qnt` has the view's own files, of which one is here; this
// model has the one thing beside them. doc/formal-models.md says why it is apart and which event of the
// registry each action here stands for.
//
// The design it fixes:
// - A view has a mark. Everything that may have changed what a look reads gives it a new one: the event
//   of a build file, an overflow, a lost watch, a changed mount table. No two marks are alike, those of
//   a view opened again at the same path included.
// - A look takes the view's mark before it reads anything, and only while the view is watched and certain.
// - A request remembers the look that had ended when it started. One that ends later may have read what was
//   written after the request's cookie, of which the sources may have nothing.
// - Its answer may rest on that look if at the pin the view has the mark which the look took, and the view's
//   sources are those of the moment when its last cookie was written: that cookie came back, the view is
//   watched and certain, every change it heard of is read, and it read nothing after that cookie.
//
// Which events are of a build file, and which are known to be harmless, is the view service's to say and
// is not modelled: here a write is of the build file or of the source file.
module looks {
  // ---- The world: one worktree with one build file and one source file ----

  pure val REQS: Set[str] = Set("r1", "r2")

  // Bounds that keep simulation and Apalache finite.
  pure val MAX_VER = 6
  pure val MAX_MARK = 9
  pure val MAX_ROOT = 3

  // ---- Types ----

  // The versions of the build file and of the source file (a missing file is a version too), and the directory
  // at the worktree's root: those made there are numbered from 1, and the number is negative once the last
  // one is gone.
  type Disk = { ver: int, src: int, root: int }
  // One watcher event, by `whose`: BUILD, SOURCE, or a request for its cookie. Delivered in `seq` order.
  type Event = { seq: int, whose: str }
  // `mountChanged`: the mount table changed since the watch last read it; no event is handed out until
  // that is noticed (IDX-22).
  type Watcher = { events: Set[Event], nextSeq: int, mountChanged: bool }
  // `root`: the directory it was opened on, 0 when it is closed. `mark`: its latest; a closed view keeps
  // the last one in the record, which nothing reads but the next opening. `src`: the version of the source
  // file that it holds; `readAt`: when it read that, by the clock of `seq`, -1 for its opening; `dirty`: it
  // heard of a change that it has yet to read.
  type View = { root: int, watched: bool, certain: bool, mark: int, src: int, readAt: int, dirty: bool }
  // A look: the mark it took, and the version it read, 0 before it has.
  type Look = { mark: int, read: int }
  // `cookie`, `cookieAt`, `cookies`: its latest cookie, when that was written, and how many it wrote.
  // `look`: the look that had ended when it started. `at`: ghost, what the disk held when its latest cookie was
  // written (when it started, without one). `rests`: the answer rests on that look. `on`: ghost, the
  // versions that such an answer is worked out from.
  type Request = { phase: str, cookie: str, cookieAt: int, cookies: int, look: Look,
    at: Held, rests: bool, on: Held }
  type Held = { ver: int, src: int }

  pure val BUILD = "build"
  pure val SOURCE = "source"
  pure val NOTHING: Held = { ver: 0, src: 0 }
  pure val NO_EVENT: Event = { seq: -1, whose: "" }
  pure val NO_LOOK: Look = { mark: 0, read: 0 }
  pure val IDLE: Request = { phase: "idle", cookie: "none", cookieAt: -1, cookies: 0, look: NO_LOOK,
    at: NOTHING, rests: false, on: NOTHING }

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
  pure def queue(w: Watcher, whose: str): Watcher =
    { ...w, events: w.events.union(Set({ seq: w.nextSeq, whose: whose })), nextSeq: w.nextSeq + 1 }
  // A new mark, for something that a look may have read may be another now.
  pure def moved(v: View): View = { ...v, mark: v.mark + 1 }

  def there: bool = disk.root > 0
  // Whether the open view is of the directory at the root now.
  def current: bool = view.root == disk.root
  def phase(r: str): str = requests.get(r).phase
  def cookieQueued(r: str): bool = watcher.events.exists(e => e.whose == r)
  // A change is heard only on the directory that is watched.
  def raised(whose: str): Watcher = if (view.watched and current) queue(watcher, whose) else watcher
  def queueBoth: Watcher =
    if (view.watched and current) queue(queue(watcher, BUILD), SOURCE) else watcher
  def held: Held = { ver: disk.ver, src: disk.src }
  // The view reads the source file, if it is another or it heard that it may be.
  def read(v: View): View =
    if (v.dirty or v.src != disk.src) { ...v, src: disk.src, readAt: watcher.nextSeq, dirty: false } else v
  pure def heardOf(v: View, e: Event): View =
    if (e.whose == BUILD) moved(v) else if (e.whose == SOURCE) { ...v, dirty: true } else v
  // One that its request no longer waits for is nothing to it.
  def cookieBack(e: Event): str -> Request =
    if (REQS.contains(e.whose) and requests.get(e.whose).cookie == "queued")
      requests.setBy(e.whose, r => { ...r, cookie: "delivered" })
    else requests
  def cookiesLost(lost: Set[Event]): str -> Request = requests.keys().mapBy(id => {
    val r = requests.get(id)
    if (r.cookie == "queued" and lost.exists(e => e.whose == id)) { ...r, cookie: "lost" } else r
  })

  // ---- Initial state: the view is open, and nobody has looked ----

  action init = all {
    disk' = { ver: 1, src: 1, root: 1 },
    watcher' = { events: Set(), nextSeq: 0, mountChanged: false },
    view' = { root: 1, watched: true, certain: true, mark: 1, src: 1, readAt: -1, dirty: false },
    running' = NO_LOOK,
    found' = NO_LOOK,
    requests' = REQS.mapBy(_ => IDLE),
  }

  // ---- The disk ----

  // The build file is written, made or deleted.
  action write: bool = all {
    disk.ver < MAX_VER,
    disk' = { ...disk, ver: disk.ver + 1 },
    watcher' = raised(BUILD),
    requests' = requests, view' = view, running' = running, found' = found,
  }

  // The source file is.
  action edit: bool = all {
    disk.src < MAX_VER,
    disk' = { ...disk, src: disk.src + 1 },
    watcher' = raised(SOURCE),
    requests' = requests, view' = view, running' = running, found' = found,
  }

  // A filesystem is mounted or unmounted over the build file (IDX-22): it is another, and no event says so.
  action mountChange: bool = all {
    disk.ver < MAX_VER,
    disk' = { ...disk, ver: disk.ver + 1 },
    watcher' = if (view.watched) { ...watcher, mountChanged: true } else watcher,
    requests' = requests, view' = view, running' = running, found' = found,
  }

  // The worktree goes, deleted (its watch hears that) or `gone` elsewhere (it hears nothing); or it is made
  // again at its path (IDX-30), of which the old view's watch hears nothing.
  action turnRoot(gone: bool): bool = all {
    disk.ver < MAX_VER,
    disk.src < MAX_VER,
    there or disk.root > 0 - MAX_ROOT,
    disk' = { ver: disk.ver + 1, src: disk.src + 1, root: if (there) 0 - disk.root else 1 - disk.root },
    watcher' = if (there and not(gone)) queueBoth else watcher,
    requests' = requests, view' = view, running' = running, found' = found,
  }

  // ---- The watcher ----

  // Hands out the next event: the build file's gives the view a new mark, the source file's has it read again,
  // a cookie is its request's barrier.
  action deliver: bool = {
    val e = first(watcher)
    all {
      e.seq >= 0,
      not(watcher.mountChanged),
      view.mark < MAX_MARK,
      watcher' = { ...watcher, events: watcher.events.exclude(Set(e)) },
      view' = heardOf(view, e),
      requests' = cookieBack(e),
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

  // A full scan that started with the watch up ends, and the view is certain again: one step here, whose
  // parts are for `views` to tell apart.
  action scan: bool = all {
    view.watched,
    not(view.certain),
    view' = { ...read(view), certain: true },
    disk' = disk, watcher' = watcher, running' = running, found' = found, requests' = requests,
  }

  // The view reads the change that it heard of.
  action reread: bool = all {
    view.dirty,
    view.certain,
    view' = read(view),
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
      view' = if (open) { ...view, root: 0, watched: false, certain: false, src: 0, readAt: -1, dirty: false }
        else { root: disk.root, watched: true, certain: true, mark: view.mark + 1,
          src: disk.src, readAt: -1, dirty: false },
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
    requests' = requests.set(req, { ...IDLE, phase: "waiting", look: found, at: held,
      cookie: if (view.watched) "queued" else "none", cookieAt: watcher.nextSeq,
      cookies: if (view.watched) 1 else 0 }),
    watcher' = if (view.watched) queue(watcher, req) else watcher,
    disk' = disk, view' = view, running' = running, found' = found,
  }

  // The wait for its cookie ends at a deadline, or the cookie could not be written: what was raised before it
  // may still be on its way, and nothing says that the watch lost anything.
  action cookieLate(req: str): bool = all {
    phase(req) == "waiting",
    requests.get(req).cookie == "queued",
    requests' = requests.setBy(req, r => { ...r, cookie: "lost" }),
    disk' = disk, watcher' = watcher, view' = view, running' = running, found' = found,
  }

  // Its second and last cookie: the view read something after the first was written. If the view's directory is
  // no longer at its path, nothing hears this one.
  action requestRecookie(req: str): bool = {
    val r = requests.get(req)
    all {
      r.phase == "waiting",
      r.cookie == "delivered",
      r.cookies < 2,
      view.watched,
      view.readAt > r.cookieAt,
      requests' = requests.set(req,
        { ...r, cookie: "queued", cookieAt: watcher.nextSeq, cookies: r.cookies + 1, at: held }),
      watcher' = raised(req),
      disk' = disk, view' = view, running' = running, found' = found,
    }
  }

  // Whether the view's sources are what the disk held when `r`'s latest cookie was written, and every change
  // of the build before that has been heard.
  pure def ofTheCookie(r: Request, v: View): bool = and {
    r.cookie == "delivered", v.watched, v.certain, not(v.dirty), v.readAt <= r.cookieAt,
  }

  pure def pinned(r: Request, v: View, look: Look, heard: bool): Request = {
    val rests = heard and v.mark == look.mark
    { ...r, phase: "pinned", rests: rests,
      on: if (rests) { ver: look.read, src: v.src } else NOTHING }
  }

  action requestPin(req: str): bool = {
    val r = requests.get(req)
    all {
      r.phase == "waiting",
      r.cookie != "queued",
      requests' = requests.set(req, pinned(r, view, r.look, ofTheCookie(r, view))),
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
    edit,
    mountChange,
    nondet gone = Set(true, false).oneOf() turnRoot(gone),
    all { watcher.events != Set(), nondet seq = watcher.events.map(e => e.seq).oneOf() dropEvent(seq) },
    watchLost,
  }

  action recoverStep = any { mountNoticed, watchRestored, scan, reread, turnView }

  action lookStep = any { lookStart, lookRead, lookEnd }

  action requestStep = any {
    nondet req = REQS.oneOf() requestStart(req),
    nondet req = REQS.oneOf() cookieLate(req),
    nondet req = REQS.oneOf() requestRecookie(req),
    nondet req = REQS.oneOf() requestPin(req),
    nondet req = REQS.oneOf() finish(req),
  }

  action step = any { disturbStep, deliver, recoverStep, lookStep, requestStep }

  // ---- Invariants ----

  // An answer that rests on a look has the build and the sources that the disk held at one moment between the
  // request's start and its pin: when its latest cookie was written.
  val RestsOnWhatWas = REQS.forall(id => {
    val r = requests.get(id)
    r.rests implies r.on == r.at
  })

  // No look has a mark that its view has yet to get.
  val MarksAreGivenOnce = running.mark <= view.mark and found.mark <= view.mark

  // ---- What makes the first of them hold: it holds at the start, and after every step from a state in which
  // it held (`looksInductive`) ----

  def noted(l: Look): bool = l.mark == view.mark and view.root != 0
  def queuedBefore(whose: str, seq: int): bool =
    watcher.events.exists(e => e.whose == whose and e.seq < seq)

  // While its mark is the view's, a look read what the disk holds, or its change is on its way.
  def lookHolds(l: Look): bool = and {
    l.mark == 0 implies l.read == 0,
    noted(l) implies and {
      view.watched,
      view.certain,
      (l.read != 0 and current) implies or {
        l.read == disk.ver, watcher.mountChanged, queuedBefore(BUILD, watcher.nextSeq),
      },
    },
  }

  // The same of the view's own reading.
  val ViewHolds = (view.watched and view.certain and current) implies or {
    view.src == disk.src, view.dirty, queuedBefore(SOURCE, watcher.nextSeq),
  }

  // A waiting request: its look and the view's sources are of its latest cookie's moment, or what says that
  // they are not comes before that cookie.
  def waits(req: str): bool = {
    val r = requests.get(req)
    val l = r.look
    r.phase == "waiting" implies and {
      not(r.rests),
      (l.mark == 0) == (l.read == 0),
      lookHolds(l),
      l.mark <= view.mark,
      cookieQueued(req) implies r.cookie.in(Set("queued", "lost")),
      watcher.events.forall(e => e.whose == req implies e.seq == r.cookieAt),
      (r.cookie == "queued" and current) implies cookieQueued(req),
      r.cookie == "delivered" implies r.cookieAt < watcher.nextSeq,
      (noted(l) and r.cookie == "delivered") implies and {
        l.read == r.at.ver,
        or { view.src == r.at.src, view.dirty, view.readAt > r.cookieAt },
      },
      (noted(l) and r.cookie == "queued" and cookieQueued(req)) implies and {
        or { l.read == r.at.ver, watcher.mountChanged, queuedBefore(BUILD, r.cookieAt) },
        or {
          view.src == r.at.src, view.dirty, view.readAt > r.cookieAt, queuedBefore(SOURCE, r.cookieAt),
        },
      },
    }
  }

  val WhyItHolds = and {
    view.root <= (if (there) disk.root else 0 - disk.root),
    view.root == 0 implies (not(view.watched) and REQS.forall(req => phase(req) == "idle")),
    view.certain implies view.watched,
    watcher.events.forall(e => e.seq < watcher.nextSeq),
    // Nothing is numbered above the next event: so numbers may be given anew in their order (`looksInductive`).
    view.readAt <= watcher.nextSeq,
    REQS.forall(req => requests.get(req).cookieAt <= watcher.nextSeq),
    REQS.forall(req => watcher.events.forall(e => watcher.events.forall(f =>
      (e.whose == req and f.whose == req) implies e == f))),
    ViewHolds,
    lookHolds(running),
    lookHolds(found),
    found.mark != 0 implies found.read != 0,
    REQS.forall(waits),
    REQS.forall(req => phase(req) == "idle" implies requests.get(req) == IDLE),
  }

  // `WhyItHolds` is for the induction alone (`looksInductive`): the bounded check takes three times as long with it.
  val allInvariants = and { RestsOnWhatWas, MarksAreGivenOnce }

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

  // A look starts after a request's cookie came back, once the source file and then the build file were written,
  // and ends before the pin: nothing was heard, so the marks are the same. The answer does not rest on it, for
  // its sources are of before.
  action lookAfterTheCookie = any {
    all { phase("r1") == "idle", nondet req = Set("r1").oneOf() requestStart(req) },
    all { phase("r1") == "waiting", requests.get("r1").cookie == "queued", deliver },
    all { requests.get("r1").cookie == "delivered", disk.src == 1, edit },
    all { requests.get("r1").cookie == "delivered", disk.src == 2, disk.ver == 1, write },
    all { disk.ver == 2, found == NO_LOOK, lookStep },
    all { disk.ver == 2, found != NO_LOOK, phase("r1") == "waiting",
          nondet req = Set("r1").oneOf() requestPin(req) },
  }

  // The build file is written after a look, and the wait for the request's cookie ends before either is heard. The
  // look's mark still stands, and the answer does not rest on it.
  action lateCookieAfterAWrite = any {
    all { disk.ver == 1, found == NO_LOOK, lookStep },
    all { disk.ver == 1, found != NO_LOOK, write },
    all { disk.ver == 2, phase("r1") == "idle", nondet req = Set("r1").oneOf() requestStart(req) },
    all { requests.get("r1").cookie == "queued", nondet req = Set("r1").oneOf() cookieLate(req) },
    all { phase("r1") == "waiting", requests.get("r1").cookie == "lost",
          nondet req = Set("r1").oneOf() requestPin(req) },
  }

  // The source file is written after a look. The request's cookie comes back, the view reads the file, and the
  // second cookie proves that the build is still the one of the look.
  action sourceReadAfterTheCookie = any {
    all { disk.src == 1, found == NO_LOOK, lookStep },
    all { disk.src == 1, found != NO_LOOK, edit },
    all { disk.src == 2, phase("r1") == "idle", nondet req = Set("r1").oneOf() requestStart(req) },
    all { requests.get("r1").cookie == "queued", deliver },
    all { requests.get("r1").cookie == "delivered", view.dirty, reread },
    all { requests.get("r1").cookie == "delivered", not(view.dirty), requests.get("r1").cookies == 1,
          nondet req = Set("r1").oneOf() requestRecookie(req) },
    all { requests.get("r1").cookie == "delivered", requests.get("r1").cookies == 2,
          phase("r1") == "waiting", nondet req = Set("r1").oneOf() requestPin(req) },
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
      .expect(and { requests.get("r1").rests, requests.get("r1").on.ver == 1 })
      .then(write)
      .then(requestStart("r2")).then(deliver).then(deliver).then(requestPin("r2"))
      .expect(not(requests.get("r2").rests))
      .then(finish("r1"))
      .then(lookStart).then(lookRead).then(lookEnd)
      .then(requestStart("r1")).then(deliver).then(requestPin("r1"))
      .expect(and { requests.get("r1").rests, requests.get("r1").on.ver == 2 })

  run writeAfterTheCookieLeavesTheAnswerOfItsMomentTest =
    looked.then(requestStart("r1")).then(deliver).then(write).then(requestPin("r1")).then(deliver)
      .expect(and { requests.get("r1").rests, requests.get("r1").on.ver == 1, disk.ver == 2, view.mark == 2 })

  run lookAfterTheCookieTest =
    init.then(requestStart("r1")).then(deliver).then(edit).then(write)
      .then(lookStart).then(lookRead).then(lookEnd).then(requestPin("r1"))
      .expect(and { found.mark == view.mark, not(requests.get("r1").rests) })

  run lateCookieAfterAWriteTest =
    looked.then(write).then(requestStart("r1")).then(cookieLate("r1")).then(requestPin("r1"))
      .expect(and { requests.get("r1").look.mark == view.mark, not(requests.get("r1").rests) })

  // One that comes after its deadline is nothing to the request any more.
  run cookieAfterItsDeadlineTest =
    looked.then(requestStart("r1")).then(cookieLate("r1")).then(deliver).then(requestPin("r1"))
      .expect(not(requests.get("r1").rests))

  run sourceReadAfterTheCookieTest =
    looked.then(edit).then(requestStart("r1")).then(deliver).then(deliver).then(reread)
      .then(requestRecookie("r1")).then(deliver).then(requestPin("r1"))
      .expect(requests.get("r1").on == { ver: 1, src: 2 })

  // Without its second cookie the answer rests on nothing, and no third one is written.
  run readAfterTheCookieRestsOnNothingTest =
    looked.then(edit).then(requestStart("r1")).then(deliver).then(deliver).then(reread)
      .then(requestPin("r1"))
      .expect(not(requests.get("r1").rests))

  run changeYetToBeReadRestsOnNothingTest =
    looked.then(edit).then(requestStart("r1")).then(deliver).then(deliver).then(requestPin("r1"))
      .expect(not(requests.get("r1").rests))

  run secondCookieWithoutAReadIsRefusedTest =
    looked.then(requestStart("r1")).then(deliver).then(requestRecookie("r1")).fail()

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

  // ---- Broken-model controls: each must violate `RestsOnWhatWas` ----

  // Takes its mark when it ends.
  action lookEndTakingTheMark: bool = all {
    running.read != 0,
    found' = { ...running, mark: view.mark },
    running' = NO_LOOK,
    disk' = disk, watcher' = watcher, view' = view, requests' = requests,
  }

  run markAtTheEndViolatesRestsOnWhatWasTest =
    init.then(lookStart).then(lookRead).then(write).then(deliver).then(lookEndTakingTheMark)
      .then(requestStart("r1")).then(deliver).then(requestPin("r1"))
      .expect(not(RestsOnWhatWas))

  // A pin by a rule with one thing left out.
  action pinBy(req: str, look: Look, heard: bool): bool = all {
    phase(req) == "waiting",
    requests' = requests.set(req, pinned(requests.get(req), view, look, heard)),
    disk' = disk, watcher' = watcher, view' = view, running' = running, found' = found,
  }

  // Does not wait for its cookie.
  run noCookieViolatesRestsOnWhatWasTest =
    looked.then(write).then(requestStart("r1")).then(pinBy("r1", found, true))
      .expect(not(RestsOnWhatWas))

  // Takes a cookie that never came for one that did.
  run lateCookieViolatesRestsOnWhatWasTest =
    looked.then(write).then(requestStart("r1")).then(cookieLate("r1"))
      .then(pinBy("r1", found, ofTheCookie({ ...requests.get("r1"), cookie: "delivered" }, view)))
      .expect(not(RestsOnWhatWas))

  // Takes the last look at its pin, and not the one that had ended when it started.
  run newestLookViolatesRestsOnWhatWasTest =
    init.then(requestStart("r1")).then(deliver).then(edit).then(write)
      .then(lookStart).then(lookRead).then(lookEnd)
      .then(pinBy("r1", found, ofTheCookie(requests.get("r1"), view)))
      .expect(not(RestsOnWhatWas))

  // Takes sources that were read after its cookie: the read has the second edit, which came after a write of
  // the build file that is not heard yet.
  run lateReadViolatesRestsOnWhatWasTest =
    looked.then(edit).then(requestStart("r1")).then(deliver).then(deliver)
      .then(write).then(edit).then(reread).then(pinBy("r1", found, true))
      .expect(not(RestsOnWhatWas))

  // Takes sources of which a change was heard and not read.
  run unreadChangeViolatesRestsOnWhatWasTest =
    looked.then(edit).then(requestStart("r1")).then(deliver).then(deliver)
      .then(pinBy("r1", found, true))
      .expect(not(RestsOnWhatWas))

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

  run quietOverflowViolatesRestsOnWhatWasTest =
    looked.then(write).then(dropEventQuietly(0)).then(scan)
      .then(requestStart("r1")).then(deliver).then(requestPin("r1"))
      .expect(not(RestsOnWhatWas))

  // A lost watch that gives no new mark.
  action watchLostQuietly: bool = all {
    view.watched,
    view' = { ...view, watched: false, certain: false },
    watcher' = { ...watcher, mountChanged: false },
    disk' = disk, running' = running, found' = found, requests' = requests,
  }

  run quietLossViolatesRestsOnWhatWasTest =
    looked.then(watchLostQuietly).then(write).then(watchRestored).then(scan)
      .then(requestStart("r1")).then(deliver).then(requestPin("r1"))
      .expect(not(RestsOnWhatWas))

  // A look that starts while nothing is heard.
  action lookStartUnwatched: bool = all {
    running == NO_LOOK,
    running' = { mark: view.mark, read: 0 },
    disk' = disk, watcher' = watcher, view' = view, found' = found, requests' = requests,
  }

  run unwatchedLookViolatesRestsOnWhatWasTest =
    init.then(watchLost).then(lookStartUnwatched).then(lookRead).then(lookEnd)
      .then(write).then(watchRestored).then(scan)
      .then(requestStart("r1")).then(deliver).then(requestPin("r1"))
      .expect(not(RestsOnWhatWas))

  // A view opened afresh that counts from 1 again.
  action openCountingAgain: bool = all {
    view.root == 0,
    there,
    view' = { root: disk.root, watched: true, certain: true, mark: 1, src: disk.src, readAt: -1,
      dirty: false },
    disk' = disk, watcher' = watcher, running' = running, found' = found, requests' = requests,
  }

  run markGivenTwiceViolatesRestsOnWhatWasTest =
    looked.then(turnRoot(true)).then(turnRoot(true)).then(turnView).then(openCountingAgain)
      .then(requestStart("r1")).then(deliver).then(requestPin("r1"))
      .expect(not(RestsOnWhatWas))

  // Hands out an event without reading the mount table first, and takes a build file's for harmless.
  action deliverQuietly: bool = {
    val e = first(watcher)
    all {
      e.seq >= 0,
      watcher' = { ...watcher, events: watcher.events.exclude(Set(e)) },
      requests' = cookieBack(e),
      disk' = disk, view' = view, running' = running, found' = found,
    }
  }

  run unheededEventViolatesRestsOnWhatWasTest =
    looked.then(write).then(requestStart("r1")).then(deliverQuietly).then(deliver)
      .then(requestPin("r1"))
      .expect(not(RestsOnWhatWas))

  run missedMountViolatesRestsOnWhatWasTest =
    looked.then(mountChange).then(requestStart("r1")).then(deliverQuietly).then(requestPin("r1"))
      .expect(not(RestsOnWhatWas))
}

// The induction (PROJ-02): from any state in which `looks`'s invariants and `WhyItHolds` hold, whether or not a run
// leads there, one step leads to another. With `init`, where they hold, that is every depth, and not only the runs of
// a bound's length. The states are all those with at most four events in the queue at one time and the versions, marks and
// directories that `looks` has at most.
//
// **However many events there were before.** `nextSeq` only grows, and here it is 7 at most. But the model only compares
// the numbers of events (`<`, `<=`, `==`), and one more is above all of them, for none is above `nextSeq` (`WhyItHolds`). So a state is as good as
// the one with its numbers given anew from 0 in their order, and steps to the same, -1 staying what it is: "none", below all. At
// most eight numbers are in a state: four queued events, `readAt`, two `cookieAt` and `nextSeq`, the greatest. So 0 to 7 have every order.
module looksInductive {
  import looks.*

  var stepped: bool

  val induced = allInvariants and WhyItHolds

  action start = all { init, stepped' = false }

  action anyState = {
    nondet ver = 1.to(MAX_VER).oneOf()
    nondet src = 1.to(MAX_VER).oneOf()
    nondet root = Set(-3, -2, -1, 1, 2, 3).oneOf()
    nondet queued = 0.to(6).setOfMaps(Set("none", BUILD, SOURCE, "r1", "r2")).oneOf()
    nondet nextSeq = 0.to(7).oneOf()
    nondet mountChanged = Set(true, false).oneOf()
    nondet viewRoot = 0.to(MAX_ROOT).oneOf()
    nondet watched = Set(true, false).oneOf()
    nondet certain = Set(true, false).oneOf()
    nondet mark = 1.to(MAX_MARK).oneOf()
    nondet viewSrc = 0.to(MAX_VER).oneOf()
    nondet readAt = (-1).to(7).oneOf()
    nondet dirty = Set(true, false).oneOf()
    nondet runningMark = 0.to(MAX_MARK).oneOf()
    nondet runningRead = 0.to(MAX_VER).oneOf()
    nondet foundMark = 0.to(MAX_MARK).oneOf()
    nondet foundRead = 0.to(MAX_VER).oneOf()
    nondet phases = REQS.setOfMaps(Set("idle", "waiting", "pinned")).oneOf()
    nondet cookie = REQS.setOfMaps(Set("none", "queued", "delivered", "lost")).oneOf()
    nondet cookieAt = REQS.setOfMaps((-1).to(7)).oneOf()
    nondet cookies = REQS.setOfMaps(0.to(2)).oneOf()
    nondet lookMark = REQS.setOfMaps(0.to(MAX_MARK)).oneOf()
    nondet lookRead = REQS.setOfMaps(0.to(MAX_VER)).oneOf()
    nondet atVer = REQS.setOfMaps(0.to(MAX_VER)).oneOf()
    nondet atSrc = REQS.setOfMaps(0.to(MAX_VER)).oneOf()
    nondet rests = REQS.setOfMaps(Set(true, false)).oneOf()
    nondet onVer = REQS.setOfMaps(0.to(MAX_VER)).oneOf()
    nondet onSrc = REQS.setOfMaps(0.to(MAX_VER)).oneOf()
    all {
      0.to(6).filter(seq => queued.get(seq) != "none").size() <= 4,
      disk' = { ver: ver, src: src, root: root },
      watcher' = {
        events: 0.to(6).filter(seq => queued.get(seq) != "none").map(seq => { seq: seq, whose: queued.get(seq) }),
        nextSeq: nextSeq, mountChanged: mountChanged,
      },
      view' = { root: viewRoot, watched: watched, certain: certain, mark: mark, src: viewSrc, readAt: readAt,
        dirty: dirty },
      running' = { mark: runningMark, read: runningRead },
      found' = { mark: foundMark, read: foundRead },
      requests' = REQS.mapBy(req => {
        phase: phases.get(req), cookie: cookie.get(req), cookieAt: cookieAt.get(req), cookies: cookies.get(req),
        look: { mark: lookMark.get(req), read: lookRead.get(req) },
        at: { ver: atVer.get(req), src: atSrc.get(req) },
        rests: rests.get(req),
        on: { ver: onVer.get(req), src: onSrc.get(req) },
      }),
      stepped' = false,
    }
  }

  action oneStep = all { not(stepped), induced, step, stepped' = true }

  val stillHolds = stepped implies induced

  // `formal-verify` requires that Apalache refuses both of these, or the above may hold for want of a state, a step or
  // a check: that no step can be taken from a state with more than four events numbered (one step numbers two at most), and that a pin which takes the newest look keeps the invariants.
  val nothingStepped = not(stepped and watcher.nextSeq > 6)

  action brokenStep = all {
    not(stepped),
    induced,
    nondet req = REQS.oneOf() pinBy(req, found, ofTheCookie(requests.get(req), view)),
    stepped' = true,
  }
}
