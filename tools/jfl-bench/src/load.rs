//! How busy the machine is, and on what power (BENCH-08): a row of plan §1.7 counts only on an idle
//! machine, so `just bench-rows` asks before every step.
//!
//! The question is the share of idle CPU over a second or two, not the load average, which still
//! holds the step before; and how many whole CPUs were busy, since a share hides one of many. The waiting is the system tool's (`top`, `vmstat`): this crate has no
//! grant to sleep.

use serde::{Deserialize, Serialize};

/// The share of idle CPU from which a machine counts as idle, in percent.
const IDLE_PCT: f64 = 90.0;

/// How much of one CPU may be busy on an idle machine: a backup or an indexer takes one whole, which
/// on 16 CPUs is 6 % of them.
const BUSY_CPUS: f64 = 0.5;

/// The machine just before a step.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Load {
    /// The step about to start.
    pub step: String,
    /// The CPUs' idle share now, percent.
    pub idle_pct: Option<f64>,
    /// How many CPUs there are.
    pub cpus: usize,
    /// Whether it runs on mains power.
    pub mains: Option<bool>,
    /// Whether the system saves power at the cost of speed.
    pub low_power: Option<bool>,
}

impl Load {
    /// How many CPUs' worth of work ran.
    pub fn busy_cpus(&self) -> Option<f64> {
        Some((100.0 - self.idle_pct?) / 100.0 * self.cpus as f64)
    }

    /// Whether the machine was idle; `None` when it did not say.
    pub fn is_idle(&self) -> Option<bool> {
        Some(self.idle_pct? >= IDLE_PCT && self.busy_cpus()? <= BUSY_CPUS)
    }
}

/// This machine's CPUs.
fn cpus() -> usize {
    std::thread::available_parallelism().map_or(1, usize::from)
}

/// Samples taken before a machine is called busy.
const SAMPLES: usize = 5;

/// The machine now, before `step`, sampled again while it is busy: the step before may still be
/// ending, which says nothing of the machine.
pub fn read(step: &str) -> Load {
    settled(|| sample(step))
}

/// The first of [`SAMPLES`] samples that is idle, or the last.
fn settled(mut sample: impl FnMut() -> Load) -> Load {
    let mut now = sample();
    for _ in 1..SAMPLES {
        if now.is_idle() != Some(false) {
            break;
        }
        now = sample();
    }
    now
}

/// One sample.
#[cfg(target_os = "macos")]
fn sample(step: &str) -> Load {
    use crate::darwin;
    let ask = |program: &str, args: &[&str]| darwin::output(program, args);
    Load {
        step: step.to_string(),
        idle_pct: ask("/usr/bin/top", &["-l", "2", "-s", "2", "-n", "0"])
            .and_then(|t| darwin::parse_top_idle(&t)),
        cpus: cpus(),
        mains: ask("/usr/bin/pmset", &["-g", "batt"]).and_then(|t| darwin::parse_on_mains(&t)),
        low_power: ask("/usr/bin/pmset", &["-g"]).and_then(|t| darwin::parse_low_power(&t)),
    }
}

/// One sample. The power is not asked of Linux.
#[cfg(not(target_os = "macos"))]
fn sample(step: &str) -> Load {
    let vmstat = std::process::Command::new("vmstat")
        .args(["2", "2"])
        .env("LC_ALL", "C")
        .output();
    Load {
        step: step.to_string(),
        idle_pct: vmstat
            .ok()
            .and_then(|o| parse_vmstat_idle(&String::from_utf8_lossy(&o.stdout))),
        cpus: cpus(),
        mains: None,
        low_power: None,
    }
}

/// The `id` column of the last line `vmstat DELAY 2` prints (vmstat(8)).
pub fn parse_vmstat_idle(text: &str) -> Option<f64> {
    let column = text
        .lines()
        .nth(1)?
        .split_whitespace()
        .position(|c| c == "id")?;
    text.lines()
        .next_back()?
        .split_whitespace()
        .nth(column)?
        .parse()
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_call_a_machine_busy_only_when_every_sample_is() {
        // given
        let first_idle = |samples: &[f64]| {
            let mut left = samples.iter().copied();
            settled(|| Load {
                step: "a".to_string(),
                idle_pct: left.next(),
                cpus: 4,
                mains: None,
                low_power: None,
            })
            .idle_pct
        };
        // when
        // then
        assert_eq!(first_idle(&[40.0, 95.0, 10.0]), Some(95.0));
        assert_eq!(
            first_idle(&[40.0, 50.0, 60.0, 70.0, 80.0, 99.0]),
            Some(80.0)
        );
    }

    #[test]
    fn should_not_be_idle_when_one_cpu_of_many_is_busy() {
        // given
        let idle = |cpus: usize, idle_pct: f64| {
            Load {
                step: "a".to_string(),
                idle_pct: Some(idle_pct),
                cpus,
                mains: None,
                low_power: None,
            }
            .is_idle()
        };
        // when
        // then: 6 % of 16 CPUs are one whole
        assert_eq!(idle(16, 94.0), Some(false));
        assert_eq!(idle(16, 97.0), Some(true));
        assert_eq!(idle(4, 89.0), Some(false));
        assert_eq!(idle(4, 91.0), Some(true));
    }

    #[test]
    fn should_read_the_last_idle_column_when_vmstat_prints_two_samples() {
        // given
        let text =
            "procs -----------memory---------- ---swap-- -----io---- -system-- -------cpu-------
 r  b   swpd   free   buff  cache   si   so    bi    bo   in   cs us sy id wa st gu
 1  0      0 123456   7890 456789    0    0    12    34  567  890 40 10 50  0  0  0
 0  0      0 123456   7890 456789    0    0     0     0  100  200  1  2 97  0  0  0
";
        // when
        // then
        assert_eq!(parse_vmstat_idle(text), Some(97.0));
        assert_eq!(parse_vmstat_idle("vmstat: not found\n"), None);
    }
}
