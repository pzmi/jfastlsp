//! The daemon's raised soft `RLIMIT_NOFILE` and its children (ver §2, integration; IDX-21):
//! `jfl-process` neither restores nor changes the limit, so git, `javac` and Gradle inherit
//! whatever the daemon set at its start (`daemon/limits.rs`'s module doc says why). Each test
//! binary is its own process, and nextest runs each test in its own, so setting the limit here
//! reaches no other test.

use std::time::Duration;

use jfl_process::{Command, Ending, Exit, Runner};
use rustix::process::{Resource, Rlimit, getrlimit, setrlimit};

#[test]
fn should_give_a_child_the_parent_s_soft_limit_when_jfl_process_starts_it() {
    // given: a soft limit of the test's own choosing, one below the lower of the current soft
    // limit and 1000 (lowering it is always allowed, and it is no limit a shell picks by itself)
    let now = getrlimit(Resource::Nofile);
    let soft = now
        .current
        .unwrap_or(1000)
        .min(1000)
        .checked_sub(1)
        .unwrap();
    setrlimit(
        Resource::Nofile,
        Rlimit {
            current: Some(soft),
            maximum: now.maximum,
        },
    )
    .unwrap();
    let command = Command::new("/bin/sh").args(["-c", "ulimit -n"]);

    // when
    let outcome = Runner::new()
        .run(&command, Duration::from_secs(30))
        .unwrap();

    // then: the child reports the parent's soft limit
    assert_eq!(outcome.ending, Ending::Exited(Exit::Code(0)));
    assert_eq!(
        String::from_utf8_lossy(outcome.stdout.bytes()).trim(),
        soft.to_string()
    );
}
