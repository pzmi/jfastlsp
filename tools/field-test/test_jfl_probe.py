"""Self-test of jfl_probe.py over a generated repository: `just field-test-check [JFL]`, seconds."""

import json
import os
import signal
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path

PROBE = Path(__file__).with_name("jfl_probe.py")
JFL = sys.argv.pop(1) if len(sys.argv) > 1 else "jfl"
GIT = [
    "git",
    "-c",
    "user.name=t",
    "-c",
    "user.email=t@example.invalid",
    "-c",
    "commit.gpgsign=false",
]


class Probe(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.scratch = Path(scratch.name).resolve()
        self.repo, self.out = self.scratch / "secretrepo", self.scratch / "out"
        home = self.repo / "secretmodule/src/main/java/secretpkg"
        home.mkdir(parents=True)
        for n in range(12):
            uses = "".join(f" SecretType{m} f{m};" for m in range(n))
            (home / f"SecretType{n}.java").write_text(
                f"package secretpkg;\nclass SecretType{n} {{{uses} }}\n"
            )
        self.git("init", "--quiet")
        self.git("add", ".")
        self.git("commit", "--quiet", "-m", "one")
        self.git("worktree", "add", "--quiet", "--detach", str(self.scratch / "secrettree"))
        # Any hook of the project's that runs leaves a mark.
        self.mark = self.scratch / "hook-ran"
        for name in ("post-checkout", "pre-commit", "post-commit", "post-index-change"):
            hook = self.repo / ".git/hooks" / name
            hook.parent.mkdir(exist_ok=True)
            hook.write_text(f"#!/bin/sh\ntouch '{self.mark}'\n")
            hook.chmod(0o755)
        self.before = self.state()

    def git(self, *args):
        done = subprocess.run([*GIT, "-C", str(self.repo), *args], capture_output=True, check=True)
        return done.stdout

    def state(self):
        trees = [self.repo, self.scratch / "secrettree"]
        files = {p: p.stat().st_mtime_ns for t in trees for p in t.rglob("*.java")}
        return self.git("worktree", "list"), self.git("stash", "list"), files

    def start(self, **more):
        args = ["--jfl", JFL, "--out", str(self.out), "--fresh", "--types", "4", "--rounds", "1"]
        return subprocess.Popen(
            [sys.executable, str(PROBE), str(self.repo), *args],
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            text=True,
            **more,
        )

    def left(self):
        """The daemons and state directories of a probe that are there now."""
        ps = subprocess.run(["ps", "-ww", "-axo", "args="], capture_output=True, text=True).stdout
        running = {row for row in ps.splitlines() if "jfl daemon" in row and "/jfl-probe-" in row}
        return running | {str(p) for p in Path("/tmp").glob("jfl-probe-*")}

    def check_clean(self, there_before):
        self.assertEqual(self.left() - there_before, set())
        self.assertEqual(self.state(), self.before)
        self.assertFalse(self.mark.exists(), "a hook of the project ran")

    def test_should_pass_and_name_nothing_when_the_run_finishes(self):
        # given
        there = self.left()

        # when
        probe = self.start()
        output, _ = probe.communicate(timeout=120)

        # then
        self.assertEqual(probe.returncode, 0, output)
        text = next(self.out.glob("summary-*.json")).read_text()
        summary = json.loads(text)
        self.assertTrue(summary["finished"])
        self.assertNotIn("secret", text.lower())
        self.assertNotIn(str(self.scratch), text)
        self.assertEqual({k: v for k, v in summary["checks"].items() if v["fail"]}, {})
        self.check_clean(there)

    def test_should_remove_what_it_made_when_it_is_stopped_in_the_edits(self):
        # given
        there = self.left()
        probe = self.start()
        while "throwaway" not in (line := probe.stdout.readline()):
            self.assertTrue(line, "the probe ended early")
        deadline = time.monotonic() + 30
        while len(self.git("worktree", "list").splitlines()) < 3 and time.monotonic() < deadline:
            time.sleep(0.01)

        # when
        os.kill(probe.pid, signal.SIGTERM)
        probe.communicate(timeout=60)

        # then
        self.assertNotEqual(probe.returncode, 0)
        self.check_clean(there)


if __name__ == "__main__":
    unittest.main()
