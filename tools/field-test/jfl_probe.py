"""Checks `jfl lsp` against a Java repository and its Git worktrees.

Python 3.9 or later, standard library only, macOS and Linux. It never writes to an existing worktree:
the edit tests run in one throwaway worktree it creates and removes, with the project's hooks off.
With --fresh it starts its own daemon and stops that one alone. The summary holds counts, times and
kinds of reason only; names of anything to look at go to a separate file that stays on this machine.
One part asks about a project and a JAR of its own making, in a directory of its own with a daemon and
an empty home of its own: no Gradle or Maven cache of yours is read for it.

    python3 jfl_probe.py /path/to/repo --out ~/jfl-field-test
"""

import argparse
import json
import os
import platform
import queue
import random
import re
import shutil
import signal
import subprocess
import sys
import tempfile
import threading
import time
import zipfile
from pathlib import Path
from urllib.parse import quote, unquote, urlparse

TOKEN = re.compile(
    r'"""(?:\\.|[^\\])*?"""|"(?:\\.|[^"\\\n])*"|\'(?:\\.|[^\'\\\n])*\'|//[^\n]*|/\*.*?\*/', re.S
)
TYPE = re.compile(r"\b(?:class|interface|enum|record)\s+([A-Z][A-Za-z0-9_]{5,})\b")
# What hover says of a declaration's references: what it checked, and how many places in other files it did not.
COUNTS = re.compile(
    r"references: (?:(\d+) (?:proved|exact))?(?:, )?(?:(\d+) only the build has to confirm)?(?:, )?(?:(\d+) possible)?"
    r"(?: in this file)?(?:[,;] )?(?:(\d+) places? with this name in other files, not checked; )?"
    r"(?:(complete)|incomplete(?:( for now)?: (.*?))?)(?: \(textDocument/references .*)?$",
    re.M,
)
STATUS = re.compile(r"incomplete: (.*?)\)`")


def blank(text):
    """The source with comments and literals blanked, every offset kept."""
    return TOKEN.sub(lambda m: re.sub(r"[^\n]", " ", m.group()), text)


def uri_of(path):
    return "file://" + quote(str(path))


def path_of(uri):
    return unquote(urlparse(uri).path)


# No hook or file monitor of the project's runs, nothing is signed, needs a name or repacks the
# repository, which every worktree shares.
QUIET = [
    *("-c", "core.hooksPath=/dev/null", "-c", "core.fsmonitor=false", "-c", "commit.gpgsign=false"),
    *("-c", "user.name=jfl-probe", "-c", "user.email=jfl-probe@example.invalid"),
    *("-c", "gc.auto=0", "-c", "maintenance.auto=false"),
]


# `git worktree add` creates `.git/worktrees/<name>/commondir` and then writes it. Whatever reads the
# list of worktrees in between, another `worktree add` or `remove` too, dies with this (Git 2.43).
HALF_MADE = re.compile(r"failed to read .*commondir")


class Stop:
    """A signal to stop that came while it was held back (`git_once`)."""

    held = False
    number = 0


def git(cwd, *args, check=True):
    """What Git prints. While another process adds a worktree it is asked again, for ten seconds."""
    given_up = time.monotonic() + 10
    while True:
        code, out, err = git_once(cwd, args)
        if not code or not HALF_MADE.search(err) or time.monotonic() > given_up:
            break
        time.sleep(0.02)
    if check and code:
        raise RuntimeError(f"git {' '.join(args)}: {err.strip()}")
    return out


def git_once(cwd, args):
    """Stopped with SIGTERM when this run is: Git then removes the worktree it was adding. Killed, as
    `subprocess.run` does, it can leave an empty `commondir`, and no worktree can be listed, added or
    removed in the repository until someone deletes that entry by hand."""
    # Only the main thread takes signals. One that comes while `Popen` runs would leave a Git that
    # nobody can stop: it waits until there is a process.
    main_thread = threading.current_thread() is threading.main_thread()
    if main_thread:
        Stop.held = True
    process = subprocess.Popen(
        ["git", "-C", str(cwd), *QUIET, *args],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        env={
            **os.environ,
            "GIT_OPTIONAL_LOCKS": "0",
            "GIT_LFS_SKIP_SMUDGE": "1",
            "LC_ALL": "C",  # HALF_MADE is English
        },
        # A group of its own: Git checks the files out in a child, which must stop too.
        start_new_session=True,
    )
    with process:
        try:
            if main_thread:
                Stop.held = False
                if number := Stop.number:
                    Stop.number = 0  # the cleanup asks Git too
                    sys.exit(128 + number)
            out, err = process.communicate()
        except BaseException:
            try:
                os.killpg(process.pid, signal.SIGTERM)
            except OSError:
                pass  # it has just ended
            process.wait()
            raise
    return process.returncode, out, err


def java_files(root):
    out = git(root, "ls-files", "-z", "--cached", "--others", "--exclude-standard", "--", "*.java")
    return sorted({root / p for p in out.split("\0") if p and (root / p).is_file()})


def read(path):
    try:
        return path.read_bytes().decode("utf-8")
    except (OSError, UnicodeDecodeError):
        return None


# What decides whether an answer can be `complete`, counted by the public names below and nothing of the
# project's. The first two are jfl's own lists: `OTHER_JVM_EXTENSIONS`
# (crates/jfl-application/src/languages.rs) and `PROCESSOR_PACKAGES` (crates/jfl-lang-java/src/processors.rs);
# the self-test compares them.
OTHER_EXTENSIONS = (
    *(".kt", ".kts", ".groovy", ".gvy", ".gy", ".gsh", ".scala", ".sc", ".clj", ".cljc", ".xtend"),
    *(".jsp", ".jspf", ".jspx", ".tag", ".tagx", ".aj", ".bsh", ".gsp", ".jte", ".kte"),
)
PROCESSORS = (
    *("lombok", "org.mapstruct", "org.immutables", "com.google.auto", "dagger", "javax.inject"),
    *("jakarta.inject", "io.micronaut", "javax.persistence", "jakarta.persistence"),
    *("org.hibernate.annotations", "com.querydsl", "io.soabase.recordbuilder"),
    *("org.inferred.freebuilder", "org.openjdk.jmh.annotations", "org.openjdk.jcstress.annotations"),
    *("org.jboss.logging.annotations", "jakarta.data", "androidx.room", "org.seasar.doma"),
)
IMPORT = re.compile(r"^\s*import\s+(?:static\s+)?([\w.]+)", re.M)
BUILD_WORDS = {
    "annotationProcessor": re.compile(r"annotationProcessor", re.I),
    "kapt": re.compile(r"\bkapt"),
    "ksp": re.compile(r"\bksp"),
}


def census(root):
    """How many files there are of each kind that can keep an answer from being complete."""
    out = git(root, "ls-files", "-z", "--cached", "--others", "--exclude-standard")
    names = sorted({name for name in out.split("\0") if name})
    build = [n for n in names if n.lower().endswith((".gradle", ".gradle.kts"))]
    # `os.path.splitext` finds no extension in `.kt`, a name that is one and nothing else.
    other = [Path(f"a{Path(n).name}").suffix.lower() for n in names if n not in set(build)]
    using = dict.fromkeys(PROCESSORS, 0)
    for name in names:
        if name.endswith(".java"):
            imports = IMPORT.findall(read(root / name) or "")
            for package in using:
                using[package] += any(f"{i}.".startswith(f"{package}.") for i in imports)
    scripts = [read(root / name) or "" for name in build]
    return {
        "other_language_files": {e: other.count(e) for e in OTHER_EXTENSIONS if e in other},
        "java_files_importing_a_processor": {p: n for p, n in using.items() if n},
        "build_files": len(build),
        "build_files_naming": {
            word: sum(bool(shape.search(s)) for s in scripts) for word, shape in BUILD_WORDS.items()
        },
    }


def position(text, offset):
    """0-based line and UTF-16 column."""
    start = text.rfind("\n", 0, offset) + 1
    return {
        "line": text.count("\n", 0, offset),
        "character": len(text[start:offset].encode("utf-16-le")) // 2,
    }


# What makes an answer incomplete only for now, and every reason by kind: a reason in a hover may
# name the project's modules, so the summary holds the kind alone.
PASSING = {
    "module partly indexed",
    "module stale",
    "module at another generation",
    "module not indexed",
}
PASSING |= {"changes not yet indexed", "index loading", "deadline", "watcher lost events"}
REASONS = [
    (r"^module .* partly indexed", "module partly indexed"),
    (r"^module .* stale", "module stale"),
    (r"^module .* indexed at generation|^completeness computed", "module at another generation"),
    (r"^module .* not indexed$", "module not indexed"),
    (r"not yet indexed$", "changes not yet indexed"),
    (r"^index loading$", "index loading"),
    (r"^deadline$", "deadline"),
    (r"lost events", "watcher lost events"),
    (r"^filesystem not watched$", "filesystem not watched"),
    (r"files? in other (JVM )?languages not indexed$", "files in other languages"),
    (r"^generated sources|annotation processor", "generated sources"),
    (r"syntax error", "syntax errors"),
    (r"^target not resolved", "target not resolved"),
    (r"used without its name", "implicit uses"),
    (r"can change with no event", "paths with no event"),
    (r"^\d+ more$", "more, not named"),
]


def kind_of(reason):
    return next((kind for shape, kind in REASONS if re.search(shape, reason)), "another reason")


def why_incomplete(text):
    """The kinds of reason a hover gives for its counts: (lasting, for now). None when it gives
    none: the counts are complete, or `jfl` is older than the reasons."""
    counts = COUNTS.search(text)
    if not counts or not counts[7]:
        return None
    if counts[6]:
        lasting, passing = "", counts[7]
    else:
        lasting, _, passing = counts[7].partition("; for now: ")
    status = STATUS.search(text)
    above = {kind_of(r) for r in status[1].split("; ")} if status else set()

    def kinds(reasons):
        # `as above` is every reason of the status line, which are then of one sort.
        named = {kind_of(r) for r in reasons.split("; ") if r and r != "as above"}
        return sorted(named | (above if "as above" in reasons.split("; ") else set()))

    return kinds(lasting), kinds(passing)


class Refused(Exception):
    """An error answer, or none in time: counted, and the run goes on."""


class Lsp:
    """One `jfl lsp` process rooted at a worktree."""

    started = []

    def __init__(self, jfl, root, state, limit=0, command=None, options=None, env=None):
        args = command or [jfl, "lsp"] + (["--state-dir", str(state)] if state else [])
        self.process = subprocess.Popen(
            args,
            cwd=root,
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.DEVNULL,
            start_new_session=bool(command),
            env=env,
        )
        Lsp.started.append(self)
        self.why = []
        self.replies = queue.Queue()
        self.last = 0
        threading.Thread(target=self._read, daemon=True).start()
        started = time.perf_counter()
        self.ask(
            "initialize",
            {
                "processId": os.getpid(),
                "rootUri": uri_of(root),
                "capabilities": {},
                "initializationOptions": options or {"referencesLimit": limit},
            },
            300 if command else 60,
        )
        self.initialize_ms = (time.perf_counter() - started) * 1000
        self._send({"method": "initialized", "params": {}})

    def _read(self):
        out = self.process.stdout
        while True:
            size = None
            while True:
                line = out.readline()
                if not line:
                    self.replies.put(None)
                    return
                if line == b"\r\n":
                    break
                if line.lower().startswith(b"content-length:"):
                    size = int(line.split(b":")[1])
            message = json.loads(out.read(size))
            if "id" in message and "method" not in message:
                self.replies.put(message)

    def _send(self, message):
        body = json.dumps({"jsonrpc": "2.0", **message}).encode()
        self.process.stdin.write(b"Content-Length: %d\r\n\r\n" % len(body) + body)
        self.process.stdin.flush()

    def ask(self, method, params, timeout=60):
        self.last += 1
        self._send({"id": self.last, "method": method, "params": params})
        while True:
            try:
                reply = self.replies.get(timeout=timeout)
            except queue.Empty:
                raise Refused(f"{method}: no answer in {timeout} s") from None
            if reply is None:
                self.replies.put(None)
                raise RuntimeError("jfl lsp exited")
            if reply["id"] == self.last:
                if "error" in reply:
                    raise Refused(f"{method}: {reply['error'].get('message')}")
                return reply["result"]

    def at(self, method, path, where, timeout=60):
        params = {"textDocument": {"uri": uri_of(path)}, "position": where}
        if method.endswith("references"):
            params["context"] = {"includeDeclaration": True}
        return self.ask(method, params, timeout)

    def counts(self, path, where):
        """(exact, possible, complete, why not) from hover on a declaration, or None."""
        hover = self.at("textDocument/hover", path, where)
        text = hover["contents"]["value"] if hover else ""
        found = COUNTS.search(text)
        if not found:
            return None
        proved, *possible = (int(n or 0) for n in found.group(1, 2, 3, 4))
        return proved, sum(possible), bool(found[5]), why_incomplete(text)

    def ready(self, path, where):
        """Whether the worktree is indexed and up to date. Answers can still be incomplete then,
        for a lasting reason (a Kotlin file that may use the name unseen, generated sources), kept in `why`. The counts say which
        of their reasons pass; the status line's are judged by their kind."""
        try:
            hover = self.at("textDocument/hover", path, where)
        except Refused:
            self.why = ["a request failed"]
            return False
        text = hover["contents"]["value"] if hover else ""
        found = STATUS.search(text)
        status = {kind_of(reason) for reason in found[1].split("; ")} if found else set()
        lasting, passing = why_incomplete(text) or ([], [])
        self.why = sorted(status | {*lasting, *passing})
        return bool(hover) and not passing and not (PASSING & status) - set(lasting)

    def close(self):
        try:
            self.ask("shutdown", None, 10)
            self._send({"method": "exit"})
            self.process.wait(10)
        except Exception:
            self.process.kill()


class Report:
    def __init__(self):
        self.times = {}
        self.checks = {}
        self.details = []
        self.shares = {}
        self.reasons = {}

    def because(self, reasons):
        """Counts the kinds of reason a hover gave for its incomplete counts."""
        for sort, kinds in zip(("lasting", "for now"), reasons or ()):
            for kind in kinds:
                key = f"{kind} ({sort})"
                self.reasons[key] = self.reasons.get(key, 0) + 1

    def share(self, name, yes):
        row = self.shares.setdefault(name, {"yes": 0, "no": 0})
        row["yes" if yes else "no"] += 1

    def timed(self, name, call):
        started = time.perf_counter()
        value = call()
        self.times.setdefault(name, []).append((time.perf_counter() - started) * 1000)
        return value

    def check(self, name, ok, detail=None):
        row = self.checks.setdefault(name, {"pass": 0, "fail": 0})
        row["pass" if ok else "fail"] += 1
        if not ok and detail:
            self.details.append({"check": name, **detail})

    def summary(self):
        def spread(values):
            values = sorted(values)
            at = lambda q: round(values[min(len(values) - 1, int(q * len(values)))], 1)
            return {"n": len(values), "p50_ms": at(0.5), "p95_ms": at(0.95), "max_ms": at(1)}

        return {
            "times": {k: spread(v) for k, v in self.times.items()},
            "checks": self.checks,
            "shares": self.shares,
            "counts_incomplete_because": self.reasons,
        }


def until(call, good, seconds):
    """Asks until `good` or the deadline; returns (last value, seconds waited)."""
    started = time.monotonic()
    while True:
        value = call()
        waited = time.monotonic() - started
        if good(value) or waited > seconds:
            return value, waited
        time.sleep(0.05)


def sample_types(files, rng, wanted):
    """Types declared once in the whole tree: (name, file, offset), and every blanked source."""
    sources = {}
    declared = {}
    for path in files:
        text = read(path)
        if text is None or "\\u" in text:
            continue
        code = blank(text)
        sources[path] = (text, code)
        for found in TYPE.finditer(code):
            declared.setdefault(found[1], []).append((path, found.start(1)))
    single = [(name, *at[0]) for name, at in sorted(declared.items()) if len(at) == 1]
    rng.shuffle(single)
    return single[:wanted], sources


def other_sources(root):
    """The text of each file in another JVM language. A Gradle script is one only below `src`: any
    other compiles against the build, not against the project's classes."""
    out = git(root, "ls-files", "-z", "--cached", "--others", "--exclude-standard")
    found = {}
    for name in sorted({name for name in out.split("\0") if name}):
        script = name.lower().endswith((".gradle", ".gradle.kts"))
        if "/src/" in f"/{name}" if script else name.lower().endswith(OTHER_EXTENSIONS):
            text = read(root / name)
            if text is not None:
                found[root / name] = text
    return found


def named_elsewhere(name, others):
    """Where those files hold the name, comments and strings included: jfl lists each place."""
    word = re.compile(rf"\b{name}\b", re.A)
    places = set()
    for path, text in others.items():
        for found in word.finditer(text):
            where = position(text, found.start())
            places.add((str(path), where["line"], where["character"]))
    return places


def expected_places(name, declaration, sources):
    """Where the name is written in code, apart from its declaration and its constructors."""
    word = re.compile(rf"\b{name}\b")
    places = set()
    for path, (text, code) in sources.items():
        if name not in code:
            continue
        for found in word.finditer(code):
            before = code[: found.start()].rstrip()
            after = code[found.end() :].lstrip()
            if (path, found.start()) == declaration:
                continue
            constructor = (
                path == declaration[0]
                and after.startswith(("(", "{"))
                and not re.search(
                    r"\b(?:new|extends|implements|throws|return)$|[.,:(=&|?>@]$", before
                )
            )
            # A method or a variable may share a type's name, and `package`/`import` lines are not
            # all references; the caller reports a miss as something to look at, not as a verdict.
            if constructor or re.search(r"\b(?:package|import)\b[^;]*$", before[-300:]):
                continue
            where = position(text, found.start())
            places.add((str(path), where["line"], where["character"]))
    return places


def navigation(lsp, root, others, files, report, rng, wanted, deep):
    """Latency, isolation and completeness on one worktree; `deep` reads every source to look for
    missed uses and wrong definitions."""
    types, sources = sample_types(
        files if deep else rng.sample(files, min(300, len(files))), rng, wanted
    )
    elsewhere = other_sources(root) if deep else {}

    def look(name, path, offset):
        where = position(sources[path][0], offset)
        counts = report.timed("hover", lambda: lsp.counts(path, where))
        found = report.timed("references", lambda: lsp.at("textDocument/references", path, where))
        places = {
            (path_of(f["uri"]), f["range"]["start"]["line"], f["range"]["start"]["character"])
            for f in found or []
        }
        foreign = [p for p, _, _ in places if any(under(p, other) for other in others)]
        foreign += [p for p, _, _ in places if not under(p, root)]
        report.check("references stay in their worktree", not foreign, {"files": foreign[:5]})
        report.share("declarations with a hover", counts is not None)
        report.share("answers marked complete", bool(counts and counts[2]))
        report.because(counts and counts[3])
        if deep and lsp.ready(path, where):
            expected = expected_places(name, (path, offset), sources)
            sure = "complete" if counts and counts[2] else "incomplete"
            if sure == "complete":
                expected |= named_elsewhere(name, elsewhere)
            missed = sorted(expected - places)
            report.check(
                f"an answer marked {sure} has every use",
                not missed,
                {"type": name, "file": str(path), "missed": missed[:10], "count": len(missed)},
            )
        # A place in another language is a name found in its text: no definition is asked from it.
        uses = [
            p for p in places if p[0].endswith(".java") and p[:2] != (str(path), where["line"])
        ]
        if uses:
            use, line, column = rng.choice(sorted(uses))
            target = report.timed(
                "definition",
                lambda: lsp.at(
                    "textDocument/definition", Path(use), {"line": line, "character": column}
                ),
            )
            target = target if isinstance(target, list) else [target] if target else []
            report.share("definitions answered", bool(target))
            if target and deep:
                ok = any(path_of(t.get("uri", t.get("targetUri", ""))) == str(path) for t in target)
                report.check(
                    "a definition is the right one", ok, {"type": name, "from": f"{use}:{line + 1}"}
                )
        report.timed("symbol search", lambda: lsp.ask("workspace/symbol", {"query": name[:6]}))
        report.timed(
            "document symbols",
            lambda: lsp.ask("textDocument/documentSymbol", {"textDocument": {"uri": uri_of(path)}}),
        )

    for name, path, offset in types:
        try:
            look(name, path, offset)
            report.check("every request is answered", True)
        except Refused as error:
            detail = {"type": name, "file": str(path), "error": str(error)}
            report.check("every request is answered", False, detail)


def under(path, root):
    return str(path).startswith(str(root).rstrip("/") + "/")


def freshness(lsp, root, report, rounds):
    """Edits in a throwaway worktree, each asked about at once."""
    files = [p for p in java_files(root) if p.name != "module-info.java" and read(p) is not None]
    beside = next((p for p in files if "/src/main/" in str(p)), files[0])
    home = beside.parent
    package = re.search(r"^\s*package\s+([\w.]+)\s*;", blank(read(beside)), re.M)
    head = f"package {package[1]};\n" if package else ""
    target = home / "JflProbeTarget.java"
    target.write_text(f"{head}class JflProbeTarget {{}}\n")
    where = position(target.read_text(), target.read_text().index("JflProbeTarget"))

    def callers():
        found = lsp.at("textDocument/references", target, where) or []
        return {Path(path_of(f["uri"])).name for f in found} - {target.name}

    def step(name, change, want):
        change()
        first = callers()
        honest = first == want or not lsp.ready(target, where)
        report.check("right or honestly incomplete right after an edit", honest, {"step": name})
        last, waited = until(callers, lambda got: got == want, 15)
        report.check("right within 15 s of an edit", last == want, {"step": name})
        report.times.setdefault("edit to right answer", []).append(waited * 1000)

    lsp.at("textDocument/hover", target, where)
    until(lambda: lsp.ready(target, where), bool, 300)
    made = set()
    for n in range(rounds):
        one, two = home / f"JflProbeUse{n}.java", home / f"JflProbeMoved{n}.java"
        body = f"{head}class {{}} {{ JflProbeTarget t; }}\n"
        step("create", lambda: one.write_text(body.replace("{}", one.stem, 1)), made | {one.name})
        step("rename", lambda: one.rename(two), made | {two.name})
        step("edit away", lambda: two.write_text(f"{head}class {two.stem} {{}}\n"), made)
        step(
            "edit back", lambda: two.write_text(body.replace("{}", two.stem, 1)), made | {two.name}
        )
        made.add(two.name)
    # A branch switch, as a detached commit no branch holds. Never `git stash`: every worktree of
    # the repository shares one stash list, and another agent may be using it.
    before = git(root, "rev-parse", "HEAD").strip()
    git(root, "add", "-A")
    git(root, "commit", "--quiet", "--no-verify", "-m", "jfl-probe: throwaway")
    after = git(root, "rev-parse", "HEAD").strip()
    git(root, "checkout", "--quiet", "--detach", before)
    gone, _ = until(
        lambda: lsp.ask("workspace/symbol", {"query": "JflProbeTarget"}) or [], lambda g: not g, 15
    )
    report.check(
        "a branch switch removes them",
        not [g for g in gone if under(path_of(g["location"]["uri"]), root)],
    )
    switch_back = lambda: git(root, "checkout", "--quiet", "--detach", after)
    step("branch switch", switch_back, made)


def class_file(name, methods):
    """The bytes of a public class `name` below `Object` with these methods: (name, descriptor)."""
    pool = []

    def entry(tag, body):
        pool.append(bytes([tag]) + body)
        return len(pool).to_bytes(2, "big")

    def text(value):
        return entry(1, len(value).to_bytes(2, "big") + value.encode())

    this, above = (entry(7, text(n)) for n in (name, "java/lang/Object"))
    members = b"".join(
        # public native, and so without code
        b"\x01\x01" + text(method) + text(shape) + b"\0\0"
        for method, shape in methods
    )
    return b"".join(
        [
            b"\xca\xfe\xba\xbe\0\0\0\x34",  # Java 8
            (len(pool) + 1).to_bytes(2, "big"),
            *pool,
            b"\0\x21" + this + above + b"\0\0" + b"\0\0",
            len(methods).to_bytes(2, "big") + members,
            b"\0\0",
        ]
    )


# A project of the probe's own. `Base` has `held` and `bare` in the made JAR; `Missing` is in none. At each
# call: whether it means the project's own method, as javac binds it; at the others it means the JAR's.
LIBRARY_PROJECT = """package jflprobe;

import jflprobe.lib.Base;
import jflprobe.lib.Missing;

class Under extends Base {
    void held(Under a) {}
    void own(Under a) {}
    public void bare() {}
    void calls(Under u, Object o) {
        /*no*/held(o);
        /*yes*/own(u);
        /*yes*/bare();
        /*yes*/this.own(u);
        new Base() {
            void inside() { /*no*/bare(); }
        };
    }
    class Inner extends Base {
        void inside() { /*no*/bare(); }
    }
}

class Unread extends Missing {
    void held(Unread a) {}
    void calls(Unread u) { /*yes*/held(u); }
}
"""


LIBRARY_METHODS = (("held", "(Ljava/lang/Object;)V"), ("bare", "()V"))


def library_check(jfl, made, report, methods=LIBRARY_METHODS, seconds=15):
    """What is offered at a call in a class below a type that only a JAR has: never the project's
    method where the JAR has one of the name, and still the project's where it has none."""
    jar = made / "home/.gradle/caches/modules-2/files-2.1/jflprobe/lib/1.0/0/lib-1.0.jar"
    jar.parent.mkdir(parents=True)
    with zipfile.ZipFile(jar, "w", zipfile.ZIP_DEFLATED) as out:
        out.writestr("jflprobe/lib/Base.class", class_file("jflprobe/lib/Base", methods))
    root = made / "project"
    source = root / "src/main/java/jflprobe/Under.java"
    source.parent.mkdir(parents=True)
    source.write_text(LIBRARY_PROJECT)
    git(made, "init", "--quiet", str(root))
    git(root, "add", "-A")
    git(root, "commit", "--quiet", "--no-verify", "-m", "jfl-probe: made up")
    home = made / "home"
    env = {**os.environ, "HOME": str(home), "GRADLE_USER_HOME": str(home / ".gradle")}
    lsp = Lsp(jfl, root, made / "state", env=env)
    calls = [
        (found[1] == "yes", position(LIBRARY_PROJECT, found.end()))
        for found in re.finditer(r"/\*(yes|no)\*/(?:this\.)?", LIBRARY_PROJECT)
    ]

    def offered():
        return [bool(lsp.at("textDocument/definition", source, where)) for _, where in calls]

    # The JAR is read behind the first answers; until then the arguments of a call decide.
    want = [yes for yes, _ in calls]
    got, _ = until(offered, lambda got: got == want, seconds)
    for (yes, where), was in zip(calls, got):
        name = (
            "a call that no JAR's method can take keeps its definition"
            if yes
            else "a method that a JAR has is not taken for the project's"
        )
        report.check(name, was == yes, {"made-up file, line": where["line"] + 1})


def daemons(state):
    """(pid, resident KB) of the running daemons: those of `state`, or every one without it."""
    command = ["ps", "-ww", "-axo", "pid=,rss=,args="]
    rows = subprocess.run(command, capture_output=True, text=True).stdout.splitlines()
    shape = r"\s*(\d+)\s+(\d+)\s+(?:.*/)?jfl daemon\b"
    if state:
        shape += rf".* --state-dir \S*{re.escape(str(state))}(?:\s|$)"
    return [(int(m[1]), int(m[2])) for m in (re.match(shape, row) for row in rows) if m]


def daemon_memory(state):
    """The largest daemon's resident memory in MB."""
    return round(max((rss for _, rss in daemons(state)), default=0) * 1024 / 1e6)


def stop_daemon(state):
    """Stops the daemon this run started, known by its own state directory, waits until it is gone,
    then removes the directory."""
    for number, seconds in ((signal.SIGTERM, 20), (signal.SIGKILL, 10)):
        for pid, _ in daemons(state):
            try:
                os.kill(pid, number)
            except ProcessLookupError:
                pass
        if not until(lambda: daemons(state), lambda left: not left, seconds)[0]:
            break
    shutil.rmtree(state, ignore_errors=True)
    if daemons(state) or state.exists():
        print(f"could not stop this run's daemon or remove {state}", file=sys.stderr)


def remove_worktree(repo, scratch):
    """Removes the throwaway worktree. No `git worktree prune`: it could drop the entries of other
    worktrees whose disk is away."""
    # Twice: an interrupted `worktree add` leaves it locked.
    git(repo, "worktree", "remove", "--force", "--force", str(scratch), check=False)
    shutil.rmtree(scratch.parent, ignore_errors=True)
    listed = git(repo, "worktree", "list", "--porcelain", check=False)
    # The list always has the main worktree: an empty one could not be read.
    if not listed or f"worktree {scratch}\n" in listed:
        print(f"run: git worktree remove --force --force {scratch}", file=sys.stderr)


def stop_on(number, _frame):
    if Stop.held:
        Stop.number = number
    else:
        sys.exit(128 + number)


def main():
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawTextHelpFormatter
    )
    parser.add_argument("repo", type=Path)
    parser.add_argument("--out", type=Path, default=Path.home() / "jfl-field-test")
    parser.add_argument("--jfl", default="jfl")
    parser.add_argument(
        "--worktrees", type=int, default=10, help="how many existing worktrees to use"
    )
    parser.add_argument("--types", type=int, default=30, help="types to check in each worktree")
    parser.add_argument(
        "--deep",
        type=int,
        default=1,
        help="worktrees whose every source is read to look for missed uses",
    )
    parser.add_argument(
        "--rounds", type=int, default=5, help="rounds of edits in the throwaway worktree"
    )
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--no-edits", action="store_true", help="skip the throwaway worktree")
    parser.add_argument(
        "--fresh", action="store_true", help="use a new daemon and index, to measure a cold start"
    )
    args = parser.parse_args()
    jfl = shutil.which(args.jfl)
    if not jfl:
        sys.exit("jfl is not on the PATH (or pass --jfl /path/to/jfl)")
    repo = args.repo.resolve()
    rows = git(repo, "worktree", "list", "--porcelain").split("\n\n")
    listed = {
        Path(r.splitlines()[0].split(" ", 1)[1]).resolve(): r
        for r in rows
        if r.startswith("worktree ") and "\nbare" not in r and "\nprunable" not in r
    }
    # Answers may name no other worktree, one this run does not open included.
    known = list(listed)
    # Git holds this lock until a new worktree has its files; before that it may not even open.
    trees = [t for t, r in listed.items() if "\nlocked initializing" not in r]
    trees = [t for t in trees if t.is_dir() and java_files(t)][: args.worktrees]
    if not trees:
        sys.exit("no worktree with Java files")
    args.out.mkdir(parents=True, exist_ok=True)
    stamp = time.strftime("%Y%m%d-%H%M%S")
    state = Path(tempfile.mkdtemp(prefix=f"jfl-probe-{os.getpid()}-", dir="/tmp")) if args.fresh else None
    report, opened = Report(), []
    result = {
        "jfl": subprocess.run([jfl], capture_output=True, text=True).stdout.strip(),
        "system": f"{platform.system()} {platform.machine()}, {os.cpu_count()} CPUs",
        "cold": args.fresh,
        "seed": args.seed,
        "finished": False,
        "repository": census(trees[0]),
        "worktrees": [],
    }
    scratch = None
    made = Path(tempfile.mkdtemp(prefix=f"jfl-probe-{os.getpid()}-", dir="/tmp"))
    for number in (signal.SIGINT, signal.SIGTERM, signal.SIGHUP):
        signal.signal(number, stop_on)
    try:
        for number, tree in enumerate(trees, 1):
            files = java_files(tree)
            print(f"worktree {number}/{len(trees)}: {len(files)} Java files", flush=True)
            lsp = Lsp(jfl, tree, state)
            opened.append((lsp, tree, files))
            first = next(
                ((p, t, f) for p in files if (t := read(p)) for f in [TYPE.search(blank(t))] if f),
                None,
            )
            kotlin = git(tree, "ls-files", "--", "*.kt").count("\n")
            row = {"java_files": len(files), "kotlin_files": kotlin}
            row["initialize_ms"] = round(lsp.initialize_ms, 1)
            if first:
                path, text, found = first
                where = position(text, found.start(1))
                started = time.perf_counter()
                try:
                    lsp.at("textDocument/definition", path, where, 120)
                except Refused as error:
                    report.check("every request is answered", False, {"error": str(error)})
                row["first_answer_ms"] = round((time.perf_counter() - started) * 1000)
                ready, _ = until(lambda: lsp.ready(path, where), bool, 300)
                row["still_incomplete_because"] = lsp.why
                row["indexed_after_ms"] = (
                    round((time.perf_counter() - started) * 1000) if ready else None
                )
                report.check("the worktree gets fully indexed", ready, {"worktree": str(tree)})
            row["daemon_mb"] = daemon_memory(state)
            result["worktrees"].append(row)
        rng = random.Random(args.seed)
        for number, (lsp, tree, files) in enumerate(opened, 1):
            print(f"checking worktree {number}/{len(opened)}", flush=True)
            others = [t for t in known if t != tree and not under(tree, t)]
            navigation(lsp, tree, others, files, report, rng, args.types, number <= args.deep)
        failures = []

        def together(lsp, tree, files, seed):
            try:
                others = [t for t in known if t != tree and not under(tree, t)]
                mine = Report()
                navigation(
                    lsp,
                    tree,
                    others,
                    files,
                    mine,
                    random.Random(seed),
                    max(5, args.types // 3),
                    False,
                )
                failures.append(mine)
            except Exception as error:  # reported below, whatever it is
                failures.append(error)

        print("all worktrees at once", flush=True)
        threads = [
            threading.Thread(target=together, args=(*o, args.seed + n), daemon=True)
            for n, o in enumerate(opened)
        ]
        [t.start() for t in threads]
        [t.join() for t in threads]
        for mine in failures:
            if isinstance(mine, Exception):
                report.check("all worktrees at once: no error", False, {"error": str(mine)})
                continue
            report.check("all worktrees at once: no error", True)
            for name, values in mine.times.items():
                report.times.setdefault(f"{name}, all at once", []).extend(values)
            for name, counted in mine.checks.items():
                row = report.checks.setdefault(name, {"pass": 0, "fail": 0})
                row["pass"] += counted["pass"]
                row["fail"] += counted["fail"]
            for name, counted in mine.shares.items():
                row = report.shares.setdefault(name, {"yes": 0, "no": 0})
                row["yes"] += counted["yes"]
                row["no"] += counted["no"]
            for name, count in mine.reasons.items():
                report.reasons[name] = report.reasons.get(name, 0) + count
            report.details += mine.details
        if not args.no_edits:
            scratch = Path(tempfile.mkdtemp(prefix=f"jfl-probe-tree-{os.getpid()}-")).resolve() / "tree"
            print("edits in a throwaway worktree", flush=True)
            git(repo, "worktree", "add", "--detach", str(scratch), "HEAD")
            lsp = Lsp(jfl, scratch, state)
            try:
                freshness(lsp, scratch, report, args.rounds)
            except Refused as error:
                report.check("every request is answered", False, {"error": str(error)})
            result["daemon_mb_at_end"] = daemon_memory(state)
        print("a project and a JAR of the probe's own", flush=True)
        try:
            library_check(jfl, made.resolve(), report)
        except Refused as error:
            report.check("every request is answered", False, {"error": str(error)})
        result["finished"] = True
    finally:
        for number in (signal.SIGINT, signal.SIGTERM, signal.SIGHUP):
            signal.signal(number, signal.SIG_IGN)
        for lsp in Lsp.started:
            lsp.close()
        if scratch:
            remove_worktree(repo, scratch)
        if state:
            stop_daemon(state)
        stop_daemon(made.resolve() / "state")
        shutil.rmtree(made, ignore_errors=True)
        result.update(report.summary())
        summary = args.out / f"summary-{stamp}.json"
        details = args.out / f"details-{stamp}-private.json"
        summary.write_text(json.dumps(result, indent=2) + "\n")
        details.write_text(json.dumps(report.details, indent=2) + "\n")
        print(json.dumps(result, indent=2))
        print(f"\nsummary (counts and times only): {summary}")
        print(f"to look into (names your files, keep it private): {details}")


if __name__ == "__main__":
    main()
