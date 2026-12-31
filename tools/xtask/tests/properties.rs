//! `xtask properties` and the gate's seed (FND-25), against a cargo that writes down what it is asked.

mod support;

use std::error::Error;
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

type TestResult = Result<(), Box<dyn Error>>;

/// The gate's seed, frozen: a change of it is made on purpose, here too.
const SEED: &str = "20261231";

/// Writes down its seed and arguments. At the seed in `bad` one test fails; `ran` is how many it says it ran.
const CARGO: &str = r#"#!/bin/sh
echo "seed $PROPTEST_RNG_SEED: $*" >> "$FAKE_DIR/log"
ran=$(cat "$FAKE_DIR/ran")
if [ "$PROPTEST_RNG_SEED" = "$(cat "$FAKE_DIR/bad")" ]; then
  echo "        FAIL [   0.025s] (1/2) jfl-a::hostile deep::should_hold" >&2
  echo "     Summary [   0.030s] $ran tests run: 1 passed, 1 failed, 0 skipped" >&2
  echo "        FAIL [   0.025s] (1/2) jfl-a::hostile deep::should_hold" >&2
  exit 100
fi
echo "     Summary [   0.030s] $ran tests run: $ran passed, 0 skipped" >&2
"#;

/// A repository with two property tests in one crate, removed when dropped.
struct World(PathBuf);

impl World {
    fn new(case: &str) -> Result<Self, Box<dyn Error>> {
        let dir =
            std::env::temp_dir().join(format!("xtask-properties-{}-{case}", std::process::id()));
        if dir.try_exists()? {
            fs::remove_dir_all(&dir)?;
        }
        let world = Self(dir);
        for dir in [
            "bin",
            "repo/tools",
            "repo/crates/jfl-a/src",
            "repo/crates/jfl-a/tests",
        ] {
            fs::create_dir_all(world.0.join(dir))?;
        }
        let root = support::manifest_dir().join("../..");
        for file in [
            "rust-toolchain.toml",
            "mise.toml",
            "mise.lock",
            "tools/versions.toml",
        ] {
            fs::copy(root.join(file), world.0.join("repo").join(file))?;
        }
        world.write("repo/crates/jfl-a/src/lib.rs", "fn no_test() {}\n")?;
        world.write(
            "repo/crates/jfl-a/tests/hostile.rs",
            "mod deep { proptest! { #[test] fn should_hold(a in 0..9) {} #[test] fn should_stay(b in 0..9) {} } }\n",
        )?;
        for (tool, body) in [("cargo", CARGO), ("cargo-nextest", "#!/bin/sh\n")] {
            world.write(&format!("bin/{tool}"), body)?;
            let chmod = Command::new("chmod")
                .arg("+x")
                .arg(world.0.join("bin").join(tool))
                .output()?;
            assert!(chmod.status.success());
        }
        world.write("bad", "none")?;
        world.write("ran", "2")?;
        let init = Command::new("git")
            .args(["init", "-q"])
            .current_dir(world.0.join("repo"))
            .output()?;
        assert!(init.status.success());
        Ok(world)
    }

    fn write(&self, file: &str, text: &str) -> TestResult {
        Ok(fs::write(self.0.join(file), text)?)
    }

    fn read(&self, file: &str) -> String {
        fs::read_to_string(self.0.join(file)).unwrap_or_default()
    }

    fn xtask(&self, args: &[&str]) -> Result<Output, Box<dyn Error>> {
        let repo = self.0.join("repo");
        let mut path = std::ffi::OsString::from(self.0.join("bin"));
        path.push(":/usr/bin:/bin");
        Ok(Command::new(env!("CARGO_BIN_EXE_xtask"))
            .arg("--root")
            .arg(&repo)
            .args(args)
            .current_dir(&repo)
            .env_clear()
            .env("PATH", path)
            .env("HOME", &self.0)
            .env("TMPDIR", &self.0)
            .env("XDG_CACHE_HOME", self.0.join("cache"))
            .env("FAKE_DIR", &self.0)
            .env("GITHUB_STEP_SUMMARY", self.0.join("summary"))
            .output()?)
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn printed(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

#[test]
fn should_draw_from_the_gates_seed_when_a_stage_runs_the_tests() -> TestResult {
    // given
    let world = World::new("gate")?;

    // when
    let output = world.xtask(&["check-only", "unit-tests", "integration-tests"])?;

    // then
    assert!(output.status.success(), "{}", printed(&output));
    let log = world.read("log");
    assert!(log.lines().count() >= 2, "{log}");
    let seeded = format!("seed {SEED}: nextest run");
    assert!(log.lines().all(|line| line.starts_with(&seeded)), "{log}");
    Ok(())
}

#[test]
fn should_ask_every_property_test_at_each_seed_when_the_first_is_named() -> TestResult {
    // given
    let world = World::new("named")?;

    // when
    let output = world.xtask(&["properties", "3", "18446744073709551615"])?;

    // then
    assert!(output.status.success(), "{}", printed(&output));
    let log = world.read("log");
    let seeds: Vec<&str> = log.lines().filter_map(|l| l.split(':').next()).collect();
    assert_eq!(seeds, ["seed 18446744073709551615", "seed 0", "seed 1"]);
    let filter = "-p jfl-a -E (package(=jfl-a) & test(/(^|::)(should_hold|should_stay)$/))";
    assert!(log.lines().all(|line| line.ends_with(filter)), "{log}");
    assert!(
        world
            .read("summary")
            .contains("2 tests passed at each of 3 seeds"),
        "{}",
        world.read("summary")
    );
    Ok(())
}

#[test]
fn should_draw_another_seed_when_none_is_named() -> TestResult {
    // given
    let world = World::new("fresh")?;

    // when
    let runs = [world.xtask(&["properties"])?, world.xtask(&["properties"])?];

    // then
    assert!(runs.iter().all(|run| run.status.success()));
    let log = world.read("log");
    let seeds: Vec<&str> = log.lines().filter_map(|l| l.split(':').next()).collect();
    assert!(
        matches!(seeds[..], [one, two] if one != two && one != format!("seed {SEED}")),
        "{log}"
    );
    Ok(())
}

#[test]
fn should_name_the_seed_the_test_and_the_command_when_a_test_fails() -> TestResult {
    // given
    let world = World::new("red")?;
    world.write("bad", "8")?;

    // when
    let output = world.xtask(&["properties", "5", "7"])?;

    // then: it ends there
    assert_eq!(output.status.code(), Some(1), "{}", printed(&output));
    assert_eq!(world.read("log").lines().count(), 2);
    let row = "| `jfl-a::hostile deep::should_hold` | `8` | `just properties 1 8` |";
    let summary = world.read("summary");
    assert_eq!(summary.matches(row).count(), 1, "{summary}");
    assert!(printed(&output).contains(row), "{}", printed(&output));
    Ok(())
}

#[test]
fn should_fail_when_fewer_tests_ran_than_there_are() -> TestResult {
    // given
    let world = World::new("fewer")?;
    world.write("ran", "1")?;

    // when
    let output = world.xtask(&["properties"])?;

    // then
    assert_eq!(output.status.code(), Some(1));
    let text = printed(&output);
    assert!(text.contains("after 1 of 2"), "{text}");
    Ok(())
}

#[test]
fn should_fail_when_no_crate_has_a_property_test() -> TestResult {
    // given
    let world = World::new("none")?;
    world.write("repo/crates/jfl-a/tests/hostile.rs", "")?;

    // when
    let output = world.xtask(&["properties"])?;

    // then
    assert_eq!(output.status.code(), Some(1));
    assert!(world.read("log").is_empty());
    Ok(())
}
