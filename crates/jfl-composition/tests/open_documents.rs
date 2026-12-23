//! Seeded sessions of `jfl lsp` whose documents a shell changes behind the client's back (ver §7.5):
//! the client opens a file when it first asks about it, says its own edits and never a shell's, as
//! Claude Code does. The oracle is the last writer's text: where that is the disk's, each answer names
//! what stands at the position there; where it is the client's and the disk has another, the request is
//! refused as `ContentModified`.
//!
//! The change fuzzer (ver §7.4) asks the daemon itself and opens nothing, so whatever the session does
//! to a question with its own copy of a document is searched for here alone.
//!
//! Fixed seeds run in `check`; `just fuzz-documents` runs more. A failure prints its steps, both texts
//! and the command that takes the same steps again.

#[cfg(test)]
mod session {
    use std::collections::BTreeSet;
    use std::path::{Path, PathBuf};
    use std::time::{Duration, SystemTime};

    use jfl_testkit::fixtures::ScratchDir;
    use jfl_testkit::fixtures::git::Repo;
    use jfl_testkit::lsp_transcript::Live;
    use jfl_testkit::poll::wait_until;
    use serde_json::{Value, json};

    /// Only a session or a daemon that is stuck reaches it.
    const DEADLINE: Duration = Duration::from_secs(30);

    /// A worktree and a state directory, whose daemon is stopped when this is dropped.
    pub(crate) struct World {
        scratch: ScratchDir,
        root: PathBuf,
    }

    impl World {
        pub(crate) fn new() -> Self {
            let scratch = ScratchDir::new(&std::env::temp_dir(), "jfl-od").unwrap();
            let root = std::fs::canonicalize(scratch.path()).unwrap().join("wt");
            Repo::init(&root, &[("Other.java", b"class Other {}\n")]).unwrap();
            Self { scratch, root }
        }

        fn state(&self) -> PathBuf {
            self.scratch.path().join("state")
        }
    }

    impl Drop for World {
        fn drop(&mut self) {
            let _stopped = jfl_composition::daemon::stop_running(&self.state(), DEADLINE);
        }
    }

    /// `SplitMix64`: a seed's steps are the same on every machine.
    pub(crate) struct Rng(pub(crate) u64);

    impl Rng {
        fn below(&mut self, n: usize) -> usize {
            self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            let z = usize::try_from((z ^ (z >> 31)) >> 1).unwrap();
            z.checked_rem(n).unwrap()
        }
    }

    /// The files, each with names of its own (the class's letter first), of several lengths: a column
    /// moved to a line's end then falls on another name, on none, or stays.
    const CLASSES: [&str; 3] = ["A", "B", "C"];
    const NAMES: [&str; 5] = ["", "x", "xy", "wide", "widerThanThat"];

    /// A class whose methods are each declared once and call each other, some to a line, below a few
    /// lines of nothing.
    fn text(rng: &mut Rng, class: usize) -> String {
        let letter = CLASSES[class].to_lowercase();
        let mut left: Vec<String> = NAMES.iter().map(|n| format!("{letter}{n}")).collect();
        let all = left.clone();
        let mut out = String::new();
        for _ in 0..rng.below(4) {
            out.push_str(["\n", "//\n", "// a longer line of nothing\n"][rng.below(3)]);
        }
        out.push_str(&format!("class {} {{", CLASSES[class]));
        while !left.is_empty() {
            let name = left.swap_remove(rng.below(left.len()));
            let called = &all[rng.below(all.len())];
            out.push_str(["\n", " ", "\n\n  "][rng.below(3)]);
            match rng.below(3) {
                0 => out.push_str(&format!("void {name}() {{ {called}(); }}")),
                _ => out.push_str(&format!("void {name}() {{}}")),
            }
        }
        out.push_str("\n}\n");
        out
    }

    /// A name's place: line, first column, the column after it.
    pub(crate) type Site = (usize, usize, usize);

    /// Every method name in `text`, with whether it is declared there.
    fn sites(text: &str) -> Vec<(String, Site, bool)> {
        let mut found = Vec::new();
        for (line, content) in text.lines().enumerate() {
            for (at, _) in content.match_indices("()") {
                let start = content[..at]
                    .rfind(' ')
                    .map_or(0, |space| space.saturating_add(1));
                let declared = content[..start].ends_with("void ");
                found.push((content[start..at].to_owned(), (line, start, at), declared));
            }
        }
        found
    }

    /// What is done before a question.
    #[derive(Debug, Clone, Copy)]
    enum Step {
        /// Nothing.
        Ask,
        /// Another text written by a shell; the client says nothing.
        Shell,
        /// A line added on top, or the first one taken away, by a shell.
        ShellLine,
        /// The client's own edit: written, then said.
        Edit,
        /// Said and not written.
        Type,
        /// Closed; the next question opens it again.
        Close,
        /// Another file of an older time moved into its place by a shell.
        ShellMove,
        /// Opened again, then written by a shell before any question.
        OpenThenShell,
        /// The daemon killed.
        Kill,
    }

    const STEPS: [Step; 11] = [
        Step::Ask,
        Step::Shell,
        Step::Shell,
        Step::ShellLine,
        Step::ShellLine,
        Step::Edit,
        Step::Type,
        Step::Close,
        Step::ShellMove,
        Step::OpenThenShell,
        Step::Kill,
    ];

    #[derive(Debug, Default)]
    pub(crate) struct Tally {
        /// Answers held to the disk's text, those of documents whose open text is an older one, and
        /// refusals.
        pub(crate) right: usize,
        pub(crate) behind: usize,
        pub(crate) refused: usize,
    }

    /// One file, as the disk and the client have it.
    #[derive(Debug, Clone, Default)]
    struct File {
        disk: String,
        open: Option<(i32, String)>,
        /// The client's text was said after the disk's was written.
        typed: bool,
    }

    pub(crate) struct Session {
        lsp: Live,
        root: PathBuf,
        state: PathBuf,
        files: Vec<File>,
        id: u32,
        done: Vec<String>,
        pub(crate) tally: Tally,
    }

    impl Session {
        pub(crate) fn start(world: &World, rng: &mut Rng) -> Self {
            let state = world.state();
            let state = state.to_str().unwrap();
            let args = ["lsp", "--state-dir", state, "--idle-timeout", "60"];
            let path = std::env::var_os("PATH").unwrap_or_default();
            let lsp = Live::start(
                Path::new(env!("CARGO_BIN_EXE_jfl-composition-test-daemon")),
                &args,
                &[("PATH", path.as_os_str())],
                &world.scratch.path().join("live"),
            )
            .unwrap();
            let mut session = Self {
                lsp,
                root: world.root.join("open"),
                state: world.state(),
                files: vec![File::default(); CLASSES.len()],
                id: 0,
                done: Vec::new(),
                tally: Tally::default(),
            };
            std::fs::create_dir_all(&session.root).unwrap();
            for class in 0..CLASSES.len() {
                let text = text(rng, class);
                session.write(class, text);
            }
            let all = json!({"capabilities": {}, "initializationOptions": {"referencesLimit": 0}});
            session.call("initialize", &all);
            session
        }

        fn path(&self, class: usize) -> PathBuf {
            self.root.join(format!("{}.java", CLASSES[class]))
        }

        fn uri(&self, class: usize) -> String {
            format!("file://{}", self.path(class).display())
        }

        fn say(&mut self, method: &str, params: &Value) {
            self.lsp
                .send(&json!({"jsonrpc": "2.0", "method": method, "params": params}))
                .unwrap();
        }

        fn call(&mut self, method: &str, params: &Value) -> Value {
            self.id = self.id.saturating_add(1);
            let id = self.id;
            self.lsp
                .send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}))
                .unwrap();
            loop {
                let message = self.lsp.next(DEADLINE).unwrap();
                if message["id"] == id {
                    return message;
                }
            }
        }

        /// Writes the file so that its time is a new one: two writes within a tick of the file
        /// system's clock are one to whoever compares times.
        fn write(&mut self, class: usize, text: String) {
            let path = self.path(class);
            let time =
                |path: &Path| -> Option<SystemTime> { path.metadata().ok()?.modified().ok() };
            let before = time(&path);
            wait_until(DEADLINE, "a new modification time", || {
                std::fs::write(&path, &text).unwrap();
                time(&path) != before
            })
            .unwrap();
            self.files[class].disk = text;
            self.files[class].typed = false;
        }

        /// `mv` of a file last written up to a day ago.
        fn move_into_place(&mut self, rng: &mut Rng, class: usize, text: String) {
            let from = self.root.join("moved.txt");
            std::fs::write(&from, &text).unwrap();
            let age = Duration::from_millis(u64::try_from(rng.below(86_400_000)).unwrap());
            let file = std::fs::File::options().write(true).open(&from).unwrap();
            file.set_modified(SystemTime::now().checked_sub(age).unwrap())
                .unwrap();
            std::fs::rename(&from, self.path(class)).unwrap();
            self.files[class].disk = text;
            self.files[class].typed = false;
        }

        fn close(&mut self, class: usize) {
            if self.files[class].open.take().is_some() {
                let params = json!({"textDocument": {"uri": self.uri(class)}});
                self.say("textDocument/didClose", &params);
                self.files[class].typed = false;
            }
        }

        fn kill(&mut self) {
            let running = || jfl_composition::daemon::running_pid(&self.state, DEADLINE);
            if let Some(pid) = running() {
                assert!(jfl_testkit::signal::send(pid, "KILL"));
                wait_until(DEADLINE, "the killed daemon to be gone", || {
                    running().is_none()
                })
                .unwrap();
            }
        }

        fn tell(&mut self, class: usize, text: String) {
            let version = self.files[class]
                .open
                .as_ref()
                .map(|(version, _)| version.saturating_add(1));
            let mut document = json!({"uri": self.uri(class), "languageId": "java",
                "version": version.unwrap_or(1)});
            if version.is_some() {
                let changes = json!([{"text": &text}]);
                let params = json!({"textDocument": document, "contentChanges": changes});
                self.say("textDocument/didChange", &params);
            } else {
                document["text"] = json!(&text);
                self.say("textDocument/didOpen", &json!({"textDocument": document}));
            }
            self.files[class].typed = text != self.files[class].disk;
            self.files[class].open = Some((version.unwrap_or(1), text));
        }

        /// One step and one question about its file.
        pub(crate) fn step(&mut self, rng: &mut Rng) -> Result<(), String> {
            let class = rng.below(CLASSES.len());
            let step = STEPS[rng.below(STEPS.len())];
            self.done.push(format!("{step:?} {}", CLASSES[class]));
            match step {
                Step::Ask => {}
                Step::Shell => {
                    let text = text(rng, class);
                    self.write(class, text);
                }
                Step::ShellLine => {
                    let disk = &self.files[class].disk;
                    let text = match disk.split_once('\n') {
                        Some((first, rest)) if !first.contains("class") && rng.below(2) == 0 => {
                            rest.to_owned()
                        }
                        _ => format!("{}{disk}", ["\n", "// one\n"][rng.below(2)]),
                    };
                    self.write(class, text);
                }
                Step::Edit => {
                    let text = text(rng, class);
                    self.write(class, text.clone());
                    if self.files[class].open.is_some() {
                        self.tell(class, text);
                    }
                }
                Step::Type => {
                    let text = text(rng, class);
                    if self.files[class].open.is_some() {
                        self.tell(class, text);
                    }
                }
                Step::Close => self.close(class),
                Step::ShellMove => {
                    let text = text(rng, class);
                    self.move_into_place(rng, class, text);
                }
                Step::OpenThenShell => {
                    self.close(class);
                    self.tell(class, self.files[class].disk.clone());
                    // The session's own refusal: it has read the message before the write.
                    let refused = self.call("jfl/none", &json!({}));
                    assert_eq!(refused["error"]["code"], -32601, "{refused}");
                    let text = text(rng, class);
                    self.write(class, text);
                }
                Step::Kill => self.kill(),
            }
            if self.files[class].open.is_none() {
                self.tell(class, self.files[class].disk.clone());
            }
            self.ask(rng, class)
        }

        /// Asks at a name, or at a line of nothing, of the disk's text.
        fn ask(&mut self, rng: &mut Rng, class: usize) -> Result<(), String> {
            let file = self.files[class].clone();
            let sites = sites(&file.disk);
            let empty = file.disk.lines().position(str::is_empty);
            let (name, line, column) = match empty {
                Some(line) if rng.below(6) == 0 => (None, line, rng.below(20)),
                _ => {
                    let (name, (line, start, end), _) = &sites[rng.below(sites.len())];
                    (
                        Some(name),
                        *line,
                        rng.below(end.saturating_sub(*start)).saturating_add(*start),
                    )
                }
            };
            let of = |declared: bool| -> BTreeSet<Site> {
                let named = sites.iter().filter(|(n, ..)| Some(n) == name);
                named
                    .filter(|(_, _, is)| *is || !declared)
                    .map(|(_, site, _)| *site)
                    .collect()
            };
            let method = ["definition", "references", "hover"][rng.below(3)];
            let mut params = json!({"textDocument": {"uri": self.uri(class)},
                "position": {"line": line, "character": column}});
            if method == "references" {
                params["context"] = json!({"includeDeclaration": true});
            }
            self.done
                .push(format!("  {method} {name:?} at {line}:{column}"));
            let answer = self.call(&format!("textDocument/{method}"), &params);
            let result = &answer["result"];
            let right = match (file.typed, name) {
                (true, _) => answer["error"]["code"] == -32801,
                (false, None) => answer.get("error").is_none() && result.is_null(),
                (false, Some(name)) => match method {
                    "hover" => hover_is_right(result, name, of(false).len()),
                    _ => self.places(result) == Some((class, of(method == "definition"))),
                },
            };
            if !right {
                let open = file.open.map(|(_, text)| text).unwrap_or_default();
                let done = self.done.join("\n");
                let disk = file.disk;
                return Err(format!(
                    "{answer}\nthe steps:\n{done}\nthe disk:\n{disk}\nthe client's:\n{open}"
                ));
            }
            if file.typed {
                self.tally.refused = self.tally.refused.saturating_add(1);
            } else {
                self.tally.right = self.tally.right.saturating_add(1);
            }
            let behind = file.open.is_some_and(|(_, text)| text != file.disk);
            if behind && !file.typed {
                self.tally.behind = self.tally.behind.saturating_add(1);
            }
            Ok(())
        }

        /// The one file `result` lists places in, and the places.
        fn places(&self, result: &Value) -> Option<(usize, BTreeSet<Site>)> {
            let list = result.as_array()?;
            let uri = list.first()?["uri"].as_str()?;
            let class = (0..CLASSES.len()).find(|&class| self.uri(class) == uri)?;
            let number = |at: &Value| usize::try_from(at.as_u64()?).ok();
            let mut found = BTreeSet::new();
            for one in list {
                let (start, end) = (&one["range"]["start"], &one["range"]["end"]);
                let site = (
                    number(&start["line"])?,
                    number(&start["character"])?,
                    number(&end["character"])?,
                );
                if one["uri"] != uri || !found.insert(site) {
                    return None;
                }
            }
            Some((class, found))
        }
    }

    /// Whether the hover describes `name`, and counts its `places` but the declaration when it says
    /// that the counts are complete.
    fn hover_is_right(result: &Value, name: &str, places: usize) -> bool {
        let text = result["contents"]["value"].as_str().unwrap_or_default();
        let Some((_, counts)) = text.split_once("references: ") else {
            // A call's hover counts nothing.
            return text.contains(&format!("void {name}()"));
        };
        let line = counts.lines().next().unwrap_or_default();
        let numbers = line
            .split([' ', ','])
            .filter_map(|w| w.parse::<usize>().ok());
        let whole = line.contains(", complete");
        text.contains(&format!("void {name}()"))
            && (!whole || numbers.take(2).sum::<usize>().saturating_add(1) == places)
    }
}

#[cfg(test)]
mod daemon_or_jvm {
    use super::session::{Rng, Session, Tally, World};

    fn run(seed: u64, steps: usize) -> Result<Tally, String> {
        let world = World::new();
        let mut rng = Rng(seed);
        let mut session = Session::start(&world, &mut rng);
        for step in 1..=steps {
            session
                .step(&mut rng)
                .map_err(|e| format!("just fuzz-documents {seed} 1 {step}\n{e}"))?;
        }
        Ok(session.tally)
    }

    #[test]
    fn should_answer_from_the_last_written_text_when_a_shell_changes_open_documents() {
        // given
        let seeds = [1, 2, 3];
        // when
        let ran = seeds.map(|seed| run(seed, 80).unwrap_or_else(|e| panic!("{e}")));
        // then: each kind of answer was there to hold
        for tally in ran {
            assert!(tally.right > tally.behind, "{tally:?}");
            assert!(tally.behind > 0 && tally.refused > 0, "{tally:?}");
        }
    }

    /// `just fuzz-documents`: the seeds and steps it names.
    #[cfg(feature = "long-fuzz")]
    #[test]
    fn should_answer_from_the_last_written_text_when_a_recipe_names_the_seeds() {
        // given
        let number = |name: &str| -> u64 {
            let given = std::env::var(name).unwrap_or_else(|_| panic!("no {name}"));
            given.parse().unwrap()
        };
        let (from, seeds) = (number("JFL_FUZZ_FROM"), number("JFL_FUZZ_SEEDS"));
        let steps = usize::try_from(number("JFL_FUZZ_STEPS")).unwrap();
        assert!(seeds > 0 && steps > 0, "nothing to run");
        // when
        let mut failed = Vec::new();
        for seed in from..from.saturating_add(seeds) {
            match run(seed, steps) {
                Ok(tally) => println!("seed {seed}: {tally:?}"),
                Err(failure) => {
                    println!("{failure}");
                    failed.push(seed);
                }
            }
        }
        // then
        assert!(failed.is_empty(), "failed: {failed:?}");
    }
}
