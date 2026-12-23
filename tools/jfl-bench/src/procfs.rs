//! Another process's memory, children and command line: `/proc`, or `ps` on macOS.
//!
//! Peak RSS is the kernel's high-water mark (`VmHWM`), steady RSS the current resident set
//! (`VmRSS`). macOS has no `/proc`; `ps` ([`crate::darwin`]) gives the current resident set only, so
//! `peak_kib` is `None` there and a metric that needs it is left out with a note, never
//! approximated. The peak a macOS process leaves at its exit is [`crate::memory`]'s.

#[cfg(not(target_os = "macos"))]
use std::path::Path;

#[cfg(target_os = "macos")]
use crate::darwin;

/// The two memory lines of a `status` file, in KiB.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MemStatus {
    /// `VmHWM`: peak resident set so far.
    pub peak_kib: Option<u64>,
    /// `VmRSS`: resident set now.
    pub rss_kib: Option<u64>,
}

/// Parse the text of a `/proc/<pid>/status` file.
pub fn parse_status(text: &str) -> MemStatus {
    let mut out = MemStatus::default();
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:") {
            out.peak_kib = kib(rest);
        } else if let Some(rest) = line.strip_prefix("VmRSS:") {
            out.rss_kib = kib(rest);
        }
    }
    out
}

fn kib(rest: &str) -> Option<u64> {
    rest.split_whitespace().next()?.parse().ok()
}

/// The memory status of process `pid`, or of this process for `None`.
#[cfg(target_os = "macos")]
pub fn read_status(pid: Option<u32>) -> Option<MemStatus> {
    let pid = pid.unwrap_or_else(std::process::id).to_string();
    let rss_kib = darwin::parse_ps_rss(&darwin::output("/bin/ps", &["-o", "rss=", "-p", &pid])?);
    Some(MemStatus {
        peak_kib: None,
        rss_kib,
    })
}

/// The memory status of process `pid`, or of this process for `None`.
#[cfg(not(target_os = "macos"))]
pub fn read_status(pid: Option<u32>) -> Option<MemStatus> {
    let path = match pid {
        Some(pid) => format!("/proc/{pid}/status"),
        None => "/proc/self/status".to_string(),
    };
    let text = std::fs::read_to_string(Path::new(&path)).ok()?;
    Some(parse_status(&text))
}

/// Parse a `/proc/<pid>/task/<pid>/children` file: the pids of a thread's children, separated
/// by spaces. A word that is not a pid makes the whole answer `None`.
pub fn parse_children(text: &str) -> Option<Vec<u32>> {
    text.split_whitespace().map(|w| w.parse().ok()).collect()
}

/// The children of process `pid` (its main thread's), where `/proc` has them. The jdtls arm
/// finds the JVM this way: it is the one child of the `timeout` the harness starts.
#[cfg(not(target_os = "macos"))]
pub fn children(pid: u32) -> Option<Vec<u32>> {
    let path = format!("/proc/{pid}/task/{pid}/children");
    parse_children(&std::fs::read_to_string(Path::new(&path)).ok()?)
}

/// Whether process `pid` is certainly gone: `false` when the system does not say.
#[cfg(target_os = "macos")]
pub fn is_gone(pid: u32) -> bool {
    darwin::output("/bin/ps", &["-axo", "pid="])
        .is_some_and(|text| darwin::lists(&text, std::process::id()) && !darwin::lists(&text, pid))
}

/// Whether process `pid` is certainly gone: `false` when the system does not say.
#[cfg(not(target_os = "macos"))]
pub fn is_gone(pid: u32) -> bool {
    let there = |p: u32| Path::new("/proc").join(p.to_string()).exists();
    there(std::process::id()) && !there(pid)
}

/// The children of process `pid`.
#[cfg(target_os = "macos")]
pub fn children(pid: u32) -> Option<Vec<u32>> {
    darwin::parse_ps_children(&darwin::output("/bin/ps", &["-xo", "pid=,ppid="])?, pid)
}

/// The one process of this user whose command line holds every one of `words`, none of which has
/// a space; `None` when there is none or more than one.
#[cfg(target_os = "macos")]
pub fn find(words: &[&str]) -> Option<u32> {
    darwin::parse_ps_find(&darwin::output("/bin/ps", &["-xwwo", "pid=,args="])?, words)
}

/// The one process whose command line holds every one of `words` as whole arguments, where
/// `/proc` has them; `None` when there is none or more than one. The jfl daemon is found this way:
/// it runs in its own session, no child of the harness, and its state directory names it.
///
/// Pinned by: `tests::should_find_only_itself_when_its_own_arguments_are_asked`.
#[cfg(not(target_os = "macos"))]
pub fn find(words: &[&str]) -> Option<u32> {
    let mut found = None;
    for entry in std::fs::read_dir("/proc").ok()?.flatten() {
        let Ok(pid) = entry.file_name().to_string_lossy().parse::<u32>() else {
            continue;
        };
        let line = std::fs::read(entry.path().join("cmdline")).unwrap_or_default();
        let args: Vec<&[u8]> = line.split(|b| *b == 0).collect();
        if words.iter().all(|w| args.contains(&w.as_bytes())) && found.replace(pid).is_some() {
            return None;
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_read_peak_and_current_when_the_status_has_both_lines() {
        // given
        let text = "Name:\tjfl-bench\nVmPeak:\t  99999 kB\nVmHWM:\t   15360 kB\nVmRSS:\t   12288 kB\nThreads:\t5\n";
        // when
        let s = parse_status(text);
        // then
        assert_eq!(s.peak_kib, Some(15360));
        assert_eq!(s.rss_kib, Some(12288));
    }

    #[test]
    fn should_answer_none_when_the_lines_are_absent_or_malformed() {
        // given
        let text = "Name:\tkernel-thread\nVmHWM:\tmany kB\n";
        // when
        let s = parse_status(text);
        // then
        assert_eq!(s, MemStatus::default());
    }

    #[test]
    fn should_read_each_pid_when_parsing_a_children_file() {
        // given
        let text = "4242 4250 \n";
        // when
        let pids = parse_children(text);
        // then
        assert_eq!(pids, Some(vec![4242, 4250]));
        assert_eq!(parse_children(""), Some(vec![]));
        assert_eq!(parse_children("12 x"), None);
        assert_eq!(parse_children("-1"), None);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn should_find_only_itself_when_its_own_arguments_are_asked() {
        // given: this test process's own arguments (nextest names the test in them)
        let args: Vec<String> = std::env::args().collect();
        let words: Vec<&str> = args.iter().map(String::as_str).collect();
        // when
        let found = find(&words);
        let none = find(&["no-process-has-this-argument-7c1e"]);
        // then
        assert_eq!(found, Some(std::process::id()));
        assert_eq!(none, None);
    }
}
