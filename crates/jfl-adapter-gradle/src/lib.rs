//! `ProjectModelSource`: the Gradle model that our init script writes (ADR 0048). Role: adapter.
//!
//! - [`script`]: the init script as shipped, and its place in the state directory. The user's own
//!   Gradle runs it; nothing here starts a process.
//! - [`parse`]: the model's JSON, read as untrusted input: [`count`] bounds it as a whole before
//!   anything is built from it, `shape` is its typed form, and what comes out has every index in
//!   range and every path a [`Place`](jfl_application::Place).
//! - [`disk`]: the port over the state directory, every blocking call on the injected
//!   `BlockingPool` (fnd §4.4).

pub mod count;
pub mod disk;
pub mod parse;
pub mod script;
mod shape;

pub use disk::{DiskModels, digest};
