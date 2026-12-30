//! `jfl lsp` end to end over a live session (ver §2, e2e): what a transcript cannot say because a
//! step must wait for an answer before the next one. The daemon a session started is killed
//! mid-session, and the next request is answered by a daemon started again with the session's
//! open documents restored (plan §5.2); a disk written after an open document arrived wins over
//! it (plan §4.4). Each daemon is found through its socket (`jfl/status`), killed by its pid, and
//! the last one stopped when the test's world is dropped.

#[cfg(test)]
mod claude_code;
#[cfg(test)]
mod support;

#[cfg(test)]
mod given {
    use std::ffi::OsStr;
    use std::path::Path;
    use std::time::Duration;

    use jfl_testkit::lsp_transcript::Live;
    use serde_json::{Value, json};

    use super::support::{DEADLINE, World};

    pub(crate) const MAIN_TEXT: &str =
        include_str!("../../../fixtures/lsp/worktree/src/demo/Main.java");

    /// How long a status probe waits for the daemon.
    pub(crate) const PROBE: Duration = Duration::from_secs(5);

    /// `jfl lsp` started in `world` for a live session.
    pub(crate) fn live(world: &World) -> Live {
        live_with(world, &[])
    }

    /// The same with `more` in its environment.
    pub(crate) fn live_with(world: &World, more: &[(&str, &OsStr)]) -> Live {
        let (args, path) = world.command();
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        Live::start(
            Path::new(env!("CARGO_BIN_EXE_jfl")),
            &args,
            &[&[("PATH", path.as_os_str())], more].concat(),
            &world.scratch().join("live"),
        )
        .unwrap()
    }

    pub(crate) fn initialize() -> Value {
        json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"capabilities": {}}})
    }

    pub(crate) fn open(world: &World, version: i32, text: &str) -> Value {
        json!({"jsonrpc": "2.0", "method": "textDocument/didOpen", "params": {"textDocument": {
            "uri": world.substitute("file://{{root}}/src/demo/Main.java"),
            "languageId": "java", "version": version, "text": text}}})
    }

    /// `textDocument/definition` of Main.java at `line`, on the call of `tick` (76 UTF-16 units
    /// in, after two astral characters).
    pub(crate) fn tick(world: &World, id: u32, line: u32) -> Value {
        json!({"jsonrpc": "2.0", "id": id, "method": "textDocument/definition", "params": {
            "textDocument": {"uri": world.substitute("file://{{root}}/src/demo/Main.java")},
            "position": {"line": line, "character": 76}}})
    }

    /// `tick`'s declaration, as the answer names it (in Main.java, as the request spelled it), on
    /// the disk's text, the line `extra` lines down.
    pub(crate) fn tick_declared(world: &World, extra: u32) -> Value {
        let line = 5_u32.saturating_add(extra);
        json!([{"uri": world.substitute("file://{{root}}/src/demo/Main.java"),
            "range": {"start": {"line": line, "character": 19}, "end": {"line": line, "character": 23}}}])
    }

    /// A second file: its second line is empty, and its third ends where its first has `first`.
    pub(crate) const TWO_TEXT: &str =
        "class Two { void first() {} void second() {} }\n\nclass X { int i; }\n";

    /// Where [`TWO_TEXT`] is in the worktree.
    pub(crate) const TWO: &str = "src/demo/Two.java";

    fn two(world: &World) -> String {
        world.substitute("file://{{root}}/src/demo/Two.java")
    }

    pub(crate) fn open_two(world: &World) -> Value {
        json!({"jsonrpc": "2.0", "method": "textDocument/didOpen", "params": {"textDocument": {
            "uri": two(world), "languageId": "java", "version": 1, "text": TWO_TEXT}}})
    }

    /// `textDocument/definition` of Two.java at `line` and `character`.
    pub(crate) fn declared(world: &World, id: u32, line: u32, character: u32) -> Value {
        json!({"jsonrpc": "2.0", "id": id, "method": "textDocument/definition", "params": {
            "textDocument": {"uri": two(world)},
            "position": {"line": line, "character": character}}})
    }

    /// The answer that names Two.java's declaration on `line` between `start` and `end`.
    pub(crate) fn named(world: &World, line: u32, start: u32, end: u32) -> Value {
        json!([{"uri": two(world), "range": {"start": {"line": line, "character": start},
            "end": {"line": line, "character": end}}}])
    }

    /// `jfl` with `args` and the state directory of `world`: its exit code, stdout and stderr.
    pub(crate) fn jfl(world: &World, args: &[&str]) -> (Option<i32>, String, String) {
        let state = world.state().to_string_lossy().into_owned();
        let argv = [&[env!("CARGO_BIN_EXE_jfl")], args, &["--state-dir", &state]].concat();
        jfl_testkit::fixtures::output(world.scratch(), &argv).unwrap()
    }

    pub(crate) fn shutdown_and_exit(lsp: &mut Live, id: u32) {
        lsp.send(&json!({"jsonrpc": "2.0", "id": id, "method": "shutdown"}))
            .unwrap();
        assert_eq!(lsp.next(DEADLINE).unwrap()["result"], Value::Null);
        lsp.send(&json!({"jsonrpc": "2.0", "method": "exit"}))
            .unwrap();
    }
}

use given::{
    MAIN_TEXT, PROBE, TWO, TWO_TEXT, declared, initialize, jfl, live, live_with, named, open,
    open_two, shutdown_and_exit, tick, tick_declared,
};
use jfl_testkit::contracts::library_indexer::{ClassFile, Member};
use jfl_testkit::fixtures::git::Repo;
use jfl_testkit::fixtures::jar;
use jfl_testkit::poll::wait_until;
use serde_json::json;
use support::{DEADLINE, World};

#[test]
fn should_answer_from_a_restarted_daemon_with_the_open_documents_when_the_daemon_was_killed() {
    // given: an open document that differs from the disk (one line added on top), which the
    // daemon holds as the connection's overlay and so refuses to answer from the disk
    let world = World::new();
    let mut lsp = live(&world);
    lsp.send(&initialize()).unwrap();
    assert_eq!(lsp.next(DEADLINE).unwrap()["id"], 1);
    let edited = format!("// a line the disk does not have\n{MAIN_TEXT}");
    lsp.send(&open(&world, 1, &edited)).unwrap();
    lsp.send(&tick(&world, 2, 13)).unwrap();
    let before = lsp.next(DEADLINE).unwrap();
    let first = jfl_composition::daemon::running_pid(&world.state(), PROBE).unwrap();

    // when: the daemon is killed, then the client asks again
    assert!(jfl_testkit::signal::send(first, "KILL"));
    wait_until(DEADLINE, "the killed daemon to stop answering", || {
        jfl_composition::daemon::running_pid(&world.state(), PROBE).is_none()
    })
    .unwrap();
    lsp.send(&tick(&world, 3, 13)).unwrap();
    let after = lsp.next(DEADLINE).unwrap();
    let second = jfl_composition::daemon::running_pid(&world.state(), PROBE).unwrap();
    lsp.send(&json!({"jsonrpc": "2.0", "method": "textDocument/didChange", "params": {
        "textDocument": {"uri": world.substitute("file://{{root}}/src/demo/Main.java"), "version": 2},
        "contentChanges": [{"range": {"start": {"line": 0, "character": 0},
            "end": {"line": 1, "character": 0}}, "text": ""}]}}))
        .unwrap();
    lsp.send(&tick(&world, 4, 12)).unwrap();
    let synced = lsp.next(DEADLINE).unwrap();
    shutdown_and_exit(&mut lsp, 5);

    // then: the new daemon holds the re-sent document (ContentModified again, not an answer
    // from the disk), and answers once the document equals the disk
    assert_eq!(before["error"]["code"], -32801, "{before}");
    assert_eq!(after["id"], 3);
    assert_eq!(after["error"]["code"], -32801, "{after}");
    assert_ne!(first, second);
    assert_eq!(synced["id"], 4);
    assert_eq!(synced["result"], tick_declared(&world, 0), "{synced}");
    assert_eq!(lsp.finish(DEADLINE).unwrap(), Some(0));
}

#[test]
fn should_answer_from_the_disk_when_it_was_written_after_the_open_document() {
    // given: an open document the disk does not hold
    // (the worktree spelled through a link above it, the open document and the request in that
    // spelling: FND-17)
    let world = World::of_test("lsp-daemon", true);
    let mut lsp = live(&world);
    lsp.send(&initialize()).unwrap();
    assert_eq!(lsp.next(DEADLINE).unwrap()["id"], 1);
    let edited = format!("// a line the disk does not have\n{MAIN_TEXT}");
    lsp.send(&open(&world, 1, &edited)).unwrap();
    lsp.send(&tick(&world, 2, 13)).unwrap();
    let refused = lsp.next(DEADLINE).unwrap();

    // when: an agent's tool writes the file (another line on top), the editor never told; the
    // client asks at a position of its own text that is a position of the disk's too
    Repo::open(&world.root)
        .write(
            "src/demo/Main.java",
            format!("// another line\n{MAIN_TEXT}").as_bytes(),
        )
        .unwrap();
    lsp.send(&tick(&world, 3, 13)).unwrap();
    let answered = lsp.next(DEADLINE).unwrap();
    shutdown_and_exit(&mut lsp, 4);

    // then: the disk wins (plan §4.4): answered from it, no longer ContentModified
    assert_eq!(refused["error"]["code"], -32801, "{refused}");
    assert_eq!(answered["id"], 3);
    assert_eq!(answered["result"], tick_declared(&world, 1), "{answered}");
    assert_eq!(lsp.finish(DEADLINE).unwrap(), Some(0));
}

#[test]
fn should_answer_from_the_disk_when_the_daemon_was_killed_after_a_shell_wrote_an_open_document() {
    // given: a document opened with the disk's own text, and answered for
    let world = World::new();
    let mut lsp = live(&world);
    lsp.send(&initialize()).unwrap();
    assert_eq!(lsp.next(DEADLINE).unwrap()["id"], 1);
    lsp.send(&open(&world, 1, MAIN_TEXT)).unwrap();
    lsp.send(&tick(&world, 2, 12)).unwrap();
    let before = lsp.next(DEADLINE).unwrap();

    // when: a shell adds a line, the daemon is killed, and the client asks where the name is now
    let text = format!("// another line\n{MAIN_TEXT}");
    let repo = Repo::open(&world.root);
    repo.write("src/demo/Main.java", text.as_bytes()).unwrap();
    let pid = jfl_composition::daemon::running_pid(&world.state(), PROBE).unwrap();
    assert!(jfl_testkit::signal::send(pid, "KILL"));
    wait_until(DEADLINE, "the killed daemon to stop answering", || {
        jfl_composition::daemon::running_pid(&world.state(), PROBE).is_none()
    })
    .unwrap();
    lsp.send(&tick(&world, 3, 13)).unwrap();
    let after = lsp.next(DEADLINE).unwrap();
    shutdown_and_exit(&mut lsp, 4);

    // then: the new daemon gets the old text with what the disk was then, so the disk wins
    assert_eq!(before["result"], tick_declared(&world, 0), "{before}");
    assert_eq!(after["result"], tick_declared(&world, 1), "{after}");
    assert_eq!(lsp.finish(DEADLINE).unwrap(), Some(0));
}

#[test]
fn should_find_symbols_in_the_worktree_of_the_file_last_asked_about_when_it_is_not_the_root_s() {
    // given: a session at the main checkout, and a worktree below it whose class has another name
    let world = World::new();
    let repo = Repo::open(&world.root);
    let nested = repo.add_agent_worktree("n").unwrap();
    nested
        .write("src/Agent.java", b"class AgentOnly {}\n")
        .unwrap();
    let mut lsp = live(&world);
    let mut rooted = initialize();
    rooted["params"]["rootUri"] = json!(world.substitute("file://{{root}}"));
    lsp.send(&rooted).unwrap();
    assert_eq!(lsp.next(DEADLINE).unwrap()["id"], 1);
    let symbols = |id: u32| json!({"jsonrpc": "2.0", "id": id, "method": "workspace/symbol", "params": {"query": "AgentOnly"}});

    // when: it is searched for before a file of the worktree is asked about, and after
    lsp.send(&symbols(2)).unwrap();
    let before = lsp.next(DEADLINE).unwrap();
    let agent = "{{root_uri}}/.claude/worktrees/n/src/Agent.java";
    let uri = world.substitute(&format!("file://{agent}"));
    lsp.send(
        &json!({"jsonrpc": "2.0", "id": 3, "method": "textDocument/hover",
        "params": {"textDocument": {"uri": uri}, "position": {"line": 0, "character": 7}}}),
    )
    .unwrap();
    let _hover = lsp.next(DEADLINE).unwrap();
    lsp.send(&symbols(4)).unwrap();
    let after = lsp.next(DEADLINE).unwrap();
    shutdown_and_exit(&mut lsp, 5);

    // then
    assert_eq!(before["result"], json!([]), "{before}");
    assert_eq!(after["result"][0]["location"]["uri"], json!(uri), "{after}");
    assert_eq!(lsp.finish(DEADLINE).unwrap(), Some(0));
}

#[test]
fn should_answer_for_the_name_asked_about_when_a_line_was_added_above_it_on_the_disk_alone() {
    // given: a document opened with the disk's own text, and answered for
    let world = World::new();
    let repo = Repo::open(&world.root);
    repo.write(TWO, TWO_TEXT.as_bytes()).unwrap();
    let mut lsp = live(&world);
    lsp.send(&initialize()).unwrap();
    assert_eq!(lsp.next(DEADLINE).unwrap()["id"], 1);
    lsp.send(&open_two(&world)).unwrap();
    lsp.send(&declared(&world, 2, 0, 33)).unwrap();
    let before = lsp.next(DEADLINE).unwrap();

    // when: a shell adds lines on top, the client never says so, and it asks where the disk has the
    // name; the open text's line there is empty, then ends inside what is another name on the disk
    let mut answers = Vec::new();
    for (id, above) in [(3, "//\n"), (4, "//\n//\n")] {
        let text = format!("{above}{TWO_TEXT}");
        repo.write(TWO, text.as_bytes()).unwrap();
        lsp.send(&declared(&world, id, id - 2, 33)).unwrap();
        answers.push(lsp.next(DEADLINE).unwrap());
    }
    shutdown_and_exit(&mut lsp, 5);

    // then: the disk's text alone says what is there, never the open one's line ends
    assert_eq!(before["result"], named(&world, 0, 33, 39), "{before}");
    assert_eq!(
        answers[0]["result"],
        named(&world, 1, 33, 39),
        "{answers:?}"
    );
    assert_eq!(
        answers[1]["result"],
        named(&world, 2, 33, 39),
        "{answers:?}"
    );
    assert_eq!(lsp.finish(DEADLINE).unwrap(), Some(0));
}

/// A class of the package `lib` with the method `check`, or with none.
const fn library(entry: &'static str, name: &'static str, checks: bool) -> ClassFile {
    const CHECK: &[Member] = &[Member {
        name: "check",
        private: false,
    }];
    ClassFile {
        entry,
        name,
        supertypes: &["java/lang/Object"],
        fields: &[],
        methods: if checks { CHECK } else { &[] },
        types: &[],
    }
}

#[test]
fn should_send_no_likely_definition_when_a_cached_jar_has_the_name() {
    // given: Gradle's cache with two versions of a library, of which the newer has `check` in `Kept`; `Plain` has it in
    // neither, and `Absent` is in no JAR
    let world = World::of_test("definition-cached", false);
    let home = world.scratch().join("gradle");
    let cache = home.join("caches/modules-2/files-2.1/lib/lib");
    let kept = |checks| library("lib/Kept.class", "lib/Kept", checks);
    let plain = library("lib/Plain.class", "lib/Plain", false);
    jar::write(&cache.join("1.0/aa/lib-1.0.jar"), &[kept(false), plain]).unwrap();
    jar::write(&cache.join("1.1/bb/lib-1.1.jar"), &[kept(true), plain]).unwrap();
    let mut lsp = live_with(&world, &[("GRADLE_USER_HOME", home.as_os_str())]);
    lsp.send(&initialize()).unwrap();
    assert_eq!(lsp.next(DEADLINE).unwrap()["id"], 1);
    let shelf = world.substitute("file://{{root}}/src/demo/cached/Shelf.java");
    let mut id = 1_u32;
    let mut ask = |line: u32| {
        id = id.saturating_add(1);
        lsp.send(&json!({"jsonrpc": "2.0", "id": id, "method": "textDocument/definition",
            "params": {"textDocument": {"uri": shelf}, "position": {"line": line, "character": 8}}}))
            .unwrap();
        lsp.next(DEADLINE).unwrap()["result"].clone()
    };

    // when: the call below `Kept` is asked until the JARs are read, which no message tells; then the other two
    let mut last = json!(null);
    let withheld = wait_until(
        DEADLINE,
        "the call below Kept to have no definition",
        || {
            last = ask(10);
            last == json!([])
        },
    );
    let others = [18, 26].map(&mut ask);
    shutdown_and_exit(&mut lsp, 1000);

    // then: `check` of `Crate` and of `Bin`
    withheld.unwrap_or_else(|e| panic!("{e:?}: {last}"));
    let declared = |line: u32| {
        json!([{"uri": shelf, "range": {"start": {"line": line, "character": 9},
            "end": {"line": line, "character": 14}}}])
    };
    assert_eq!(others, [declared(15), declared(23)]);
    assert_eq!(lsp.finish(DEADLINE).unwrap(), Some(0));
}

#[test]
fn should_print_the_status_when_a_daemon_runs_and_say_so_when_none_does() {
    // given: no daemon yet
    let world = World::new();
    let none = jfl(&world, &["status"]);
    // when: a session started one and asked about a file
    let mut lsp = live(&world);
    lsp.send(&initialize()).unwrap();
    lsp.next(DEADLINE).unwrap();
    lsp.send(&tick(&world, 2, 12)).unwrap();
    lsp.next(DEADLINE).unwrap();
    let (code, text, _) = jfl(&world, &["status"]);
    let (json_code, json, _) = jfl(&world, &["status", "--json"]);
    let (usage, _, _) = jfl(&world, &["status", "--jsn"]);
    // then
    assert_eq!((none.0, none.1.as_str()), (Some(3), ""));
    assert!(none.2.contains("no jfl daemon runs"), "{}", none.2);
    assert_eq!((code, json_code, usage), (Some(0), Some(0), Some(2)));
    // (as the daemon spells it, whatever links lead to the temporary directory)
    assert!(text.contains("/real/a+b/c@d/wt\n"), "{text}");
    assert!(text.contains("files read: "), "{text}");
    let pid = jfl_composition::daemon::running_pid(&world.state(), PROBE).unwrap();
    let status: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(status["daemon"]["pid"], pid);
    assert_eq!(status["views"].as_array().unwrap().len(), 1);
    shutdown_and_exit(&mut lsp, 3);
}
