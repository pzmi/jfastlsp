"""Times jfl beside an installed Eclipse JDT Language Server, in one and in three worktrees at once.

For each it records the seconds from a server's start to its first right definition, and the memory
the servers hold then. It works in worktrees it makes and removes; both servers start with nothing
stored. **jdtls imports the project's build, so this runs Gradle or Maven on it**, which may use the
network and leaves the build tool's own caches and daemon behind. The output holds counts and times.

    python3 jdtls_compare.py /path/to/repo
"""

import argparse
import json
import os
import random
import re
import shutil
import signal
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path

sys.dont_write_bytecode = True
from jfl_probe import (  # noqa: E402
    Lsp,
    Refused,
    expected_places,
    git,
    java_files,
    path_of,
    remove_worktree,
    sample_types,
    stop_daemon,
    stop_on,
)


def questions(tree, wanted):
    """Uses of types with a unique name in files that import them by name, which jfl can answer today
    (it leaves most other uses unanswered; the probe counts those):
    (file, line, column, where the type is), relative to the worktree."""
    types, sources = sample_types(java_files(tree), random.Random(1), 20 * wanted)
    found = []
    for name, path, offset in types:
        places = expected_places(name, (path, offset), sources)
        named = re.compile(rf"^\s*import\s+[\w.]+\.{name}\s*;", re.M)
        used = sorted(p for p in places if named.search(sources[Path(p[0])][1]))
        if used:
            file, line, column = used[0]
            found.append((Path(file).relative_to(tree), line, column, path.relative_to(tree)))
        if len(found) == wanted:
            break
    return found


def first_definition(lsp, tree, asked, started, wait):
    """Seconds from `started` to the first definition in the right file, or None."""
    for file in {file for file, *_ in asked}:
        text = (tree / file).read_text()
        document = {"uri": (tree / file).as_uri(), "languageId": "java", "version": 1, "text": text}
        lsp._send({"method": "textDocument/didOpen", "params": {"textDocument": document}})
    while time.perf_counter() - started < wait:
        for file, line, column, home in asked:
            try:
                where = {"line": line, "character": column}
                got = lsp.at("textDocument/definition", tree / file, where, 30) or []
            except Refused:
                continue
            got = got if isinstance(got, list) else [got]
            if any(path_of(g.get("uri", g.get("targetUri", ""))) == str(tree / home) for g in got):
                return round(time.perf_counter() - started, 2)
        time.sleep(0.05)
    return None


def resident_mb(roots, state):
    """The memory of these processes and all they started, and of the daemon of `state`. A build
    tool's daemon that has left the tree is not counted."""
    rows = subprocess.run(
        ["ps", "-ww", "-axo", "pid=,ppid=,rss=,args="], capture_output=True, text=True
    ).stdout.splitlines()
    rows = [row.split(None, 3) for row in rows]
    rows = [r for r in rows if len(r) == 4]
    ours = {r[0] for r in rows if "jfl daemon" in r[3] and str(state) in r[3]} | set(roots)
    while more := {r[0] for r in rows if r[1] in ours} - ours:
        ours |= more
    return round(sum(int(r[2]) for r in rows if r[0] in ours) * 1024 / 1e6)


def run(server, count, args, trees, asked):
    state = Path(tempfile.mkdtemp(prefix=f"jfl-probe-{os.getpid()}-", dir="/tmp"))
    opened = []
    seconds = [None] * count
    failed = []

    def one(n):
        try:
            ask(n)
        except Exception as error:  # a server that did not start or died: no time, and said so
            failed.append(type(error).__name__)

    def ask(n):
        started = time.perf_counter()
        if server == "jfl":
            lsp = Lsp(args.jfl, trees[n], state)
        else:
            lsp = Lsp(None, trees[n], None, 0, [args.jdtls, "-data", str(state / str(n))], {})
        opened.append(lsp)
        seconds[n] = first_definition(lsp, trees[n], asked, started, args.wait)

    try:
        threads = [threading.Thread(target=one, args=(n,), daemon=True) for n in range(count)]
        [t.start() for t in threads]
        [t.join() for t in threads]
        memory = resident_mb([str(lsp.process.pid) for lsp in opened], state)
        return {
            "server": server,
            "worktrees": count,
            "first_definition_s": seconds,
            "resident_mb": memory,
            "servers_failed": failed,
        }
    finally:
        for lsp in list(Lsp.started):
            lsp.close()
            if server != "jfl":
                # Its own session: the Java process behind the launcher goes too.
                try:
                    os.killpg(lsp.process.pid, signal.SIGTERM)
                except (ProcessLookupError, PermissionError):
                    pass
        Lsp.started.clear()
        stop_daemon(state)


def main():
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawTextHelpFormatter
    )
    parser.add_argument("repo", type=Path)
    parser.add_argument("--jfl", default="jfl")
    parser.add_argument("--jdtls", default="jdtls")
    parser.add_argument("--wait", type=int, default=900, help="seconds to wait for a definition")
    args = parser.parse_args()
    for name in ("jfl", "jdtls"):
        found = shutil.which(getattr(args, name))
        if not found:
            sys.exit(f"{name} is not installed: nothing to compare")
        setattr(args, name, os.path.abspath(found))
    repo = args.repo.resolve()
    trees = []
    for number in (signal.SIGINT, signal.SIGTERM, signal.SIGHUP):
        signal.signal(number, stop_on)
    result = {"runs": []}
    try:
        # Each run gets worktrees of its own: a build's output in one would help the next.
        for server in ("jfl", "jdtls"):
            for count in (1, 3):
                mine = []
                for _ in range(count):
                    tree = Path(tempfile.mkdtemp(prefix=f"jfl-probe-tree-{os.getpid()}-")).resolve() / "tree"
                    trees.append(tree)
                    mine.append(tree)
                    git(repo, "worktree", "add", "--detach", str(tree), "HEAD")
                asked = questions(mine[0], 10)
                if not asked:
                    sys.exit("no type with a unique name is imported by another file")
                print(f"{server}, {count} worktree(s)", file=sys.stderr, flush=True)
                result["runs"].append(run(server, count, args, mine, asked))
    finally:
        for number in (signal.SIGINT, signal.SIGTERM, signal.SIGHUP):
            signal.signal(number, signal.SIG_IGN)
        for tree in trees:
            remove_worktree(repo, tree)
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
