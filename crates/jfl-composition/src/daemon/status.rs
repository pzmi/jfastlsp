//! `jfl status` (IDX-13, plan §2.4): what the running daemon says of itself, `jfl/status` of every open view, as the
//! protocol's JSON or as text for a person.
//!
//! It asks and does nothing else: it starts no daemon, stops none (not one of another major either, which a
//! [`super::proxy::Proxy`] does), and writes nothing. So it speaks over a [`ClientConn`] of its own.
//!
//! Pinned by `tests/status.rs`.

use std::ffi::OsString;
use std::fmt::Write as _;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use jfl_adapter_ipc::client::{ClientConn, ConnectError, Received, RecvError};
use jfl_adapter_ipc::{SocketPath, StateDir};
use jfl_application::library_report::{printable, shown};
use jfl_protocol::messages::{
    BuildModelStatus, ClientInfo, ClientKind, Handshake, HandshakeParams, LibrariesStatus,
    ModelState, ModelsStatus, NamedPaths, Status, StatusParams, StatusResult, WorktreeModels,
};
use jfl_protocol::rpc::{Outcome, RequestId};
use jfl_protocol::{DecodeError, DocumentUri, PROTOCOL_VERSION, Version, codec};
use serde::Deserialize;
use serde_json::value::RawValue;

/// How long the whole question may take: as long as the plugin gives one of its own (`requestTimeout`).
pub const BUDGET: Duration = Duration::from_secs(10);

/// Why the daemon calls no view complete in a status. It says nothing of the view, so the text leaves it out.
pub const NOT_ASKED: &str =
    "no question was asked, and only one looks for changes that nothing told of";

/// Reasons shown of one view; `--json` has all.
const REASONS: usize = 10;

/// What `jfl status` runs with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusConfig {
    /// The state directory whose daemon is asked.
    pub state_dir: PathBuf,
    /// The protocol's result in place of the text.
    pub json: bool,
}

impl StatusConfig {
    /// The arguments after `status`: `[--json] [--state-dir DIR]`. Without `--state-dir`,
    /// [`super::default_state_dir`].
    pub fn from_args(args: &[OsString]) -> Result<Self, String> {
        let mut state_dir = None;
        let mut json = false;
        let mut rest = args.iter();
        while let Some(flag) = rest.next() {
            match flag.to_str() {
                Some("--json") => json = true,
                Some("--state-dir") => {
                    let dir = rest.next().ok_or("--state-dir takes a value")?;
                    state_dir = Some(PathBuf::from(dir));
                }
                _ => {
                    return Err(format!(
                        "unknown argument {}",
                        shown(&flag.to_string_lossy())
                    ));
                }
            }
        }
        let state_dir = state_dir
            .or_else(super::default_state_dir)
            .ok_or("no --state-dir, and neither XDG_STATE_HOME nor HOME is set")?;
        Ok(Self { state_dir, json })
    }
}

/// Why there is no status.
#[derive(Debug, thiserror::Error)]
pub enum NoStatus {
    /// Nobody listens.
    #[error(
        "no jfl daemon runs for {}. `jfl lsp` starts one, which Claude Code runs with the plugin at the first question \
         about a Java file; this command starts none",
        shown(&.0.to_string_lossy())
    )]
    NoDaemon(PathBuf),
    /// It took longer than it may.
    #[error("the jfl daemon did not answer in time: it may be busy, so ask again")]
    TimedOut,
    /// The daemon's answer, or its refusal, in words.
    #[error("the jfl daemon gave no status: {}", printable(.0))]
    Refused(String),
    /// The state directory or the socket.
    #[error("the jfl daemon cannot be reached: {}", printable(.0))]
    Unreachable(String),
}

impl NoStatus {
    /// The process's exit code (plan §2.4).
    #[must_use]
    pub const fn code(&self) -> u8 {
        match self {
            Self::NoDaemon(_) | Self::Refused(_) | Self::Unreachable(_) => 3,
            Self::TimedOut => 4,
        }
    }
}

impl From<RecvError> for NoStatus {
    fn from(error: RecvError) -> Self {
        match error {
            RecvError::TimedOut => Self::TimedOut,
            RecvError::Framing(e) => Self::Refused(e.to_string()),
            RecvError::Io(e) => Self::Unreachable(e.to_string()),
        }
    }
}

/// The status as `config` wants it printed.
pub fn status(config: &StatusConfig) -> Result<String, NoStatus> {
    let body = ask(&config.state_dir, PROTOCOL_VERSION, BUDGET)?;
    if config.json {
        return json(&body);
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    text(&body, u64::try_from(now.as_millis()).unwrap_or(u64::MAX))
}

/// The answer to `jfl/status` of the daemon of `state_dir`, as it came, asked in `protocol` within `budget`.
pub fn ask(state_dir: &Path, protocol: Version, budget: Duration) -> Result<Vec<u8>, NoStatus> {
    let end = Instant::now().checked_add(budget);
    let mut remaining = || end.and_then(|end| end.checked_duration_since(Instant::now()));
    let unreachable = |e: &dyn std::fmt::Display| NoStatus::Unreachable(e.to_string());
    let none = || NoStatus::NoDaemon(state_dir.to_owned());
    // `StateDir::open` would make it.
    if std::fs::symlink_metadata(state_dir).is_err_and(|e| e.kind() == io::ErrorKind::NotFound) {
        return Err(none());
    }
    let state = StateDir::open(state_dir).map_err(|e| unreachable(&e))?;
    let socket = SocketPath::of_state(&state).map_err(|e| unreachable(&e))?;
    let mut conn = ClientConn::connect(socket.path()).map_err(|e| match e {
        ConnectError::Absent | ConnectError::Refused => none(),
        ConnectError::Io(e) => unreachable(&e),
    })?;
    let mut call = |request: Result<Vec<u8>, codec::EncodeError>| {
        let request = request.map_err(|e| NoStatus::Refused(e.to_string()))?;
        conn.send(&request, &mut remaining)?;
        match conn.recv(&mut remaining)? {
            Received::Frame(body) => Ok(body),
            Received::Eof => Err(NoStatus::Refused("it closed the connection".to_owned())),
        }
    };
    let client = ClientInfo {
        kind: ClientKind::Cli,
        version: env!("CARGO_PKG_VERSION").to_owned(),
    };
    let hello = HandshakeParams { protocol, client };
    let hello = codec::request::<Handshake>(RequestId::from("hello"), hello);
    let hello = call(codec::encode(&hello))?;
    outcome(codec::decode_response::<Handshake>(&hello).map(|answer| answer.outcome))?;
    let params = StatusParams { worktree: None };
    let request = codec::request::<Status>(RequestId::from("status"), params);
    call(codec::encode(&request))
}

/// What the daemon answered, if it is a result.
fn outcome<T>(answer: Result<Outcome<T>, DecodeError>) -> Result<T, NoStatus> {
    match answer {
        Ok(Outcome::Result(result)) => Ok(result),
        Ok(Outcome::Error(e)) => Err(NoStatus::Refused(e.message)),
        Err(e) => Err(NoStatus::Refused(e.to_string())),
    }
}

/// The result in the answer `body` as the daemon wrote it, on a line: what a newer daemon adds is kept.
pub fn json(body: &[u8]) -> Result<String, NoStatus> {
    #[derive(Deserialize)]
    struct Answer<'a> {
        #[serde(borrow)]
        result: Option<&'a RawValue>,
    }
    let answer: Answer<'_> =
        serde_json::from_slice(body).map_err(|e| NoStatus::Refused(e.to_string()))?;
    match answer.result {
        Some(result) => Ok(format!("{}\n", result.get())),
        // An error, in its own words.
        None => decoded(body).and(Err(NoStatus::Refused("no result".to_owned()))),
    }
}

fn decoded(body: &[u8]) -> Result<StatusResult, NoStatus> {
    outcome(codec::decode_response::<Status>(body).map(|answer| answer.outcome))
}

/// The answer `body` for a person who reads it `now` milliseconds after the Unix epoch.
pub fn text(body: &[u8], now: u64) -> Result<String, NoStatus> {
    let status = decoded(body)?;
    let mut page = Page(String::new());
    let daemon = &status.daemon;
    page.line(
        0,
        &format!(
            "jfl daemon {}, process {}, protocol {}",
            daemon.version, daemon.pid, daemon.protocol
        ),
    );
    page.views(&status);
    page.libraries(status.libraries.as_ref());
    page.models(status.models.as_ref(), now);
    Ok(page.0)
}

/// The text so far. Every line goes through [`Page::line`], so nothing that does not print is ever written, whoever wrote
/// the words: names of files, directories and classes are in them.
struct Page(String);

impl Page {
    fn line(&mut self, depth: usize, text: &str) {
        let indent = depth.saturating_mul(2);
        // Writing to a string does not fail.
        let _written = writeln!(self.0, "{:indent$}{}", "", printable(text));
    }

    fn title(&mut self, text: &str) {
        self.0.push('\n');
        self.line(0, text);
    }

    fn more(&mut self, depth: usize, more: usize) {
        if more > 0 {
            self.line(depth, &format!("and {more} more"));
        }
    }

    fn views(&mut self, status: &StatusResult) {
        self.title("Worktrees");
        if status.views.is_empty() {
            let models = status.models.as_ref();
            let none = if models.is_some_and(|models| !models.worktrees.is_empty()) {
                "this daemon is of an older build, which does not say how much of each is read"
            } else {
                "none is open: the first question about a Java file opens its worktree"
            };
            self.line(1, none);
        }
        for view in &status.views {
            self.line(1, &path(&view.view.worktree));
            let mut files = format!("files read: {} of {}", view.indexed, view.files);
            if view.stale > 0 {
                let _written = write!(files, ", {} changed since", view.stale);
            }
            self.line(2, &files);
            let because = view.completeness.incomplete_because();
            let reasons: Vec<&String> = because.iter().filter(|it| *it != NOT_ASKED).collect();
            for reason in reasons.iter().take(REASONS) {
                self.line(2, &format!("incomplete: {reason}"));
            }
            self.more(2, reasons.len().saturating_sub(REASONS));
            if let Some(broken) = &view.syntax_errors {
                self.named(2, "with a syntax error", broken);
            }
        }
    }

    fn libraries(&mut self, libraries: Option<&LibrariesStatus>) {
        self.title("Cached JARs of Gradle and Maven");
        let Some(libraries) = libraries else {
            self.line(1, "nothing is known of them yet");
            return;
        };
        let (jars, unread) = (libraries.jars, libraries.unread_jars);
        self.line(1, &format!("{jars} found, {unread} of them not read"));
        if libraries.cut {
            self.line(1, "there are more than jfl reads: some were left out");
        }
        if libraries.failed_runs > 0 {
            let failed = libraries.failed_runs;
            self.line(1, &format!("looks at them that broke: {failed}"));
        }
        let Some(named) = &libraries.named else {
            return;
        };
        if let Some(imports) = &named.imports {
            self.line(1, imports);
        }
        self.named(1, "not read, or not wholly", &named.unread);
        self.named(1, "with a class of a worktree", &named.copies);
        self.named(1, "not followed", &named.not_followed);
    }

    fn named(&mut self, depth: usize, what: &str, paths: &NamedPaths) {
        if paths.first.is_empty() {
            return;
        }
        self.line(depth, &format!("{what}:"));
        for named in &paths.first {
            self.line(
                depth.saturating_add(1),
                &format!("{}: {}", named.path, named.because),
            );
        }
        self.more(
            depth.saturating_add(1),
            usize::try_from(paths.more).unwrap_or(usize::MAX),
        );
    }

    fn models(&mut self, models: Option<&ModelsStatus>, now: u64) {
        self.title("Gradle models");
        let Some(models) = models else {
            self.line(1, "nothing is known of them");
            return;
        };
        if models.worktrees.is_empty() {
            self.line(1, "no worktree is open");
        }
        for worktree in &models.worktrees {
            self.worktree(worktree, now);
        }
        if models.failed_runs > 0 {
            let failed = models.failed_runs;
            self.line(1, &format!("looks at them that broke: {failed}"));
        }
        let made = |build: &BuildModelStatus| {
            matches!(build.state, ModelState::Current | ModelState::Other)
        };
        let mut builds = models.worktrees.iter().flat_map(|w| &w.builds);
        if let Some(command) = &models.command
            && !builds.all(made)
        {
            self.line(
                1,
                "To make a model, run this in the build's directory. It runs the build's own scripts, and covers the builds that it includes:",
            );
            self.line(2, command);
            if printable(command) != *command {
                self.line(
                    2,
                    "(it has characters that are not shown as they are: take it from `jfl status --json`)",
                );
            }
        }
    }

    fn worktree(&mut self, worktree: &WorktreeModels, now: u64) {
        self.line(1, &path(&worktree.worktree));
        if let Some(why) = &worktree.unread {
            self.line(2, &format!("nothing is known: {why}"));
            return;
        }
        let looked = age(worktree.looked_at_ms, now);
        self.line(2, &format!("looked at {looked} ago"));
        if worktree.builds.is_empty() {
            self.line(2, "no Gradle build was found");
        }
        for build in &worktree.builds {
            self.build(build, &worktree.worktree, now);
        }
        if worktree.builds_left_out > 0 {
            let left = worktree.builds_left_out;
            self.line(
                2,
                &format!("builds left out: {left}, so nothing in this worktree rests on a model"),
            );
        }
    }

    fn build(&mut self, build: &BuildModelStatus, worktree: &DocumentUri, now: u64) {
        let hindered = !build.because.is_empty() || build.more_reasons > 0;
        let state = match build.state {
            ModelState::Missing => "no model was made",
            ModelState::Current if hindered => "the model is current, but not all may rest on it",
            ModelState::Current => "the model is current",
            ModelState::NotCurrent => "the model is not current",
            ModelState::Refused => "the model cannot be used",
            ModelState::Other => {
                "a newer jfl made this model's state, which this one does not know"
            }
        };
        self.line(2, &format!("{}: {state}", within(&build.root, worktree)));
        if let Some(made) = build.made_at_ms {
            let mut line = format!("made {} ago", age(made, now));
            if let Some(gradle) = &build.gradle {
                let _written = write!(line, " by Gradle {gradle}");
            }
            if let Some(made_in) = build.made_in.as_ref().filter(|it| **it != build.root) {
                let _written = write!(line, " in {}", path(made_in));
            }
            self.line(3, &line);
            let mut tasks = format!(
                "compile tasks: {}, of which {} say nothing that may be relied on",
                build.compile_tasks, build.without_a_claim
            );
            if build.changed_jars > 0 {
                let _written = write!(tasks, "; JARs changed since: {}", build.changed_jars);
            }
            self.line(3, &tasks);
        }
        for because in &build.because {
            self.line(3, &format!("in the way: {because}"));
        }
        self.more(3, usize::try_from(build.more_reasons).unwrap_or(usize::MAX));
    }
}

/// The path of `uri` for a person.
fn path(uri: &DocumentUri) -> String {
    shown(uri.file().path())
}

/// The path of a build from its worktree's root, which stands above it.
fn within(build: &DocumentUri, worktree: &DocumentUri) -> String {
    let (build, root) = (build.file().path(), worktree.file().path());
    match build.strip_prefix(root) {
        Some("") => "the root".to_owned(),
        Some(below) if below.starts_with('/') => shown(below.trim_start_matches('/')),
        _ => shown(build),
    }
}

/// How long before `now` it was `then`; nothing for a clock that was set back.
fn age(then: u64, now: u64) -> String {
    let seconds = now.saturating_sub(then) / 1000;
    let (minutes, hours, days) = (seconds / 60, seconds / 3600, seconds / 86_400);
    match (days, hours, minutes) {
        (0, 0, 0) => format!("{seconds} s"),
        (0, 0, _) => format!("{minutes} min"),
        (0, _, _) => format!("{hours} h"),
        (1, _, _) => "1 day".to_owned(),
        _ => format!("{days} days"),
    }
}
