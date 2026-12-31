//! M1's gate (plan §10.1, LSP-06) over a real daemon, through both carriers at once: `jfl lsp`'s
//! session over stdio and the daemon's protocol, which carries the envelope LSP cannot
//! (plan §2.5). `doc/eval/m1.md` maps each gate item to its test.
//!
//! **What each carrier is held to.** An envelope that says `complete=true` holds exactly the
//! truth on the disk, at every ask, the first one after an edit included (ADR 0014). An LSP list
//! has no place for `complete`: it may miss a site while the envelope would say so (LSP-09), so a
//! list is only ever wrong for a while, and becomes right with no `jfl/sync`.
//!
//! The truth is read off the disk by text: every fixture spells each name asked about only where
//! Java binds it to the declaration asked about.

#[cfg(test)]
mod given {
    use std::collections::BTreeSet;
    use std::ffi::OsString;
    use std::path::{Path, PathBuf};
    use std::time::Duration;

    use jfl_adapter_ipc::{SocketPath, StateDir};
    use jfl_composition::daemon::ProcessLauncher;
    use jfl_composition::daemon::proxy::{Budget, Proxy};
    use jfl_domain::{FileUri, PositionEncoding};
    use jfl_protocol::envelope::{WireEnvelope, WireRange};
    use jfl_protocol::messages::{
        ClientKind, Definition, Implementations, PositionParams, References, ReferencesParams,
        Symbols, SymbolsParams, SymbolsResult,
    };
    use jfl_protocol::rpc::Outcome;
    use jfl_protocol::{DocumentUri, Method};
    use jfl_testkit::fixtures::{ScratchDir, files_under};
    use jfl_testkit::lsp_transcript::Live;
    use serde_json::{Value, json};

    /// The test binary: `jfl lsp` and `jfl daemon`, the entries `jfl` calls.
    const PROGRAM: &str = env!("CARGO_BIN_EXE_jfl-composition-test-daemon");

    /// How long one answer, or a wait for the index to catch up, may take; only a stuck daemon
    /// reaches it.
    pub(crate) const BOUND: Duration = Duration::from_secs(30);

    /// A file's URI and a range: start line and column, end line and column.
    pub(crate) type Place = (String, u32, u32, u32, u32);

    /// A scratch directory and the state directory of the one daemon every client of the test
    /// shares, stopped when dropped.
    pub(crate) struct World {
        scratch: ScratchDir,
        root: PathBuf,
    }

    impl World {
        pub(crate) fn new() -> Self {
            let scratch = ScratchDir::new(&std::env::temp_dir(), "jfl-m1").unwrap();
            let root = std::fs::canonicalize(scratch.path()).unwrap();
            Self { scratch, root }
        }

        pub(crate) fn path(&self, name: &str) -> PathBuf {
            self.root.join(name)
        }

        fn state(&self) -> PathBuf {
            self.scratch.path().join("s")
        }

        /// A client of the daemon's protocol.
        pub(crate) fn protocol(&self, name: &str) -> Protocol {
            let state = StateDir::open(&self.state()).unwrap();
            let socket = SocketPath::of_state(&state).unwrap();
            let launcher = ProcessLauncher::new(Path::new(PROGRAM), state.clone())
                .with_idle(Duration::from_secs(60));
            let budget = Budget {
                reply: Duration::from_secs(20),
                spawn: Duration::from_secs(20),
            };
            Protocol(Proxy::new(
                name,
                ClientKind::Cli,
                state,
                socket,
                launcher,
                budget,
            ))
        }

        /// A `jfl lsp` session rooted at `root`, its references whole (`referencesLimit` 0).
        pub(crate) fn lsp(&self, name: &str, root: &Path) -> Lsp {
            let state = self.state().to_string_lossy().into_owned();
            let path = std::env::var_os("PATH").unwrap_or_else(|| OsString::from("/usr/bin:/bin"));
            let live = Live::start(
                Path::new(PROGRAM),
                &["lsp", "--state-dir", &state, "--idle-timeout", "60"],
                &[("PATH", path.as_os_str())],
                &self.root.join(format!("lsp-{name}")),
            )
            .unwrap();
            let mut lsp = Lsp { live, id: 0 };
            lsp.request(
                "initialize",
                &json!({"capabilities": {}, "rootUri": uri(root).as_str(),
                    "initializationOptions": {"referencesMode": "superset", "referencesLimit": 0}}),
            )
            .unwrap();
            lsp
        }
    }

    impl Drop for World {
        fn drop(&mut self) {
            let _stopped =
                jfl_composition::daemon::stop_running(&self.state(), Duration::from_secs(10));
        }
    }

    pub(crate) fn uri(path: &Path) -> DocumentUri {
        DocumentUri::from(FileUri::from_path(&path.to_string_lossy()).unwrap())
    }

    pub(crate) fn place(uri: &DocumentUri, WireRange(range): WireRange) -> Place {
        (
            uri.as_str().to_owned(),
            range.start().line(),
            range.start().column(),
            range.end().line(),
            range.end().column(),
        )
    }

    /// `exact`, then `possible`.
    pub(crate) fn places(envelope: &WireEnvelope) -> Vec<Place> {
        let exact = envelope
            .exact
            .iter()
            .map(|l| place(&l.location.uri, l.location.range));
        let possible = envelope.possible.iter().map(|p| place(&p.uri, p.range));
        exact.chain(possible).collect()
    }

    pub(crate) fn set(places: &[Place]) -> BTreeSet<Place> {
        places.iter().cloned().collect()
    }

    /// The daemon's protocol: every answer with its envelope.
    pub(crate) struct Protocol(Proxy<ProcessLauncher>);

    impl Protocol {
        fn call<M: Method>(&mut self, params: M::Params) -> M::Result {
            match self.0.call::<M>(params, BOUND).unwrap().outcome {
                Outcome::Result(result) => result,
                Outcome::Error(e) => panic!("{} refused: {e:?}", M::NAME),
            }
        }

        pub(crate) fn definition(&mut self, at: PositionParams) -> WireEnvelope {
            self.call::<Definition>(at)
        }

        pub(crate) fn references(&mut self, at: PositionParams) -> WireEnvelope {
            self.call::<References>(ReferencesParams {
                at,
                exact_only: false,
                include_declaration: false,
                proximity: false,
            })
        }

        pub(crate) fn implementations(&mut self, at: PositionParams) -> WireEnvelope {
            self.call::<Implementations>(at)
        }

        pub(crate) fn symbols(
            &mut self,
            worktree: &Path,
            query: &str,
            limit: Option<u32>,
        ) -> SymbolsResult {
            self.call::<Symbols>(SymbolsParams {
                worktree: uri(worktree),
                query: query.to_owned(),
                kind: None,
                limit,
                position_encoding: PositionEncoding::Utf16,
                whole: false,
            })
        }
    }

    /// A `jfl lsp` session.
    pub(crate) struct Lsp {
        live: Live,
        id: u64,
    }

    impl Lsp {
        /// `method`'s result, or its error; notifications in between are skipped.
        pub(crate) fn request(&mut self, method: &str, params: &Value) -> Result<Value, Value> {
            self.id = self.id.saturating_add(1);
            self.live
                .send(&json!({"jsonrpc": "2.0", "id": self.id, "method": method, "params": params}))
                .unwrap();
            loop {
                let message = self.live.next(BOUND).unwrap();
                if message["id"] == json!(self.id) {
                    return match message.get("error") {
                        Some(error) => Err(error.clone()),
                        None => Ok(message["result"].clone()),
                    };
                }
            }
        }

        /// `method`'s list; none for `null` (a definition not resolved). An error is no answer:
        /// it fails the test, never reads as an empty list.
        fn list(&mut self, method: &str, params: &Value) -> Vec<Value> {
            match self.request(method, params) {
                Ok(Value::Array(all)) => all,
                Ok(Value::Null) => Vec::new(),
                other => panic!("{method} {params}: {other:?}"),
            }
        }

        /// The locations `method` answers at `at`, in order.
        pub(crate) fn locations(&mut self, method: &str, at: &PositionParams) -> Vec<Place> {
            self.list(
                method,
                &json!({"textDocument": {"uri": at.uri.as_str()},
                    "position": {"line": at.line, "character": at.col},
                    "context": {"includeDeclaration": false}}),
            )
            .iter()
            .map(location)
            .collect()
        }

        pub(crate) fn symbols(&mut self, query: &str) -> Vec<Place> {
            self.list("workspace/symbol", &json!({"query": query}))
                .iter()
                .map(|symbol| location(&symbol["location"]))
                .collect()
        }
    }

    fn location(value: &Value) -> Place {
        let at = |end: &str, axis: &str| {
            u32::try_from(value["range"][end][axis].as_u64().unwrap()).unwrap()
        };
        (
            value["uri"].as_str().unwrap().to_owned(),
            at("start", "line"),
            at("start", "character"),
            at("end", "line"),
            at("end", "character"),
        )
    }

    /// Every whole-word `name` in the ASCII Java sources under `dir`.
    pub(crate) fn words(dir: &Path, name: &str) -> BTreeSet<Place> {
        let word = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_');
        let mut out = BTreeSet::new();
        for (file, bytes) in files_under(dir).unwrap() {
            if !file.ends_with(".java") {
                continue;
            }
            let text = String::from_utf8(bytes).unwrap();
            assert!(text.is_ascii(), "{file}");
            for (n, line) in text.lines().enumerate() {
                for (at, _) in line.match_indices(name) {
                    let end = at.saturating_add(name.len());
                    if word(line[..at].chars().next_back()) || word(line[end..].chars().next()) {
                        continue;
                    }
                    let number = |n: usize| u32::try_from(n).unwrap();
                    out.insert((
                        uri(&dir.join(&file)).as_str().to_owned(),
                        number(n),
                        number(at),
                        number(n),
                        number(end),
                    ));
                }
            }
        }
        out
    }

    /// The position of the first `needle` in `file`, `skip` columns in.
    pub(crate) fn at(file: &Path, needle: &str, skip: usize) -> PositionParams {
        let text = std::fs::read_to_string(file).unwrap();
        let (line, column) = text
            .lines()
            .enumerate()
            .find_map(|(n, line)| line.find(needle).map(|c| (n, c.saturating_add(skip))))
            .unwrap_or_else(|| panic!("no {needle} in {}", file.display()));
        PositionParams {
            uri: uri(file),
            line: u32::try_from(line).unwrap(),
            col: u32::try_from(column).unwrap(),
            position_encoding: PositionEncoding::Utf16,
            clamp: false,
            whole: false,
        }
    }
}

/// The checks every test makes, and the worktrees they are made on.
#[cfg(test)]
mod checks {
    use std::collections::BTreeSet;
    use std::path::{Path, PathBuf};

    use super::given::{BOUND, Lsp, Place, Protocol, World, at, place, places, set, uri, words};
    use jfl_protocol::envelope::WireEnvelope;
    use jfl_testkit::checkout::manifest_dir;
    use jfl_testkit::fixtures::files_under;
    use jfl_testkit::fixtures::git::Repo;
    use jfl_testkit::poll::wait_until;
    use serde_json::{Value, json};

    /// What one envelope is against the truth on the disk.
    #[derive(Debug, PartialEq, Eq)]
    pub(crate) enum Verdict {
        /// The truth, and `complete=true`.
        Right,
        /// `complete=false`: the answer promises nothing it lacks.
        Incomplete,
        /// `complete=true` and not the truth: ADR 0014 broken.
        Wrong,
    }

    pub(crate) fn verdict(
        found: &BTreeSet<Place>,
        complete: bool,
        truth: &BTreeSet<Place>,
    ) -> Verdict {
        match (complete, found == truth) {
            (false, _) => Verdict::Incomplete,
            (true, true) => Verdict::Right,
            (true, false) => Verdict::Wrong,
        }
    }

    /// Asks until the envelope is complete, and fails at the first complete one that is not `truth`.
    pub(crate) fn settle(
        what: &str,
        truth: &BTreeSet<Place>,
        mut ask: impl FnMut() -> WireEnvelope,
    ) {
        let mut reasons = Vec::new();
        let waited = wait_until(BOUND, what, || {
            let envelope = ask();
            reasons = envelope.completeness.incomplete_because().to_vec();
            let found = set(&places(&envelope));
            let verdict = verdict(&found, envelope.completeness.complete(), truth);
            assert_ne!(
                verdict,
                Verdict::Wrong,
                "{what}: complete=true with {found:#?}, the disk has {truth:#?}"
            );
            verdict == Verdict::Right
        });
        assert!(waited.is_ok(), "{what}: never complete: {reasons:?}");
    }

    /// Asks `jfl lsp` until its list is `truth`, with no repeated location.
    pub(crate) fn settle_lsp(
        what: &str,
        truth: &BTreeSet<Place>,
        mut ask: impl FnMut() -> Vec<Place>,
    ) {
        let mut last = Vec::new();
        let waited = wait_until(BOUND, what, || {
            last = ask();
            assert_eq!(set(&last).len(), last.len(), "{what}: repeated in {last:?}");
            set(&last) == *truth
        });
        assert!(waited.is_ok(), "{what}: {last:#?} is not {truth:#?}");
    }

    /// The repository's root.
    pub(crate) fn repository() -> PathBuf {
        manifest_dir(env!("CARGO_MANIFEST_DIR"), std::env::current_dir()).join("../..")
    }

    /// A git copy at `to` of the fixture tree `from`.
    pub(crate) fn copy(from: &Path, to: &Path) -> Repo {
        let files = files_under(from).unwrap();
        let borrowed: Vec<(&str, &[u8])> = files
            .iter()
            .map(|(path, bytes)| (path.as_str(), bytes.as_slice()))
            .collect();
        Repo::init(to, &borrowed).unwrap()
    }

    /// A golden no daemon can be made to give: its deadline passes on a scripted clock.
    pub(crate) const SCRIPTED: [&str; 1] = ["def.deadline.json"];

    /// What the daemon proves that a golden's canned indexer, which has no syntax trees, holds as
    /// `possible`: the golden, the locations that move to `exact` (file under `com/acme/`, 0-based
    /// line and column of the start), the definition's target (a golden definition has none), and
    /// whether the answer is complete. Each is javac's binding too: `tests/definitions` holds every
    /// `exact` of this project to javac's.
    type Proof = (
        &'static str,
        &'static [(&'static str, u32, u32)],
        Option<&'static str>,
        bool,
    );

    #[rustfmt::skip]
    const PROVED: [Proof; 20] = [
        ("def.inherited-method.json", &[("billing/Billing.java", 32, 26)],
            Some("com.acme.billing.Billing#standard()"), true),
        ("def.probe.field-beside-patterns.json", &[("probe/Patterns.java", 6, 8)],
            Some("com.acme.probe.Patterns#count"), true),
        ("def.probe.inherited-across-packages.json", &[("billing/Billing.java", 32, 26)],
            Some("com.acme.billing.Billing#standard()"), true),
        ("def.probe.interface-static-not-inherited.json", &[("probe/Host2.java", 4, 16)],
            Some("com.acme.probe.Host2#tool()"), true),
        ("def.probe.package-private-not-inherited.json", &[("shop/Retry.java", 6, 8)],
            Some("com.acme.shop.Retry#retries()"), true),
        ("def.probe.private-not-inherited.json", &[("probe/Host.java", 4, 9)],
            Some("com.acme.probe.Host#helper()"), true),
        ("def.probe2.inherited-member-type-over-own-name.json", &[("probe2/SelfBase.java", 4, 17)],
            Some("com.acme.probe2.SelfBase$Self"), true),
        ("def.same-package-supertype.json", &[("billing/Billing.java", 36, 8)],
            Some("com.acme.billing.Billing#retries()"), true),
        ("def.static-call.json", &[("billing/Billing.java", 32, 26)],
            Some("com.acme.billing.Billing#standard()"), true),
        ("impls.gate.class-across-packages.json",
            &[("billing/PremiumBilling.java", 5, 13), ("shop/Discount.java", 5, 6), ("shop/Retry.java", 10, 10)],
            None, true),
        ("impls.gate.class.json", &[("refs/Audit.java", 3, 6), ("refs/Audit.java", 10, 6)], None, true),
        ("refs.field.text-block-and-comment.json",
            &[("refs/Clerk.java", 26, 14), ("refs/Tally.java", 12, 8), ("refs/Tally.java", 18, 8)], None, true),
        ("refs.gate.class.json",
            &[("refs/Audit.java", 3, 20), ("refs/Audit.java", 10, 19), ("refs/Audit.java", 14, 13),
                ("refs/Clerk.java", 9, 18), ("refs/Clerk.java", 24, 17)], None, true),
        ("refs.gate.constructor.json", &[("refs/Clerk.java", 9, 36)], None, true),
        ("refs.gate.private-field.json",
            &[("refs/Tally.java", 19, 8), ("refs/Tally.java", 34, 15)], None, true),
        ("refs.gate.private-method.json", &[("billing/Billing.java", 13, 8)], None, true),
        ("refs.gate.static-method.json",
            &[("shop/Checkout.java", 11, 15), ("shop/Discount.java", 7, 15), ("shop/Shop.java", 10, 44)], None, true),
        ("refs.kotlin-caller.json",
            &[("refs/Clerk.java", 13, 14), ("refs/Tally.java", 24, 8), ("refs/Tally.java", 25, 13),
                ("refs/Tally.java", 40, 12)],
            None, false),
        ("refs.method.comments-and-strings.json",
            &[("refs/Clerk.java", 13, 14), ("refs/Tally.java", 24, 8), ("refs/Tally.java", 25, 13),
                ("refs/Tally.java", 40, 12)],
            None, true),
        // Asked at a call behind a field, which names its method once the field's type is proved.
        ("refs.gate.unproved-use.json",
            &[("refs/Clerk.java", 13, 14), ("refs/Tally.java", 24, 8), ("refs/Tally.java", 25, 13),
                ("refs/Tally.java", 40, 12)],
            Some("com.acme.refs.Tally#post(int)"), true),
    ];

    /// Definitions the daemon proves to be none of the golden's candidates: a name in a type's header, which the
    /// scope rules of the text read in its body. The golden, the file under `com/acme/`, the name's range and the
    /// target. Javac's bindings too.
    #[rustfmt::skip]
    const CORRECTED: [(&str, &str, [u32; 4], &str); 2] = [
        ("def.probe2.header-annotation.json", "probe2/Marker.java", [3, 11, 3, 17], "com.acme.probe2.Marker"),
        ("def.probe2.header-extends.json", "probe2/HBase.java", [3, 6, 3, 11], "com.acme.probe2.HBase"),
    ];

    /// Candidates of a golden that the daemon proves to be another declaration's, and says so: the golden, the file
    /// under `com/acme/`, and the 0-based line and column of the start. `this.cents` is the field, not the
    /// method; `new Tally(1)` is of the constructor, not of the class.
    #[rustfmt::skip]
    const ANOTHERS: [(&str, &str, u32, u32); 2] = [
        ("refs.gate.class.json", "refs/Clerk.java", 9, 36),
        ("refs.kotlin-caller-of-final.json", "money/Money.java", 8, 13),
    ];

    /// Candidates of a golden that the daemon would prove, were it known that no later JDK gives `Record` a member of the
    /// name (PREC-26): the golden, the file under `com/acme/`, and the 0-based line and column of the start.
    #[rustfmt::skip]
    const LIKELY: [(&str, &str, u32, u32); 3] = [
        ("refs.gate.enum-constant.json", "refs/Entry.java", 9, 30),
        ("refs.gate.enum.json", "refs/Entry.java", 9, 25),
        ("refs.gate.record-component.json", "refs/Entry.java", 5, 27),
    ];

    /// Whether `hit` starts there, in the file under `com/acme/`.
    fn starts_at(hit: &Value, file: &str, line: u32, column: u32) -> bool {
        let uri = hit["uri"].as_str().unwrap();
        uri.ends_with(&format!("/com/acme/{file}"))
            && hit["range"][0] == line
            && hit["range"][1] == column
    }

    /// The parts of an answer that are its own, not its run's (`view`, `freshness`, `query`).
    pub(crate) fn promised(answer: &Value) -> Value {
        [
            "target",
            "exact",
            "possible",
            "symbols",
            "complete",
            "incomplete_because",
        ]
        .iter()
        .map(|key| answer[*key].clone())
        .collect()
    }

    /// Candidates of a golden that go when its target is proved, as in [`ANOTHERS`]: `tally.post(amount, amount)` is
    /// never a call of `post(int)`.
    #[rustfmt::skip]
    const GONE: [(&str, &str, u32, u32); 1] = [("refs.gate.unproved-use.json", "refs/Clerk.java", 14, 14)];

    /// Definitions behind a value whose type the daemon knows and whose member it does not (PREC-13): the golden, and the
    /// candidate that is no member of that type, as above. Two overloads of `billing.charge` take its arguments.
    #[rustfmt::skip]
    const OF_A_VALUE: [(&str, &str, u32, u32); 1] = [("def.receiver-unknown.json", "shop/Cart.java", 14, 17)];

    /// The answer a real daemon owes for the golden `name`: the golden itself, but for the
    /// [`PROVED`], [`CORRECTED`], [`ANOTHERS`], [`LIKELY`], [`OF_A_VALUE`] and [`GONE`] locations.
    pub(crate) fn owed(name: &str, golden: &Value) -> Value {
        let mut owed = golden.clone();
        if let Some((_, file, range, symbol)) = CORRECTED.iter().find(|c| c.0 == name) {
            let asked = golden["query"]["uri"].as_str().unwrap();
            let (root, _) = asked.split_once("/com/acme/").unwrap();
            owed["exact"] = json!([{"uri": format!("{root}/com/acme/{file}"), "range": range}]);
            owed["possible"] = json!([]);
            owed["target"] = json!({"symbol": symbol, "status": "exact"});
            owed["incomplete_because"] = json!([]);
            owed["complete"] = json!(true);
            return owed;
        }
        for (_, file, line, column) in ANOTHERS.iter().filter(|a| a.0 == name) {
            let hits = owed["possible"].as_array_mut().unwrap();
            let hit = hits.iter_mut().find(|h| starts_at(h, file, *line, *column));
            hit.unwrap()["why"] =
                json!("matched by name (the syntax-tree resolver binds it to another declaration)");
        }
        for (_, file, line, column) in LIKELY.iter().filter(|a| a.0 == name) {
            let hits = owed["possible"].as_array_mut().unwrap();
            let hit = hits.iter_mut().find(|h| starts_at(h, file, *line, *column));
            let hit = hit.unwrap();
            hit["reason"] = json!("build_unconfirmed");
            hit["why"] = json!(
                "the build has not confirmed it (members of `Enum` and `Record` in the JDKs so far)"
            );
        }
        for (_, file, line, column) in OF_A_VALUE.iter().filter(|a| a.0 == name) {
            let hits = owed["possible"].as_array_mut().unwrap();
            let at = hits.iter().position(|h| starts_at(h, file, *line, *column));
            hits.remove(at.unwrap());
            for hit in hits {
                hit["reason"] = json!("overload_not_proved");
                hit["why"] = json!("overload not proved (of the type before it)");
            }
        }
        let Some((_, proved, target, complete)) = PROVED.iter().find(|p| p.0 == name) else {
            return owed;
        };
        for (_, file, line, column) in GONE.iter().filter(|a| a.0 == name) {
            let hits = owed["possible"].as_array_mut().unwrap();
            let at = hits.iter().position(|h| starts_at(h, file, *line, *column));
            hits.remove(at.unwrap());
        }
        let (moved, left): (Vec<Value>, Vec<Value>) = owed["possible"]
            .as_array()
            .unwrap()
            .iter()
            .cloned()
            .partition(|hit| {
                proved
                    .iter()
                    .any(|(file, line, column)| starts_at(hit, file, *line, *column))
            });
        assert_eq!(
            moved.len(),
            proved.len(),
            "{name}: a proof names no candidate"
        );
        assert_eq!(golden["exact"], json!([]), "{name}");
        owed["exact"] = moved
            .iter()
            .map(|hit| json!({"uri": hit["uri"], "range": hit["range"]}))
            .collect();
        owed["possible"] = Value::Array(left);
        if let Some(symbol) = target {
            owed["target"] = json!({"symbol": symbol, "status": "exact"});
            owed["incomplete_because"] = json!([]);
        }
        owed["complete"] = json!(complete);
        owed
    }

    /// What `jfl lsp` sends for `envelope` (plan §2.5): of a definition the proved, else a proved owner's
    /// overloads, else at most five candidates of which none only shares the name (ADR 0045), else nothing.
    /// The rule is written out here, not asked of the code that applies it.
    pub(crate) fn mapped(op: &str, envelope: &Value) -> Vec<Place> {
        let envelope: WireEnvelope = serde_json::from_value(envelope.clone()).unwrap();
        if op != "def" {
            return places(&envelope);
        }
        let ambiguous = envelope
            .target
            .as_ref()
            .is_some_and(|t| t.status == jfl_protocol::envelope::WireTargetStatus::Ambiguous);
        let by_name = ["receiver_type_unknown", "method_reference"];
        let likely = envelope.target.is_none()
            && envelope.possible.len() <= 5
            && envelope
                .possible
                .iter()
                .all(|hit| !by_name.contains(&hit.reason.as_str()));
        if !envelope.exact.is_empty() || !(ambiguous || likely) {
            return envelope
                .exact
                .iter()
                .map(|l| place(&l.location.uri, l.location.range))
                .collect();
        }
        places(&envelope)
    }

    /// The multi-module fixture's modules, each with the package its probe goes in.
    pub(crate) const MODULES: [(&str, &str); 3] = [
        ("ledger-core", "core"),
        ("ledger-api", "api"),
        ("ledger-app", "app"),
    ];

    /// A declaration of `ledger-core` every module may use: its file, where its name is declared, the
    /// name, and an expression that uses it.
    pub(crate) const TARGETS: [(&str, &str, &str, &str); 6] = [
        ("Money", "record Money(", "Money", "(Money) x"),
        ("Money", "Money negate()", "negate", "((Money) x).negate()"),
        ("Money", "Money zero(", "zero", "Money.zero(null)"),
        ("Currency", "    EUR", "EUR", "Currency.EUR"),
        (
            "Account",
            "Money balance()",
            "balance",
            "((Account) x).balance()",
        ),
        (
            "Ledger",
            "Account open(",
            "open",
            "((Ledger) x).open(null, null)",
        ),
    ];

    pub(crate) const DOOR: &str = "src/p/Door.java";
    pub(crate) const LATCH: &str = "src/p/Latch.java";
    pub(crate) const VISITOR: &str = "src/q/Visitor.java";
    pub(crate) const LATCH_TEXT: &str = "package p;\n\npublic interface Latch {}\n";
    pub(crate) const BAR: &str = "src/p/Bar.java";
    pub(crate) const BAR_TEXT: &str = "package p;\n\npublic class Bar implements Latch {}\n";

    pub(crate) fn door(lines: usize) -> String {
        let shift = "// shifted\n".repeat(lines);
        format!("package p;\n\n{shift}public class Door {{\n    public void knock() {{}}\n}}\n")
    }

    /// A caller of `Door.knock` `calls` times.
    pub(crate) fn visitor(class: &str, calls: usize) -> String {
        let calls = "        door.knock();\n".repeat(calls);
        format!(
            "package q;\n\nimport p.Door;\n\nclass {class} {{\n    void visit(Door door) {{\n{calls}    }}\n}}\n"
        )
    }

    /// The declaration of `name` in `file`.
    pub(crate) fn declared(file: &Path, name: &str) -> BTreeSet<Place> {
        let at = at(file, name, 0);
        let end = at.col.saturating_add(u32::try_from(name.len()).unwrap());
        BTreeSet::from([(at.uri.as_str().to_owned(), at.line, at.col, at.line, end)])
    }

    /// The calls of `knock` under `root`'s own sources.
    pub(crate) fn knocks(root: &Path) -> BTreeSet<Place> {
        let own = declared(&root.join(DOOR), "knock");
        words(&root.join("src"), "knock")
            .difference(&own)
            .cloned()
            .collect()
    }

    /// `found`, every one of its files a source of the worktree at `root`.
    fn own(root: &Path, found: Vec<Place>) -> Vec<Place> {
        let sources = format!("{}/", uri(&root.join("src")).as_str());
        for (file, ..) in &found {
            assert!(
                file.starts_with(&sources),
                "{file} is not of {}",
                root.display()
            );
        }
        found
    }

    /// [`own`], of every location of an envelope.
    fn own_envelope(root: &Path, envelope: WireEnvelope) -> WireEnvelope {
        own(root, places(&envelope));
        envelope
    }

    /// Asks everything of the worktree at `root` through both carriers, each answer checked against
    /// that worktree's own files. No answer, partial ones included, may name a file outside its sources.
    pub(crate) fn check_view(
        name: &str,
        root: &Path,
        protocol: &mut Protocol,
        lsp: &mut Lsp,
        only: &str,
    ) {
        let what = |question: &str| format!("{name}: {question}");
        let use_of_door = at(&root.join(VISITOR), "(Door", 1);
        let knock = at(&root.join(DOOR), "knock", 0);
        let latch = at(&root.join(LATCH), "Latch", 0);
        let door = declared(&root.join(DOOR), "Door");
        let mut latches = declared(&root.join(BAR), "Bar");
        if !only.is_empty() {
            latches.extend(declared(&root.join(format!("src/p/{only}.java")), only));
        }
        settle(&what("definition"), &door, || {
            own_envelope(root, protocol.definition(use_of_door.clone()))
        });
        settle(&what("references"), &knocks(root), || {
            own_envelope(root, protocol.references(knock.clone()))
        });
        settle(&what("implementations"), &latches, || {
            own_envelope(root, protocol.implementations(latch.clone()))
        });
        settle_lsp(&what("LSP definition"), &door, || {
            own(root, lsp.locations("textDocument/definition", &use_of_door))
        });
        settle_lsp(&what("LSP references"), &knocks(root), || {
            own(root, lsp.locations("textDocument/references", &knock))
        });
        settle_lsp(&what("LSP implementation"), &latches, || {
            own(root, lsp.locations("textDocument/implementation", &latch))
        });
        settle_lsp(&what("LSP workspace symbol"), &door, || {
            own(root, lsp.symbols("Door"))
        });
        // Every other worktree's own class is a class this one does not have.
        let bolts = if only.is_empty() {
            BTreeSet::new()
        } else {
            declared(&root.join(format!("src/p/{only}.java")), only)
        };
        settle_lsp(&what("LSP workspace symbol of its own"), &bolts, || {
            own(root, lsp.symbols("Bolt"))
        });
    }

    /// `lib.Bell`, whose `ring` [`ringer`]'s files call.
    pub(crate) const BELL: &str = "lib/lib/Bell.java";
    pub(crate) const BELL_TEXT: &str =
        "package lib;\n\npublic class Bell {\n    public void ring() {}\n}\n";

    /// A class that declares `knob` and calls `Bell.ring` in it, or, with `mute`, does neither: an
    /// answer never names such a file, so a stale one is not caught by its text being read again.
    pub(crate) fn ringer(class: &str, mute: bool) -> String {
        if mute {
            return format!("class {class} {{}}\n");
        }
        format!("class {class} {{\n    void knob(lib.Bell bell) {{ bell.ring(); }}\n}}\n")
    }

    /// Asks the workspace's symbols and a reference right after each change of one worktree.
    pub(crate) struct RightAfter<'a> {
        pub(crate) name: &'a str,
        pub(crate) root: &'a Path,
        pub(crate) protocol: &'a mut Protocol,
        /// Which of the two met the last change.
        pub(crate) symbols_first: bool,
    }

    /// The files of [`Links::repo`] an answer names.
    pub(crate) const LINKABLE: [&str; 4] = ["src/A.java", "src/S.java", "a/d/F.java", "a/G.java"];

    /// Files outside every worktree, each with a text to find, and links to them.
    pub(crate) struct Links<'w> {
        world: &'w World,
        outside: PathBuf,
    }

    impl<'w> Links<'w> {
        pub(crate) fn new(world: &'w World) -> Self {
            let outside = world.path("outside");
            for (file, class) in [("d/F.java", "F"), ("a/d/F.java", "F"), ("G.java", "G")] {
                let file = outside.join(file);
                std::fs::create_dir_all(file.parent().unwrap()).unwrap();
                std::fs::write(file, ringer(class, false)).unwrap();
            }
            Self { world, outside }
        }

        /// A worktree of [`LINKABLE`], all tracked and `a/` ignored.
        pub(crate) fn repo(&self, name: &str) -> Repo {
            let first = [(".gitignore", &b"a/\n"[..]), (BELL, BELL_TEXT.as_bytes())];
            let repo = Repo::init(&self.world.path(name), &first).unwrap();
            for file in LINKABLE {
                Self::write(&repo, file);
            }
            repo.git(&["add", "--all", "--force"]).unwrap();
            repo
        }

        fn write(repo: &Repo, file: &str) {
            let class = file.rsplit('/').next().unwrap().trim_end_matches(".java");
            repo.write(file, ringer(class, false).as_bytes()).unwrap();
        }

        /// A link to `to`, outside, in the place of what is `at`.
        pub(crate) fn put(&self, repo: &Repo, to: &str, at: &str) {
            let at = repo.root().join(at);
            if at.is_dir() {
                std::fs::remove_dir_all(&at).unwrap();
            } else {
                std::fs::remove_file(&at).unwrap();
            }
            std::os::unix::fs::symlink(self.outside.join(to), at).unwrap();
        }

        /// `file` in the place of the link `at`, which is it or a directory above it.
        pub(crate) fn real(&self, repo: &Repo, at: &str, file: &str) {
            std::fs::remove_file(repo.root().join(at)).unwrap();
            Self::write(repo, file);
        }

        /// Another text in `file`, outside.
        pub(crate) fn edit(&self, file: &str) {
            std::fs::write(self.outside.join(file), ringer("Edited", false)).unwrap();
        }
    }

    impl<'a> RightAfter<'a> {
        pub(crate) fn new(name: &'a str, root: &'a Path, protocol: &'a mut Protocol) -> Self {
            Self {
                name,
                root,
                protocol,
                symbols_first: false,
            }
        }

        /// `knob`'s declarations and `ring`'s calls at once after `what`, never complete and wrong,
        /// until each is complete and exactly those of `files`; the generation that was.
        pub(crate) fn check(&mut self, what: &str, files: &[&str]) -> u64 {
            let truth = |word: &str| -> BTreeSet<Place> {
                files
                    .iter()
                    .flat_map(|file| {
                        let path = self.root.join(file);
                        let own = uri(&path).as_str().to_owned();
                        words(path.parent().unwrap(), word)
                            .into_iter()
                            .filter(move |p| p.0 == own)
                    })
                    .collect()
            };
            let (knobs, rings) = (truth("knob"), truth("ring"));
            let ring = at(&self.root.join(BELL), "ring", 0);
            let mut generation = 0;
            let (root, protocol) = (self.root, &mut *self.protocol);
            // References first at the one change, symbols first at the next: whichever comes
            // first meets the change.
            self.symbols_first = !self.symbols_first;
            for symbols in [self.symbols_first, !self.symbols_first] {
                let what = format!("{}, {what}, symbols {symbols}", self.name);
                let truth = if symbols { &knobs } else { &rings };
                let mut last = String::new();
                let waited = wait_until(BOUND, &what, || {
                    let (found, complete) = if symbols {
                        let answer = protocol.symbols(root, "knob", None);
                        generation = answer.view.generation;
                        last = format!("{answer:?}");
                        let found = answer.symbols.iter();
                        let found = found.map(|s| place(&s.location.uri, s.location.range));
                        (found.collect(), answer.completeness.complete())
                    } else {
                        let answer = protocol.references(ring.clone());
                        last = format!("{answer:?}");
                        (set(&places(&answer)), answer.completeness.complete())
                    };
                    let verdict = verdict(&found, complete, truth);
                    assert_ne!(
                        verdict,
                        Verdict::Wrong,
                        "{what}: complete=true with {found:#?}, the disk has {truth:#?}"
                    );
                    verdict == Verdict::Right
                });
                assert!(
                    waited.is_ok(),
                    "{what}: never right: {last}\nwant {truth:#?}"
                );
            }
            generation
        }
    }
}

use std::collections::BTreeSet;
use std::sync::Barrier;

use checks::{
    BAR, BAR_TEXT, BELL, BELL_TEXT, DOOR, LATCH, LATCH_TEXT, LINKABLE, Links, MODULES, RightAfter,
    SCRIPTED, TARGETS, VISITOR, Verdict, check_view, copy, door, knocks, mapped, owed, promised,
    repository, ringer, settle, settle_lsp, verdict, visitor,
};
use given::{BOUND, Place, World, at, place, places, set, uri, words};
use jfl_adapter_git::GIT_COMPOSES_NAMES;
use jfl_application::names::nfc;
use jfl_domain::PositionEncoding;
use jfl_protocol::DocumentUri;
use jfl_protocol::messages::{PositionParams, SymbolsResult};
use jfl_testkit::fixtures::git::Repo;
use jfl_testkit::fixtures::{files_under, run};
use jfl_testkit::poll::wait_until;
use serde_json::Value;

#[test]
fn should_call_an_envelope_wrong_only_when_it_claims_complete_without_the_truth() {
    // given
    let site = |line| ("file:///a.java".to_owned(), line, 0, line, 4);
    let truth = BTreeSet::from([site(1), site(2)]);
    let short = BTreeSet::from([site(1)]);
    // when
    let verdicts = [
        verdict(&truth, true, &truth),
        verdict(&short, true, &truth),
        verdict(&short, false, &truth),
    ];
    // then
    assert_eq!(
        verdicts,
        [Verdict::Right, Verdict::Wrong, Verdict::Incomplete]
    );
}

#[test]
fn should_answer_each_golden_or_its_pinned_proof_when_its_query_is_asked_through_the_protocol_and_lsp()
 {
    // given: the fixture project the goldens were made over, in a real worktree
    let world = World::new();
    let root = world.path("m");
    copy(&repository().join("fixtures/java/projects/shop"), &root);
    let mut protocol = world.protocol("goldens");
    let mut lsp = world.lsp("goldens", &root);
    let mut goldens =
        files_under(&repository().join("crates/jfl-lang-java/tests/fixtures/queries")).unwrap();
    // Those made beside a Kotlin caller go last, since the others were made without it.
    let beside_kotlin = |name: &str| name.starts_with("refs.kotlin-caller");
    goldens.sort_by_key(|(name, _)| beside_kotlin(name));
    let mut asked = 0;
    for (name, bytes) in goldens {
        if SCRIPTED.contains(&name.as_str()) {
            continue;
        }
        if beside_kotlin(&name) {
            let caller = root.join("src/main/kotlin/com/acme/refs/Ledger.kt");
            std::fs::create_dir_all(caller.parent().unwrap()).unwrap();
            let text = "package com.acme.refs\n\nfun record(t: Tally) {\n    t.post(7)\n}\n\nfun show(m: com.acme.money.Money) = m.cents()\n\nclass Daybook : Tally()\n";
            std::fs::write(caller, text).unwrap();
        }
        let text = String::from_utf8(bytes)
            .unwrap()
            .replace("file:///w/m", uri(&root).as_str());
        let golden: Value = serde_json::from_str(&text).unwrap();
        let owed = owed(&name, &golden);
        let query = &golden["query"];
        let op = query["op"].as_str().unwrap_or("sym").to_owned();
        let position = || {
            let number = |key: &str| u32::try_from(query[key].as_u64().unwrap()).unwrap();
            PositionParams {
                uri: DocumentUri::parse(query["uri"].as_str().unwrap()).unwrap(),
                line: number("line"),
                col: number("col"),
                position_encoding: PositionEncoding::Utf16,
                clamp: false,
                whole: false,
            }
        };
        // when: asked until the view is whole (its first answers may be partial, and say so)
        let limit = (name == "sym.billing-capped.json").then_some(1);
        let mut last = Value::Null;
        let waited = wait_until(BOUND, &name, || {
            last = match op.as_str() {
                "def" => serde_json::to_value(protocol.definition(position())),
                "refs" => serde_json::to_value(protocol.references(position())),
                "impls" => serde_json::to_value(protocol.implementations(position())),
                "sym" => serde_json::to_value(protocol.symbols(&root, "Billing", limit)),
                other => panic!("{name}: no operation {other}"),
            }
            .unwrap();
            promised(&last) == promised(&owed)
        });
        // then: the envelope is its golden's, what is proved aside, and LSP carries it as plan §2.5 maps it
        assert!(waited.is_ok(), "{name}: answered {last:#}\nowed {owed:#}");
        asked += 1;
        let method = match op.as_str() {
            "def" => "textDocument/definition",
            "refs" => "textDocument/references",
            "impls" => "textDocument/implementation",
            // LSP's `workspace/symbol` names no limit: the protocol's answer alone.
            _ if limit.is_some() => continue,
            _ => {
                let symbols: SymbolsResult = serde_json::from_value(golden.clone()).unwrap();
                let truth = symbols
                    .symbols
                    .iter()
                    .map(|s| place(&s.location.uri, s.location.range))
                    .collect();
                settle_lsp(&name, &truth, || lsp.symbols("Billing"));
                continue;
            }
        };
        let truth = mapped(&op, &last);
        let mut sent = Vec::new();
        settle_lsp(&name, &set(&truth), || {
            sent = lsp.locations(method, &position());
            sent.clone()
        });
        let exact = last["exact"].as_array().unwrap().len();
        assert_eq!(
            set(&sent[..exact]),
            set(&truth[..exact]),
            "{name}: `exact` is not first"
        );
    }
    assert!(asked >= 50, "only {asked} golden cases");
}

#[test]
fn should_find_the_added_caller_or_say_incomplete_when_one_is_added_in_each_module() {
    // given
    let world = World::new();
    let root = world.path("ledger");
    let repo = copy(
        &repository().join("tools/jfl-bench/fixtures/multi-module"),
        &root,
    );
    let mut protocol = world.protocol("mutation");
    let mut lsp = world.lsp("mutation", &root);
    let core = root.join("ledger-core/src/main/java/org/example/ledger/core");
    for (file, declared, name, expression) in TARGETS {
        let decl = at(
            &core.join(format!("{file}.java")),
            declared,
            declared.find(name).unwrap(),
        );
        // The sites are the whole-word uses in the probe; the rest of the answer is what it was.
        let mut before = BTreeSet::new();
        let mut reasons = Vec::new();
        let waited = wait_until(BOUND, "the references before the probe", || {
            let envelope = protocol.references(decl.clone());
            before = set(&places(&envelope));
            reasons = envelope.completeness.incomplete_because().to_vec();
            envelope.completeness.complete()
        });
        assert!(waited.is_ok(), "{name}: never complete: {reasons:?}");
        for (module, package) in MODULES {
            let what = format!("{name} used in {module}");
            let dir = format!("{module}/src/main/java/org/example/ledger/{package}/probe");
            let probe = format!(
                "package org.example.ledger.{package}.probe;\n\n\
                 import org.example.ledger.core.{};\n\n\
                 class ProbeCaller {{\n    Object probe(Object x) {{\n        return {expression};\n    }}\n}}\n",
                if name == "zero" { "Money" } else { file }
            );
            // when: the caller is written, and nothing tells the daemon
            repo.write(&format!("{dir}/ProbeCaller.java"), probe.as_bytes())
                .unwrap();
            let added = words(&root.join(&dir), name);
            assert!(!added.is_empty(), "{what}");
            let truth: BTreeSet<Place> = before.union(&added).cloned().collect();
            // then: found, or said incomplete, at every ask from the first; and found in the end
            assert_eq!(
                verdict(&before, true, &truth),
                Verdict::Wrong,
                "the check cannot see a missed {what}"
            );
            settle(&what, &truth, || protocol.references(decl.clone()));
            settle_lsp(&what, &truth, || {
                lsp.locations("textDocument/references", &decl)
            });
            run(&root, &["rm", "-r", &dir]).unwrap();
            settle(&format!("{what}, removed"), &before, || {
                protocol.references(decl.clone())
            });
        }
    }
}

#[test]
fn should_answer_each_worktree_from_its_own_files_when_ten_are_asked_in_parallel() {
    // given: a checkout with ten agents' worktrees under `.claude/worktrees/`, each with its own
    // `Door` (moved), callers (more of them) and `Bolt<n>`; half of them committed
    let world = World::new();
    let main = Repo::init(
        &world.path("repo"),
        &[
            (DOOR, door(0).as_bytes()),
            (LATCH, LATCH_TEXT.as_bytes()),
            (BAR, BAR_TEXT.as_bytes()),
            (VISITOR, visitor("Visitor", 1).as_bytes()),
        ],
    )
    .unwrap();
    let mut views = vec![(main.clone(), String::new())];
    for n in 1..=10_usize {
        let tree = main.add_agent_worktree(&format!("agent{n}")).unwrap();
        let only = format!("Bolt{n}");
        let bolt = format!("package p;\n\npublic class {only} implements Latch {{}}\n");
        tree.write(DOOR, door(n).as_bytes()).unwrap();
        tree.write(VISITOR, visitor("Visitor", n + 1).as_bytes())
            .unwrap();
        tree.write(&format!("src/p/{only}.java"), bolt.as_bytes())
            .unwrap();
        if n % 2 == 0 {
            tree.commit_all("agent").unwrap();
        }
        views.push((tree, only));
    }

    // when: every view asked at once, by an `jfl lsp` of its own as each agent has, while each
    // agent goes on editing; then: `check_view` holds every answer to the view's own files
    // The sessions start before any thread waits at the barrier, and nothing in a thread precedes its
    // wait: one that cannot start fails the test at once, and leaves no thread waiting for it.
    let sessions: Vec<_> = views
        .iter()
        .enumerate()
        .map(|(n, (tree, _))| {
            let name = format!("view{n}");
            let lsp = world.lsp(&name, tree.root());
            (name, lsp)
        })
        .collect();
    let start = Barrier::new(views.len());
    std::thread::scope(|scope| {
        for ((n, (tree, only)), (name, mut lsp)) in views.iter().enumerate().zip(sessions) {
            let (world, start) = (&world, &start);
            scope.spawn(move || {
                start.wait();
                let mut protocol = world.protocol(&name);
                for round in 0..3 {
                    check_view(&name, tree.root(), &mut protocol, &mut lsp, only);
                    tree.write(VISITOR, visitor("Visitor", n + round + 2).as_bytes())
                        .unwrap();
                    tree.write(DOOR, door(n + round + 1).as_bytes()).unwrap();
                }
                check_view(&name, tree.root(), &mut protocol, &mut lsp, only);
            });
        }
    });

    // then: one session asked about every worktree's files binds each to its own view
    let mut protocol = world.protocol("one");
    let mut lsp = world.lsp("one", main.root());
    for (n, (tree, _)) in views.iter().enumerate() {
        let knock = at(&tree.root().join(DOOR), "knock", 0);
        let truth = knocks(tree.root());
        settle(&format!("one session, view{n}"), &truth, || {
            protocol.references(knock.clone())
        });
        settle_lsp(&format!("one LSP session, view{n}"), &truth, || {
            lsp.locations("textDocument/references", &knock)
        });
    }
}

#[test]
fn should_answer_from_the_disk_without_sync_when_shell_commands_edit_the_worktree() {
    // given: a branch `other` where every declaration moved and the callers differ
    let world = World::new();
    let repo = Repo::init(
        &world.path("repo"),
        &[
            (DOOR, door(0).as_bytes()),
            (LATCH, LATCH_TEXT.as_bytes()),
            (BAR, BAR_TEXT.as_bytes()),
            (VISITOR, visitor("Visitor", 1).as_bytes()),
            ("src/q/Extra.java", visitor("Extra", 2).as_bytes()),
        ],
    )
    .unwrap();
    repo.git(&["checkout", "--quiet", "-b", "other"]).unwrap();
    repo.write(DOOR, door(4).as_bytes()).unwrap();
    repo.write(VISITOR, visitor("Visitor", 3).as_bytes())
        .unwrap();
    repo.write("src/q/Guest.java", visitor("Guest", 1).as_bytes())
        .unwrap();
    repo.git(&["rm", "--quiet", "src/q/Extra.java"]).unwrap();
    repo.commit_all("other").unwrap();
    repo.git(&["checkout", "--quiet", "main"]).unwrap();
    let mut protocol = world.protocol("shell");
    let mut lsp = world.lsp("shell", repo.root());
    check_view("before", repo.root(), &mut protocol, &mut lsp, "");

    // `sed -i.bak`: the one spelling of `-i` GNU's and BSD's sed share.
    let twice = "s/door.knock();/door.knock(); door.knock();/";
    let moved = "s/public class Door/public final class Door/";
    let edits: [&[&str]; 9] = [
        &["sed", "-i.bak", "-e", twice, VISITOR],
        &["sed", "-i.bak", "-e", moved, DOOR],
        &["rm", "src/q/Extra.java"],
        &["git", "stash", "--quiet"],
        &["git", "stash", "pop", "--quiet"],
        &["git", "checkout", "--quiet", "--", "."],
        &["git", "checkout", "--quiet", "other"],
        &["rm", "src/q/Guest.java"],
        &["git", "checkout", "--quiet", "--force", "main"],
    ];
    for argv in edits {
        // when: the command alone; nothing tells the daemon, by `didChange` or `jfl/sync`
        let before = knocks(repo.root());
        match argv {
            ["git", rest @ ..] => repo.git(rest).map(drop),
            _ => run(repo.root(), argv),
        }
        .unwrap();
        // then
        let name = argv.join(" ");
        assert!(
            before != knocks(repo.root()) || argv.contains(&moved),
            "{name} changed no answer"
        );
        check_view(&name, repo.root(), &mut protocol, &mut lsp, "");
    }
}

#[test]
fn should_answer_with_each_change_or_say_incomplete_when_asked_right_after_it() {
    // given: a main worktree and one linked to it, each with an excluded file, a tracked file in a
    // build's output and a nested repository, which the parent's watch cannot hear
    let world = World::new();
    let main = Repo::init(
        &world.path("repo"),
        &[
            ("pom.xml", b"<project/>\n"),
            (BELL, BELL_TEXT.as_bytes()),
            ("src/A.java", ringer("A", false).as_bytes()),
            ("src/B.java", ringer("B", false).as_bytes()),
            ("src/Quiet.java", ringer("Quiet", true).as_bytes()),
            ("build/Made.java", ringer("Made", true).as_bytes()),
            ("build/More.java", ringer("More", true).as_bytes()),
        ],
    )
    .unwrap();
    let linked = main
        .add_worktree(&main.root().join(".claude/worktrees/w"), "w")
        .unwrap();
    let mut protocol = world.protocol("changes");
    let exclude = main.root().join(".git/info/exclude");
    std::fs::create_dir_all(exclude.parent().unwrap()).unwrap();
    for (name, repo) in [("main", &main), ("linked", &linked)] {
        let root = repo.root();
        let write = |path: &str, mute: bool| {
            let class = path.rsplit('/').next().unwrap().trim_end_matches(".java");
            repo.write(path, ringer(class, mute).as_bytes()).unwrap();
        };
        let remove = |path: &str| std::fs::remove_file(root.join(path)).unwrap();
        let init = |path: &str| {
            Repo::open(&root.join(path))
                .git(&["init", "--quiet"])
                .unwrap();
        };
        std::fs::write(&exclude, "hidden/\n").unwrap();
        for path in ["hidden/H.java", "sub/X.java", "dir/D.java"] {
            write(path, false);
        }
        init("sub");
        let mut after = RightAfter {
            name,
            root,
            protocol: &mut protocol,
            symbols_first: false,
        };
        let mut now = vec!["src/A.java", "src/B.java", "dir/D.java"];

        // when: nothing changed
        let opened = after.check("the open", &now);
        let again = after.check("no change", &now);

        // then: nothing is published; and each change below, asked at once, is in the answer
        assert_eq!(again, opened, "{name}");
        write("src/Quiet.java", false);
        now.push("src/Quiet.java");
        after.check("an edit", &now);
        write("new/deep/N.java", false);
        now.push("new/deep/N.java");
        after.check("a new file in new directories", &now);
        remove("src/B.java");
        now.retain(|f| *f != "src/B.java");
        after.check("a removal", &now);
        write("build/Made.java", false);
        now.push("build/Made.java");
        after.check("an edit of a tracked file in the build's output", &now);
        std::fs::write(&exclude, "").unwrap();
        now.push("hidden/H.java");
        after.check("a file excluded no more", &now);
        repo.git(&["add", "-A", "src", "new"]).unwrap();
        repo.git(&["commit", "--quiet", "-m", "more"]).unwrap();
        after.check("a commit", &now);
        std::fs::remove_dir_all(root.join("sub/.git")).unwrap();
        now.push("sub/X.java");
        after.check("a nested repository made a plain directory", &now);
        write("sub/Y.java", false);
        now.push("sub/Y.java");
        after.check("a new file in it", &now);
        init("dir");
        now.retain(|f| *f != "dir/D.java");
        after.check("a directory made a repository", &now);
        write("build/gen/Late.java", true);
        remove("pom.xml");
        after.check("a build's output with no build file", &now);
        write("build/gen/Late.java", false);
        now.push("build/gen/Late.java");
        after.check("an edit in that directory", &now);
    }
}

#[test]
fn should_answer_with_a_change_no_directory_watch_hears_or_say_incomplete_when_asked_right_after() {
    // given: each way a file or its rules can change with no event in the directories the open
    // watched; every file edited names nothing before, so no answer holds a stale text to catch
    let world = World::new();
    let repo = Repo::init(
        &world.path("repo"),
        &[
            ("pom.xml", b"<project/>\n"),
            (BELL, BELL_TEXT.as_bytes()),
            ("src/A.java", ringer("A", false).as_bytes()),
            ("src/Two.java", ringer("Two", true).as_bytes()),
            ("build/Same.java", ringer("Same", true).as_bytes()),
            ("build/Last.java", ringer("Last", true).as_bytes()),
        ],
    )
    .unwrap();
    let root = repo.root();
    let write = |path: &str, mute: bool| {
        let class = path.rsplit('/').next().unwrap().trim_end_matches(".java");
        repo.write(path, ringer(class, mute).as_bytes()).unwrap();
    };
    let remove = |path: &str| std::fs::remove_file(root.join(path)).unwrap();
    // A branch with a module, whose own rules hide what its build leaves behind.
    repo.git(&["checkout", "--quiet", "-b", "module"]).unwrap();
    repo.write("mod/.gitignore", b"/build\n").unwrap();
    repo.write("mod/pom.xml", b"<project/>\n").unwrap();
    write("mod/M.java", true);
    repo.commit_all("module").unwrap();
    write("mod/build/gen/Old.java", true);
    // A nested repository in an ignored directory.
    repo.write("trees/.gitignore", b"*\n").unwrap();
    write("trees/one/X.java", true);
    Repo::open(&root.join("trees/one"))
        .git(&["init", "--quiet"])
        .unwrap();
    // Names that lead out of the worktree.
    let outside = world.path("outside");
    std::fs::create_dir_all(outside.join("dir")).unwrap();
    std::fs::write(outside.join("rules"), "Skip.java\n").unwrap();
    std::fs::write(outside.join("L.java"), ringer("L", true)).unwrap();
    std::fs::hard_link(root.join("src/Two.java"), outside.join("Two.java")).unwrap();
    let link = |to: &str, at: &str| std::os::unix::fs::symlink(outside.join(to), root.join(at));
    write("ruled/Skip.java", false);
    link("rules", "ruled/.gitignore").unwrap();
    write("named/Skip.java", false);
    std::fs::write(outside.join("named"), "Skip.java\n").unwrap();
    std::fs::hard_link(outside.join("named"), root.join("named/.gitignore")).unwrap();
    link("L.java", "src/L.java").unwrap();
    link("dir", "linked").unwrap();
    write("dangling/Z.java", true);
    link("nowhere", "dangling/.git").unwrap();
    // Git follows a linked `info/exclude`, and no linked `.gitignore` (from 2.32).
    let exclude = repo.root().join(".git/info/exclude");
    let _ = std::fs::remove_file(&exclude);
    std::fs::create_dir_all(exclude.parent().unwrap()).unwrap();
    std::fs::write(outside.join("exclude"), "\n").unwrap();
    std::os::unix::fs::symlink(outside.join("exclude"), exclude).unwrap();
    write("excluded/Ex.java", false);
    let mut protocol = world.protocol("unheard");
    let mut after = RightAfter {
        name: "unheard",
        root,
        protocol: &mut protocol,
        symbols_first: false,
    };
    let mut now = vec!["src/A.java", "ruled/Skip.java", "excluded/Ex.java"];

    // when: nothing changed
    let opened = after.check("the open", &now);
    let again = after.check("no change", &now);

    // then: nothing is published; and each change below, asked at once, is in the answer
    assert_eq!(again, opened);
    std::fs::write(outside.join("exclude"), "excluded/\n").unwrap();
    now.pop();
    after.check("a change of the linked exclude file", &now);
    remove("ruled/.gitignore");
    repo.write("ruled/.gitignore", b"Skip.java\n").unwrap();
    now.pop();
    after.check("a linked .gitignore made real", &now);
    remove("ruled/.gitignore");
    link("rules", "ruled/.gitignore").unwrap();
    now.push("ruled/Skip.java");
    after.check("a real .gitignore made a link", &now);
    std::fs::write(outside.join("Two.java"), ringer("Two", false)).unwrap();
    now.push("src/Two.java");
    after.check("a write through a hard link outside", &now);
    std::fs::write(outside.join("named"), "Other.java\n").unwrap();
    now.push("named/Skip.java");
    after.check("a change of a .gitignore through its other name", &now);
    remove("src/L.java");
    write("src/L.java", false);
    now.push("src/L.java");
    after.check("a linked file made real", &now);
    remove("linked");
    write("linked/D.java", false);
    now.push("linked/D.java");
    after.check("a linked directory made real", &now);
    write("linked/E.java", false);
    now.push("linked/E.java");
    after.check("a new file in it", &now);

    let same = root.join("build/Same.java");
    let times = std::fs::metadata(&same).unwrap().modified().unwrap();
    std::fs::write(&same, ringer("Same", false)).unwrap();
    now.push("build/Same.java");
    after.check("a tracked output file edited", &now);
    let text = ringer("Same", false)
        .replace("ring", "rung")
        .replace("knob", "knot");
    std::fs::write(&same, text).unwrap();
    let file = std::fs::File::options().write(true).open(&same).unwrap();
    file.set_modified(times).unwrap();
    drop(file);
    now.pop();
    after.check("the same size again", &now);
    let kept = std::fs::metadata(&same).unwrap().modified().unwrap();
    let text = ringer("Same", false);
    std::fs::write(&same, text).unwrap();
    let file = std::fs::File::options().write(true).open(&same).unwrap();
    file.set_modified(kept).unwrap();
    drop(file);
    now.push("build/Same.java");
    after.check("a tracked output file of the same size and mtime", &now);

    repo.git(&["checkout", "--quiet", "main"]).unwrap();
    after.check("a branch without the module", &now);
    write("mod/build/gen/New.java", false);
    now.push("mod/build/gen/New.java");
    after.check("a new file in what its build left", &now);
    write("mod/build/gen/Old.java", false);
    now.push("mod/build/gen/Old.java");
    after.check("an edit there", &now);
    std::fs::remove_dir_all(root.join("trees/one/.git")).unwrap();
    remove("trees/.gitignore");
    after.check("a hidden repository made a plain directory", &now);
    write("trees/one/X.java", false);
    now.push("trees/one/X.java");
    after.check("an edit in the once hidden repository", &now);
}

#[test]
fn should_leave_out_what_is_behind_a_link_when_one_replaces_a_tracked_directory() {
    // given: `a/` is ignored, so the walk names nothing in it, no link either
    let world = World::new();
    let links = Links::new(&world);
    let (fresh, open) = (links.repo("fresh"), links.repo("open"));
    let mut protocol = world.protocol("links");
    links.put(&fresh, "d", "a/d");
    let without = ["src/A.java", "src/S.java", "a/G.java"];

    // when: the link is there before the view opens
    let mut after = RightAfter::new("fresh", fresh.root(), &mut protocol);
    let opened = after.check("the open", &without);

    // then: every answer is complete without it, and nothing more is published
    assert_eq!(after.check("no change", &without), opened);

    // when: it comes and goes under an open view, each answer is as the disk is
    let mut after = RightAfter::new("open", open.root(), &mut protocol);
    after.check("the open", &LINKABLE);
    links.put(&open, "d", "a/d");
    after.check("the directory made a link", &without);
    links.edit("d/F.java");
    after.check("a write behind the link", &without);
    links.real(&open, "a/d", "a/d/F.java");
    after.check("the directory real again", &LINKABLE);
    links.put(&open, "a", "a");
    after.check("the ignored one made a link", &["src/A.java", "src/S.java"]);
    links.real(&open, "a", "a/d/F.java");
    let back = ["src/A.java", "src/S.java", "a/d/F.java"];
    after.check("the ignored one real again", &back);
}

#[test]
fn should_answer_complete_without_it_when_a_tracked_file_is_a_link() {
    // given: one tracked as the link it is, one where a file was tracked, both in an ignored directory
    let world = World::new();
    let links = Links::new(&world);
    let (fresh, open) = (links.repo("fresh"), links.repo("open"));
    let mut protocol = world.protocol("links");
    links.put(&fresh, "G.java", "a/G.java");
    fresh.git(&["add", "--force", "a/G.java"]).unwrap();
    let without = ["src/A.java", "src/S.java", "a/d/F.java"];

    // when: the link is there before the view opens
    let mut after = RightAfter::new("fresh", fresh.root(), &mut protocol);
    let opened = after.check("the open", &without);

    // then: every answer is complete without it, and nothing more is published
    assert_eq!(after.check("no change", &without), opened);

    // when: it comes and goes under an open view, for a listed file too, each answer is as the disk is
    let mut after = RightAfter::new("open", open.root(), &mut protocol);
    after.check("the open", &LINKABLE);
    links.put(&open, "G.java", "a/G.java");
    after.check("the ignored file made a link", &without);
    links.real(&open, "a/G.java", "a/G.java");
    after.check("the ignored file real again", &LINKABLE);
    links.put(&open, "G.java", "src/S.java");
    let listed = ["src/A.java", "a/d/F.java", "a/G.java"];
    after.check("a listed file made a link", &listed);
    links.real(&open, "src/S.java", "src/S.java");
    after.check("the listed file real again", &LINKABLE);
}

#[test]
fn should_answer_with_what_git_shows_when_names_have_their_accents_by_themselves() {
    // given: names in parts on the disk, and a rule that shows one of them again by its composed name. What
    // counts is what this Git shows: a Mac's composes a name before its rules see it (IDX-46), another does not.
    const OWN: &str = "own/E\u{301}.java";
    const LATE: &str = "de\u{301}/O\u{301}.java";
    let files = ["src/A.java", OWN, "de\u{301}/E\u{301}.java"];
    let world = World::new();
    let first: [(&str, &[u8]); 2] = [
        (BELL, BELL_TEXT.as_bytes()),
        ("own/.gitignore", "*.java\n!\u{c9}.java\n".as_bytes()),
    ];
    let repo = Repo::init(&world.path("repo"), &first).unwrap();
    let write = |path: &str, mute: bool| {
        let class = format!("C{}", path.len());
        repo.write(path, ringer(&class, mute).as_bytes()).unwrap();
    };
    for path in files {
        write(path, false);
    }
    // Those of `paths` that Git shows, spelled as the disk has them.
    let shown = |paths: &[&'static str]| -> Vec<&'static str> {
        let list = [
            "ls-files",
            "-z",
            "-co",
            "--exclude-standard",
            "--",
            "*.java",
        ];
        let printed = repo.git(&list).unwrap();
        let git: BTreeSet<_> = printed.split('\0').map(|path| nfc(path.trim())).collect();
        let paths = paths.iter().copied();
        paths.filter(|path| git.contains(&nfc(path))).collect()
    };
    let mut protocol = world.protocol("forms");
    let mut after = RightAfter::new("forms", repo.root(), &mut protocol);

    // when
    let at_first = shown(&files);
    after.check("the open", &at_first);

    // then
    assert_eq!(at_first.contains(&OWN), GIT_COMPOSES_NAMES);

    // and: each file once when the index has it, composed or not, and after a change of it
    repo.git(&["add", "--all", "--force"]).unwrap();
    after.check("staged", &files);
    write(LATE, false);
    after.check("a new one", &[files[0], files[1], files[2], LATE]);
    write(files[2], true);
    after.check("an edit", &[files[0], files[1], LATE]);
    std::fs::remove_file(repo.root().join(LATE)).unwrap();
    after.check("one gone", &[files[0], files[1]]);
}

#[test]
fn should_answer_with_what_git_shows_when_core_ignore_case_is_turned_on_and_off() {
    // given: a file that only ignoring case hides, and one that only ignoring case shows again
    let world = World::new();
    let repo = Repo::init(
        &world.path("repo"),
        &[
            (BELL, BELL_TEXT.as_bytes()),
            ("src/A.java", ringer("A", false).as_bytes()),
            (".gitignore", b"skip.java\n"),
            ("own/.gitignore", b"*.java\n!keep.java\n"),
        ],
    )
    .unwrap();
    repo.git(&["config", "core.ignoreCase", "true"]).unwrap();
    for class in ["Skip", "Keep"] {
        let dir = if class == "Skip" { "src" } else { "own" };
        let path = format!("{dir}/{class}.java");
        repo.write(&path, ringer(class, false).as_bytes()).unwrap();
    }
    let mut protocol = world.protocol("case");
    let mut after = RightAfter::new("case", repo.root(), &mut protocol);

    // when
    let on = ["src/A.java", "own/Keep.java"];
    let opened = after.check("the open", &on);

    // then: the setting holds from the open, and each change of it from the next answer
    assert_eq!(after.check("no change", &on), opened);
    repo.git(&["config", "core.ignoreCase", "false"]).unwrap();
    after.check("turned off", &["src/A.java", "src/Skip.java"]);
    repo.git(&["config", "core.ignoreCase", "true"]).unwrap();
    after.check("turned on", &on);

    // and: a checkout changes it where the configuration includes a file on that branch alone
    repo.git(&["config", "core.ignoreCase", "false"]).unwrap();
    let include = "[core]\n\tignoreCase = true\n";
    repo.write(".git/on-other", include.as_bytes()).unwrap();
    repo.git(&["config", "includeIf.onbranch:other.path", "on-other"])
        .unwrap();
    after.check("not on the branch", &["src/A.java", "src/Skip.java"]);
    repo.git(&["checkout", "--quiet", "-b", "other"]).unwrap();
    after.check("on the branch", &on);
}
