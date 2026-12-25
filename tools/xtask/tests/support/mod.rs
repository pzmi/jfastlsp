//! What xtask's integration tests share: the package directory, once the program is known to be built
//! from the tree it is run for (FND-20; `jfl_architecture::checkout` says why, and its tests pin the
//! same code). xtask depends on no crate of the workspace (fnd §2.7), hence this copy.

use std::path::{Path, PathBuf};

/// The file whose directory is a checkout's root: only the root of this repository has it.
const ROOT_FILE: &str = ".config/gate.sha256";

/// The package directory; panics when the program was built from another checkout. Pinned by
/// tests/versions.rs (`should_fail_and_name_both_trees_when_the_program_is_run_for_another_worktree`).
pub(crate) fn manifest_dir() -> PathBuf {
    let own = Path::new(env!("CARGO_MANIFEST_DIR"));
    let here = std::env::current_dir().map_err(|e| format!("no current directory: {e}"));
    let same = here.and_then(|here| same_checkout(own, &here));
    assert!(same.is_ok(), "{}", same.err().unwrap_or_default());
    own.to_path_buf()
}

/// Refuses a package directory `built` that is not in the checkout around `started_in`: the
/// innermost one, since a worktree may lie inside another.
fn same_checkout(built: &Path, started_in: &Path) -> Result<(), String> {
    let Some(here) = started_in
        .ancestors()
        .find(|dir| dir.join(ROOT_FILE).is_file())
    else {
        return Ok(());
    };
    // Every crate lies two levels below the root (`crates/<name>`, `tools/<name>`).
    let from = built.ancestors().nth(2).unwrap_or(built);
    let same = match (from.canonicalize(), here.canonicalize()) {
        (Ok(from), Ok(here)) => from == here,
        _ => false, // the tree it was built from is gone
    };
    if same {
        return Ok(());
    }
    Err(format!(
        "this program was built from {} and is run for {}: the two worktrees share a target \
         directory, and cargo took the other's build for this one's. Give each its own \
         CARGO_TARGET_DIR, or run `cargo clean --workspace` here first",
        from.display(),
        here.display()
    ))
}
