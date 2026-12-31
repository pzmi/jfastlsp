//! From the model's bytes to a [`ProjectModel`], or to why it is refused: whole, never in part.

use std::collections::BTreeSet;

use jfl_application::{
    CompileTask, Content, EntryId, Input, JarStat, Jdk, MTime, ModelRefused, NoClaim, Origin,
    PathEntry, Place, ProjectModel, Reason, RunInputs, Runs, Sha256,
};
use jfl_domain::{FileUri, RelPath};
use serde::Deserialize;

use crate::count::{BOUNDS, Bounds, check};
use crate::disk::{INIT_SCRIPTS, SETTINGS};
use crate::shape;

/// The shape that this reader knows; the script's `FORMAT`.
pub const FORMAT: u32 = 2;
/// The script's `SCRIPT`: a model of an older script may lack what a claim now rests on.
pub const SCRIPT: u32 = 3;

const NANOS: i64 = 1_000_000_000;

/// Reads a model within [`BOUNDS`].
///
/// Pinned by: `tests/model/goldens.rs`, `tests/model/hostile.rs`.
pub fn parse(text: &[u8]) -> Result<(ProjectModel, RunInputs), ModelRefused> {
    parse_within(text, &BOUNDS)
}

/// [`parse`] within other bounds.
pub fn parse_within(
    text: &[u8],
    bounds: &Bounds,
) -> Result<(ProjectModel, RunInputs), ModelRefused> {
    check(text, bounds)?;
    let head: shape::Head = json(text)?;
    if (head.format, head.script) != (FORMAT, SCRIPT) {
        return Err(ModelRefused::OtherVersion);
    }
    if head.bare {
        return Err(bare(json(text)?)?);
    }
    model(json(text)?)
}

fn json<'a, T: Deserialize<'a>>(text: &'a [u8]) -> Result<T, ModelRefused> {
    serde_json::from_slice(text).map_err(|e| ModelRefused::Malformed {
        line: e.line(),
        column: e.column(),
    })
}

/// Why the run wrote nothing else.
///
/// Pinned by: `tests/model/goldens.rs::should_be_refused_with_the_names_alone_when_the_run_was_no_plain_one`.
fn bare(raw: shape::Bare) -> Result<ModelRefused, ModelRefused> {
    absolute(&raw.root)?;
    printable(raw.gradle)?;
    Ok(ModelRefused::Bare(each(raw.why, reason)?))
}

fn model(raw: shape::Model) -> Result<(ProjectModel, RunInputs), ModelRefused> {
    let entries = each(raw.files, entry)?;
    let known = entries.len();
    let inputs = RunInputs {
        inputs: each(raw.inputs, input)?,
        changed: each(raw.changed, |path| relative(&path))?,
    };
    let model = ProjectModel {
        root: absolute(&raw.root)?,
        gradle: printable(raw.gradle)?,
        made_ms: raw.made,
        home: absolute(&raw.home)?,
        builds: places(raw.builds)?,
        projects: places(raw.projects)?,
        no_claim: each(raw.why, reason)?,
        user: settings(raw.user, &raw.home)?,
        unlisted: each(raw.unlisted, input)?,
        entries,
        compiles: each(raw.compiles, |task| compile(task, known))?,
    };
    Ok((model, inputs))
}

/// The user's own settings files: each is read at every look, so only those that the script may name, each once.
///
/// Pinned by: `tests/model/hostile.rs::should_refuse_a_model_when_its_user_files_are_not_gradle_s_own`.
fn settings(
    raw: Vec<shape::UserFile>,
    home: &str,
) -> Result<Box<[(FileUri, Sha256)]>, ModelRefused> {
    let refused = ModelRefused::BadValue("a file of the user's Gradle settings");
    let own = |path: &str| {
        let below = path.strip_prefix(home).and_then(|p| p.strip_prefix('/'));
        below.is_some_and(|name| match name.strip_prefix("init.d/") {
            Some(script) => !script.contains('/'),
            None => SETTINGS.contains(&name),
        })
    };
    let mut once = BTreeSet::new();
    let most = SETTINGS.len().saturating_add(INIT_SCRIPTS);
    if raw.len() > most || !raw.iter().all(|f| own(&f.path) && once.insert(&*f.path)) {
        return Err(refused);
    }
    each(raw, |file| {
        Ok((absolute(&file.path)?, sha256(&file.sha256)?))
    })
}

fn each<T, U>(
    from: Vec<T>,
    to: impl Fn(T) -> Result<U, ModelRefused>,
) -> Result<Box<[U]>, ModelRefused> {
    from.into_iter().map(to).collect()
}

fn input(raw: shape::Input) -> Result<Input, ModelRefused> {
    let content = match (raw.sha256, raw.link, raw.size) {
        (Some(digest), None, None) => Content::Digest(sha256(&digest)?),
        (None, Some(target), None) => Content::Link(printable(target)?),
        (None, None, Some(size)) => Content::Size(size),
        _ => return Err(ModelRefused::BadValue("an input's content")),
    };
    Ok(Input {
        path: relative(&raw.path)?,
        content,
    })
}

fn entry(raw: shape::File) -> Result<PathEntry, ModelRefused> {
    let origin = match (raw.module, raw.set, raw.library) {
        (Some(project), set, None) => Origin::Module {
            project: printable(project)?,
            set: set.map(printable).transpose()?,
        },
        (None, None, Some(name)) => Origin::Library(printable(name)?),
        (None, None, None) => Origin::Unknown,
        _ => return Err(ModelRefused::BadValue("an entry's origin")),
    };
    let jar = match (raw.size, raw.mtime) {
        (Some(size), Some(mtime)) if !raw.absent => Some(JarStat {
            size,
            mtime: time(mtime)?,
            sha256: raw.sha256.as_deref().map(sha256).transpose()?,
        }),
        (None, None) if raw.sha256.is_none() => None,
        _ => return Err(ModelRefused::BadValue("an entry's size and time")),
    };
    Ok(PathEntry {
        place: place(&raw.path)?,
        origin,
        made_by: raw.made_by.map(printable).transpose()?,
        jar,
        absent: raw.absent,
        runs: raw.runs.as_deref().map(runs).transpose()?,
    })
}

/// What of a JAR `javac` runs: each once and in the script's order, or the script did not write it.
///
/// Pinned by: `tests/model/hostile.rs::should_refuse_a_model_when_a_value_in_it_is_out_of_range`.
const fn runs(kinds: &[shape::Run]) -> Result<Runs, ModelRefused> {
    let (processor, plugin) = match kinds {
        [] => (false, false),
        [shape::Run::Processor] => (true, false),
        [shape::Run::Plugin] => (false, true),
        [shape::Run::Processor, shape::Run::Plugin] => (true, true),
        _ => return Err(ModelRefused::BadValue("what of an entry is run")),
    };
    Ok(Runs { processor, plugin })
}

fn compile(raw: shape::Compile, known: usize) -> Result<CompileTask, ModelRefused> {
    let ids = |from: Vec<u32>| {
        each(from, |at| match usize::try_from(at) {
            Ok(index) if index < known => Ok(EntryId(at)),
            _ => Err(ModelRefused::BadValue("an entry's number")),
        })
    };
    Ok(CompileTask {
        task: printable(raw.task)?,
        set: raw.set.map(printable).transpose()?,
        class_path: ids(raw.classpath)?,
        processors: ids(raw.processors)?,
        roots: places(raw.roots)?,
        stray: places(raw.stray)?,
        only: raw.only.map(places).transpose()?,
        generated: raw.generated.as_deref().map(place).transpose()?,
        output: raw.output.as_deref().map(place).transpose()?,
        release: raw.release,
        source: raw.source.map(printable).transpose()?,
        target: raw.target.map(printable).transpose()?,
        args: each(raw.args, printable)?,
        other_args: raw.other_args,
        encoding: raw.encoding.map(printable).transpose()?,
        bootstrap: raw.bootstrap,
        modular: raw.modular,
        jdk: raw.jdk.map(jdk).transpose()?,
        no_claim: each(raw.why, reason)?,
    })
}

fn jdk(raw: shape::Jdk) -> Result<Jdk, ModelRefused> {
    Ok(Jdk {
        home: absolute(&raw.home)?,
        version: printable(raw.version)?,
        vendor: printable(raw.vendor)?,
    })
}

fn reason(raw: shape::Why) -> Result<Reason, ModelRefused> {
    Ok(Reason {
        why: match raw.reason {
            shape::Kind::Changing => NoClaim::Changing,
            shape::Kind::Unresolved => NoClaim::Unresolved,
            shape::Kind::Actions => NoClaim::Actions,
            shape::Kind::Origin => NoClaim::Origin,
            shape::Kind::Rule => NoClaim::Rule,
            shape::Kind::Arguments => NoClaim::Arguments,
            shape::Kind::Sourcepath => NoClaim::SourcePath,
            shape::Kind::Executable => NoClaim::Executable,
            shape::Kind::Jvm => NoClaim::JvmArguments,
            shape::Kind::Metadata => NoClaim::Metadata,
            shape::Kind::Resolved => NoClaim::Resolved,
            shape::Kind::Error => NoClaim::Error,
            shape::Kind::Command => NoClaim::Command,
            shape::Kind::Properties => NoClaim::Properties,
            shape::Kind::Settings => NoClaim::Settings,
            shape::Kind::Wrapper => NoClaim::Wrapper,
            shape::Kind::Output => NoClaim::Output,
        },
        of: each(raw.of, printable)?,
    })
}

fn places(from: Vec<String>) -> Result<Box<[Place]>, ModelRefused> {
    each(from, |path| place(&path))
}

/// `.` is the root, a leading `/` an absolute path, anything else below the root.
fn place(path: &str) -> Result<Place, ModelRefused> {
    if path == "." {
        Ok(Place::Root)
    } else if path.starts_with('/') {
        absolute(path).map(Place::Outside)
    } else {
        relative(path).map(Place::Inside)
    }
}

/// A reason of its own: the repository's owner can only help it by renaming the file.
fn without_control(path: &str) -> Result<(), ModelRefused> {
    if path.chars().any(char::is_control) {
        return Err(ModelRefused::BadValue("a path with a control character"));
    }
    Ok(())
}

/// A path that cannot leave the build's root: no `..`, no empty component, no control character.
fn relative(path: &str) -> Result<RelPath, ModelRefused> {
    without_control(path)?;
    RelPath::new(path).map_err(|_| ModelRefused::BadValue("a path below the root"))
}

fn absolute(path: &str) -> Result<FileUri, ModelRefused> {
    without_control(path)?;
    FileUri::from_path(path).map_err(|_| ModelRefused::BadValue("an absolute path"))
}

/// Text that `status` may show: no control character, so none reaches a terminal.
fn printable(text: Box<str>) -> Result<Box<str>, ModelRefused> {
    if text.chars().any(char::is_control) {
        return Err(ModelRefused::BadValue("a name with a control character"));
    }
    Ok(text)
}

/// 64 lower-case hexadecimal digits.
fn sha256(text: &str) -> Result<Sha256, ModelRefused> {
    let refused = ModelRefused::BadValue("a digest");
    let digit = |byte: u8| match byte {
        b'0'..=b'9' => Some(byte.wrapping_sub(b'0')),
        b'a'..=b'f' => Some(byte.wrapping_sub(b'a').wrapping_add(10)),
        _ => None,
    };
    let (pairs, []) = text.as_bytes().as_chunks::<2>() else {
        return Err(refused);
    };
    let mut bytes = [0_u8; 32];
    if pairs.len() != bytes.len() {
        return Err(refused);
    }
    for (to, [high, low]) in bytes.iter_mut().zip(pairs) {
        let (Some(high), Some(low)) = (digit(*high), digit(*low)) else {
            return Err(refused);
        };
        *to = (high << 4) | low;
    }
    Ok(Sha256(bytes))
}

fn time(nanos: i64) -> Result<MTime, ModelRefused> {
    Ok(MTime {
        secs: nanos.div_euclid(NANOS),
        nanos: u32::try_from(nanos.rem_euclid(NANOS))
            .map_err(|_| ModelRefused::BadValue("a time"))?,
    })
}
