//! A scratch directory per test, the fixtures, and the script's JSON written from a model.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use jfl_application::{
    CompileTask, Content, EntryId, Input, MTime, NoClaim, Origin, PathEntry, Place, ProjectModel,
    Reason, RunInputs, Sha256,
};
use serde_json::{Value, json};

static NEXT: AtomicUsize = AtomicUsize::new(0);

/// A fresh directory under cargo's `CARGO_TARGET_TMPDIR`, removed when dropped.
pub(crate) struct Scratch(PathBuf);

impl Scratch {
    pub(crate) fn new(test: &str) -> Self {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join("jfl-adapter-gradle")
            .join(format!("{test}-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    pub(crate) fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// `fixtures/gradle/path`.
pub(crate) fn fixture(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/gradle")
        .join(path)
}

fn hex(digest: &Sha256) -> String {
    digest.0.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn place(place: &Place) -> &str {
    match place {
        Place::Root => ".",
        Place::Inside(path) => path.as_str(),
        Place::Outside(uri) => uri.path(),
    }
}

fn places(places: &[Place]) -> Vec<&str> {
    places.iter().map(place).collect()
}

/// `value` without its members that are `null`, which the script leaves out.
fn present(mut value: Value) -> Value {
    value.as_object_mut().unwrap().retain(|_, v| !v.is_null());
    value
}

fn nanos(time: MTime) -> i64 {
    // The second of the earliest times starts before any `i64` of nanoseconds.
    let whole = i128::from(time.secs).checked_mul(1_000_000_000).unwrap();
    let nanos = whole.checked_add(i128::from(time.nanos)).unwrap();
    i64::try_from(nanos).unwrap()
}

fn entry(entry: &PathEntry) -> Value {
    let (module, set, library) = match &entry.origin {
        Origin::Module { project, set } => (Some(project), set.as_ref(), None),
        Origin::Library(name) => (None, None, Some(name)),
        Origin::Unknown => (None, None, None),
    };
    present(json!({
        "path": place(&entry.place),
        "module": module,
        "set": set,
        "library": library,
        "madeBy": entry.made_by,
        "absent": entry.absent.then_some(true),
        "size": entry.jar.map(|jar| jar.size),
        "mtime": entry.jar.map(|jar| nanos(jar.mtime)),
        "sha256": entry.jar.and_then(|jar| jar.sha256).map(|digest| hex(&digest)),
        "runs": entry.runs.map(|runs| {
            let kinds = [(runs.processor, "processor"), (runs.plugin, "plugin")];
            kinds.iter().filter(|(is, _)| *is).map(|(_, kind)| *kind).collect::<Vec<_>>()
        }),
    }))
}

fn reasons(of: &[Reason]) -> Value {
    let why = |why| match why {
        NoClaim::Changing => "changing",
        NoClaim::Unresolved => "unresolved",
        NoClaim::Actions => "actions",
        NoClaim::Origin => "origin",
        NoClaim::Rule => "rule",
        NoClaim::SourcePath => "sourcepath",
        NoClaim::Executable => "executable",
        NoClaim::JvmArguments => "jvm",
        NoClaim::Metadata => "metadata",
        NoClaim::Resolved => "resolved",
        NoClaim::Error => "error",
        NoClaim::Arguments => "arguments",
        NoClaim::Command => "command",
        NoClaim::Properties => "properties",
        NoClaim::Settings => "settings",
        NoClaim::Wrapper => "wrapper",
        NoClaim::Output => "output",
    };
    of.iter()
        .map(|r| json!({"reason": why(r.why), "of": r.of}))
        .collect()
}

fn compile(task: &CompileTask) -> Value {
    let ids = |ids: &[EntryId]| ids.iter().map(|id| id.0).collect::<Vec<_>>();
    json!({
        "task": task.task,
        "set": task.set,
        "classpath": ids(&task.class_path),
        "processors": ids(&task.processors),
        "roots": places(&task.roots),
        "stray": places(&task.stray),
        "only": task.only.as_deref().map(places),
        "generated": task.generated.as_ref().map(place),
        "output": task.output.as_ref().map(place),
        "release": task.release,
        "source": task.source,
        "target": task.target,
        "args": task.args,
        "otherArgs": task.other_args,
        "encoding": task.encoding,
        "bootstrap": task.bootstrap,
        "modular": task.modular,
        "jdk": task.jdk.as_ref().map(|jdk| json!({
            "home": jdk.home.path(), "version": jdk.version, "vendor": jdk.vendor,
        })),
        "why": reasons(&task.no_claim),
    })
}

/// `model` as the script writes it.
pub(crate) fn written(model: &ProjectModel, on: &RunInputs) -> Value {
    let inputs = |of: &[Input]| {
        let one = |input: &Input| match &input.content {
            Content::Digest(digest) => json!({"path": input.path.as_str(), "sha256": hex(digest)}),
            Content::Link(target) => json!({"path": input.path.as_str(), "link": target}),
            Content::Size(size) => json!({"path": input.path.as_str(), "size": size}),
        };
        of.iter().map(one).collect::<Vec<_>>()
    };
    json!({
        "format": 2,
        "script": 3,
        "gradle": model.gradle,
        "root": model.root.path(),
        "made": model.made_ms,
        "home": model.home.path(),
        "builds": places(&model.builds),
        "projects": places(&model.projects),
        "why": reasons(&model.no_claim),
        "inputs": inputs(&on.inputs),
        "unlisted": inputs(&model.unlisted),
        "user": model.user.iter().map(|(uri, digest)| json!({"path": uri.path(), "sha256": hex(digest)})).collect::<Vec<_>>(),
        "changed": on.changed.iter().map(|path| path.as_str()).collect::<Vec<_>>(),
        "files": model.entries.iter().map(entry).collect::<Vec<_>>(),
        "compiles": model.compiles.iter().map(compile).collect::<Vec<_>>(),
    })
}
