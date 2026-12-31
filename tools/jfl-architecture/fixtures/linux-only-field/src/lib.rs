//! Negative case of the nostd stage's look at the code for a Mac: the crate is clean everywhere, its test on Linux alone.
#![no_std]

/// A configuration with a field that only Linux has.
#[derive(Debug, Default)]
pub struct Config {
    /// On every system.
    pub everywhere: bool,
    /// On Linux alone.
    #[cfg(target_os = "linux")]
    pub on_linux: bool,
}
