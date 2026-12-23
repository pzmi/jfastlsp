//! What macOS's own tools print, parsed (BENCH-08): the harness has no `/proc` there, and the
//! kernel's calls need `unsafe`, which the project forbids.
//!
//! The parsers are pure and tested on Linux; only [`output`] and its callers' `#[cfg]` halves need a
//! Mac. The formats are those of Apple's published sources
//! (<https://github.com/apple-oss-distributions>): `shell_cmds` `time/time.c`, `system_cmds`
//! `vm_stat/vm_stat.c`, `adv_cmds` `ps/`, `top` `globalstats.c`, `PowerManagement` `pmset/pmset.m`.
//! The tests' samples follow those `printf` formats; none was recorded on a Mac.
//!
//! What the memory figures are, in XNU's words (`osfmk/kern/task.c`):
//! - **Resident set**, current (`ps -o rss`) and peak (`time -l`'s "maximum resident set size"): the
//!   `phys_mem` ledger's balance and lifetime maximum: every page mapped and in memory, the
//!   file-backed ones included. The counterparts of Linux's `VmRSS` and `VmHWM`; a page
//!   the compressor took is no longer in it.
//! - **Physical footprint**, peak (`time -l`'s "peak memory footprint"): the task's anonymous memory,
//!   compressed or not, its page tables and `IOKit` mappings, and no clean file-backed page. What
//!   Activity Monitor calls memory. Linux has no such figure, so it never stands in for RSS.

/// What `program` prints, when it succeeds; in the C locale, so numbers have a `.`.
#[cfg(target_os = "macos")]
pub fn output(program: &str, args: &[&str]) -> Option<String> {
    let out = std::process::Command::new(program)
        .args(args)
        .env("LC_ALL", "C")
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// A command line's start that ends it after `secs`: `alarm(3)` outlives `exec`, and `jfl` leaves
/// `SIGALRM` at its default, which ends it. The process is `jfl`'s own: no wrapper stays.
#[cfg(any(target_os = "macos", test))]
pub(crate) fn alarm(secs: u64) -> Vec<String> {
    vec![
        "/usr/bin/perl".to_string(),
        "-e".to_string(),
        "alarm shift @ARGV; exec { $ARGV[0] } @ARGV or die \"exec: $!\\n\"".to_string(),
        secs.to_string(),
    ]
}

/// The resident set `ps -o rss= -p PID` prints, KiB. A zero is no measurement: `ps` prints one for
/// a process it may not look into.
pub fn parse_ps_rss(text: &str) -> Option<u64> {
    text.trim().parse().ok().filter(|kib| *kib > 0)
}

/// The pids whose parent is `pid`, from `ps -xo pid=,ppid=`.
pub fn parse_ps_children(text: &str, pid: u32) -> Option<Vec<u32>> {
    let mut found = Vec::new();
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let mut cols = line.split_whitespace().map(str::parse::<u32>);
        let (child, parent) = (cols.next()?.ok()?, cols.next()?.ok()?);
        if parent == pid {
            found.push(child);
        }
    }
    Some(found)
}

/// Whether `pid` is among those of `ps -axo pid=`.
pub fn lists(text: &str, pid: u32) -> bool {
    text.lines().any(|l| l.trim().parse() == Ok(pid))
}

/// The one pid whose command line has every one of `words`, from `ps -xwwo pid=,args=`; `None` for
/// none or several.
pub fn parse_ps_find(text: &str, words: &[&str]) -> Option<u32> {
    let mut found = None;
    for line in text.lines() {
        let mut cols = line.split_whitespace();
        let Some(pid) = cols.next().and_then(|p| p.parse().ok()) else {
            continue;
        };
        let args: Vec<&str> = cols.collect();
        if words.iter().all(|w| args.contains(w)) && found.replace(pid).is_some() {
            return None;
        }
    }
    found
}

/// The peaks `/usr/bin/time -l` reports of the command it ran, bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExitPeaks {
    /// "maximum resident set size" (`getrusage(2)`: in bytes).
    pub rss: u64,
    /// "peak memory footprint"; absent where the kernel gives none.
    pub footprint: Option<u64>,
}

/// The two memory lines of `/usr/bin/time -l`.
pub fn parse_time_l(text: &str) -> Option<ExitPeaks> {
    let bytes = |label: &str| {
        text.lines()
            .find_map(|l| l.trim().strip_suffix(label)?.trim().parse::<u64>().ok())
            .filter(|b| *b > 0)
    };
    Some(ExitPeaks {
        rss: bytes("maximum resident set size")?,
        footprint: bytes("peak memory footprint"),
    })
}

/// The bytes of file contents in memory, from `vm_stat`: "File-backed pages" times the page size.
pub fn parse_vm_stat_file_backed(text: &str) -> Option<u64> {
    let page: u64 = text
        .lines()
        .next()?
        .split_once("page size of ")?
        .1
        .split_whitespace()
        .next()?
        .parse()
        .ok()?;
    let pages: u64 = text
        .lines()
        .find_map(|l| l.strip_prefix("File-backed pages:"))?
        .trim()
        .trim_end_matches('.')
        .parse()
        .ok()?;
    pages.checked_mul(page)
}

/// The share of the CPUs that was idle, in percent, from the last sample `top -l 2 -n 0` prints: its
/// first counts from the boot.
pub fn parse_top_idle(text: &str) -> Option<f64> {
    text.lines()
        .rev()
        .find_map(|l| l.strip_prefix("CPU usage:"))?
        .split(',')
        .find_map(|part| part.trim().strip_suffix("% idle"))?
        .parse()
        .ok()
}

/// Whether the machine runs on mains power, from the first line of `pmset -g batt`. The
/// lines after it hold a battery's id, which is never read.
pub fn parse_on_mains(text: &str) -> Option<bool> {
    let from = text
        .lines()
        .next()?
        .strip_prefix("Now drawing from '")?
        .strip_suffix('\'')?;
    match from {
        "AC Power" => Some(true),
        "Battery Power" | "UPS Power" => Some(false),
        _ => None,
    }
}

/// Whether Low Power Mode is on, from `pmset -g`: `lowpowermode` 1, or on a machine that has High
/// Power Mode too, `powermode` 1 (0 is automatic, 2 high).
pub fn parse_low_power(text: &str) -> Option<bool> {
    text.lines().find_map(|l| {
        let mut cols = l.split_whitespace();
        matches!(cols.next()?, "lowpowermode" | "powermode").then(|| cols.next() == Some("1"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `time.c`'s lines, `"%20ld  %s\n"` each.
    const TIME_L: &str = "        9.52 real        31.36 user         2.09 sys
           523943936  maximum resident set size
                   0  average shared memory size
                   0  average unshared data size
                   0  average unshared stack size
               33402  page reclaims
                  12  page faults
                   0  swaps
                   0  block input operations
                   0  block output operations
                 120  messages sent
                 118  messages received
                   0  signals received
               20123  voluntary context switches
               91234  involuntary context switches
        301234567890  instructions retired
        101234567890  cycles elapsed
           498765432  peak memory footprint
";

    /// `vm_stat.c`'s `snapshot`: the header, then `"%-30s %16llu.\n"` each.
    const VM_STAT: &str = "Mach Virtual Memory Statistics: (page size of 16384 bytes)
Pages free:                               123456.
Pages active:                             345678.
Pages purgeable:                            9876.
\"Translation faults\":                1234567890.
File-backed pages:                        200000.
Anonymous pages:                          400000.
";

    #[test]
    fn should_tell_the_peak_rss_from_the_peak_footprint_when_time_prints_both() {
        // given
        let older = TIME_L.replace("           498765432  peak memory footprint\n", "");
        // when
        let peaks = parse_time_l(TIME_L).unwrap();
        // then
        assert_eq!(peaks.rss, 523_943_936);
        assert_eq!(peaks.footprint, Some(498_765_432));
        assert_eq!(parse_time_l(&older).unwrap().footprint, None);
        assert_eq!(parse_time_l("        9.52 real\n"), None);
    }

    #[test]
    fn should_give_bytes_when_vm_stat_counts_pages_of_its_own_size() {
        // given
        // when
        // then
        assert_eq!(parse_vm_stat_file_backed(VM_STAT), Some(200_000 * 16384));
        assert_eq!(parse_vm_stat_file_backed("File-backed pages: 3.\n"), None);
        assert_eq!(parse_vm_stat_file_backed(""), None);
    }

    #[test]
    fn should_take_no_zero_for_a_measurement_when_ps_prints_one() {
        // given
        // when
        // then
        assert_eq!(parse_ps_rss("511664\n"), Some(511_664));
        assert_eq!(parse_ps_rss("     0\n"), None);
        assert_eq!(parse_ps_rss(""), None);
    }

    #[test]
    fn should_find_the_daemon_and_not_its_proxy_when_both_name_the_state_directory() {
        // given
        let listing = "  501 /sbin/launchd
 4242 /r/target/release/jfl lsp --state-dir /var/folders/a/T/b/state --idle-timeout 1
 4243 /r/target/release/jfl daemon --state-dir /var/folders/a/T/b/state --notify /x
 4244 /r/target/release/jfl daemon --state-dir /Users/a/other
";
        let words = ["daemon", "--state-dir", "/var/folders/a/T/b/state"];
        // when
        // then
        assert_eq!(parse_ps_find(listing, &words), Some(4243));
        assert_eq!(parse_ps_find(listing, &["daemon"]), None);
        assert_eq!(parse_ps_find(listing, &["absent"]), None);
    }

    #[test]
    fn should_list_only_its_own_children_when_ps_prints_every_process() {
        // given
        let listing = "    1     0\n 4242   900\n 4243  4242\n 4244     1\n";
        // when
        // then
        assert_eq!(parse_ps_children(listing, 4242), Some(vec![4243]));
        assert_eq!(parse_ps_children(listing, 7), Some(vec![]));
        assert_eq!(parse_ps_children("a b\n", 7), None);
        assert!(lists("    1\n 4242\n", 4242) && !lists("    1\n 4242\n", 42));
    }

    #[test]
    fn should_read_the_second_sample_when_top_prints_two() {
        // given
        let text = "Processes: 500 total\nLoad Avg: 1.52, 1.60, 1.71 \nCPU usage: 20.0% user, 30.0% sys, 50.0% idle \n\nProcesses: 500 total\nCPU usage: 1.20% user, 2.40% sys, 96.40% idle \n";
        // when
        // then
        assert_eq!(parse_top_idle(text), Some(96.4));
        assert_eq!(parse_top_idle("CPU usage: unknown\n"), None);
    }

    #[test]
    fn should_read_the_power_when_pmset_prints_it() {
        // given
        let mains = "Now drawing from 'AC Power'\n -InternalBattery-0 (id=1)\t100%; charged; 0:00 remaining present: true\n";
        let battery = "Now drawing from 'Battery Power'\n";
        // when
        // then
        assert_eq!(parse_on_mains(mains), Some(true));
        assert_eq!(parse_on_mains(battery), Some(false));
        assert_eq!(parse_on_mains("No power\n"), None);
        assert_eq!(parse_low_power(" lowpowermode         1\n"), Some(true));
        assert_eq!(
            parse_low_power(" sleep                1\n powermode            2\n"),
            Some(false)
        );
        assert_eq!(parse_low_power(" sleep                1\n"), None);
    }

    #[test]
    fn should_leave_the_command_as_arguments_when_an_alarm_starts_it() {
        // given
        // when
        let argv = alarm(600);
        // then
        assert_eq!(argv.len(), 4);
        assert_eq!(argv.last().map(String::as_str), Some("600"));
    }
}
