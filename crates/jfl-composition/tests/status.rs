//! `jfl status` (IDX-13): the text and the JSON of an answer, and what is said where there is none.

use std::path::Path;
use std::time::Duration;

use jfl_adapter_ipc::{SocketPath, StateDir};
use jfl_composition::daemon::host::HostConfig;
use jfl_composition::daemon::proxy::{Budget, Proxy};
use jfl_composition::daemon::status::{NoStatus, ask, json, text};
use jfl_composition::daemon::stepped::SteppedHost;
use jfl_composition::daemon::{ProcessLauncher, running_pid, stop_running};
use jfl_protocol::messages::ClientKind;
use jfl_protocol::{PROTOCOL_VERSION, Version};
use jfl_testkit::fixtures::ScratchDir;

/// When the answers of the fixtures are read.
const NOW: u64 = 1_798_538_196_000;

/// More than any answer takes; the bound only stops a daemon that hangs.
const LONG: Duration = Duration::from_secs(30);

const EVERY_PART: &str = include_str!("fixtures/status/every-part.json");

/// The response whose result is `result`.
fn answer(result: &str) -> Vec<u8> {
    let result = result.trim_end();
    format!(r#"{{"jsonrpc":"2.0","id":"status","result":{result}}}"#).into_bytes()
}

#[test]
fn should_print_every_part_when_there_is_something_to_say_of_each() {
    // given: every state of a model, and names with what does not print
    let body = answer(EVERY_PART);
    // when
    let text = text(&body, NOW).unwrap();
    // then
    assert_eq!(text, include_str!("fixtures/status/every-part.txt"));
    assert!(text.chars().all(|c| c == '\n' || !c.is_control()));
}

#[test]
fn should_say_that_there_is_nothing_when_no_worktree_is_open() {
    // given: a daemon just started, and one with a view that has nothing to report
    let cases = [
        (
            include_str!("fixtures/status/started.json"),
            include_str!("fixtures/status/started.txt"),
        ),
        (
            include_str!("fixtures/status/healthy.json"),
            include_str!("fixtures/status/healthy.txt"),
        ),
    ];
    for (result, want) in cases {
        // when
        let text = text(&answer(result), NOW).unwrap();
        // then
        assert_eq!(text, want);
    }
}

#[test]
fn should_not_say_that_no_worktree_is_open_when_an_older_daemon_names_none() {
    // given: a daemon that knows of worktrees by their models alone
    let mut older: serde_json::Value = serde_json::from_str(EVERY_PART).unwrap();
    older["views"] = serde_json::json!([]);
    // when
    let text = text(&answer(&older.to_string()), NOW).unwrap();
    // then
    assert!(
        text.contains("Worktrees\n  this daemon is of an older build"),
        "{text}"
    );
}

#[test]
fn should_keep_what_a_newer_daemon_adds_when_json_is_asked_for() {
    // given: a member, and a state of a model, that this build does not know
    let newer = EVERY_PART
        .replacen(
            "{\"schema_version\"",
            "{\"newer\":[1.50],\"schema_version\"",
            1,
        )
        .replacen("\"missing\"", "\"newer\"", 1);
    let body = answer(&newer);
    // when
    let (json, text) = (json(&body).unwrap(), text(&body, NOW).unwrap());
    // then
    assert!(newer.contains("[1.50]") && json == newer);
    assert!(text.contains("which this one does not know"), "{text}");
}

#[test]
fn should_give_the_daemon_s_words_when_it_answers_with_an_error() {
    // given
    let body =
        br#"{"jsonrpc":"2.0","id":"status","error":{"code":-32603,"message":"it\u001b broke"}}"#;
    // when
    let said = [json(body), text(body, NOW)].map(|said| said.unwrap_err());
    // then
    for error in said {
        assert_eq!(error.code(), 3);
        assert_eq!(
            error.to_string(),
            "the jfl daemon gave no status: it\\u{1b} broke"
        );
    }
}

#[test]
fn should_start_and_make_nothing_when_no_daemon_runs() {
    // given: no state directory, and one without a daemon
    let scratch = ScratchDir::new(&std::env::temp_dir(), "jfl-status").unwrap();
    let (absent, empty) = (scratch.path().join("absent"), scratch.path().join("empty"));
    StateDir::open(&empty).unwrap();
    for dir in [&absent, &empty] {
        // when
        let none = ask(dir, PROTOCOL_VERSION, LONG).unwrap_err();
        // then
        assert!(matches!(none, NoStatus::NoDaemon(_)), "{none}");
        assert_eq!(none.code(), 3);
        assert!(none.to_string().contains("`jfl lsp` starts one"), "{none}");
    }
    assert!(!absent.exists());
    assert_eq!(std::fs::read_dir(&empty).unwrap().count(), 0);
}

#[test]
fn should_end_at_its_deadline_when_the_daemon_does_not_answer() {
    // given: one that listens and accepts nobody
    let scratch = ScratchDir::new(&std::env::temp_dir(), "jfl-status").unwrap();
    let state = StateDir::open(&scratch.path().join("state")).unwrap();
    let mut host = SteppedHost::new(HostConfig {
        state: state.clone(),
        socket: SocketPath::of_state(&state).unwrap(),
        uid: jfl_adapter_ipc::current_uid(),
        notify: None,
    })
    .unwrap();
    host.lock().unwrap();
    host.listen().unwrap();
    // when
    let none = ask(state.path(), PROTOCOL_VERSION, Duration::from_millis(50)).unwrap_err();
    // then
    assert!(matches!(none, NoStatus::TimedOut), "{none}");
    assert_eq!(none.code(), 4);
}

#[test]
fn should_leave_the_daemon_running_when_it_speaks_another_protocol() {
    // given: a daemon, and this client as one of another minor, then of another major
    let scratch = ScratchDir::new(&std::env::temp_dir(), "jfl-status").unwrap();
    let state = StateDir::open(&scratch.path().join("state")).unwrap();
    let program = Path::new(env!("CARGO_BIN_EXE_jfl-composition-test-daemon"));
    let mut proxy = Proxy::new(
        "starter",
        ClientKind::Cli,
        state.clone(),
        SocketPath::of_state(&state).unwrap(),
        ProcessLauncher::new(program, state.clone()).with_idle(LONG),
        Budget::default(),
    );
    proxy.attach(LONG).unwrap();
    let before = running_pid(state.path(), LONG);
    let of = |major, minor| ask(state.path(), Version { major, minor }, LONG);
    // when
    let minor = of(PROTOCOL_VERSION.major, u16::MAX).and_then(|body| text(&body, NOW));
    let major = of(PROTOCOL_VERSION.major + 1, 0);
    let after = running_pid(state.path(), LONG);
    let stopped = stop_running(state.path(), LONG);
    // then
    let pid = before.unwrap();
    assert!(minor.unwrap().contains(&format!("process {pid},")));
    let major = major.unwrap_err();
    assert_eq!(major.code(), 3);
    assert!(major.to_string().contains("restart the daemon"), "{major}");
    assert_eq!((after, stopped), (Some(pid), true));
}
