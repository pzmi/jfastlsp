//! `xtask force-conditions` (FND-06) over a scratch repository of two crates without dependencies, with
//! the real git, cargo and nextest: each case commits one change and asks which of its conditions no test
//! needs. Every forced condition is a nested build, so the cases are in nextest's `nested-cargo` group
//! (.config/nextest.toml).

mod support;

use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

type TestResult = Result<(), Box<dyn Error>>;

/// What the scratch repository begins with: `door`, and `house`, whose tests are the only ones of `even`.
const FILES: [(&str, &str); 6] = [
    (
        "Cargo.toml",
        "[workspace]\nmembers = [\"door\", \"house\"]\nresolver = \"3\"\n",
    ),
    (
        "Cargo.lock",
        "version = 4\n\n[[package]]\nname = \"door\"\nversion = \"0.1.0\"\n\n[[package]]\nname = \"house\"\nversion = \"0.1.0\"\ndependencies = [\n \"door\",\n]\n",
    ),
    (
        "door/Cargo.toml",
        "[package]\nname = \"door\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    ),
    ("door/src/lib.rs", "\n"),
    (
        "house/Cargo.toml",
        "[package]\nname = \"house\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\ndoor = { path = \"../door\" }\n",
    ),
    ("house/src/lib.rs", "\n"),
];

/// A change with one check that no test needs: that the door is there.
const DOOR: &str = r#"pub fn small(n: u32) -> bool {
    n < 10
}

pub fn door(n: u32, there: bool) -> &'static str {
    if small(n)
        && there
    {
        "open"
    } else {
        "shut"
    }
}

pub fn even(n: u32) -> bool {
    n % 2 == 0
}

pub fn marked(n: u32) -> u32 {
    let mut n = n;
    n |= 4;
    n
}

#[cfg(test)]
mod tests {
    #[test]
    fn small_and_there() {
        assert_eq!([super::door(1, true), super::door(20, true)], ["open", "shut"]);
    }
}
"#;

const HOUSE: &str =
    "#[test]\nfn even() {\n    assert_eq!([1, 2].map(door::even), [false, true]);\n}\n";

fn printed(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

/// The scratch repository of one case.
struct World {
    repo: PathBuf,
}

impl World {
    fn new(case: &str) -> Result<Self, Box<dyn Error>> {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join("force-conditions")
            .join(case);
        if dir.try_exists()? {
            fs::remove_dir_all(&dir)?;
        }
        let world = Self {
            repo: dir.join("repo"),
        };
        let root = support::manifest_dir().join("../..");
        for file in [
            "rust-toolchain.toml",
            "mise.toml",
            "mise.lock",
            "tools/versions.toml",
        ] {
            world.write(file, &fs::read_to_string(root.join(file))?)?;
        }
        world.git(&["init", "-q"])?;
        world.commit(&FILES)?;
        Ok(world)
    }

    fn write(&self, file: &str, text: &str) -> TestResult {
        let file = self.repo.join(file);
        fs::create_dir_all(file.parent().ok_or("no directory")?)?;
        Ok(fs::write(file, text)?)
    }

    fn git(&self, args: &[&str]) -> Result<String, Box<dyn Error>> {
        let output = Command::new("git")
            .args(["-c", "user.name=a", "-c", "user.email=a@example.com"])
            .args(["-c", "commit.gpgsign=false"])
            .args(args)
            .current_dir(&self.repo)
            .output()?;
        assert!(output.status.success(), "{}", printed(&output));
        Ok(String::from_utf8(output.stdout)?)
    }

    fn commit(&self, files: &[(&str, &str)]) -> TestResult {
        for (file, text) in files {
            self.write(file, text)?;
        }
        self.git(&["add", "."])?;
        self.git(&["commit", "-q", "-m", "a change"])?;
        Ok(())
    }

    /// `xtask force-conditions <args>` for the repository: its exit code and what it said.
    fn force(&self, args: &[&str]) -> Result<(Option<i32>, String), Box<dyn Error>> {
        let mut command = Command::new(env!("CARGO_BIN_EXE_xtask"));
        command
            .arg("--root")
            .arg(&self.repo)
            .arg("force-conditions")
            .args(args)
            .current_dir(&self.repo)
            .env_clear()
            .env("CARGO_TARGET_DIR", self.repo.with_file_name("target"));
        for var in ["PATH", "HOME", "RUSTUP_HOME", "CARGO_HOME"] {
            if let Some(value) = std::env::var_os(var) {
                command.env(var, value);
            }
        }
        let output = command.output()?;
        Ok((output.status.code(), printed(&output)))
    }
}

#[test]
fn should_name_the_one_check_that_no_test_needs_when_a_range_adds_it() -> TestResult {
    // given: beside it checks that are needed, one of them by the other crate only, and a number
    let world = World::new("survivor")?;
    world.commit(&[("door/src/lib.rs", DOOR), ("house/tests/even.rs", HOUSE)])?;
    // and what the caller has not committed, and a checkout that a killed run left
    world.write("door/src/lib.rs", "not Rust\n")?;
    let before = world.git(&["status", "--porcelain"])?;
    let left = world
        .repo
        .with_file_name("target")
        .join("force-conditions/tree");
    fs::create_dir_all(left.parent().ok_or("no directory")?)?;
    world.git(&["worktree", "add", "-q", "--detach", &left.to_string_lossy()])?;
    // when
    let (code, said) = world.force(&["HEAD"])?;
    // then
    assert_eq!(code, Some(0), "{said}");
    // and what the tests of its own crate leave is put to the other's, by the command that is named
    let (_, command) = said
        .split_once("with: just force-conditions ")
        .ok_or("no command")?;
    let args: Vec<&str> = command.split_whitespace().collect();
    let (code, said) = world.force(&args)?;
    assert_eq!(code, Some(0), "{said}");
    let (_, end) = said.split_once("\n\n").ok_or("no end")?;
    let survived = "3 forced, 1 survived; 0 more did not compile\n  door/src/lib.rs:7: `there` made true\nconditions only: a statement that is left out is not tried\n";
    assert_eq!(end, survived, "{said}");
    // and a run that takes the rest of that file leaves out the first
    let (code, said) = world.force(&["HEAD", "door/src/lib.rs", "5"])?;
    assert_eq!(code, Some(0), "{said}");
    assert!(said.contains("6 of 10 conditions to force\n"), "{said}");
    assert!(!said.contains("\n4: ") && said.contains("\n5: "), "{said}");
    // and nothing of the caller's is touched, and no checkout stays
    let kept = fs::read_to_string(world.repo.join("door/src/lib.rs"))?;
    assert_eq!(
        (kept.as_str(), world.git(&["status", "--porcelain"])?),
        ("not Rust\n", before)
    );
    assert_eq!(world.git(&["worktree", "list"])?.lines().count(), 1);
    Ok(())
}

#[test]
fn should_fail_when_the_tests_are_red_before_anything_is_forced() -> TestResult {
    // given
    let world = World::new("red")?;
    let wrong = DOOR.replace(r#"["open", "shut"]"#, r#"["shut", "open"]"#);
    world.commit(&[("door/src/lib.rs", &wrong)])?;
    // when
    let (code, said) = world.force(&["HEAD"])?;
    // then
    assert_eq!(code, Some(1), "{said}");
    assert!(
        said.contains("the tests of door are red before anything is forced"),
        "{said}"
    );
    assert!(!said.contains("SURVIVED"), "{said}");
    Ok(())
}

#[test]
fn should_fail_when_nothing_was_forced() -> TestResult {
    // given: a range without a condition, one with none that is a bool, and one that does not exist
    let world = World::new("nothing")?;
    let marked = "pub fn marked(n: &mut u32) {\n    *n |= 4;\n}\n";
    world.commit(&[("door/src/lib.rs", "pub fn f() {}\n")])?;
    world.commit(&[("door/src/lib.rs", marked)])?;
    let why = [
        (
            "HEAD~2..HEAD~1",
            "no condition on the lines that were asked about",
        ),
        ("HEAD", "none of them compiles"),
        ("HEAD house", "no condition on the lines"),
        ("HEAD 3", "no condition on the lines"),
        ("nowhere", "git rev-parse"),
    ];
    for (range, why) in why {
        // when
        let args: Vec<&str> = range.split(' ').collect();
        let (code, said) = world.force(&args)?;
        // then
        assert_eq!(code, Some(1), "{range}: {said}");
        assert!(said.contains(why), "{range}: {said}");
    }
    Ok(())
}
