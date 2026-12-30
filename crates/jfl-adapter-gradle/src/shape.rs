//! The model's JSON as the init script writes it, format version 2, member for member.
//!
//! An unknown member is refused: the script and this reader ship together, so one that is not
//! known here was not written by the script.

use serde::Deserialize;

/// The versions, read by themselves first: a model of another version may have any shape.
#[derive(Deserialize)]
pub(crate) struct Head {
    pub(crate) format: u32,
    pub(crate) script: u32,
    /// It is a [`Bare`].
    #[serde(default)]
    pub(crate) bare: bool,
}

/// All that is written of a run that was no plain one.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Bare {
    #[serde(rename = "format")]
    pub(crate) _format: u32,
    #[serde(rename = "script")]
    pub(crate) _script: u32,
    #[serde(rename = "bare")]
    pub(crate) _bare: bool,
    pub(crate) gradle: Box<str>,
    pub(crate) root: String,
    pub(crate) why: Vec<Why>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Model {
    #[serde(rename = "format")]
    pub(crate) _format: u32,
    #[serde(rename = "script")]
    pub(crate) _script: u32,
    pub(crate) gradle: Box<str>,
    pub(crate) root: String,
    pub(crate) made: u64,
    pub(crate) home: String,
    pub(crate) builds: Vec<String>,
    pub(crate) projects: Vec<String>,
    pub(crate) why: Vec<Why>,
    pub(crate) inputs: Vec<Input>,
    pub(crate) unlisted: Vec<Input>,
    pub(crate) user: Vec<UserFile>,
    pub(crate) changed: Vec<String>,
    pub(crate) files: Vec<File>,
    pub(crate) compiles: Vec<Compile>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Input {
    pub(crate) path: String,
    pub(crate) sha256: Option<String>,
    pub(crate) link: Option<Box<str>>,
    pub(crate) size: Option<u64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct UserFile {
    pub(crate) path: String,
    pub(crate) sha256: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct File {
    pub(crate) path: String,
    pub(crate) module: Option<Box<str>>,
    pub(crate) set: Option<Box<str>>,
    pub(crate) library: Option<Box<str>>,
    #[serde(rename = "madeBy")]
    pub(crate) made_by: Option<Box<str>>,
    #[serde(default)]
    pub(crate) absent: bool,
    pub(crate) size: Option<u64>,
    /// Nanoseconds since the Unix epoch.
    pub(crate) mtime: Option<i64>,
    pub(crate) sha256: Option<String>,
    /// Of a JAR on a processor path that could be read.
    pub(crate) runs: Option<Vec<Run>>,
}

#[derive(Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Run {
    Processor,
    Plugin,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Compile {
    pub(crate) task: Box<str>,
    pub(crate) set: Option<Box<str>>,
    pub(crate) classpath: Vec<u32>,
    pub(crate) processors: Vec<u32>,
    pub(crate) roots: Vec<String>,
    pub(crate) stray: Vec<String>,
    pub(crate) only: Option<Vec<String>>,
    pub(crate) generated: Option<String>,
    pub(crate) output: Option<String>,
    pub(crate) release: Option<u32>,
    pub(crate) source: Option<Box<str>>,
    pub(crate) target: Option<Box<str>>,
    pub(crate) args: Vec<Box<str>>,
    #[serde(rename = "otherArgs")]
    pub(crate) other_args: bool,
    pub(crate) encoding: Option<Box<str>>,
    pub(crate) bootstrap: bool,
    pub(crate) modular: bool,
    pub(crate) jdk: Option<Jdk>,
    pub(crate) why: Vec<Why>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Jdk {
    pub(crate) home: String,
    pub(crate) version: Box<str>,
    pub(crate) vendor: Box<str>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Why {
    pub(crate) reason: Kind,
    pub(crate) of: Vec<Box<str>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Kind {
    Changing,
    Origin,
    Rule,
    Unresolved,
    Actions,
    Arguments,
    Sourcepath,
    Executable,
    Jvm,
    Metadata,
    Resolved,
    Error,
    Command,
    Properties,
    Settings,
    Wrapper,
    Output,
}
