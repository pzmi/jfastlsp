//! `jfl lsp` asked as Claude Code asks (LSP-20): the real binary, one process per session, over one real
//! daemon. The first field test (2026-12-23) found faults that every test had passed, because the tests asked as no
//! real client does. What [`given::Agent`] does, and how it is known:
//!
//! - it opens a file with its text on the disk when it first asks about it, and says nothing when a shell edits
//!   one, since it does not know: **observed** (LSP-15);
//! - each subagent has a `jfl lsp` of its own: **reported** (plan §5.1). One process also gets questions about files of
//!   another worktree than its root: **observed** (LSP-17);
//! - it asks at positions of the disk's text, which is what the agent has read: **observed** (LSP-15);
//! - told `ServerCancelled` with "ask again", it asks again: **assumed** (LSP-21); what it does with an error is not
//!   documented, and jfl's messages say what to do;
//! - it never closes a file and never sends `workspace/didChangeWatchedFiles`: **assumed**, the harder case,
//!   since neither is in Claude Code's documentation;
//! - its own edits are written to the disk and then said by `didChange` with the whole text and `didSave`: **assumed**;
//! - a busy session has several questions on their way at once (tool calls in parallel): **assumed**.

mod given {
    use std::collections::BTreeSet;
    use std::path::{Path, PathBuf};

    use jfl_testkit::fixtures::git::Repo;
    use jfl_testkit::fixtures::text_of;
    use jfl_testkit::lsp_transcript::Live;
    use serde_json::{Value, json};

    use super::super::support::{DEADLINE, World};

    /// A session of Claude Code: one `jfl lsp`, and what its client has said to it.
    pub(crate) struct Agent {
        lsp: Live,
        opened: BTreeSet<PathBuf>,
        /// Requests sent, and those of them that have no answer yet.
        sent: u32,
        waiting: BTreeSet<u32>,
    }

    impl Agent {
        /// A session `name` started in `root`.
        pub(crate) fn start(world: &World, name: &str, root: &Path) -> Self {
            let (args, path) = world.command();
            let args: Vec<&str> = args.iter().map(String::as_str).collect();
            let lsp = Live::start(
                Path::new(env!("CARGO_BIN_EXE_jfl")),
                &args,
                &[("PATH", path.as_os_str())],
                &world.scratch().join(name),
            )
            .unwrap();
            let mut agent = Self {
                lsp,
                opened: BTreeSet::new(),
                sent: 0,
                waiting: BTreeSet::new(),
            };
            let root = uri(root);
            agent.request(
                "initialize",
                json!({"processId": null, "rootUri": root,
                    "workspaceFolders": [{"uri": root, "name": "w"}], "capabilities": {}}),
            );
            assert!(agent.answer()["capabilities"].is_object());
            agent.say("initialized", json!({}));
            agent
        }

        fn say(&mut self, method: &str, params: Value) {
            let message = json!({"jsonrpc": "2.0", "method": method, "params": params});
            self.lsp.send(&message).unwrap();
        }

        fn request(&mut self, method: &str, params: Value) {
            self.sent = self.sent.checked_add(1).unwrap();
            self.waiting.insert(self.sent);
            let message =
                json!({"jsonrpc": "2.0", "id": self.sent, "method": method, "params": params});
            self.lsp.send(&message).unwrap();
        }

        /// The result `message` holds for a question that waits for it; `None` for what the server says of itself.
        fn read(&mut self, mut message: Value) -> Option<Value> {
            if !message["method"].is_null() {
                return None;
            }
            let id = message["id"].as_u64().unwrap();
            assert!(
                self.waiting.remove(&u32::try_from(id).unwrap()),
                "{message}"
            );
            assert!(message["error"].is_null(), "{message}");
            Some(message["result"].take())
        }

        /// The next answer's result, to any question that waits for one: LSP lets answers come in another order.
        pub(crate) fn answer(&mut self) -> Value {
            loop {
                let message = self.lsp.next(DEADLINE).unwrap();
                if let Some(result) = self.read(message) {
                    return result;
                }
            }
        }

        /// The results that are there, without waiting.
        pub(crate) fn answers(&mut self) -> Vec<Value> {
            let messages = self.lsp.arrived();
            messages.into_iter().filter_map(|m| self.read(m)).collect()
        }

        /// Sends `method` about `needle` in `file`, where the disk has it, the file opened first when this session
        /// has not yet.
        pub(crate) fn send(&mut self, method: &str, file: &Path, needle: &str) {
            let text = text_of(file).unwrap();
            if self.opened.insert(file.to_owned()) {
                let document =
                    json!({"uri": uri(file), "languageId": "java", "version": 1, "text": text});
                self.say("textDocument/didOpen", json!({"textDocument": document}));
            }
            let (line, character) = place(&text, needle);
            self.request(
                method,
                json!({"textDocument": {"uri": uri(file)},
                    "position": {"line": line, "character": character},
                    "context": {"includeDeclaration": false}, "query": needle}),
            );
        }

        /// The answer to `method` about `needle` in `file`.
        pub(crate) fn ask(&mut self, method: &str, file: &Path, needle: &str) -> Value {
            assert!(self.waiting.is_empty());
            self.send(method, file, needle);
            self.answer()
        }

        /// What a search for `name`, which `file` writes, finds: asked again each time the answer says to.
        pub(crate) fn search(&mut self, file: &Path, name: &str) -> Value {
            assert!(self.waiting.is_empty());
            for _ in 0..10 {
                self.send("workspace/symbol", file, name);
                let message = loop {
                    let message = self.lsp.next(DEADLINE).unwrap();
                    if message["method"].is_null() {
                        break message;
                    }
                };
                if message["error"]["code"] != -32802 {
                    return self.read(message).unwrap();
                }
                let said = message["error"]["message"].as_str().unwrap();
                assert!(said.contains("ask again"), "{said}");
                self.waiting.clear();
            }
            panic!("never answered: {name}");
        }

        /// The agent's own edit of `file`: the disk first, then the server.
        pub(crate) fn edit(&mut self, file: &Path, version: u32, text: &str) {
            assert!(self.opened.contains(file));
            write(file, text);
            let document = json!({"uri": uri(file), "version": version});
            self.say(
                "textDocument/didChange",
                json!({"textDocument": document, "contentChanges": [{"text": text}]}),
            );
            let document = json!({"uri": uri(file)});
            self.say("textDocument/didSave", json!({"textDocument": document}));
        }

        /// Ends the session.
        pub(crate) fn leave(mut self) {
            while !self.waiting.is_empty() {
                let _late: Value = self.answer();
            }
            self.request("shutdown", Value::Null);
            assert_eq!(self.answer(), Value::Null);
            self.say("exit", Value::Null);
            assert_eq!(self.lsp.finish(DEADLINE).unwrap(), Some(0));
        }
    }

    /// Writes `file`, as a tool or a shell does.
    pub(crate) fn write(file: &Path, text: &str) {
        let name = file.file_name().unwrap().to_str().unwrap();
        let directory = Repo::open(file.parent().unwrap());
        directory.write(name, text.as_bytes()).unwrap();
    }

    pub(crate) fn uri(path: &Path) -> String {
        format!("file://{}", path.display())
    }

    /// Line and character of the first `needle` in `text` (none of these texts has a character of
    /// another width before it on its line).
    fn place(text: &str, needle: &str) -> (usize, usize) {
        let (before, _) = text.split_once(needle).unwrap();
        let line = before.matches('\n').count();
        (line, before.rsplit('\n').next().unwrap().len())
    }

    /// Where `file` has `needle` on the disk, as an answer names it: its URI and line.
    pub(crate) fn on_disk(file: &Path, needle: &str) -> (String, usize) {
        let text = text_of(file).unwrap();
        (uri(file), place(&text, needle).0)
    }

    /// The URI, as this client spells one, and the first line of each location of `answer`,
    /// sorted.
    pub(crate) fn places(answer: &Value) -> Vec<(String, usize)> {
        let place = |at: &Value| {
            let at = if at["location"].is_null() {
                at
            } else {
                &at["location"]
            };
            let line = at["range"]["start"]["line"].as_u64().unwrap();
            let uri = at["uri"]
                .as_str()
                .unwrap()
                .replace("%2B", "+")
                .replace("%40", "@");
            (uri, usize::try_from(line).unwrap())
        };
        let mut places: Vec<_> = answer.as_array().unwrap().iter().map(place).collect();
        places.sort();
        places
    }

    /// The hits hover counts: the exact and the possible.
    pub(crate) fn counted(hover: &Value) -> usize {
        let text = hover["contents"]["value"].as_str().unwrap();
        let counts = text.split_once("references: ").unwrap().1;
        let (exact, rest) = counts.split_once(" exact, ").unwrap();
        let (possible, _) = rest.split_once(" possible").unwrap();
        let [exact, possible] = [exact, possible].map(|n| n.parse::<usize>().unwrap());
        exact.checked_add(possible).unwrap()
    }
}

use std::path::{Path, PathBuf};

use given::{Agent, counted, on_disk, places, write};
use jfl_testkit::fixtures::git::Repo;
use jfl_testkit::fixtures::text_of;
use jfl_testkit::poll::wait_until;

use super::support::{DEADLINE, World};

const DEFINITION: &str = "textDocument/definition";
const REFERENCES: &str = "textDocument/references";
const HOVER: &str = "textDocument/hover";
const SYMBOL: &str = "workspace/symbol";

const SHOP: &str = "src/shop/Shop.java";
const TILL: &str = "src/till/Till.java";

/// A class, and another that imports and uses it, in `root`'s worktree.
fn shop(root: &Path) -> [PathBuf; 2] {
    let shop = "package shop;\n\npublic class Shop {\n    public void sell() {}\n}\n";
    let till = "package till;\n\nimport shop.Shop;\n\nclass Till {\n    void ring(Shop at) {}\n}\n";
    let repo = Repo::open(root);
    [(SHOP, shop), (TILL, till)].map(|(path, text)| {
        repo.write(path, text.as_bytes()).unwrap();
        root.join(path)
    })
}

/// The main checkout of `world`, spelled without the link that a temporary directory is under on macOS: an answer
/// names a file that this session never sent by that path.
fn checkout(world: &World) -> Repo {
    let top = Repo::open(&world.root).git(&["rev-parse", "--show-toplevel"]);
    Repo::open(Path::new(top.unwrap().trim()))
}

/// A shell's edit of `file`: `lines` new lines on top.
fn shell_adds(file: &Path, lines: usize) {
    let text = text_of(file).unwrap();
    write(file, &format!("{}{text}", "// a line\n".repeat(lines)));
}

/// What an agent finds out about a class of the worktree of `shop` and `till`, each answer held to what the disk has.
fn look_around(agent: &mut Agent, [shop, till]: &[PathBuf; 2]) {
    let declared = on_disk(shop, "class Shop");
    let found = agent.ask(DEFINITION, till, "Shop at");
    assert_eq!(places(&found), std::slice::from_ref(&declared), "{found}");

    let hover = agent.ask(HOVER, shop, "Shop {");
    let listed = agent.ask(REFERENCES, shop, "Shop {");
    let uses = [on_disk(till, "import shop.Shop"), on_disk(till, "Shop at")];
    assert_eq!(places(&listed), uses, "{listed}");
    assert_eq!(counted(&hover), uses.len(), "{hover}");

    // a file of this worktree is what was asked about last
    let named = agent.ask(SYMBOL, shop, "Shop");
    assert_eq!(places(&named), [declared], "{named}");
}

#[test]
fn should_answer_each_agent_from_the_disk_of_the_worktree_it_asks_about_when_only_shells_edit() {
    // given: a main checkout and two worktrees below it, the same class on another line in each; a session in
    // the main checkout and one in a worktree; the third worktree is a subagent's of the first session
    let world = World::new();
    let repo = checkout(&world);
    let main = shop(repo.root());
    let [own, sub] = ["own", "sub"].map(|name| {
        let files = shop(repo.add_agent_worktree(name).unwrap().root());
        shell_adds(&files[0], name.len());
        files
    });
    shell_adds(&sub[0], 1);
    let own_root = repo.root().join(".claude/worktrees/own");
    let mut first = Agent::start(&world, "first", repo.root());
    let mut second = Agent::start(&world, "second", &own_root);

    for round in 0..3 {
        // when: each asks about its worktrees in turn
        look_around(&mut first, &main);
        look_around(&mut second, &own);
        look_around(&mut first, &sub);

        // then: every answer was the disk's (in `look_around`); shells edit, and the server is not told; before the
        // last round the daemon is gone too, so each session says again what it once opened
        for file in main.iter().chain(&own).chain(&sub) {
            shell_adds(file, 1);
        }
        if round == 1 {
            let probe = std::time::Duration::from_secs(5);
            let running = || jfl_composition::daemon::running_pid(&world.state(), probe);
            assert!(jfl_testkit::signal::send(running().unwrap(), "KILL"));
            wait_until(DEADLINE, "the daemon to be gone", || running().is_none()).unwrap();
        }
    }

    // when: an agent edits by its own tool, and a shell the same file after it
    let text = text_of(&sub[1]).unwrap();
    first.edit(&sub[1], 2, &format!("// said\n{text}"));
    look_around(&mut first, &sub);
    shell_adds(&sub[1], 1);
    look_around(&mut first, &sub);
    first.leave();
    second.leave();
}

mod daemon_or_jvm {
    use super::*;

    /// Writes `FILES` classes to `repo`, so that an open does not read all of a worktree.
    fn many(repo: &Repo) {
        for n in 0..FILES {
            let text = format!("package many;\nclass C{n} {{}}\n");
            repo.write(&format!("src/many/p{}/C{n}.java", n % 10), text.as_bytes())
                .unwrap();
        }
    }

    #[test]
    fn should_find_the_class_or_say_to_ask_again_when_a_search_is_the_first_question_in_a_worktree()
    {
        // given: worktrees that nobody asked about and that an open reads in part, with a class in the file of its
        // name and one in another's
        let world = World::new();
        let repo = checkout(&world);
        many(&repo);
        let _files = shop(repo.root());
        let host = "src/zoo/Host.java";
        let zoo = "package zoo;\n\nclass Guest {} // Nobody\n";
        repo.write(host, zoo.as_bytes()).unwrap();
        repo.commit_all("many").unwrap();
        let mut agent = Agent::start(&world, "agent", repo.root());
        let cold = |name: &str| repo.add_agent_worktree(name).unwrap().root().to_owned();

        // when: each is searched for in a worktree of its own
        let [one, two, three] = ["one", "two", "three"].map(cold);
        let called = agent.search(&one.join(TILL), "Shop");
        let other = agent.search(&two.join(host), "Guest");
        let nobody = agent.search(&three.join(host), "Nobody");
        let after = agent.ask(HOVER, &three.join(TILL), "Shop at");

        // then: the class where that worktree has it, and "nothing" only once the worktree was read whole
        assert_eq!(places(&called), [on_disk(&one.join(SHOP), "class Shop")]);
        assert_eq!(places(&other), [on_disk(&two.join(host), "class Guest")]);
        assert_eq!(nobody, serde_json::json!([]));
        let status = after["contents"]["value"].as_str().unwrap();
        assert!(status.contains("`exact`"), "{status}");
        agent.leave();
    }

    /// Questions a busy session has sent and not had answered: enough that one is always at the daemon, also while
    /// this test looks at the other sessions.
    const AHEAD: usize = 16;

    /// The answers of its own within which each session has its worktree whole, however many ask beside it, and
    /// before which none is left behind. A count, not a time.
    const PROMISED: usize = 100;

    /// Files beside the two asked about: more than an open reads, so that three slices are left to the settle.
    const FILES: usize = 1_100;

    /// A session that never stops asking, and when it first had an answer from a whole worktree.
    struct Busy {
        agent: Agent,
        till: PathBuf,
        answers: usize,
        whole_at: Option<usize>,
    }

    impl Busy {
        fn start(world: &World, name: &str, root: &Path) -> Self {
            let mut busy = Self {
                agent: Agent::start(world, name, root),
                till: root.join(TILL),
                answers: 0,
                whole_at: None,
            };
            for _ in 0..AHEAD {
                busy.agent.send(HOVER, &busy.till, "Shop at");
            }
            busy
        }

        /// Reads the answers that are there, and asks once more for each; how many there were.
        fn go_on(&mut self) -> usize {
            let answers = self.agent.answers();
            for hover in &answers {
                self.answers = self.answers.checked_add(1).unwrap();
                let text = hover["contents"]["value"].as_str().unwrap();
                // `exact (incomplete: ...)` while the worktree is not whole
                if text.contains("`exact`") {
                    self.whole_at.get_or_insert(self.answers);
                }
                self.agent.send(HOVER, &self.till, "Shop at");
            }
            answers.len()
        }
    }

    /// Lets every session go on asking until `done`, or until one has had more answers than promised.
    fn go_on(sessions: &mut [Busy], done: impl Fn(&Busy) -> bool) {
        while !sessions.iter().all(&done) && sessions.iter().all(|s| s.answers < PROMISED) {
            wait_until(DEADLINE, "an answer to any session", || {
                sessions.iter_mut().map(Busy::go_on).max() > Some(0)
            })
            .unwrap();
        }
    }

    #[test]
    fn should_answer_every_agent_and_index_every_worktree_when_none_of_them_stops_asking() {
        // given: four worktrees that an open reads in part; two busy sessions in the first and one in each of two
        // others, and a session that starts in the fourth when each of them has had an answer
        let world = World::new();
        let repo = checkout(&world);
        many(&repo);
        let _files = shop(repo.root());
        repo.commit_all("many").unwrap();
        let [one, two, late] = ["one", "two", "late"].map(|name| {
            let made = repo.add_agent_worktree(name).unwrap();
            made.root().to_owned()
        });
        let mut sessions: Vec<Busy> = [repo.root(), repo.root(), &one, &two]
            .into_iter()
            .enumerate()
            .map(|(n, root)| Busy::start(&world, &format!("agent{n}"), root))
            .collect();
        go_on(&mut sessions, |s| s.answers > 0);
        sessions.push(Busy::start(&world, "late", &late));

        // when: each asks its next question as soon as it has an answer, until all have had a whole one
        go_on(&mut sessions, |s| s.whole_at.is_some());

        // then: no session had to wait for that longer than promised, and none for an answer (`Agent::leave`)
        let counts: Vec<_> = sessions.iter().map(|s| (s.answers, s.whole_at)).collect();
        assert!(
            counts.iter().all(|(_, whole)| whole.is_some()),
            "{counts:?}"
        );
        for session in sessions {
            session.agent.leave();
        }
    }
}
