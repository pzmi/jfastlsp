"""Self-test of jfl_probe.py over a generated repository: `just field-test-check [JFL]`, seconds."""

import json
import os
import re
import signal
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path

# Importing the probe leaves no `__pycache__` in the checkout.
sys.dont_write_bytecode = True
from jfl_probe import OTHER_EXTENSIONS, PROCESSORS, why_incomplete  # noqa: E402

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

    def start(self, *extra, **more):
        args = ["--jfl", JFL, "--out", str(self.out), "--fresh", "--types", "4", "--rounds", "1"]
        args += extra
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

    def test_should_say_why_counts_are_incomplete_when_a_kotlin_file_is_there(self):
        # given
        module = self.repo / "secretmodule"
        (module / "SecretUse.kt").write_text("package secretpkg\n")
        (module / "build.gradle").write_text("dependencies { testAnnotationProcessor 'secret' }\n")
        (module / "src/main/java/secretpkg/SecretMapper.java").write_text(
            "package secretpkg;\nimport javax.inject.Inject;\nimport javax.injected.No;\n"
            "class SecretMapper {}\n"
        )
        self.before = self.state()
        there = self.left()

        # when
        probe = self.start("--no-edits", "--worktrees", "1")
        output, _ = probe.communicate(timeout=120)

        # then
        self.assertEqual(probe.returncode, 0, output)
        text = next(self.out.glob("summary-*.json")).read_text()
        summary = json.loads(text)
        self.assertNotIn("secret", text.lower())
        self.assertEqual(summary["shares"]["answers marked complete"]["yes"], 0)
        self.assertEqual(
            summary["worktrees"][0]["still_incomplete_because"],
            ["files in other languages", "generated sources"],
        )
        self.assertEqual(
            summary["repository"],
            {
                "other_language_files": {".kt": 1},
                "java_files_importing_a_processor": {"javax.inject": 1},
                "build_files": 1,
                "build_files_naming": {"annotationProcessor": 1, "kapt": 0, "ksp": 0},
            },
        )
        self.assertIn("files in other languages (lasting)", summary["counts_incomplete_because"])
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


class Compare(unittest.TestCase):
    """The comparison against a stand-in for jdtls, which answers from its third request on."""

    setUp, git, state = Probe.setUp, Probe.git, Probe.state
    left, check_clean = Probe.left, Probe.check_clean

    def test_should_time_both_servers_and_leave_nothing_when_a_jdtls_is_given(self):
        # given
        user = self.repo / "secretmodule/src/main/java/secretuser/SecretUser.java"
        user.parent.mkdir()
        user.write_text(
            "package secretuser;\nimport secretpkg.SecretType3;\nclass SecretUser { SecretType3 t; }\n"
        )
        self.git("add", ".")
        self.git("commit", "--quiet", "--no-verify", "-m", "two")
        self.mark.unlink(missing_ok=True)
        self.before = self.state()
        jdtls = self.scratch / "jdtls"
        jdtls.write_text(
            f"#!{sys.executable}\n"
            """
import json, pathlib, sys
asked = 0
while True:
    size = None
    while (line := sys.stdin.buffer.readline()) != b"\\r\\n":
        if not line:
            sys.exit()
        size = int(line.split(b":")[1])
    message = json.loads(sys.stdin.buffer.read(size))
    if message["method"] == "exit":
        sys.exit()
    if "id" not in message:
        continue
    result = {}
    if message["method"] == "textDocument/definition":
        asked += 1
        at = {"line": 1, "character": 6}
        files = pathlib.Path.cwd().rglob("*.java")
        result = [{"uri": f"file://{f}", "range": {"start": at, "end": at}} for f in files]
        result = result if asked > 2 else []
    body = json.dumps({"jsonrpc": "2.0", "id": message["id"], "result": result}).encode()
    sys.stdout.buffer.write(b"Content-Length: %d\\r\\n\\r\\n" % len(body) + body)
    sys.stdout.flush()
"""
        )
        jdtls.chmod(0o755)
        there = self.left()

        # when
        done = subprocess.run(
            [sys.executable, str(PROBE.with_name("jdtls_compare.py")), str(self.repo)]
            + ["--jfl", JFL, "--jdtls", str(jdtls), "--wait", "30"],
            capture_output=True,
            text=True,
            timeout=120,
        )

        # then
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertNotIn("secret", done.stdout.lower())
        rows = json.loads(done.stdout)["runs"]
        self.assertEqual(
            [(r["server"], r["worktrees"]) for r in rows],
            [("jfl", 1), ("jfl", 3), ("jdtls", 1), ("jdtls", 3)],
        )
        for row in rows:
            self.assertEqual(len(row["first_definition_s"]), row["worktrees"])
            self.assertNotIn(None, row["first_definition_s"])
            self.assertGreater(row["resident_mb"], 0)
            self.assertEqual(row["servers_failed"], [])
        self.check_clean(there)


class Lists(unittest.TestCase):
    def test_should_hold_jfl_s_own_lists_when_they_change(self):
        # given
        crates = PROBE.parents[2] / "crates"
        languages = (crates / "jfl-application/src/languages.rs").read_text()
        resolve = (crates / "jfl-lang-java/src/resolve.rs").read_text()

        # when
        extensions = re.search(r"OTHER_JVM_EXTENSIONS: [^=]*= \[(.*?)\n\];", languages, re.S)
        packages = re.search(r"PROCESSOR_PACKAGES: [^=]*= \[(.*?)\n\];", resolve, re.S)

        # then
        self.assertEqual(set(re.findall(r'"([^"]+)"', extensions[1])), set(OTHER_EXTENSIONS))
        self.assertEqual(set(re.findall(r'"([^"]+)"', packages[1])), set(PROCESSORS))


class Reasons(unittest.TestCase):
    def test_should_tell_lasting_reasons_from_passing_ones_when_a_hover_is_read(self):
        # given
        kotlin, partly = (
            "3 files in other languages not indexed",
            "module : partly indexed (1 of 9)",
        )
        head = "references: 1 exact, 2 possible, "
        note = " (textDocument/references may cut them: it sends at most 1 possible)"
        texts = [
            f"`exact`\n\n{head}incomplete: {kotlin}{note}\n\nmodule `:`",
            f"`exact`\n\n{head}incomplete for now: deadline",
            f"`exact (incomplete: {partly})`\n\n{head}incomplete: {kotlin}; 2 more; for now: as above",
            f"`exact (incomplete: {partly})`\n\n{head}incomplete for now: as above; deadline",
            f"`exact`\n\n{head}incomplete",
            f"`exact`\n\n{head}complete{note}",
        ]

        # when
        read = [why_incomplete(text) for text in texts]

        # then
        self.assertEqual(
            read,
            [
                (["files in other languages"], []),
                ([], ["deadline"]),
                (["files in other languages", "more, not named"], ["module partly indexed"]),
                ([], ["deadline", "module partly indexed"]),
                None,
                None,
            ],
        )


if __name__ == "__main__":
    unittest.main()
