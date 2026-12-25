//! The tree a program was built from, held against the tree it is run for (FND-20).
//!
//! A test or a bench finds the repository by the `CARGO_MANIFEST_DIR` compiled into it. Cargo gives a
//! crate of the workspace the same name in every worktree and calls a program fresh by the times of its
//! sources, so of two worktrees that share a target directory one may be handed the program the
//! other built. It then judges the other tree, or a tree that is gone, and a bench compares a build
//! with itself. Cargo and nextest start tests and benches in their package's directory, so the checkout
//! a program is started in names the tree it is run for. That holds for a program started by its
//! path as well, where cargo sets no variable to compare.
//!
//! **What it cannot see:** a crate linked into the program that is neither the program nor this
//! one. One target directory per worktree (fnd §11.2) is what rules that out.
//!
//! `jfl-testkit` has the same check for the product's tests and benches, and `tools/xtask/tests/support/`
//! for xtask's: neither may depend on this crate, nor this one on them (fnd §2.6, §2.7).

use std::io;
use std::path::{Path, PathBuf};

/// The file whose directory is a checkout's root: only the root of this repository has it.
const ROOT_FILE: &str = ".config/gate.sha256";

/// The package directory `compiled` (the caller's `env!("CARGO_MANIFEST_DIR")`), once the program and
/// this library are known to be built from the checkout that `started_in` lies in. A program started
/// outside every checkout is run for none, so it passes.
///
/// Pinned by `checkout::tests` and tests/architecture.rs
/// (`should_fail_and_name_both_trees_when_the_program_is_run_for_another_worktree`).
///
/// # Errors
///
/// The program or this library was built from another checkout; the message names both.
pub fn built_here(compiled: &str, started_in: io::Result<PathBuf>) -> Result<PathBuf, String> {
    let started_in = started_in.map_err(|e| format!("no current directory: {e}"))?;
    for built in [compiled, env!("CARGO_MANIFEST_DIR")] {
        same_checkout(Path::new(built), &started_in)?;
    }
    Ok(PathBuf::from(compiled))
}

/// [`built_here`] for the directory the caller was started in.
///
/// # Panics
///
/// With its message, when it refuses: a test's helper has nobody to hand an error to.
#[must_use]
pub fn manifest_dir(compiled: &str) -> PathBuf {
    let here = built_here(compiled, std::env::current_dir());
    assert!(here.is_ok(), "{}", here.err().unwrap_or_default());
    here.unwrap_or_default()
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Two checkouts and a third inside the first, removed when dropped.
    struct Checkouts(PathBuf);

    impl Checkouts {
        fn new(name: &str) -> Self {
            let root =
                std::env::temp_dir().join(format!("jfl-checkout-{name}-{}", std::process::id()));
            let made = Checkouts(root.clone());
            for tree in ["a", "b", "a/.worktrees/c"] {
                let config = root.join(tree).join(".config");
                std::fs::create_dir_all(root.join(tree).join("tools/t")).unwrap();
                std::fs::create_dir_all(&config).unwrap();
                std::fs::write(config.join("gate.sha256"), "").unwrap();
            }
            made
        }

        fn at(&self, path: &str) -> PathBuf {
            self.0.join(path)
        }
    }

    impl Drop for Checkouts {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn should_accept_a_program_when_it_is_started_in_the_checkout_it_was_built_from() {
        // given
        let trees = Checkouts::new("own");
        let built = trees.at("a/tools/t");

        // when
        let verdicts =
            ["a", "a/tools", "a/tools/t"].map(|dir| same_checkout(&built, &trees.at(dir)));

        // then
        assert_eq!(verdicts, [Ok(()), Ok(()), Ok(())]);
    }

    #[test]
    fn should_name_both_trees_when_the_program_was_built_from_another_worktree() {
        // given: a worktree beside it, one inside it, and the one around it
        let trees = Checkouts::new("other");
        let cases = [("a", "b"), ("a", "a/.worktrees/c"), ("a/.worktrees/c", "a")];

        for (from, here) in cases {
            // when
            let refused = same_checkout(&trees.at(from).join("tools/t"), &trees.at(here));

            // then
            let why = refused.unwrap_err();
            let named = format!(
                "built from {} and is run for {}:",
                trees.at(from).display(),
                trees.at(here).display()
            );
            assert!(why.contains(&named), "{why}");
        }
    }

    #[test]
    fn should_name_both_trees_when_the_one_it_was_built_from_is_gone() {
        // given: the worktree a landing built in, removed when it ended (2026-12-25)
        let trees = Checkouts::new("gone");
        let built = trees.at("landed/tree/tools/t");

        // when
        let refused = same_checkout(&built, &trees.at("b/tools/t"));

        // then
        let why = refused.unwrap_err();
        assert!(
            why.contains(&trees.at("landed/tree").display().to_string()),
            "{why}"
        );
        assert!(why.contains(&trees.at("b").display().to_string()), "{why}");
    }

    #[test]
    fn should_accept_a_program_when_it_is_started_outside_every_checkout() {
        // given: a directory with a file of the marker's name that is not the marker
        let trees = Checkouts::new("outside");
        std::fs::write(trees.at("gate.sha256"), "").unwrap();

        // when
        let verdict = same_checkout(&trees.at("a/tools/t"), &trees.at("."));

        // then
        assert_eq!(verdict, Ok(()));
    }

    #[test]
    fn should_refuse_the_program_when_only_this_library_is_from_another_worktree() {
        // given: a program of the checkout it is started in, linked with this library, which is not
        let trees = Checkouts::new("library");
        let program = trees.at("b/tools/t");

        // when
        let refused = built_here(&program.display().to_string(), Ok(program.clone()));

        // then
        let why = refused.unwrap_err();
        let library = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .unwrap();
        let named = format!(
            "built from {} and is run for {}:",
            library.display(),
            trees.at("b").display()
        );
        assert!(why.contains(&named), "{why}");
    }

    #[test]
    fn should_refuse_the_program_when_only_it_is_from_another_worktree() {
        // given: this library, of the checkout it is started in, linked into a program that is not
        let trees = Checkouts::new("program");
        let program = trees.at("a/tools/t").display().to_string();
        let library = env!("CARGO_MANIFEST_DIR");

        // when
        let refused = built_here(&program, Ok(library.into()));

        // then
        let why = refused.unwrap_err();
        let named = format!("built from {} and is run for ", trees.at("a").display());
        assert!(why.contains(&named), "{why}");
    }
}
