//! The daemon's protocol, as `tests/m1_gate.rs` speaks it: one scratch directory, one daemon, one
//! client. Kept small and apart, since a module both targets include would leave half of it unused in
//! this one, which the gate refuses.

use std::path::{Path, PathBuf};
use std::time::Duration;

use jfl_adapter_ipc::{SocketPath, StateDir};
use jfl_composition::daemon::ProcessLauncher;
use jfl_composition::daemon::proxy::{Budget, Proxy};
use jfl_domain::{FileUri, PositionEncoding};
use jfl_protocol::envelope::WireRange;
use jfl_protocol::messages::{
    ClientKind, PositionParams, References, ReferencesParams, Symbols, SymbolsParams,
};
use jfl_protocol::rpc::Outcome;
use jfl_protocol::{DocumentUri, Method};
use jfl_testkit::fixtures::ScratchDir;

use crate::oracle::Site;

/// The test binary whose `daemon` is the one `jfl` starts.
const PROGRAM: &str = env!("CARGO_BIN_EXE_jfl-composition-test-daemon");

/// How long one answer may take; only a stuck daemon reaches it.
const REPLY: Duration = Duration::from_secs(30);

/// What is asked of a worktree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Question {
    /// `workspace/symbol`, which names no file.
    Symbols,
    /// The references of `Hub.tick`, declared in the worktree's own `Hub.java`.
    References,
    /// Those of `Rim.turn`, declared there too, in a class that a Kotlin one can extend.
    Lent,
}

impl Question {
    /// The word every site of the true answer spells.
    pub(crate) fn word(self) -> &'static str {
        match self {
            Self::Symbols => "knob",
            Self::References => "tick",
            Self::Lent => "turn",
        }
    }

    /// The type whose name alone is a reason that a Kotlin file may use the method asked about (IDX-55).
    pub(crate) fn lender(self) -> Option<&'static str> {
        (self == Self::Lent).then_some("Rim")
    }
}

/// The file whose methods the references are asked of; no change touches it.
pub(crate) const HUB: &str = "Hub.java";
/// `Hub` is `final`, so that a Kotlin file that names it is no reason by that alone (IDX-55); `Rim` is not.
pub(crate) const HUB_TEXT: &str =
    "final class Hub { void tick() {} }\nclass Rim { public void turn() {} }\n";

/// One answer. A site outside the worktree asked is in `outside`, by its URI.
#[derive(Debug)]
pub(crate) struct Answer {
    pub(crate) sites: Vec<Site>,
    pub(crate) outside: Vec<String>,
    pub(crate) complete: bool,
    pub(crate) because: Vec<String>,
}

/// A scratch directory and its daemon, stopped when dropped.
pub(crate) struct World {
    root: PathBuf,
    client: Proxy<ProcessLauncher>,
    scratch: ScratchDir,
}

impl World {
    pub(crate) fn new() -> Self {
        let scratch = ScratchDir::new(&std::env::temp_dir(), "jfl-cf").unwrap();
        let root = std::fs::canonicalize(scratch.path()).unwrap();
        let state = StateDir::open(&scratch.path().join("s")).unwrap();
        let socket = SocketPath::of_state(&state).unwrap();
        let launcher = ProcessLauncher::new(Path::new(PROGRAM), state.clone())
            .with_idle(Duration::from_secs(60));
        let budget = Budget {
            reply: Duration::from_secs(20),
            spawn: Duration::from_secs(20),
        };
        let client = Proxy::new("fuzz", ClientKind::Cli, state, socket, launcher, budget);
        Self {
            root,
            client,
            scratch,
        }
    }

    pub(crate) fn path(&self, name: &str) -> PathBuf {
        self.root.join(name)
    }

    /// `question` asked of the worktree at `root`; an error when the daemon refuses it.
    pub(crate) fn ask(&mut self, root: &Path, question: Question) -> Result<Answer, String> {
        let (found, completeness) = match question {
            Question::Symbols => {
                let answer = self.call::<Symbols>(SymbolsParams {
                    worktree: uri(root),
                    query: question.word().to_owned(),
                    kind: None,
                    limit: None,
                    position_encoding: PositionEncoding::Utf16,
                    whole: false,
                })?;
                let found = answer.symbols.into_iter();
                let found: Vec<_> = found.map(|s| (s.location.uri, s.location.range)).collect();
                (found, answer.completeness)
            }
            Question::References | Question::Lent => {
                let (line, column) = (0..)
                    .zip(HUB_TEXT.lines())
                    .find_map(|(n, line)| Some((n, line.find(question.word())?)))
                    .unwrap();
                let answer = self.call::<References>(ReferencesParams {
                    at: PositionParams {
                        uri: uri(&root.join(HUB)),
                        line,
                        col: u32::try_from(column).unwrap(),
                        position_encoding: PositionEncoding::Utf16,
                        clamp: false,
                        whole: false,
                    },
                    exact_only: false,
                    include_declaration: false,
                    proximity: false,
                })?;
                let exact = answer
                    .exact
                    .into_iter()
                    .map(|l| (l.location.uri, l.location.range));
                let possible = answer.possible.into_iter().map(|p| (p.uri, p.range));
                (exact.chain(possible).collect(), answer.completeness)
            }
        };
        let own = format!("file://{}/", root.to_str().unwrap());
        let (mut sites, mut outside) = (Vec::new(), Vec::new());
        for (uri, WireRange(range)) in found {
            let (start, end) = (range.start(), range.end());
            assert_eq!(start.line(), end.line(), "a name on two lines: {uri:?}");
            match uri.as_str().strip_prefix(&own) {
                Some(path) => {
                    sites.push((path.to_owned(), start.line(), start.column(), end.column()))
                }
                None => outside.push(uri.as_str().to_owned()),
            }
        }
        Ok(Answer {
            sites,
            outside,
            complete: completeness.complete(),
            because: completeness.incomplete_because().to_vec(),
        })
    }

    fn call<M: Method>(&mut self, params: M::Params) -> Result<M::Result, String> {
        match self.client.call::<M>(params, REPLY) {
            Ok(reply) => match reply.outcome {
                Outcome::Result(result) => Ok(result),
                Outcome::Error(error) => Err(format!("{} refused: {error:?}", M::NAME)),
            },
            Err(error) => Err(format!("{} not answered: {error:?}", M::NAME)),
        }
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let state = self.scratch.path().join("s");
        let _stopped = jfl_composition::daemon::stop_running(&state, Duration::from_secs(10));
    }
}

fn uri(path: &Path) -> DocumentUri {
    DocumentUri::from(FileUri::from_path(&path.to_string_lossy()).unwrap())
}
