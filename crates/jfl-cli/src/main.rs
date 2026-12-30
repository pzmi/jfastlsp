//! The `jfl` binary: `jfl lsp` is the stdio language server (plan §2.5, a proxy over the daemon);
//! `jfl daemon` runs the daemon (normally spawned on demand by a proxy, plan §5.2); without
//! arguments, `jfl` prints its version, and its commit when xtask's `install` built it (fnd §9).
//! `jfl status` prints what the running daemon says of itself. The other subcommands arrive with IDX-13.

use std::ffi::OsString;
use std::io::{self, Write as _};
use std::process::ExitCode;

use jfl_composition::daemon::lsp::{self, LspConfig};
use jfl_composition::daemon::status::{self, StatusConfig};
use jfl_composition::daemon::{self, DaemonConfig};

const USAGE: &str = "usage: jfl [lsp [--state-dir DIR] [--idle-timeout SECONDS]]\n       \
                     jfl [daemon [--state-dir DIR] [--notify PATH] [--idle-timeout SECONDS]]\n       \
                     jfl [status [--json] [--state-dir DIR]]";

fn main() -> ExitCode {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    match args.split_first() {
        None => {
            // The commit is known only to a build xtask's `install` made.
            match option_env!("JFL_COMMIT") {
                Some(commit) => println!("jfl {} ({commit})", env!("CARGO_PKG_VERSION")),
                None => println!("jfl {}", env!("CARGO_PKG_VERSION")),
            }
            ExitCode::SUCCESS
        }
        Some((command, rest)) if command == "daemon" => match DaemonConfig::from_args(rest) {
            Ok(config) => match daemon::serve(&config) {
                Ok(stopped) => {
                    // The daemon's log is its stderr; a WARN event, by its fixed name (fnd §5).
                    if let Some(warning) = stopped.warning {
                        eprintln!("jfl daemon: WARN {}", warning.event());
                    }
                    ExitCode::SUCCESS
                }
                Err(why) => {
                    eprintln!("jfl daemon: {why}");
                    ExitCode::from(1)
                }
            },
            Err(why) => {
                eprintln!("jfl daemon: {why}\n{USAGE}");
                ExitCode::from(2)
            }
        },
        Some((command, rest)) if command == "lsp" => match LspConfig::from_args(rest) {
            Ok(config) => ExitCode::from(lsp::run(&config)),
            Err(why) => {
                eprintln!("jfl lsp: {why}\n{USAGE}");
                ExitCode::from(2)
            }
        },
        Some((command, rest)) if command == "status" => match StatusConfig::from_args(rest) {
            Ok(config) => match status::status(&config) {
                Ok(text) => print(&text),
                Err(none) => {
                    eprintln!("jfl status: {none}");
                    ExitCode::from(none.code())
                }
            },
            Err(why) => {
                eprintln!("jfl status: {why}\n{USAGE}");
                ExitCode::from(2)
            }
        },
        Some(_) => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}

/// Writes `text`. A reader that has enough (`| head`) is no failure, and `print!` would panic on it.
fn print(text: &str) -> ExitCode {
    let mut out = io::stdout().lock();
    match out.write_all(text.as_bytes()).and_then(|()| out.flush()) {
        Err(e) if e.kind() != io::ErrorKind::BrokenPipe => {
            eprintln!("jfl: the answer could not be written: {e}");
            ExitCode::from(1)
        }
        _ => ExitCode::SUCCESS,
    }
}
