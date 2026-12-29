//! The `jfl-memory` suite (BENCH-08, plan §1.7's "Peak RSS of the syntax tier"): the daemon's memory
//! with one checkout wholly indexed and nothing else.
//!
//! The harness starts the daemon itself, so that it can read what the system tells only of a child:
//!
//! - `rss`: the resident set once the view is whole (`VmRSS`; macOS `ps`).
//! - `rss_peak` (Linux): the kernel's high-water mark at that moment (`VmHWM`).
//! - `rss_peak_at_exit` (macOS): the same quantity, but over the daemon's whole life, read at its
//!   exit (`/usr/bin/time -l`), because macOS tells no peak RSS of a running process without a call
//!   that needs `unsafe`. The store's write-back is in it, so it can only be the higher of the two:
//!   its own name keeps the series apart.
//! - `footprint_peak_at_exit` (macOS): the physical footprint's peak ([`crate::darwin`] says what that
//!   is). Not RSS, and held to no RSS budget.
//!
//! Pinned by: this module's tests (the metrics each platform's figures become); the run itself needs a
//! built `jfl` and is `just bench jfl-memory`'s.

use std::path::Path;
use std::process::{Child, Stdio};

use crate::darwin::ExitPeaks;
use crate::error::{BenchError, Context, Result};
use crate::jfl::{JflRun, Session, command, definition, initialize, settle, under_deadline};
use crate::procfs::{self, MemStatus};
use crate::queries;
use crate::report::{Better, Metric};
use crate::suite::JflMemory;

/// Seconds the daemon stays without a client: enough for the session to come after it.
const IDLE_SECS: &str = "5";

/// The daemon as the wrapper's child, ended when dropped.
struct Daemon(Child);

impl Drop for Daemon {
    fn drop(&mut self) {
        // The wrapper only: the daemon under it ends by itself, idle.
        if matches!(self.0.try_wait(), Ok(None)) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}

/// What the daemon's command line starts with, the exit figures going to `file`.
#[cfg(target_os = "macos")]
fn wrapper(file: &Path, deadline_secs: u64) -> Vec<String> {
    let mut argv = vec![
        "/usr/bin/time".to_string(),
        "-l".to_string(),
        "-o".to_string(),
        file.display().to_string(),
    ];
    argv.extend(under_deadline(deadline_secs));
    argv
}

/// What the daemon's command line starts with: Linux tells the peak while the daemon runs.
#[cfg(not(target_os = "macos"))]
fn wrapper(_file: &Path, deadline_secs: u64) -> Vec<String> {
    under_deadline(deadline_secs)
}

/// The suite.
pub fn memory_suite(r: &JflRun<'_>, m: &JflMemory, notes: &mut Vec<String>) -> Result<Vec<Metric>> {
    if !r.jfl.is_file() {
        return Err(BenchError::new(format!("no jfl at {}", r.jfl.display())));
    }
    let picked = queries::pick(r.root, m.sites, r.seed)?;
    let sites = crate::arms::usage_sites(r.root, &picked);
    let first = sites.first().context("no usage site picked")?;
    let parent = r.scratch.join("jfl-memory");
    crate::jdtls::fresh_dir(&parent)?;
    let state = parent.join("state");
    let exit_file = parent.join("exit");

    let mut argv = wrapper(&exit_file, m.deadline_secs);
    argv.extend([
        r.jfl.display().to_string(),
        "daemon".to_string(),
        "--state-dir".to_string(),
        state.display().to_string(),
        "--idle-timeout".to_string(),
        IDLE_SECS.to_string(),
    ]);
    let log =
        std::fs::File::create(parent.join("daemon.log")).context("create the daemon's log")?;
    let mut daemon = Daemon(
        command(&argv, r.home)?
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(log)
            .spawn()
            .context("start the daemon")?,
    );
    // A session that came before the socket would start a daemon of its own. The daemon's own word that
    // it is ready goes to a socket (`--notify`), which this crate may not open, and nothing else here
    // blocks until a file exists: so it is looked for, for the tenth of a second that a start takes, and
    // no longer than the daemon lives.
    while !state.join("sock").exists() {
        if let Some(status) = daemon.0.try_wait().context("look at the daemon")? {
            return Err(BenchError::new(format!("the daemon ended early: {status}")));
        }
        std::thread::yield_now();
    }
    let mut session = Session::start(r, m.deadline_secs, &state, "memory")?;
    initialize(&mut session, r.root, false)?;
    session
        .client
        .request("textDocument/definition", definition(first))?;
    settle(&mut session, first)?;
    let live = match procfs::children(daemon.0.id()).as_deref() {
        Some([pid]) => procfs::read_status(Some(*pid)),
        _ => None,
    };
    session.end()?;
    let status = daemon.0.wait().context("wait for the daemon")?;
    if !status.success() {
        return Err(BenchError::new(format!("the daemon ended with {status}")));
    }
    let at_exit = std::fs::read_to_string(&exit_file)
        .ok()
        .and_then(|t| crate::darwin::parse_time_l(&t));
    let metrics = metrics(r.size, live.unwrap_or_default(), at_exit);
    if metrics.is_empty() {
        notes.push("jfl-memory: the daemon's memory could not be read: left out".into());
    }
    Ok(metrics)
}

/// Each figure under the name that says what it is.
fn metrics(size: &str, live: MemStatus, at_exit: Option<ExitPeaks>) -> Vec<Metric> {
    let kib = |v: u64| v as f64 / 1024.0;
    let bytes = |v: u64| v as f64 / (1024.0 * 1024.0);
    [
        ("rss", live.rss_kib.map(kib)),
        ("rss_peak", live.peak_kib.map(kib)),
        ("rss_peak_at_exit", at_exit.map(|e| bytes(e.rss))),
        (
            "footprint_peak_at_exit",
            at_exit.and_then(|e| e.footprint).map(bytes),
        ),
    ]
    .into_iter()
    .filter_map(|(name, mib)| {
        Some(Metric::single(
            format!("jfl-memory/{size}/{name}"),
            "MiB",
            Better::Smaller,
            mib?,
        ))
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(metrics: &[Metric]) -> Vec<(&str, f64)> {
        metrics.iter().map(|m| (m.name.as_str(), m.value)).collect()
    }

    #[test]
    fn should_keep_each_platform_s_figures_apart_when_naming_them() {
        // given
        let linux = MemStatus {
            peak_kib: Some(2048),
            rss_kib: Some(1024),
        };
        let mac = MemStatus {
            peak_kib: None,
            rss_kib: Some(1024),
        };
        let exit = ExitPeaks {
            rss: 3 * 1024 * 1024,
            footprint: Some(5 * 1024 * 1024),
        };
        // when
        // then
        assert_eq!(
            named(&metrics("large", linux, None)),
            [
                ("jfl-memory/large/rss", 1.0),
                ("jfl-memory/large/rss_peak", 2.0)
            ]
        );
        assert_eq!(
            named(&metrics("large", mac, Some(exit))),
            [
                ("jfl-memory/large/rss", 1.0),
                ("jfl-memory/large/rss_peak_at_exit", 3.0),
                ("jfl-memory/large/footprint_peak_at_exit", 5.0)
            ]
        );
        assert!(metrics("large", MemStatus::default(), None).is_empty());
    }
}
