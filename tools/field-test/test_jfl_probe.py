"""Self-test of jfl_probe.py over a generated repository: `just field-test-check [JFL]`, seconds."""

import contextlib
import io
import json
import os
import re
import shutil
import signal
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path

# Importing the probe leaves no `__pycache__` in the checkout.
sys.dont_write_bytecode = True
from jfl_probe import (  # noqa: E402
    COUNTS,
    OTHER_EXTENSIONS,
    PROCESSORS,
    Lsp,
    Report,
    git,
    library_check,
    named_elsewhere,
    other_sources,
    remove_worktree,
    stop_daemon,
    why_incomplete,
)

OTHER_LASTING = "files in other languages (lasting)"
# How many calls of the probe's own project each check asks about.
LIBRARY = {
    "a method that a JAR has is not taken for the project's": 3,
    "a call that no JAR's method can take keeps its definition": 4,
}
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

    def left(self, pid):
        """The daemons and directories of the run `pid` that are there now. Another checkout's test
        may run at the same time."""
        ps = subprocess.run(["ps", "-ww", "-axo", "args="], capture_output=True, text=True).stdout
        mine = f"/jfl-probe-{pid}-"
        running = {row for row in ps.splitlines() if "jfl daemon" in row and mine in row}
        trees = Path(tempfile.gettempdir()).glob(f"jfl-probe-tree-{pid}-*")
        return running | {str(p) for p in (*Path("/tmp").glob(mine[1:] + "*"), *trees)}

    def check_clean(self, pid):
        self.assertEqual(self.left(pid), set())
        self.assertEqual(self.state(), self.before)
        self.assertFalse(self.mark.exists(), "a hook of the project ran")

    def test_should_pass_and_name_nothing_when_the_run_finishes(self):
        # given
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
        self.assertEqual({k: summary["checks"][k]["pass"] for k in LIBRARY}, LIBRARY)
        self.check_clean(probe.pid)

    def test_should_fail_when_what_the_jar_has_is_offered_as_the_project_s(self):
        # given: a JAR whose class has nothing, as one that jfl did not read
        made = Path(tempfile.mkdtemp(prefix=f"jfl-probe-{os.getpid()}-", dir="/tmp")).resolve()
        report, before = Report(), len(Lsp.started)

        # when
        try:
            library_check(shutil.which(JFL), made, report, methods=(), seconds=2)
        finally:
            for lsp in Lsp.started[before:]:
                lsp.close()
            stop_daemon(made / "state")
            shutil.rmtree(made)

        # then: only those that the JAR's names decide
        failed = {k: row["fail"] for k, row in report.checks.items() if row["fail"]}
        self.assertEqual(failed, {k: n for k, n in LIBRARY.items() if "is not taken" in k})
        self.assertEqual(len(report.details), 3)

    def run_reading_only(self, *extra):
        """The probe's summary over the repository as it now is, without the edits, and its text."""
        self.before = self.state()
        probe = self.start("--no-edits", "--worktrees", "1", *extra)
        output, _ = probe.communicate(timeout=120)
        self.assertEqual(probe.returncode, 0, output)
        self.check_clean(probe.pid)
        text = next(self.out.glob("summary-*.json")).read_text()
        self.assertNotIn("secret", text.lower())
        return json.loads(text)

    def test_should_find_answers_complete_when_kotlin_names_a_type_or_none(self):
        # given: one file that names nothing, one that names every type
        module = self.repo / "secretmodule"
        (module / "SecretNothing.kt").write_text("package secretpkg\n")
        uses = "".join(f"val a{n}: SecretType{n % 12}? = null // \U0001f600\n" for n in range(24))
        (module / "SecretUse.kt").write_text(f"package secretpkg\n{uses}")

        # when
        summary = self.run_reading_only("--types", "12")

        # then
        self.assertEqual(summary["worktrees"][0]["still_incomplete_because"], [])
        self.assertEqual(summary["counts_incomplete_because"], {})
        self.assertEqual(summary["shares"]["answers marked complete"]["no"], 0)
        # No Java file uses the twelfth type, and no definition is asked from a Kotlin file.
        self.assertEqual(summary["times"]["definition"]["n"], 11)
        self.assertEqual({k: v for k, v in summary["checks"].items() if v["fail"]}, {})
        self.assertEqual(
            summary["checks"]["an answer marked complete has every use"], {"pass": 12, "fail": 0}
        )

    def test_should_give_a_lasting_reason_when_a_file_may_use_a_type_unlisted(self):
        # given: a renaming import names one type, and its other places cannot be listed
        module = self.repo / "secretmodule"
        (module / "SecretUse.kt").write_text(
            "package secretuse\nimport secretpkg.SecretType0 as Hidden\nval a: Hidden? = null\n"
        )

        # when
        summary = self.run_reading_only("--types", "12")

        # then: the first file's type is that one
        self.assertEqual(
            summary["worktrees"][0]["still_incomplete_because"], ["files in other languages"]
        )
        self.assertEqual(set(summary["counts_incomplete_because"]), {OTHER_LASTING})
        self.assertGreater(summary["shares"]["answers marked complete"]["yes"], 0)
        self.assertEqual({k: v for k, v in summary["checks"].items() if v["fail"]}, {})

    def test_should_give_the_reason_for_every_type_when_an_aspect_is_there(self):
        # given
        (self.repo / "secretmodule/SecretAspect.aj").write_text("aspect SecretAspect {}\n")

        # when
        summary = self.run_reading_only()

        # then
        self.assertEqual(set(summary["counts_incomplete_because"]), {OTHER_LASTING})
        self.assertEqual(summary["shares"]["answers marked complete"]["yes"], 0)

    def test_should_count_what_can_keep_answers_incomplete_when_a_processor_is_used(self):
        # given
        module = self.repo / "secretmodule"
        (module / "SecretNothing.kt").write_text("package secretpkg\n")
        (module / "build.gradle").write_text("dependencies { testAnnotationProcessor 'secret' }\n")
        (module / "src/main/java/secretpkg/SecretMapper.java").write_text(
            "package secretpkg;\nimport javax.inject.Inject;\nimport javax.injected.No;\n"
            "class SecretMapper {}\n"
        )

        # when
        summary = self.run_reading_only()

        # then
        self.assertEqual(
            summary["repository"],
            {
                "other_language_files": {".kt": 1},
                "java_files_importing_a_processor": {"javax.inject": 1},
                "build_files": 1,
                "build_files_naming": {"annotationProcessor": 1, "kapt": 0, "ksp": 0},
            },
        )
        # The file with the processor is judged incomplete for it, and nothing else is (ADR 0043).
        self.assertEqual(
            summary["worktrees"][0]["still_incomplete_because"], ["generated sources"]
        )
        self.assertGreater(summary["shares"]["answers marked complete"]["yes"], 0)

    def test_should_remove_what_it_made_when_it_is_stopped_in_the_edits(self):
        # given
        probe = self.start()
        while "throwaway" not in (line := probe.stdout.readline()):
            self.assertTrue(line, "the probe ended early")
        deadline = time.monotonic() + 30
        # By the kit's `git`: the probe is adding a worktree now, and a plain one can fail on it.
        while len(git(self.repo, "worktree", "list").splitlines()) < 3:
            self.assertLess(time.monotonic(), deadline)
            time.sleep(0.01)

        # when
        os.kill(probe.pid, signal.SIGTERM)
        probe.communicate(timeout=60)

        # then
        self.assertNotEqual(probe.returncode, 0)
        self.check_clean(probe.pid)

    def other_git(self, script):
        """The environment in which `git` is the shell `script`, and Git itself is `$GIT`."""
        shim = self.scratch / "bin/git"
        shim.parent.mkdir()
        shim.write_text(f"#!/bin/sh\nGIT='{shutil.which('git')}'\n{script}")
        shim.chmod(0o755)
        return {**os.environ, "PATH": f"{shim.parent}{os.pathsep}{os.environ['PATH']}"}

    def test_should_finish_when_each_look_at_the_worktrees_meets_one_half_added(self):
        # given: every other `git worktree` command finds the entry of `secretother` as it is between the
        # creation of `commondir` and the write
        self.git("worktree", "add", "--quiet", "--detach", str(self.scratch / "secretother"))
        self.mark.unlink(missing_ok=True)
        self.before = self.state()
        entry, met = self.repo / ".git/worktrees/secretother", self.scratch / "met"
        env = self.other_git(
            f"""
case " $* " in *" worktree "*) ;; *) exec "$GIT" "$@" ;; esac
if [ -e '{entry}/whole' ]; then
    mv '{entry}/whole' '{entry}/commondir'
    exec "$GIT" "$@"
fi
mv '{entry}/commondir' '{entry}/whole'
: > '{entry}/commondir'
"$GIT" "$@"
code=$?
echo "$code $*" >> '{met}'
exit $code
"""
        )

        # when
        probe = self.start("--worktrees", "1", env=env)
        output, _ = probe.communicate(timeout=120)

        # then: Git failed once at each of the list, the add, the removal and the last list
        self.assertEqual(probe.returncode, 0, output)
        met = [line.split(" worktree ") for line in met.read_text().splitlines()]
        self.assertEqual({code.split()[0] for code, _ in met}, {"128"})
        self.assertEqual([what.split()[0] for _, what in met], ["list", "add", "remove", "list"])
        self.check_clean(probe.pid)

    def held_in_the_add(self):
        """The entry of the probe's own worktree, and an environment whose `git worktree add` creates its
        `commondir`, never writes it, and removes what it made on SIGTERM, as Git does."""
        entry = self.repo / ".git/worktrees/tree"
        return entry, self.other_git(
            f"""
case " $* " in *" worktree add "*) ;; *) exec "$GIT" "$@" ;; esac
trap 'rm -r "{entry}"; exit 143' TERM
mkdir '{entry}'
echo '{self.scratch}/secretgone/.git' > '{entry}/gitdir'
: > '{entry}/commondir'
while :; do sleep 0.05; done
"""
        )

    def test_should_leave_no_half_added_worktree_when_it_is_stopped_while_git_adds_one(self):
        # given
        entry, env = self.held_in_the_add()
        probe = self.start("--worktrees", "1", env=env)
        deadline = time.monotonic() + 60
        while not (entry / "commondir").exists():
            self.assertLess(time.monotonic(), deadline)
            self.assertIsNone(probe.poll(), "the probe ended early")
            time.sleep(0.01)

        # when
        os.kill(probe.pid, signal.SIGTERM)
        probe.communicate(timeout=60)

        # then
        self.assertNotEqual(probe.returncode, 0)
        self.check_clean(probe.pid)

    def test_should_leave_no_half_added_worktree_when_the_stop_comes_as_git_starts(self):
        # given: the signal comes when Git runs and its `Popen` has not returned
        entry, env = self.held_in_the_add()
        starts = f"""
import os, pathlib, signal, subprocess, sys, time
sys.dont_write_bytecode = True
sys.path.insert(0, {str(PROBE.parent)!r})
import jfl_probe
class Stopped(subprocess.Popen):
    def __init__(self, args, **more):
        super().__init__(args, **more)
        if "add" in args and "worktree" in args:
            while not pathlib.Path({str(entry / "commondir")!r}).exists():
                time.sleep(0.01)
            os.kill(os.getpid(), signal.SIGTERM)
subprocess.Popen = Stopped
jfl_probe.main()
"""
        args = [str(self.repo), "--jfl", JFL, "--out", str(self.out), "--fresh", "--types", "1"]

        # when
        probe = subprocess.Popen(
            [sys.executable, "-c", starts, *args, "--worktrees", "1"],
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            text=True,
            env=env,
        )
        output, _ = probe.communicate(timeout=60)

        # then
        self.assertEqual(probe.returncode, 128 + signal.SIGTERM, output)
        self.check_clean(probe.pid)

    def test_should_say_how_to_remove_the_worktree_when_the_list_cannot_be_read(self):
        # given
        no_repository = self.scratch / "secretempty"
        no_repository.mkdir()
        tree = no_repository / "own/tree"

        # when
        with contextlib.redirect_stderr(io.StringIO()) as said:
            remove_worktree(no_repository, tree)

        # then
        self.assertIn(f"git worktree remove --force --force {tree}", said.getvalue())

    def test_should_leave_out_a_worktree_when_git_is_still_adding_it(self):
        # given: an entry as it is before `commondir` is there, with which no Git command works in the worktree
        late = self.scratch / "secretlate"
        self.git("worktree", "add", "--quiet", "--detach", str(late))
        self.mark.unlink(missing_ok=True)
        entry = self.repo / ".git/worktrees/secretlate"
        (entry / "locked").write_text("initializing\n")
        (entry / "commondir").unlink()

        # when
        summary = self.run_reading_only("--worktrees", "3")

        # then
        self.assertEqual(len(summary["worktrees"]), 2)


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

        # when
        probe = subprocess.Popen(
            [sys.executable, str(PROBE.with_name("jdtls_compare.py")), str(self.repo)]
            + ["--jfl", JFL, "--jdtls", str(jdtls), "--wait", "30"],
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
        )
        output, errors = probe.communicate(timeout=120)

        # then
        self.assertEqual(probe.returncode, 0, errors)
        self.assertNotIn("secret", output.lower())
        rows = json.loads(output)["runs"]
        self.assertEqual(
            [(r["server"], r["worktrees"]) for r in rows],
            [("jfl", 1), ("jfl", 3), ("jdtls", 1), ("jdtls", 3)],
        )
        for row in rows:
            self.assertEqual(len(row["first_definition_s"]), row["worktrees"])
            self.assertNotIn(None, row["first_definition_s"])
            self.assertGreater(row["resident_mb"], 0)
            self.assertEqual(row["servers_failed"], [])
        self.check_clean(probe.pid)


class Elsewhere(unittest.TestCase):
    setUp, git, state = Probe.setUp, Probe.git, Probe.state

    def test_should_find_each_place_a_complete_answer_must_list_when_other_languages_name_a_type(self):
        # given
        script = self.repo / "build/src/main/kotlin/secret.gradle.kts"
        texts = {
            "SecretUse.KT": "// SecretType1\nval \U0001f600 = 1; val a: SecretType1 = SecretType10\n",
            "page.jsp": 'é"SecretType1"é\n',
            "build.gradle": "// SecretType1\n",
            "Notes.md": "SecretType1\n",
        }
        for name, text in texts.items():
            (self.repo / name).write_text(text)
        (self.repo / "Binary.kt").write_bytes(b"\xff SecretType1")
        script.parent.mkdir(parents=True)
        script.write_text("SecretType1\n")

        # when
        places = named_elsewhere("SecretType1", other_sources(self.repo))

        # then: columns count UTF-16 units
        self.assertEqual(
            places,
            {
                (str(self.repo / "SecretUse.KT"), 0, 3),
                (str(self.repo / "SecretUse.KT"), 1, 19),
                (str(self.repo / "page.jsp"), 0, 2),
                (str(script), 0, 0),
            },
        )


class Lists(unittest.TestCase):
    def test_should_hold_jfl_s_own_lists_when_they_change(self):
        # given
        crates = PROBE.parents[2] / "crates"
        languages = (crates / "jfl-application/src/languages.rs").read_text()
        processors = (crates / "jfl-lang-java/src/processors.rs").read_text()

        # when
        extensions = re.search(r"OTHER_JVM_EXTENSIONS: [^=]*= \[(.*?)\n\];", languages, re.S)
        packages = re.search(r"PROCESSOR_PACKAGES: [^=]*= \[(.*?)\n\];", processors, re.S)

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
        head = "references: 1 proved, 2 possible, "
        note = " (textDocument/references lists at most 1 possible)"
        unread = "references: 1 place with this name in other files, not checked; "
        texts = [
            f"`exact`\n\n{head}incomplete: {kotlin}{note}\n\nmodule `:`",
            f"`exact`\n\n{head}incomplete for now: deadline",
            f"`exact (incomplete: {partly})`\n\n{head}incomplete: {kotlin}; 2 more; for now: as above",
            f"`exact (incomplete: {partly})`\n\n{head}incomplete for now: as above; deadline",
            f"`exact`\n\n{head}incomplete",
            f"`exact`\n\n{head}complete{note}",
            f"`exact`\n\n{unread}incomplete: {kotlin}{note}",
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
                (["files in other languages"], []),
            ],
        )

    def test_should_count_all_the_places_when_hover_checked_some_of_them(self):
        # given
        texts = [
            "references: 12 proved, 3 possible, complete",
            "references: 259 proved, 12 only the build has to confirm, 48 possible, complete (textDocument/references lists at most 50 possible)",
            "references: 3 proved, 1 possible in this file; 40 places with this name in other files, not checked; complete",
            "references: 393 places with this name in other files, not checked; incomplete for now: deadline (textDocument/references checks them)",
        ]

        # when
        read = [COUNTS.search(text).group(1, 2, 3, 4, 5) for text in texts]

        # then
        self.assertEqual(
            read,
            [
                ("12", None, "3", None, "complete"),
                ("259", "12", "48", None, "complete"),
                ("3", None, "1", "40", "complete"),
                (None, None, None, "393", None),
            ],
        )


if __name__ == "__main__":
    unittest.main()
