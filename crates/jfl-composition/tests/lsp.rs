//! `jfl lsp`'s session in process (component): the adapter's session over in-memory pipes, the
//! [`Session`] handler, and the link's loop over a stand-in daemon that each test drives through
//! channels, so the order of a cancellation and the daemon's answer is forced, never hoped for
//! (the transcripts of `fixtures/lsp/` cannot hold a request in flight: their input is written
//! whole before the server starts). No sleeps: the test, the link and the session meet on
//! channels.

#[cfg(test)]
mod given {
    use std::io::{Read, Write};
    use std::sync::atomic::AtomicU8;
    use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
    use std::sync::{Arc, Mutex};
    use std::thread::{self, JoinHandle};

    use jfl_adapter_lsp::memory::{PipeReader, PipeWriter, pipe};
    use jfl_adapter_lsp::{Config, Ended, serve};
    use jfl_composition::daemon::lsp::{Answer, Ask, Daemon, Failure, LINK_QUEUE, Session, link};
    use jfl_composition::daemon::proxy::Said;
    use jfl_protocol::frame::FrameDecoder;
    use jfl_protocol::{DocumentUri, WireEnvelope};
    use serde_json::{Value, json};

    pub(crate) const MAIN: &str = "file:///w/src/Main.java";

    /// What the stand-in daemon was told, in order.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub(crate) enum Heard {
        Open(String, i32, String),
        Change(String, i32, String),
        Close(String),
        Definition(u32, u32),
        /// Its line, and whether the list must be whole.
        References(u32, bool),
        /// The directory whose worktree is searched.
        Symbols(String),
    }

    /// A daemon that reports each call on `heard` and answers each definition and references with what the
    /// test sends on `answers` (waiting for it); every other method it answers `MethodNotFound`, as a
    /// daemon of an older build does.
    pub(crate) struct StandIn {
        heard: SyncSender<Heard>,
        answers: Arc<Mutex<Receiver<Result<WireEnvelope, Failure>>>>,
    }

    impl Daemon for StandIn {
        fn open(&mut self, uri: DocumentUri, said: Said) {
            let _ = self.heard.send(Heard::Open(
                uri.as_str().to_owned(),
                said.version,
                said.text,
            ));
        }

        fn change(&mut self, uri: DocumentUri, said: Said) {
            let _ = self.heard.send(Heard::Change(
                uri.as_str().to_owned(),
                said.version,
                said.text,
            ));
        }

        fn close(&mut self, uri: &DocumentUri) {
            let _ = self.heard.send(Heard::Close(uri.as_str().to_owned()));
        }

        fn ask(&mut self, ask: Ask, _budget: std::time::Duration) -> Result<Answer, Failure> {
            let heard = match ask {
                Ask::Symbols(asked, _) => {
                    let searched = asked.worktree.as_str().to_owned();
                    let nowhere = searched.starts_with("file:///nowhere");
                    let _ = self.heard.send(Heard::Symbols(searched));
                    return if nowhere {
                        Err(Failure {
                            code: jfl_protocol::rpc::ErrorCode::NotInWorktree,
                            message: "no worktree there".to_owned(),
                        })
                    } else {
                        Ok(Answer::Symbols(no_symbols()))
                    };
                }
                Ask::Definition(at) => Heard::Definition(at.line, at.col),
                Ask::References(asked) => Heard::References(asked.at.line, asked.at.whole),
                _ => {
                    return Err(Failure {
                        code: jfl_protocol::rpc::ErrorCode::MethodNotFound,
                        message: "the stand-in answers definitions, references and symbols only"
                            .to_owned(),
                    });
                }
            };
            let _ = self.heard.send(heard);
            self.answers
                .lock()
                .unwrap()
                .recv()
                .unwrap()
                .map(Answer::Envelope)
        }
    }

    /// The client's end of a session with a stand-in daemon.
    pub(crate) struct Client {
        to_server: PipeWriter,
        from_server: PipeReader,
        decoder: FrameDecoder,
        pending: Vec<u8>,
        /// Messages read while waiting for another id's answer.
        stash: Vec<Value>,
        pub(crate) heard: Receiver<Heard>,
        pub(crate) answers: SyncSender<Result<WireEnvelope, Failure>>,
        server: JoinHandle<Ended>,
    }

    impl Client {
        pub(crate) fn start() -> Self {
            let (to_server, server_in) = pipe();
            let (server_out, from_server) = pipe();
            let (heard_tx, heard) = sync_channel(64);
            let (answers, answers_rx) = sync_channel(64);
            let (items, queue) = sync_channel(LINK_QUEUE);
            thread::spawn(move || {
                let mut daemon = StandIn {
                    heard: heard_tx,
                    answers: Arc::new(Mutex::new(answers_rx)),
                };
                link(&queue, &mut daemon);
            });
            let session = Session::new(items, Arc::new(AtomicU8::new(0)), "0.0.0");
            let server =
                thread::spawn(move || serve(server_in, server_out, session, &Config::default()));
            let mut client = Self {
                to_server,
                from_server,
                decoder: FrameDecoder::new(1 << 20),
                pending: Vec::new(),
                stash: Vec::new(),
                heard,
                answers,
                server,
            };
            client.send(
                &json!({"jsonrpc": "2.0", "id": "init", "method": "initialize",
                "params": {"capabilities": {}, "rootUri": "file:///w"}}),
            );
            client.answer(&json!("init"));
            client
        }

        pub(crate) fn send(&mut self, message: &Value) {
            let body = message.to_string();
            let frame = format!("Content-Length: {}\r\n\r\n{body}", body.len());
            self.to_server.write_all(frame.as_bytes()).unwrap();
        }

        pub(crate) fn definition(&mut self, id: u32, line: u32, character: u32) {
            self.send(&json!({"jsonrpc": "2.0", "id": id, "method": "textDocument/definition",
                "params": {"textDocument": {"uri": MAIN}, "position": {"line": line, "character": character}}}));
        }

        pub(crate) fn references(&mut self, id: u32, line: u32) {
            self.send(&json!({"jsonrpc": "2.0", "id": id, "method": "textDocument/references",
                "params": {"textDocument": {"uri": MAIN}, "position": {"line": line, "character": 0},
                    "context": {"includeDeclaration": false}}}));
        }

        pub(crate) fn cancel(&mut self, id: u32) {
            self.send(
                &json!({"jsonrpc": "2.0", "method": "$/cancelRequest", "params": {"id": id}}),
            );
        }

        pub(crate) fn notify(&mut self, method: &str, params: Value) {
            self.send(&json!({"jsonrpc": "2.0", "method": method, "params": params}));
        }

        /// Sends `shutdown` under `id` and waits for its answer: the session's main loop answers it
        /// in order, so every message sent before it has been applied once it comes. Answers to
        /// other requests may come before or after it (the pool answers in any order): they are
        /// kept for [`Client::answer`].
        pub(crate) fn barrier(&mut self, id: &str) {
            self.send(&json!({"jsonrpc": "2.0", "id": id, "method": "shutdown"}));
            self.answer(&json!(id));
        }

        /// The answer to request `id`, whenever it came; others read meanwhile are kept.
        pub(crate) fn answer(&mut self, id: &Value) -> Value {
            if let Some(at) = self.stash.iter().position(|m| &m["id"] == id) {
                return self.stash.remove(at);
            }
            loop {
                let next = self.recv();
                if &next["id"] == id {
                    return next;
                }
                self.stash.push(next);
            }
        }

        /// Every message read but not taken by [`Client::answer`].
        pub(crate) fn unclaimed(&self) -> &[Value] {
            &self.stash
        }

        fn recv(&mut self) -> Value {
            loop {
                while !self.pending.is_empty() {
                    let progress = self.decoder.feed(&self.pending).unwrap();
                    self.pending.drain(..progress.consumed);
                    if let Some(body) = progress.frame {
                        return serde_json::from_slice(&body).unwrap();
                    }
                }
                let mut chunk = [0_u8; 4096];
                let n = self.from_server.read(&mut chunk).unwrap();
                assert!(n > 0, "the server's output ended");
                self.pending.extend_from_slice(&chunk[..n]);
            }
        }

        pub(crate) fn finish(self) -> Ended {
            drop(self.to_server);
            drop(self.answers);
            self.server.join().unwrap()
        }
    }

    /// A search that found nothing.
    fn no_symbols() -> jfl_protocol::messages::SymbolsResult {
        serde_json::from_value(json!({
            "schema_version": {"major": 1, "minor": 0},
            "position_encoding": "utf-16",
            "view": {"worktree": "file:///w", "head": null, "generation": 1},
            "symbols": [],
            "complete": true,
            "incomplete_because": []
        }))
        .unwrap()
    }

    pub(crate) fn envelope() -> WireEnvelope {
        serde_json::from_value(json!({
            "schema_version": {"major": 1, "minor": 0},
            "position_encoding": "utf-16",
            "query": null,
            "view": {"worktree": "file:///w", "head": null, "generation": 1},
            "target": {"symbol": "demo.Greeter#wave()", "status": "exact"},
            "exact": [{"uri": "file:///w/src/Greeter.java", "range": [3, 16, 3, 20]}],
            "possible": [],
            "complete": true,
            "incomplete_because": [],
            "freshness": {"synced_at": null, "pending_events": 0}
        }))
        .unwrap()
    }
}

use given::{Client, Heard, MAIN, envelope};
use jfl_composition::daemon::lsp::Failure;
use jfl_protocol::rpc::ErrorCode;
use serde_json::json;

#[test]
fn should_answer_request_cancelled_when_the_cancel_comes_before_the_daemon_answers() {
    // given: the daemon has the request and has not answered
    let mut client = Client::start();
    client.definition(7, 1, 2);
    assert_eq!(client.heard.recv().unwrap(), Heard::Definition(1, 2));

    // when: the cancel is applied (the barrier proves it) before the daemon answers
    client.cancel(7);
    client.barrier("after-cancel");
    client.answers.send(Ok(envelope())).unwrap();
    let answer = client.answer(&json!(7));

    // then: cancelled, whenever it was answered relative to the barrier, and only once
    assert_eq!(answer["error"]["code"], -32800, "{answer}");
    client.barrier("after-answer");
    assert!(client.unclaimed().is_empty(), "{:?}", client.unclaimed());
    client.finish();
}

#[test]
fn should_keep_the_result_when_the_cancel_comes_after_the_answer() {
    // given
    let mut client = Client::start();
    client.definition(8, 1, 2);
    assert_eq!(client.heard.recv().unwrap(), Heard::Definition(1, 2));
    client.answers.send(Ok(envelope())).unwrap();
    let answer = client.answer(&json!(8));

    // when
    client.cancel(8);
    client.barrier("after-cancel");

    // then: the result stands, and the cancel brought no second answer
    assert_eq!(
        answer["result"],
        json!([{"uri": "file:///w/src/Greeter.java", "range": {"start": {"line": 3, "character": 16}, "end": {"line": 3, "character": 20}}}])
    );
    assert!(client.unclaimed().is_empty(), "{:?}", client.unclaimed());
    client.finish();
}

#[test]
fn should_answer_at_once_and_never_ask_the_daemon_when_a_queued_request_is_cancelled() {
    // given: the link is busy with request 1, request 2 waits behind it
    let mut client = Client::start();
    client.definition(1, 0, 0);
    assert_eq!(client.heard.recv().unwrap(), Heard::Definition(0, 0));
    client.definition(2, 5, 5);

    // when: request 2 is cancelled; request 1 is still unanswered
    client.cancel(2);
    let cancelled = client.answer(&json!(2));
    client.answers.send(Ok(envelope())).unwrap();
    let first = client.answer(&json!(1));

    // then: 2 is answered before the daemon frees the link, and the daemon never hears of it
    assert_eq!(cancelled["error"]["code"], -32800, "{cancelled}");
    assert!(first["result"].is_array(), "{first}");
    client.notify(
        "textDocument/didClose",
        json!({"textDocument": {"uri": MAIN}}),
    );
    client.barrier("after-close");
    assert_eq!(client.heard.recv().unwrap(), Heard::Close(MAIN.to_owned()));
    client.finish();
}

/// The daemon's refusal of a list whose files are not all indexed.
#[cfg(test)]
fn indexing() -> Result<jfl_protocol::WireEnvelope, Failure> {
    Err(Failure {
        code: ErrorCode::Indexing,
        message: "still being indexed".to_owned(),
    })
}

#[test]
fn should_ask_again_and_let_others_by_when_the_daemon_is_still_indexing() {
    // given: references refused twice, and a definition that comes while they are asked again
    let mut client = Client::start();
    client.references(1, 7);
    let first = client.heard.recv().unwrap();
    client.answers.send(indexing()).unwrap();
    let second = client.heard.recv().unwrap();
    client.definition(2, 3, 5);
    client.barrier("asked");

    // when
    client.answers.send(indexing()).unwrap();
    let third = client.heard.recv().unwrap();
    client.answers.send(Ok(envelope())).unwrap();
    let definition = client.answer(&json!(2));
    let fourth = client.heard.recv().unwrap();
    client.answers.send(Ok(envelope())).unwrap();
    let references = client.answer(&json!(1));

    // then: the definition went before the third time, and the client saw no refusal
    let asked = Heard::References(7, true);
    assert_eq!(
        [first, second, third, fourth],
        [asked.clone(), asked.clone(), Heard::Definition(3, 5), asked]
    );
    assert!(definition["result"].is_array(), "{definition}");
    assert_eq!(references["result"][0]["range"]["start"]["line"], 3);
    client.finish();
}

#[test]
fn should_answer_a_definition_after_one_list_when_many_lists_wait() {
    // given: 25 lists, more than the session has threads and its pool has room for, the first refused
    let mut client = Client::start();
    client.references(0, 0);
    let first = client.heard.recv().unwrap();
    for id in 1..25 {
        client.references(id, id);
    }
    client.definition(100, 3, 5);
    client.barrier("asked");

    // when: the list with the daemon is refused, and what comes next is answered
    client.answers.send(indexing()).unwrap();
    let second = client.heard.recv().unwrap();
    client.answers.send(Ok(envelope())).unwrap();
    let definition = client.answer(&json!(100));
    let mut asked = Vec::new();
    for _ in 0..25 {
        asked.push(client.heard.recv().unwrap());
        client.answers.send(Ok(envelope())).unwrap();
    }
    let answers: Vec<bool> = (0..25)
        .map(|id| client.answer(&json!(id))["result"].is_array())
        .collect();

    // then: the definition waited for one list alone; then each list not asked for yet had its turn before
    // the one refused, and each was answered
    assert_eq!(first, Heard::References(0, true));
    assert_eq!(second, Heard::Definition(3, 5));
    assert!(definition["result"].is_array(), "{definition}");
    let lines = (1..25).chain([0]);
    let want: Vec<Heard> = lines.map(|line| Heard::References(line, true)).collect();
    assert_eq!(asked, want);
    assert_eq!(answers, [true; 25]);
    client.finish();
}

#[test]
fn should_answer_a_definition_after_one_list_when_many_lists_wait_on_a_settled_view() {
    // given: 25 lists, none of which the daemon refuses
    let mut client = Client::start();
    client.references(0, 0);
    let first = client.heard.recv().unwrap();
    for id in 1..25 {
        client.references(id, id);
    }
    client.definition(100, 3, 5);
    client.barrier("asked");

    // when: the list with the daemon is answered
    client.answers.send(Ok(envelope())).unwrap();
    let second = client.heard.recv().unwrap();
    for _ in 0..25 {
        client.answers.send(Ok(envelope())).unwrap();
    }
    let definition = client.answer(&json!(100));
    let answers: Vec<bool> = (0..25)
        .map(|id| client.answer(&json!(id))["result"].is_array())
        .collect();

    // then
    assert_eq!(first, Heard::References(0, true));
    assert_eq!(second, Heard::Definition(3, 5));
    assert!(definition["result"].is_array(), "{definition}");
    assert_eq!(answers, [true; 25]);
    client.finish();
}

#[test]
fn should_say_to_search_the_text_at_once_when_asking_again_would_not_help() {
    // given
    let mut client = Client::start();
    client.references(1, 7);
    assert_eq!(client.heard.recv().unwrap(), Heard::References(7, true));

    // when
    let refusal = Failure {
        code: ErrorCode::NoList,
        message: "too many files".to_owned(),
    };
    client.answers.send(Err(refusal)).unwrap();
    let answer = client.answer(&json!(1));

    // then: asked once
    assert_eq!(answer["error"]["code"], -32803, "{answer}");
    assert_eq!(
        answer["error"]["message"],
        "too many files. No partial list is sent: search the text for the name"
    );
    client.barrier("after");
    assert!(client.heard.try_recv().is_err());
    client.finish();
}

#[test]
fn should_answer_content_modified_when_the_document_changes_while_a_list_is_waited_for() {
    // given: references on an open document, refused once
    let mut client = Client::start();
    client.notify(
        "textDocument/didOpen",
        json!({"textDocument": {"uri": MAIN, "languageId": "java", "version": 1, "text": "class A {}\n"}}),
    );
    assert!(matches!(client.heard.recv().unwrap(), Heard::Open(..)));
    client.references(1, 0);
    assert_eq!(client.heard.recv().unwrap(), Heard::References(0, true));
    client.answers.send(indexing()).unwrap();
    assert_eq!(client.heard.recv().unwrap(), Heard::References(0, true));

    // when: the document changes before the second refusal
    client.notify(
        "textDocument/didChange",
        json!({"textDocument": {"uri": MAIN, "version": 2}, "contentChanges": [{"text": "\nclass A {}\n"}]}),
    );
    client.barrier("changed");
    client.answers.send(indexing()).unwrap();
    let answer = client.answer(&json!(1));

    // then: the old position is not asked about in the new text
    assert_eq!(answer["error"]["code"], -32801, "{answer}");
    assert!(matches!(client.heard.recv().unwrap(), Heard::Change(..)));
    client.finish();
}

#[test]
fn should_search_the_worktree_of_the_document_last_asked_about_when_symbols_are_asked() {
    // given: a session rooted at `/w`, with documents of a worktree below it, and one in none
    let mut client = Client::start();
    let nested = "file:///w/.claude/worktrees/n/src/N.java";
    let open = |uri: &str| json!({"textDocument": {"uri": uri, "languageId": "java", "version": 1, "text": "class N {}\n"}});
    let mut searched = Vec::new();
    let mut search = |client: &mut Client, id: u32| {
        client.send(
            &json!({"jsonrpc": "2.0", "id": id, "method": "workspace/symbol", "params": {"query": "N"}}),
        );
        assert_eq!(client.answer(&json!(id))["result"], json!([]));
        searched.push(client.heard.try_iter().last().unwrap());
    };

    // when: symbols are asked before any document, after one is opened, after one is asked about, after
    // one changes, and after one in no worktree is opened
    search(&mut client, 1);
    client.notify("textDocument/didOpen", open(nested));
    search(&mut client, 2);
    client.references(3, 0);
    client.answers.send(Ok(envelope())).unwrap();
    client.answer(&json!(3));
    search(&mut client, 4);
    client.notify(
        "textDocument/didChange",
        json!({"textDocument": {"uri": nested, "version": 2}, "contentChanges": [{"text": ""}]}),
    );
    search(&mut client, 5);
    client.notify("textDocument/didOpen", open("file:///nowhere/X.java"));
    search(&mut client, 6);

    // then
    let below = "file:///w/.claude/worktrees/n/src";
    let want = ["file:///w", below, "file:///w/src", below, "file:///w"];
    assert_eq!(searched, want.map(|dir| Heard::Symbols(dir.to_owned())));
    client.finish();
}

#[test]
fn should_search_the_root_at_once_when_the_last_document_is_in_no_worktree_and_a_list_waits() {
    // given: a list with the daemon, and then symbols asked from a document in no worktree
    let mut client = Client::start();
    client.references(1, 7);
    let first = client.heard.recv().unwrap();
    client.notify(
        "textDocument/didOpen",
        json!({"textDocument": {"uri": "file:///nowhere/X.java", "languageId": "java", "version": 1, "text": ""}}),
    );
    client.send(
        &json!({"jsonrpc": "2.0", "id": 2, "method": "workspace/symbol", "params": {"query": "N"}}),
    );
    client.barrier("asked");

    // when: the list is refused, and asked for again
    client.answers.send(indexing()).unwrap();
    let symbols = client.answer(&json!(2));
    client.answers.send(Ok(envelope())).unwrap();
    client.answer(&json!(1));

    // then: the list had no turn between the two searches
    assert_eq!(symbols["result"], json!([]));
    let mut asked = vec![first];
    asked.extend(
        client
            .heard
            .try_iter()
            .filter(|h| matches!(h, Heard::Symbols(_) | Heard::References(..))),
    );
    let list = || Heard::References(7, true);
    let searched = |dir: &str| Heard::Symbols(dir.to_owned());
    let want = [
        list(),
        searched("file:///nowhere"),
        searched("file:///w"),
        list(),
    ];
    assert_eq!(asked, want);
    client.finish();
}

#[test]
fn should_send_the_whole_text_with_its_version_when_the_client_changes_a_document_by_ranges() {
    // given
    let mut client = Client::start();
    client.notify(
        "textDocument/didOpen",
        json!({"textDocument": {"uri": MAIN, "languageId": "java", "version": 1, "text": "class 😀A {}\n"}}),
    );

    // when: ranges in UTF-16 units, applied in order
    client.notify(
        "textDocument/didChange",
        json!({"textDocument": {"uri": MAIN, "version": 2}, "contentChanges": [
            {"range": {"start": {"line": 0, "character": 8}, "end": {"line": 0, "character": 9}}, "text": "B"},
            {"range": {"start": {"line": 1, "character": 0}, "end": {"line": 1, "character": 0}}, "text": "// end\n"}
        ]}),
    );
    client.definition(3, 0, 99);
    let asked = [
        client.heard.recv().unwrap(),
        client.heard.recv().unwrap(),
        client.heard.recv().unwrap(),
    ];
    client
        .answers
        .send(Err(Failure {
            code: jfl_protocol::rpc::ErrorCode::NoSymbol,
            message: "none".to_owned(),
        }))
        .unwrap();
    let answer = client.answer(&json!(3));

    // then: the daemon got the whole texts and the column as sent, past the line's end (only the
    // daemon knows which text answers, so it clamps), and no symbol is LSP's null
    assert_eq!(
        asked,
        [
            Heard::Open(MAIN.to_owned(), 1, "class 😀A {}\n".to_owned()),
            Heard::Change(MAIN.to_owned(), 2, "class 😀B {}\n// end\n".to_owned()),
            Heard::Definition(0, 99),
        ]
    );
    assert_eq!(answer, json!({"jsonrpc": "2.0", "id": 3, "result": null}));
    client.finish();
}

#[test]
fn should_answer_content_modified_without_asking_when_a_change_does_not_fit_or_goes_back() {
    for (version, range) in [
        // a range past the text
        (
            2,
            json!({"start": {"line": 9, "character": 0}, "end": {"line": 9, "character": 0}}),
        ),
        // a version that does not increase
        (
            1,
            json!({"start": {"line": 0, "character": 0}, "end": {"line": 0, "character": 0}}),
        ),
    ] {
        // given
        let mut client = Client::start();
        client.notify(
            "textDocument/didOpen",
            json!({"textDocument": {"uri": MAIN, "languageId": "java", "version": 1, "text": "class A {}\n"}}),
        );
        assert!(matches!(client.heard.recv().unwrap(), Heard::Open(..)));

        // when
        client.notify(
            "textDocument/didChange",
            json!({"textDocument": {"uri": MAIN, "version": version},
                "contentChanges": [{"range": range, "text": "x"}]}),
        );
        client.definition(4, 0, 6);
        let answer = client.answer(&json!(4));

        // then: the daemon's overlay is dropped and the request never reaches it
        assert_eq!(client.heard.recv().unwrap(), Heard::Close(MAIN.to_owned()));
        assert_eq!(answer["error"]["code"], -32801, "{answer}");
        client.barrier("after");
        assert!(client.heard.try_recv().is_err());
        client.finish();
    }
}

#[test]
fn should_answer_request_failed_when_an_older_daemon_lacks_the_method() {
    // given: a daemon that knows no `jfl/documentSymbols` (an older build still running)
    let mut client = Client::start();

    // when
    client.send(
        &json!({"jsonrpc": "2.0", "id": 4, "method": "textDocument/documentSymbol",
        "params": {"textDocument": {"uri": MAIN}}}),
    );
    let answer = client.answer(&json!(4));

    // then: RequestFailed naming what works today, never MethodNotFound for a method initialize
    // offered
    assert_eq!(answer["error"]["code"], -32803, "{answer}");
    assert_eq!(
        answer["error"]["message"],
        jfl_composition::daemon::lsp::OLDER_DAEMON,
        "{answer}"
    );
    assert!(!jfl_composition::daemon::lsp::OLDER_DAEMON.contains("daemon stop"));
    client.finish();
}
