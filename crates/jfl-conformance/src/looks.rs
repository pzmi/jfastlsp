//! The driver of `formal/looks.qnt` (PROJ-02, `doc/formal-models.md`): the model's stimuli applied to the
//! [`ViewRegistry`] that the `views` driver drives too, over one worktree whose one source file never changes. What the
//! registry gives is each view's mark, watch and certainty, and each request's phase, cookie and mark; the disk, the watcher's
//! queue, the look and what a request's answer rested on are the driver's.
//!
//! The look is the daemon's, which reads files on a thread of its own: here it is two numbers, the mark it took of the
//! registry ([`ViewRegistry::look_start`]) and the version it read. Whether an answer rests on it, the registry says
//! ([`jfl_application::views::Pin::holds_for`]).
//!
//! Two negative controls, each pinned by a test of `tests/replay.rs`:
//!
//! - [`control`], the registered one: a look takes its mark when it ends
//!   (`should_diverge_at_the_end_of_the_look_when_the_looks_control_takes_its_mark_late`).
//! - [`control_not_telling`]: the registry is told of no build file's event
//!   (`should_diverge_at_the_event_when_the_looks_control_tells_the_registry_nothing`).

use std::collections::{BTreeMap, BTreeSet};

use jfl_application::views::{
    Cookie, Event, FileObserved, GitSeen, Mark, Observed, RequestId, RequestPhase, Stamp, Stored,
    ViewRegistry,
};
use jfl_domain::{FileUri, RelPath};
use serde::{Deserialize, Serialize};

use crate::driver::{Driver, Step, StepError};
use crate::replay::Replayer;

/// The model's requests.
const REQS: [(&str, u64); 2] = [("r1", 1), ("r2", 2)];

/// What a stat sees of the source file, of `HEAD` and of the index: the same each time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Same;

impl Observed for Same {
    fn proves_unchanged(&self, _: &Self) -> bool {
        true
    }
}

impl FileObserved for Same {
    fn present(&self) -> bool {
        true
    }
}

/// Every summary is stored.
struct AllStored;

impl Stored<()> for AllStored {
    fn holds(&self, (): &()) -> bool {
        true
    }
}

const GIT: GitSeen<Same> = GitSeen {
    head: Same,
    index: Same,
};

/// The scripted disk.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DiskObs {
    /// The build file's version.
    pub ver: i64,
    /// The directory at the worktree's root: those made there are numbered from 1; negative once it is gone.
    pub root: i64,
}

/// One queued watcher event.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct WatchEvent {
    /// Its place in the delivery order.
    pub seq: i64,
    /// The cookie's request; `""` for the build file's.
    pub req: String,
}

/// The scripted watcher's queue.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct WatcherObs {
    /// The queued events.
    pub events: BTreeSet<WatchEvent>,
    /// The next sequence number.
    pub next_seq: i64,
    /// The mount table changed since the watch last read it.
    pub mount_changed: bool,
}

/// The view.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ViewObs {
    /// The driver's record: the directory it was opened on; 0 for a closed view.
    pub root: i64,
    /// The watch is up.
    pub watched: bool,
    /// No loss since a full scan that started with the watch up.
    pub certain: bool,
    /// Its latest mark; of a closed view the last, by the driver's record.
    pub mark: i64,
}

/// A look.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LookObs {
    /// The mark it took; 0 for no look.
    pub mark: i64,
    /// The version it read; 0 before it has.
    pub read: i64,
}

/// One request.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RequestObs {
    /// `idle`, `waiting` or `pinned`.
    pub phase: String,
    /// `none`, `queued`, `delivered` or `lost`.
    pub cookie: String,
    /// The driver's record: every version of the build file from the start to the pin.
    pub history: BTreeSet<i64>,
    /// Whether the answer rests on the last look.
    pub rests: bool,
    /// The driver's record: the version which that look read.
    pub on: i64,
}

/// The looks model's variables, as the driver observes them.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LooksState {
    /// The scripted disk.
    pub disk: DiskObs,
    /// The scripted watcher.
    pub watcher: WatcherObs,
    /// The registry's view.
    pub view: ViewObs,
    /// The look under way.
    pub running: LookObs,
    /// The last look that ended.
    pub found: LookObs,
    /// The requests.
    pub requests: BTreeMap<String, RequestObs>,
}

/// The driver's faults: none for the driver, one per negative control.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fault {
    None,
    /// A look takes its mark when it ends.
    MarkAtTheEnd,
    /// The build file's events do not reach the registry.
    NotTelling,
}

/// The driver's records of one request.
#[derive(Debug, Clone, Default)]
struct Records {
    history: BTreeSet<i64>,
    rests: bool,
    on: i64,
}

/// Drives a [`ViewRegistry`] by `looks.qnt`'s actions.
#[derive(Debug, Clone)]
struct LooksDriver {
    registry: ViewRegistry<Same, Same, ()>,
    disk: DiskObs,
    watcher: WatcherObs,
    /// The directory the open view was opened on, 0 for none.
    opened_on: i64,
    /// The mark a closed view had last.
    last_mark: i64,
    running: Option<(Mark, i64)>,
    found: Option<(Mark, i64)>,
    records: BTreeMap<String, Records>,
    fault: Fault,
}

fn refused(e: impl ToString) -> StepError {
    StepError::Refused(e.to_string())
}

fn harness(e: impl ToString) -> StepError {
    StepError::Harness(e.to_string())
}

fn int(n: u64) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

fn root() -> Result<FileUri, StepError> {
    FileUri::from_path("/w/v").map_err(harness)
}

fn source() -> Result<RelPath, StepError> {
    RelPath::new("A.java").map_err(harness)
}

fn id_of(req: &str) -> Option<RequestId> {
    REQS.iter()
        .find(|(name, _)| *name == req)
        .map(|(_, id)| RequestId(*id))
}

impl LooksDriver {
    fn new(fault: Fault) -> Self {
        Self {
            registry: ViewRegistry::new(),
            disk: DiskObs { ver: 1, root: 1 },
            watcher: WatcherObs {
                events: BTreeSet::new(),
                next_seq: 0,
                mount_changed: false,
            },
            opened_on: 0,
            last_mark: 0,
            running: None,
            found: None,
            records: BTreeMap::new(),
            fault,
        }
    }

    fn stamp(&self) -> Stamp {
        Stamp(u64::try_from(self.watcher.next_seq).unwrap_or(0))
    }

    fn watched(&self) -> Result<bool, StepError> {
        Ok(self.registry.view(&root()?).is_some_and(|v| v.watched))
    }

    fn current(&self) -> bool {
        self.opened_on == self.disk.root
    }

    /// Refused on a view that is not of the directory at its root, as the view service closes it first.
    fn only_current(&self) -> Result<(), StepError> {
        if self.current() {
            Ok(())
        } else {
            Err(refused("the view is of another directory"))
        }
    }

    fn queue(&mut self, req: &str) {
        self.watcher.events.insert(WatchEvent {
            seq: self.watcher.next_seq,
            req: req.to_owned(),
        });
        self.watcher.next_seq = self.watcher.next_seq.saturating_add(1);
    }

    /// The build file is another version, heard or not.
    fn change(&mut self, heard: bool) -> Result<(), StepError> {
        self.disk.ver = self.disk.ver.saturating_add(1);
        if heard && self.watched()? && self.current() {
            self.queue("");
        }
        for (name, id) in REQS {
            let request = self.registry.request(RequestId(id));
            if request.is_some_and(|r| r.phase == RequestPhase::Waiting) {
                let records = self.records.entry(name.to_owned()).or_default();
                records.history.insert(self.disk.ver);
            }
        }
        Ok(())
    }

    fn turn_root(&mut self, gone: bool) -> Result<(), StepError> {
        let there = self.disk.root > 0;
        self.change(there && !gone)?;
        self.disk.root = if there {
            self.disk.root.saturating_neg()
        } else {
            1_i64.saturating_sub(self.disk.root)
        };
        Ok(())
    }

    fn open(&mut self) -> Result<(), StepError> {
        self.registry
            .open(root()?, true, GIT, [(source()?, Same, ())])
            .map_err(refused)?;
        self.opened_on = self.disk.root;
        Ok(())
    }

    fn turn_view(&mut self) -> Result<(), StepError> {
        self.watcher.events.clear();
        self.watcher.mount_changed = false;
        if self.opened_on == 0 {
            return self.open();
        }
        let mark = self.registry.view(&root()?).map(|v| int(v.mark.number()));
        self.registry.close(&root()?).map_err(refused)?;
        self.last_mark = mark.unwrap_or_default();
        self.opened_on = 0;
        Ok(())
    }

    fn deliver(&mut self) -> Result<(), StepError> {
        if self.watcher.mount_changed {
            return Err(refused("the mount table changed unnoticed"));
        }
        let Some(first) = self.watcher.events.pop_first() else {
            return Err(refused("no event to deliver"));
        };
        let event = match id_of(&first.req) {
            Some(id) => Event::Cookie {
                id,
                at: Stamp(u64::try_from(first.seq).unwrap_or(0)),
            },
            None if self.fault == Fault::NotTelling => return Ok(()),
            None => Event::Inputs { view: root()? },
        };
        self.registry.deliver(event).map_err(refused)
    }

    fn drop_event(&mut self, seq: i64) -> Result<(), StepError> {
        let lost = self.watcher.events.iter().find(|e| e.seq == seq).cloned();
        let lost = lost.ok_or_else(|| refused("no event with that sequence number"))?;
        self.watcher.events.remove(&lost);
        self.registry.overflow();
        match id_of(&lost.req) {
            Some(id) => self.registry.cookie_lost(id).map_err(refused),
            None => Ok(()),
        }
    }

    fn watch_lost(&mut self) -> Result<(), StepError> {
        self.watcher.mount_changed = false;
        self.registry.watch_lost(&root()?).map_err(refused)
    }

    fn scan(&mut self) -> Result<(), StepError> {
        let listed = BTreeSet::from([source()?]);
        self.registry
            .reconcile_start(&root()?, Some(&listed), |_| Same, || GIT)
            .map_err(refused)?;
        self.registry
            .publish(&root()?, &AllStored)
            .map(|_| ())
            .map_err(refused)
    }

    fn look_end(&mut self) -> Result<(), StepError> {
        let ended = self.running.take().ok_or_else(|| refused("no look"))?;
        self.found = Some(if self.fault == Fault::MarkAtTheEnd {
            let mark = self.registry.look_start(&root()?).map_err(refused)?;
            (mark, ended.1)
        } else {
            ended
        });
        Ok(())
    }

    fn request_start(&mut self, req: &str, id: RequestId) -> Result<(), StepError> {
        self.only_current()?;
        let file = root()?.join(&source()?).map_err(harness)?;
        let started = self
            .registry
            .request_start(id, &file, &Same, &GIT, self.stamp())
            .map_err(refused)?;
        if started.write_cookie {
            self.queue(req);
        }
        let records = Records {
            history: BTreeSet::from([self.disk.ver]),
            ..Records::default()
        };
        self.records.insert(req.to_owned(), records);
        Ok(())
    }

    fn request_pin(&mut self, req: &str, id: RequestId) -> Result<(), StepError> {
        let pin = self.registry.request_pin(id, &GIT).map_err(refused)?;
        let on = self.found.filter(|(mark, _)| pin.holds_for(*mark));
        let records = self.records.entry(req.to_owned()).or_default();
        records.rests = on.is_some();
        records.on = on.map_or(0, |(_, read)| read);
        Ok(())
    }

    fn apply(&mut self, step: &Step) -> Result<(), StepError> {
        let req = || -> Result<(String, RequestId), StepError> {
            let name = step.pick::<String>("req")?;
            let known = name.and_then(|name| id_of(&name).map(|id| (name, id)));
            known.ok_or_else(|| harness(format!("step {}: no known `req` pick", step.index())))
        };
        match step.action() {
            "init" => {
                *self = Self::new(self.fault);
                self.open()
            }
            "write" => self.change(true),
            "mountChange" => {
                self.watcher.mount_changed |= self.watched()?;
                self.change(false)
            }
            "turnRoot" => {
                let gone = step.pick::<bool>("gone")?;
                self.turn_root(gone.ok_or_else(|| harness("`turnRoot` without a `gone` pick"))?)
            }
            "deliver" => self.deliver(),
            "dropEvent" => {
                let seq = step.pick::<i64>("seq")?;
                self.drop_event(seq.ok_or_else(|| harness("`dropEvent` without a `seq` pick"))?)
            }
            "watchLost" | "mountNoticed" => self.watch_lost(),
            "watchRestored" => {
                self.only_current()?;
                self.registry.watch_restored(&root()?).map_err(refused)
            }
            "scan" => self.scan(),
            "turnView" => self.turn_view(),
            "lookStart" => {
                let mark = self.registry.look_start(&root()?).map_err(refused)?;
                self.running = Some((mark, 0));
                Ok(())
            }
            "lookRead" => {
                let ver = self.disk.ver;
                let look = self.running.as_mut().ok_or_else(|| refused("no look"))?;
                look.1 = ver;
                Ok(())
            }
            "lookEnd" => self.look_end(),
            "requestStart" => {
                let (name, id) = req()?;
                self.request_start(&name, id)
            }
            "requestPin" => {
                let (name, id) = req()?;
                self.request_pin(&name, id)
            }
            "finish" => {
                let (name, id) = req()?;
                self.registry.finish(id).map_err(refused)?;
                self.records.remove(&name);
                self.registry.forget(id).map_err(refused)
            }
            _ => Err(StepError::unknown(step)),
        }
    }

    fn request_obs(&self, name: &str, id: RequestId) -> RequestObs {
        let request = self.registry.request(id);
        let phase = match request.map(|r| r.phase) {
            None => "idle",
            Some(RequestPhase::Waiting) => "waiting",
            Some(RequestPhase::Pinned) => "pinned",
            Some(RequestPhase::Done) => "done",
        };
        let cookie = match request.map(|r| r.cookie) {
            None | Some(Cookie::None) => "none",
            Some(Cookie::Queued) => "queued",
            Some(Cookie::Delivered) => "delivered",
            Some(Cookie::Lost) => "lost",
        };
        let records = self.records.get(name).cloned().unwrap_or_default();
        RequestObs {
            phase: phase.to_owned(),
            cookie: cookie.to_owned(),
            history: records.history,
            rests: records.rests,
            on: records.on,
        }
    }
}

impl Driver for LooksDriver {
    type State = LooksState;

    fn step(&mut self, step: &Step) -> Result<(), StepError> {
        self.apply(step)
    }

    fn observe(&self) -> LooksState {
        let view = root().ok().and_then(|root| self.registry.view(&root));
        let look = |look: Option<(Mark, i64)>| {
            look.map_or_else(LookObs::default, |(mark, read)| LookObs {
                mark: int(mark.number()),
                read,
            })
        };
        let requests = REQS.iter().map(|(name, id)| {
            let observed = self.request_obs(name, RequestId(*id));
            ((*name).to_owned(), observed)
        });
        LooksState {
            disk: self.disk.clone(),
            watcher: self.watcher.clone(),
            view: ViewObs {
                root: self.opened_on,
                watched: view.is_some_and(|v| v.watched),
                certain: view.is_some_and(|v| v.certain),
                mark: view.map_or(self.last_mark, |v| int(v.mark.number())),
            },
            running: look(self.running),
            found: look(self.found),
            requests: requests.collect(),
        }
    }
}

/// The driver over the registry.
pub fn driver() -> Replayer {
    Replayer::new(LooksDriver::new(Fault::None))
}

/// The registered negative control: a look takes its mark when it ends.
pub fn control() -> Replayer {
    Replayer::new(LooksDriver::new(Fault::MarkAtTheEnd))
}

/// A negative control: the registry is told of no build file's event.
pub fn control_not_telling() -> Replayer {
    Replayer::new(LooksDriver::new(Fault::NotTelling))
}
