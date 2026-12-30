//! Component tests of the view registry (IDX-09, plan §4, ADR 0037): the registry over what a
//! stat of a scripted file sees, with no I/O.

use std::collections::BTreeSet;
use std::time::Duration;

use jfl_application::source_tree::{FileStat, MTime};
use jfl_application::views::{
    Event, FileSeen, GitSeen, RequestId, Stamp, Stored, ViewError, ViewRegistry,
};
use jfl_domain::{FileUri, IncompleteReason, RelPath};

type TestResult = Result<(), String>;
type Registry = ViewRegistry<FileSeen, FileSeen, u32>;

const GRANULARITY: Duration = Duration::from_millis(10);

#[derive(Default)]
struct Store(BTreeSet<u32>);

impl Stored<u32> for Store {
    fn holds(&self, key: &u32) -> bool {
        self.0.contains(key)
    }
}

fn root() -> Result<FileUri, String> {
    FileUri::from_path("/w/repo").map_err(|e| e.to_string())
}

fn rel(path: &str) -> Result<RelPath, String> {
    RelPath::new(path).map_err(|e| e.to_string())
}

fn file(path: &str) -> Result<FileUri, String> {
    root()?.join(&rel(path)?).map_err(|e| e.to_string())
}

/// A file of `size` bytes at `inode`, written at second `secs`, seen a minute later (settled).
fn seen(size: u64, inode: u64, secs: i64) -> FileSeen {
    let stat = FileStat {
        size,
        mtime: MTime { secs, nanos: 0 },
        inode,
        ctime: MTime { secs, nanos: 0 },
        links: 1,
    };
    FileSeen::new(
        Some(stat),
        MTime {
            secs: secs.saturating_add(60),
            nanos: 0,
        },
        GRANULARITY,
    )
}

fn git(head: u64) -> GitSeen<FileSeen> {
    GitSeen {
        head: seen(41, head, 10),
        index: seen(100, 1, 10),
    }
}

/// A watched view of `A.java` (key 1) and `B.java` (key 2) at generation 1, both settled.
fn opened() -> Result<(Registry, Store), String> {
    let mut registry = Registry::new();
    registry
        .open(
            root()?,
            true,
            git(1),
            [
                (rel("A.java")?, seen(10, 1, 100), 1),
                (rel("B.java")?, seen(20, 2, 100), 2),
            ],
        )
        .map_err(|e| e.to_string())?;
    Ok((registry, Store(BTreeSet::from([1, 2]))))
}

fn err(e: ViewError) -> String {
    e.to_string()
}

#[test]
fn should_answer_wholly_from_n_when_n_plus_1_publishes_while_pinned() -> TestResult {
    // given: a request pinned to generation 1, complete
    let (mut registry, mut store) = opened()?;
    let r1 = RequestId(1);
    let started = registry
        .request_start(r1, &file("A.java")?, &seen(10, 1, 100), &git(1), Stamp(0))
        .map_err(err)?;
    assert!(started.write_cookie);
    registry
        .deliver(Event::Cookie {
            id: r1,
            at: Stamp(0),
        })
        .map_err(err)?;
    let complete = registry
        .request_pin(r1, &git(1))
        .map_err(err)?
        .completeness
        .is_complete();
    assert!(complete);

    // when: both files change and generation 2 publishes
    let (a2, b2) = (seen(11, 1, 200), seen(21, 2, 200));
    for path in ["A.java", "B.java"] {
        registry
            .deliver(Event::File {
                view: root()?,
                path: rel(path)?,
            })
            .map_err(err)?;
    }
    let pending = registry
        .reconcile_start(
            &root()?,
            None,
            |p| if p.as_str() == "A.java" { a2 } else { b2 },
            || git(1),
        )
        .map_err(err)?;
    assert_eq!(pending.len(), 2);
    for (path, now, key) in [("A.java", a2, 3), ("B.java", b2, 4)] {
        store.0.insert(key);
        registry
            .summarised(&root()?, &rel(path)?, now, key, Stamp(2))
            .map_err(err)?;
    }
    let published = registry.publish(&root()?, &store).map_err(err)?;

    // then: the pinned request reads generation 1 only, both files
    assert_eq!(published.0, 2);
    let a = registry.read(r1, &rel("A.java")?).map_err(err)?.summary;
    let b = registry.read(r1, &rel("B.java")?).map_err(err)?.summary;
    assert_eq!((a, b), (Some(1), Some(2)));
    let pinned = registry
        .request(r1)
        .and_then(|r| r.pin.as_ref())
        .map(|p| p.generation.generation.0);
    assert_eq!(pinned, Some(1));
    Ok(())
}

#[test]
fn should_see_a_sed_i_write_when_the_stat_sees_it_without_sync() -> TestResult {
    // given: `sed -i` replaced A.java (a new inode, the same size, the same second); its event
    // has not arrived
    let (mut registry, mut store) = opened()?;
    let replaced = seen(10, 9, 100);
    let r1 = RequestId(1);

    // when: a request's stat sees it, and the view reconciles and publishes, with no `sync`
    registry
        .request_start(r1, &file("A.java")?, &replaced, &git(1), Stamp(1))
        .map_err(err)?;
    let early = registry.request_pin(r1, &git(1)).map(|_| ());
    let pending = registry
        .reconcile_start(&root()?, None, |_| replaced, || git(1))
        .map_err(err)?;
    store.0.insert(5);
    registry
        .summarised(&root()?, &rel("A.java")?, replaced, 5, Stamp(2))
        .map_err(err)?;
    registry.publish(&root()?, &store).map_err(err)?;
    registry
        .deliver(Event::Cookie {
            id: r1,
            at: Stamp(1),
        })
        .map_err(err)?;
    // the summary was read after the cookie: a second cookie proves no change since
    registry.request_recookie(r1, Stamp(3)).map_err(err)?;
    registry
        .deliver(Event::Cookie {
            id: r1,
            at: Stamp(3),
        })
        .map_err(err)?;
    let pin = registry.request_pin(r1, &git(1)).map_err(err)?;
    let complete = pin.completeness.is_complete();
    let generation = pin.generation.generation.0;
    let answered = registry.read(r1, &rel("A.java")?).map_err(err)?.summary;

    // then
    assert_eq!(early, Err(ViewError::NotPinnable));
    assert_eq!(pending, BTreeSet::from([rel("A.java")?]));
    assert_eq!(generation, 2);
    assert_eq!(answered, Some(5));
    assert!(complete);
    Ok(())
}

#[test]
fn should_answer_incomplete_when_a_summary_was_read_after_the_only_cookie() -> TestResult {
    // given: a request whose generation holds a summary read after its cookie
    let (mut registry, mut store) = opened()?;
    let r1 = RequestId(1);
    let changed = seen(12, 1, 300);
    registry
        .request_start(r1, &file("A.java")?, &changed, &git(1), Stamp(1))
        .map_err(err)?;
    registry
        .reconcile_start(&root()?, None, |_| changed, || git(1))
        .map_err(err)?;
    store.0.insert(7);
    registry
        .summarised(&root()?, &rel("A.java")?, changed, 7, Stamp(2))
        .map_err(err)?;
    registry.publish(&root()?, &store).map_err(err)?;
    registry
        .deliver(Event::Cookie {
            id: r1,
            at: Stamp(1),
        })
        .map_err(err)?;

    // when: it pins without a second cookie
    let pin = registry.request_pin(r1, &git(1)).map_err(err)?;

    // then
    assert!(!pin.completeness.is_complete());
    assert!(
        pin.completeness
            .reasons()
            .contains(&IncompleteReason::PendingChanges { events: 1 })
    );
    Ok(())
}

#[test]
fn should_wait_for_a_new_generation_when_the_indexed_entry_is_racy() -> TestResult {
    // given: A.java summarised within its write's tick
    let mut registry = Registry::new();
    let written = FileStat {
        size: 10,
        mtime: MTime {
            secs: 100,
            nanos: 0,
        },
        inode: 1,
        ctime: MTime {
            secs: 100,
            nanos: 0,
        },
        links: 1,
    };
    let racy = FileSeen::new(
        Some(written),
        MTime {
            secs: 100,
            nanos: 1,
        },
        GRANULARITY,
    );
    registry
        .open(root()?, true, git(1), [(rel("A.java")?, racy, 1)])
        .map_err(err)?;

    // when: a request's stat sees an equal stat
    registry
        .request_start(
            RequestId(1),
            &file("A.java")?,
            &seen(10, 1, 100),
            &git(1),
            Stamp(0),
        )
        .map_err(err)?;

    // then: an equal stat proves nothing about a racy entry
    let need = registry.request(RequestId(1)).map(|r| r.need.0);
    assert_eq!(need, Some(2));
    let dirty = registry.view(&root()?).map(|v| v.dirty.clone());
    assert_eq!(dirty, Some(BTreeSet::from([rel("A.java")?])));
    Ok(())
}

#[test]
fn should_never_claim_complete_when_the_view_is_not_watched() -> TestResult {
    // given: a view on a filesystem that cannot be watched
    let mut registry = Registry::new();
    registry
        .open(
            root()?,
            false,
            git(1),
            [(rel("A.java")?, seen(10, 1, 100), 1)],
        )
        .map_err(err)?;
    let r1 = RequestId(1);

    // when
    let started = registry
        .request_start(r1, &file("A.java")?, &seen(10, 1, 100), &git(1), Stamp(0))
        .map_err(err)?;
    let reasons = registry
        .request_pin(r1, &git(1))
        .map_err(err)?
        .completeness
        .reasons()
        .to_vec();

    // then
    assert!(!started.write_cookie);
    assert!(reasons.contains(&IncompleteReason::NotWatched));
    assert!(reasons.contains(&IncompleteReason::WatcherLostEvents));
    Ok(())
}

#[test]
fn should_answer_incomplete_and_rescan_when_head_moved_before_the_pin() -> TestResult {
    // given: a fresh request whose cookie came back
    let (mut registry, _) = opened()?;
    let r1 = RequestId(1);
    registry
        .request_start(r1, &file("B.java")?, &seen(20, 2, 100), &git(1), Stamp(0))
        .map_err(err)?;
    registry
        .deliver(Event::Cookie {
            id: r1,
            at: Stamp(0),
        })
        .map_err(err)?;

    // when: HEAD moved outside the watched root (a linked worktree's) before the pin
    let complete = registry
        .request_pin(r1, &git(2))
        .map_err(err)?
        .completeness
        .is_complete();

    // then
    assert!(!complete);
    assert_eq!(registry.view(&root()?).map(|v| v.rescan), Some(true));
    Ok(())
}

#[test]
fn should_return_from_sync_only_when_a_rescan_started_after_it_has_published() -> TestResult {
    // given: a build that started before the sync
    let (mut registry, store) = opened()?;
    registry
        .deliver(Event::File {
            view: root()?,
            path: rel("A.java")?,
        })
        .map_err(err)?;
    let unchanged = seen(10, 1, 100);
    registry
        .reconcile_start(&root()?, None, |_| unchanged, || git(1))
        .map_err(err)?;
    registry
        .summarised(&root()?, &rel("A.java")?, unchanged, 1, Stamp(0))
        .map_err(err)?;

    // when
    registry.sync_start(&root()?).map_err(err)?;
    registry.publish(&root()?, &store).map_err(err)?;
    let early = registry.sync_done(&root()?);
    registry
        .reconcile_start(
            &root()?,
            None,
            |p| {
                if p.as_str() == "A.java" {
                    unchanged
                } else {
                    seen(20, 2, 100)
                }
            },
            || git(1),
        )
        .map_err(err)?;
    registry.publish(&root()?, &store).map_err(err)?;
    let done = registry.sync_done(&root()?);

    // then
    assert_eq!(early, Err(ViewError::SyncState));
    assert_eq!(done, Ok(()));
    Ok(())
}

#[test]
fn should_wait_for_the_second_cookie_when_a_stale_first_cookie_event_arrives() -> TestResult {
    // given: the first cookie's first event is back, and a summary was read after it
    let (mut registry, mut store) = opened()?;
    let r1 = RequestId(1);
    let changed = seen(12, 1, 300);
    registry
        .request_start(r1, &file("A.java")?, &changed, &git(1), Stamp(1))
        .map_err(err)?;
    registry
        .deliver(Event::Cookie {
            id: r1,
            at: Stamp(1),
        })
        .map_err(err)?;
    registry
        .reconcile_start(&root()?, None, |_| changed, || git(1))
        .map_err(err)?;
    store.0.insert(7);
    registry
        .summarised(&root()?, &rel("A.java")?, changed, 7, Stamp(2))
        .map_err(err)?;
    registry.publish(&root()?, &store).map_err(err)?;
    registry.request_recookie(r1, Stamp(3)).map_err(err)?;

    // when: the first cookie's late event (its IN_CLOSE_WRITE) arrives after the second was written
    registry
        .deliver(Event::Cookie {
            id: r1,
            at: Stamp(1),
        })
        .map_err(err)?;
    let early = registry.request_pin(r1, &git(1)).map(|_| ());
    registry
        .deliver(Event::Cookie {
            id: r1,
            at: Stamp(3),
        })
        .map_err(err)?;
    let complete = registry
        .request_pin(r1, &git(1))
        .map_err(err)?
        .completeness
        .is_complete();

    // then: only the second cookie's own event lets it pin, and then it is complete
    assert_eq!(early, Err(ViewError::CookieQueued));
    assert!(complete);
    Ok(())
}

/// The view after its watch was lost, `C.java` created meanwhile (no event), and the watch
/// restored: a rescan is due.
fn created_while_unwatched() -> Result<(Registry, Store, FileSeen), String> {
    let (mut registry, store) = opened()?;
    registry.watch_lost(&root()?).map_err(err)?;
    registry.watch_restored(&root()?).map_err(err)?;
    Ok((registry, store, seen(30, 3, 400)))
}

fn stat_of(path: &RelPath, created: FileSeen) -> FileSeen {
    match path.as_str() {
        "A.java" => seen(10, 1, 100),
        "B.java" => seen(20, 2, 100),
        _ => created,
    }
}

/// A request on `A.java` started, its cookie back and pinned: whether it is complete, and
/// whether its generation holds `C.java`.
fn answer(registry: &mut Registry) -> Result<(bool, bool), String> {
    let r1 = RequestId(1);
    registry
        .request_start(r1, &file("A.java")?, &seen(10, 1, 100), &git(1), Stamp(5))
        .map_err(err)?;
    registry
        .deliver(Event::Cookie {
            id: r1,
            at: Stamp(5),
        })
        .map_err(err)?;
    let pin = registry.request_pin(r1, &git(1)).map_err(err)?;
    let holds = pin.generation.index.contains_key(&rel("C.java")?);
    Ok((pin.completeness.is_complete(), holds))
}

#[test]
fn should_read_a_file_created_while_the_watch_was_lost_when_the_rescan_lists_it() -> TestResult {
    // given
    let (mut registry, mut store, created) = created_while_unwatched()?;
    let listed = BTreeSet::from([rel("A.java")?, rel("B.java")?, rel("C.java")?]);

    // when
    let pending = registry
        .reconcile_start(&root()?, Some(&listed), |p| stat_of(p, created), || git(1))
        .map_err(err)?;
    store.0.insert(9);
    registry
        .summarised(&root()?, &rel("C.java")?, created, 9, Stamp(4))
        .map_err(err)?;
    registry.publish(&root()?, &store).map_err(err)?;
    let (complete, holds) = answer(&mut registry)?;

    // then: the new file is in the answer's generation, which may claim completeness
    assert_eq!(pending, BTreeSet::from([rel("C.java")?]));
    assert!(holds);
    assert!(complete);
    Ok(())
}

#[test]
fn should_stay_uncertain_when_a_rescan_has_no_listing() -> TestResult {
    // given
    let (mut registry, store, created) = created_while_unwatched()?;

    // when: the rescan re-stats only what the index holds
    let pending = registry
        .reconcile_start(&root()?, None, |p| stat_of(p, created), || git(1))
        .map_err(err)?;
    registry.publish(&root()?, &store).map_err(err)?;
    let (complete, holds) = answer(&mut registry)?;

    // then: the new file is not in the answer, and the answer says it may be incomplete
    assert!(pending.is_empty());
    assert!(!holds);
    assert!(!complete);
    assert_eq!(registry.view(&root()?).map(|v| v.certain), Some(false));
    Ok(())
}

#[test]
fn should_refuse_publish_when_a_named_summary_is_not_stored() -> TestResult {
    // given: a build whose summary of A.java was recorded but is not in the store
    let (mut registry, store) = opened()?;
    let changed = seen(13, 1, 500);
    registry
        .deliver(Event::File {
            view: root()?,
            path: rel("A.java")?,
        })
        .map_err(err)?;
    registry
        .reconcile_start(&root()?, None, |_| changed, || git(1))
        .map_err(err)?;
    registry
        .summarised(&root()?, &rel("A.java")?, changed, 8, Stamp(1))
        .map_err(err)?;

    // when
    let refused = registry.publish(&root()?, &store);

    // then
    assert_eq!(refused, Err(ViewError::NotStored));
    assert_eq!(
        registry.view(&root()?).map(|v| v.published.generation.0),
        Some(1)
    );
    Ok(())
}

/// Both files of [`opened`] changed (`A` to key 3, `B` to key 4) and delivered.
fn both_delivered() -> Result<(Registry, Store, FileSeen, FileSeen), String> {
    let (mut registry, store) = opened()?;
    for path in ["A.java", "B.java"] {
        registry
            .deliver(Event::File {
                view: root()?,
                path: rel(path)?,
            })
            .map_err(err)?;
    }
    Ok((registry, store, seen(11, 1, 200), seen(21, 2, 200)))
}

#[test]
fn should_publish_a_part_and_keep_the_rest_dirty_when_a_part_is_taken() -> TestResult {
    // given: both files delivered
    let (mut registry, mut store, a2, _) = both_delivered()?;

    // when: a part takes A alone and publishes
    let take = BTreeSet::from([rel("A.java")?]);
    let pending = registry
        .reconcile_part(&root()?, &take, |_| a2)
        .map_err(err)?;
    store.0.insert(3);
    registry
        .summarised(&root()?, &rel("A.java")?, a2, 3, Stamp(1))
        .map_err(err)?;
    let published = registry.publish(&root()?, &store).map_err(err)?;
    let r1 = RequestId(1);
    registry
        .request_start(r1, &file("A.java")?, &a2, &git(1), Stamp(2))
        .map_err(err)?;
    registry
        .deliver(Event::Cookie {
            id: r1,
            at: Stamp(2),
        })
        .map_err(err)?;
    let pin = registry.request_pin(r1, &git(1)).map_err(err)?.clone();

    // then: generation 2 holds the new A and the old B; B is still delivered, so the answer at
    // generation 2 is incomplete, though A's own stat proved it fresh
    assert_eq!(pending, take);
    assert_eq!(published.0, 2);
    assert_eq!(pin.generation.generation.0, 2);
    let summaries: Vec<Option<u32>> = pin.generation.index.values().map(|e| e.summary).collect();
    assert_eq!(summaries, vec![Some(3), Some(2)]);
    let view = registry.view(&root()?).ok_or("no view")?;
    assert_eq!(view.dirty, BTreeSet::from([rel("B.java")?]));
    assert!(!pin.completeness.is_complete());
    Ok(())
}

#[test]
fn should_refuse_a_part_that_leaves_out_a_needed_path_when_a_request_waits() -> TestResult {
    // given: both files delivered, and a request on B whose stat saw it change
    let (mut registry, _store, a2, b2) = both_delivered()?;
    let r1 = RequestId(1);
    registry
        .request_start(r1, &file("B.java")?, &b2, &git(1), Stamp(0))
        .map_err(err)?;

    // when: a part takes A alone, then A and B
    let without = registry.reconcile_part(&root()?, &BTreeSet::from([rel("A.java")?]), |_| a2);
    let needed = registry.needed(&root()?);
    let with = registry.reconcile_part(
        &root()?,
        &BTreeSet::from([rel("A.java")?, rel("B.java")?]),
        |p| if p.as_str() == "A.java" { a2 } else { b2 },
    );

    // then: B is needed; the part without it is refused, the one with it taken
    assert_eq!(needed, BTreeSet::from([rel("B.java")?]));
    assert_eq!(without, Err(ViewError::NeededNotTaken));
    assert_eq!(with.map(|t| t.len()), Ok(2));
    Ok(())
}

#[test]
fn should_refuse_a_part_when_a_rescan_is_due_or_a_path_is_not_delivered() -> TestResult {
    // given: both files delivered
    let (mut registry, _store, a2, _) = both_delivered()?;
    let unknown = BTreeSet::from([rel("C.java")?]);

    // when: a part names an undelivered path, then a rescan is asked for
    let not_dirty = registry.reconcile_part(&root()?, &unknown, |_| a2);
    let empty = registry.reconcile_part(&root()?, &BTreeSet::new(), |_| a2);
    registry
        .deliver(Event::Git { view: root()? })
        .map_err(err)?;
    let rescan = registry.reconcile_part(&root()?, &BTreeSet::from([rel("A.java")?]), |_| a2);

    // then
    assert_eq!(not_dirty, Err(ViewError::NotDirty));
    assert_eq!(empty, Err(ViewError::NothingToReconcile));
    assert_eq!(rescan, Err(ViewError::RescanDue));
    Ok(())
}

#[test]
fn should_keep_the_left_paths_dirty_and_certify_when_a_rescan_leaves_them() -> TestResult {
    // given: both files delivered (a settle's deferred files), then a commit's `.git` event
    let (mut registry, mut store, a2, b2) = both_delivered()?;
    registry
        .deliver(Event::Git { view: root()? })
        .map_err(err)?;

    // when: the rescan leaves B, reads A, and publishes; then a part takes B
    let mut statted = Vec::new();
    let pending = registry
        .reconcile_start_leaving(
            &root()?,
            Some(&BTreeSet::from([rel("A.java")?, rel("B.java")?])),
            &BTreeSet::from([rel("B.java")?]),
            |p| {
                statted.push(p.as_str().to_owned());
                if p.as_str() == "A.java" { a2 } else { b2 }
            },
            || git(2),
        )
        .map_err(err)?;
    store.0.insert(3);
    registry
        .summarised(&root()?, &rel("A.java")?, a2, 3, Stamp(1))
        .map_err(err)?;
    registry.publish(&root()?, &store).map_err(err)?;
    let after_rescan = registry.view(&root()?).ok_or("no view")?.clone();
    registry
        .reconcile_part(&root()?, &BTreeSet::from([rel("B.java")?]), |_| b2)
        .map_err(err)?;
    store.0.insert(4);
    registry
        .summarised(&root()?, &rel("B.java")?, b2, 4, Stamp(2))
        .map_err(err)?;
    registry.publish(&root()?, &store).map_err(err)?;

    // then: the rescan neither statted nor read B, recorded the new HEAD and certified the view
    // with B still delivered; the part then published B
    assert_eq!(pending, BTreeSet::from([rel("A.java")?]));
    assert_eq!(statted, vec!["A.java".to_owned()]);
    assert_eq!(after_rescan.dirty, BTreeSet::from([rel("B.java")?]));
    assert!(after_rescan.certain && !after_rescan.rescan);
    assert_eq!(after_rescan.published.git, git(2));
    let summaries: Vec<Option<u32>> = after_rescan
        .published
        .index
        .values()
        .map(|e| e.summary)
        .collect();
    assert_eq!(summaries, vec![Some(3), Some(2)]);
    let view = registry.view(&root()?).ok_or("no view")?;
    assert!(view.dirty.is_empty());
    assert_eq!(view.published.generation.0, 3);
    Ok(())
}

#[test]
fn should_refuse_to_leave_a_needed_path_when_a_rescan_starts() -> TestResult {
    // given: both files delivered, no rescan due, and a request on A whose stat saw it change
    let (mut registry, _store, a2, b2) = both_delivered()?;
    let stat = |p: &RelPath| if p.as_str() == "A.java" { a2 } else { b2 };
    let only_b = BTreeSet::from([rel("B.java")?]);
    let only_a = BTreeSet::from([rel("A.java")?]);
    let r1 = RequestId(1);
    registry
        .request_start(r1, &file("A.java")?, &a2, &git(1), Stamp(0))
        .map_err(err)?;

    // when: paths are left without a rescan; then with one, an undelivered path, A, and B
    let no_rescan = registry.reconcile_start_leaving(&root()?, None, &only_b, stat, || git(1));
    registry
        .deliver(Event::Git { view: root()? })
        .map_err(err)?;
    let undelivered = registry.reconcile_start_leaving(
        &root()?,
        None,
        &BTreeSet::from([rel("C.java")?]),
        stat,
        || git(1),
    );
    let needed = registry.reconcile_start_leaving(&root()?, None, &only_a, stat, || git(1));
    let other = registry.reconcile_start_leaving(&root()?, None, &only_b, stat, || git(1));

    // then: only the rescan leaving B, which no request needs, is taken
    assert_eq!(no_rescan, Err(ViewError::NotARescan));
    assert_eq!(undelivered, Err(ViewError::NotDirty));
    assert_eq!(needed, Err(ViewError::NeededNotTaken));
    assert_eq!(other, Ok(only_a));
    Ok(())
}

#[test]
fn should_return_from_sync_only_when_the_paths_its_rescan_left_are_published() -> TestResult {
    // given: both files delivered, and a sync whose rescan leaves B
    let (mut registry, mut store, a2, b2) = both_delivered()?;
    registry.sync_start(&root()?).map_err(err)?;
    registry
        .reconcile_start_leaving(
            &root()?,
            None,
            &BTreeSet::from([rel("B.java")?]),
            |_| a2,
            || git(1),
        )
        .map_err(err)?;
    store.0.insert(3);
    registry
        .summarised(&root()?, &rel("A.java")?, a2, 3, Stamp(1))
        .map_err(err)?;
    registry.publish(&root()?, &store).map_err(err)?;

    // when: sync returns after the rescan, during the part that takes B, and after it
    let after_rescan = registry.sync_done(&root()?);
    registry
        .reconcile_part(&root()?, &BTreeSet::from([rel("B.java")?]), |_| b2)
        .map_err(err)?;
    let during_part = registry.sync_done(&root()?);
    store.0.insert(4);
    registry
        .summarised(&root()?, &rel("B.java")?, b2, 4, Stamp(2))
        .map_err(err)?;
    registry.publish(&root()?, &store).map_err(err)?;
    let after_part = registry.sync_done(&root()?);

    // then
    assert_eq!(after_rescan, Err(ViewError::SyncState));
    assert_eq!(during_part, Err(ViewError::SyncState));
    assert_eq!(after_part, Ok(()));
    Ok(())
}

#[test]
fn should_answer_from_the_published_generation_when_a_request_names_no_file() -> TestResult {
    // given
    let (mut registry, _) = opened()?;
    let r1 = RequestId(1);

    // when
    let started = registry
        .request_start_on_view(r1, &root()?, &git(1), Stamp(0))
        .map_err(err)?;
    let early = registry.request_pin(r1, &git(1)).err();
    registry
        .deliver(Event::Cookie {
            id: r1,
            at: Stamp(0),
        })
        .map_err(err)?;
    let pin = registry.request_pin(r1, &git(1)).map_err(err)?;

    // then: the cookie is waited for, and nothing else: no build, no rescan, no dirty path
    assert!(started.write_cookie);
    assert_eq!(early, Some(ViewError::CookieQueued));
    assert!(pin.completeness.is_complete());
    assert_eq!(pin.generation.generation.0, 1);
    let view = registry.view(&root()?).ok_or("no view")?;
    assert!(!view.rescan && view.dirty.is_empty());
    assert!(registry.needed(&root()?).is_empty());
    Ok(())
}

#[test]
fn should_ask_for_a_rescan_when_a_request_on_an_untrusted_view_names_no_file() -> TestResult {
    // given: a watch lost, a watch back whose rescan has not run, and a commit no event told of
    let lost = |restored: bool| -> Result<Registry, String> {
        let (mut registry, _) = opened()?;
        registry.watch_lost(&root()?).map_err(err)?;
        if restored {
            registry.watch_restored(&root()?).map_err(err)?;
        }
        Ok(registry)
    };
    let cases = [
        (lost(false)?, git(1)),
        (lost(true)?, git(1)),
        (opened()?.0, git(2)),
    ];
    for (mut registry, now) in cases {
        // when
        let r1 = RequestId(1);
        registry
            .request_start_on_view(r1, &root()?, &now, Stamp(0))
            .map_err(err)?;
        registry.cookie_lost(r1).map_err(err)?;

        // then: it waits for a generation built after it
        assert!(registry.view(&root()?).is_some_and(|v| v.rescan));
        assert_eq!(
            registry.request_pin(r1, &now).err(),
            Some(ViewError::NotPinnable)
        );
    }
    Ok(())
}

#[test]
fn should_refuse_to_close_a_view_when_a_request_or_a_sync_uses_it() -> TestResult {
    // given: a view with a request on it, and one with a sync
    let (mut asked, _) = opened()?;
    let r1 = RequestId(1);
    asked
        .request_start(r1, &file("A.java")?, &seen(10, 1, 100), &git(1), Stamp(0))
        .map_err(err)?;
    let (mut synced, store) = opened()?;
    synced.sync_start(&root()?).map_err(err)?;

    // when: closed at each step of both
    let waiting = asked.close(&root()?);
    asked.cookie_lost(r1).map_err(err)?;
    asked.request_pin(r1, &git(1)).map_err(err)?;
    let pinned = asked.close(&root()?);
    asked.finish(r1).map_err(err)?;
    let finished = asked.close(&root()?);
    let syncing = synced.close(&root()?);
    let unchanged = |p: &RelPath| match p.as_str() {
        "A.java" => seen(10, 1, 100),
        _ => seen(20, 2, 100),
    };
    synced
        .reconcile_start(&root()?, None, unchanged, || git(1))
        .map_err(err)?;
    synced.publish(&root()?, &store).map_err(err)?;
    synced.sync_done(&root()?).map_err(err)?;
    let done = synced.close(&root()?);

    // then
    let in_use = || Err(ViewError::InUse);
    assert_eq!([waiting, pinned, syncing], [in_use(), in_use(), in_use()]);
    assert_eq!([finished, done], [Ok(()), Ok(())]);
    assert_eq!(asked.close(&root()?), Err(ViewError::UnknownView));
    Ok(())
}

#[test]
fn should_start_from_generation_one_when_a_closed_view_is_opened_again() -> TestResult {
    // given: a view past generation 1, with an event no build took
    let (mut registry, store) = opened()?;
    let event = Event::Git { view: root()? };
    registry.deliver(event.clone()).map_err(err)?;
    registry
        .reconcile_start(&root()?, None, |_| seen(10, 1, 100), || git(1))
        .map_err(err)?;
    registry
        .summarised(&root()?, &rel("B.java")?, seen(10, 1, 100), 2, Stamp(1))
        .map_err(err)?;
    registry.publish(&root()?, &store).map_err(err)?;
    registry.deliver(event).map_err(err)?;

    // when
    registry.close(&root()?).map_err(err)?;
    let unbound = registry.bind(&file("A.java")?).is_none();
    let files = [(rel("C.java")?, seen(5, 9, 300), 7)];
    registry.open(root()?, true, git(2), files).map_err(err)?;

    // then
    assert!(unbound);
    let view = registry.view(&root()?).ok_or("no view")?;
    assert_eq!(view.published.generation.0, 1);
    assert_eq!(view.published.index.len(), 1);
    assert!(view.certain && !view.rescan && view.dirty.is_empty());
    Ok(())
}

#[test]
fn should_give_no_mark_twice_when_views_are_opened_and_closed() -> TestResult {
    // given
    let (mut registry, _) = opened()?;
    let other = FileUri::from_path("/w/other").map_err(|e| e.to_string())?;
    let mark = |registry: &Registry, root: &FileUri| registry.look_start(root).map_err(err);
    let first = mark(&registry, &root()?)?;

    // when: another view is opened, one is told of a change, and the first is opened again
    registry
        .open(other.clone(), true, git(1), [])
        .map_err(err)?;
    let beside = mark(&registry, &other)?;
    let event = Event::Inputs { view: root()? };
    registry.deliver(event).map_err(err)?;
    let changed = mark(&registry, &root()?)?;
    let beside_still = mark(&registry, &other)?;
    registry.close(&root()?).map_err(err)?;
    registry.open(root()?, true, git(1), []).map_err(err)?;
    let again = mark(&registry, &root()?)?;

    // then
    let numbers = [first, beside, changed, again].map(|mark| mark.number());
    assert_eq!(numbers, [1, 2, 3, 4]);
    assert_eq!(beside_still, beside);
    Ok(())
}

#[test]
fn should_refuse_a_look_when_a_change_may_go_unheard() -> TestResult {
    // given
    let (mut registry, store) = opened()?;
    let at = root()?;
    let started = |registry: &Registry| registry.look_start(&at).is_ok();

    // when: the watch is lost, it is up again, and a full scan is published
    let before = started(&registry);
    registry.watch_lost(&at).map_err(err)?;
    let lost = started(&registry);
    registry.watch_restored(&at).map_err(err)?;
    let restored = started(&registry);
    let listed = BTreeSet::from([rel("A.java")?, rel("B.java")?]);
    let unchanged = |p: &RelPath| match p.as_str() {
        "A.java" => seen(10, 1, 100),
        _ => seen(20, 2, 100),
    };
    registry
        .reconcile_start(&at, Some(&listed), unchanged, || git(1))
        .map_err(err)?;
    registry.publish(&at, &store).map_err(err)?;
    let scanned = started(&registry);
    let unknown = FileUri::from_path("/w/none").map_err(|e| e.to_string())?;

    // then
    assert_eq!(
        [before, lost, restored, scanned],
        [true, false, false, true]
    );
    assert_eq!(registry.look_start(&unknown), Err(ViewError::UnknownView));
    Ok(())
}

#[test]
fn should_rest_on_the_look_that_had_ended_when_the_request_started() -> TestResult {
    // given: a look that ended
    let (mut registry, _) = opened()?;
    let at = root()?;
    let mark = registry.look_start(&at).map_err(err)?;
    let first = registry.look_end(&at, mark).map_err(err)?;
    let start = |registry: &mut Registry, id: u64| {
        let (id, now) = (RequestId(id), Stamp(id));
        let seen = seen(10, 1, 100);
        registry
            .request_start(id, &file("A.java")?, &seen, &git(1), now)
            .map_err(err)?;
        registry.deliver(Event::Cookie { id, at: now }).map_err(err)
    };
    let pin = |registry: &mut Registry, id: u64| {
        let pin = registry.request_pin(RequestId(id), &git(1)).map_err(err)?;
        Ok::<_, String>(pin.look)
    };

    // when: another ends with the same mark after a request started; and later something is heard before a pin
    start(&mut registry, 1)?;
    let second = registry.look_end(&at, mark).map_err(err)?;
    let of_first = pin(&mut registry, 1)?;
    start(&mut registry, 2)?;
    let of_second = pin(&mut registry, 2)?;
    start(&mut registry, 3)?;
    registry
        .deliver(Event::Inputs { view: at.clone() })
        .map_err(err)?;
    let heard = pin(&mut registry, 3)?;

    // then
    assert_eq!(
        [of_first, of_second, heard],
        [Some(first), Some(second), None]
    );
    assert_ne!(first, second);
    Ok(())
}

/// A cookie that did not come back proves nothing, whatever took it: the event of a write may still be queued,
/// and the look's mark still stands.
#[test]
fn should_rest_on_no_look_when_the_cookie_did_not_come_back() -> TestResult {
    // given
    let (mut registry, _) = opened()?;
    let at = root()?;
    let mark = registry.look_start(&at).map_err(err)?;
    let look = registry.look_end(&at, mark).map_err(err)?;
    let mut looks = Vec::new();

    // when: one request's cookie comes back, the other's wait ends
    for (id, lost) in [(1, false), (2, true)] {
        let (id, now) = (RequestId(id), Stamp(id));
        registry
            .request_start(id, &file("A.java")?, &seen(10, 1, 100), &git(1), now)
            .map_err(err)?;
        if lost {
            registry.cookie_lost(id).map_err(err)?;
        } else {
            registry
                .deliver(Event::Cookie { id, at: now })
                .map_err(err)?;
        }
        looks.push(registry.request_pin(id, &git(1)).map_err(err)?.look);
    }

    // then
    assert_eq!(looks, [Some(look), None]);
    Ok(())
}

/// The mark speaks for the build alone: with sources of another moment, build and sources would be mixed.
#[test]
fn should_rest_on_no_look_when_the_sources_are_not_of_the_cookie_s_moment() -> TestResult {
    // given: a source file changes, after a look, before a request's cookie or after it
    for case in ["unchanged", "not read", "read after the cookie"] {
        let (mut registry, mut store) = opened()?;
        let at = root()?;
        let mark = registry.look_start(&at).map_err(err)?;
        let look = registry.look_end(&at, mark).map_err(err)?;
        let id = RequestId(1);
        registry
            .request_start(id, &file("A.java")?, &seen(10, 1, 100), &git(1), Stamp(1))
            .map_err(err)?;
        registry
            .deliver(Event::Cookie { id, at: Stamp(1) })
            .map_err(err)?;

        // when: another file's change is heard, and in one case it is read and published
        if case != "unchanged" {
            registry
                .deliver(Event::File {
                    view: at.clone(),
                    path: rel("B.java")?,
                })
                .map_err(err)?;
        }
        if case == "read after the cookie" {
            let changed = seen(21, 2, 200);
            registry
                .reconcile_start(&at, None, |_| changed, || git(1))
                .map_err(err)?;
            registry
                .summarised(&at, &rel("B.java")?, changed, 9, Stamp(2))
                .map_err(err)?;
            store.0.insert(9);
            registry.publish(&at, &store).map_err(err)?;
        }
        let pinned = registry.request_pin(id, &git(1)).map_err(err)?.look;

        // then
        assert_eq!(pinned, (case == "unchanged").then_some(look), "{case}");
    }
    Ok(())
}

#[test]
fn should_keep_each_view_s_look_when_something_is_heard_in_another() -> TestResult {
    // given: two views, a look at each
    let (mut registry, _) = opened()?;
    let mut roots = vec![root()?];
    let other = FileUri::from_path("/other").map_err(|e| e.to_string())?;
    let files = [(rel("A.java")?, seen(10, 1, 100), 7)];
    registry
        .open(other.clone(), true, git(1), files)
        .map_err(err)?;
    roots.push(other.clone());
    let mut ended = Vec::new();
    for at in &roots {
        let mark = registry.look_start(at).map_err(err)?;
        ended.push(registry.look_end(at, mark).map_err(err)?);
    }

    // when
    registry
        .deliver(Event::Inputs { view: other })
        .map_err(err)?;
    let mut pinned = Vec::new();
    for (at, id) in roots.iter().zip([1, 2]) {
        let (id, now) = (RequestId(id), Stamp(id));
        let file = at.join(&rel("A.java")?).map_err(|e| e.to_string())?;
        registry
            .request_start(id, &file, &seen(10, 1, 100), &git(1), now)
            .map_err(err)?;
        registry
            .deliver(Event::Cookie { id, at: now })
            .map_err(err)?;
        pinned.push(registry.request_pin(id, &git(1)).map_err(err)?.look);
    }

    // then
    assert_eq!(pinned, [ended.first().copied(), None]);
    Ok(())
}
