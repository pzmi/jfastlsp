# Try jfl on a repository with many worktrees

For the lead agent. A person pointed you at this file from a Java repository. Run the steps below
there, with one subagent per scenario where it says so, and end with the report. It takes about 20 to
40 minutes. `<jfastlsp>` below is the jfastlsp checkout this file is in.

## Rules

- **Work only in worktrees you create for this test.** Never edit, stash, commit, switch or clean an
  existing worktree or branch: other agents may be working there. Never push. Never use `git stash`:
  every worktree shares its list.
- Create yours with `git -c core.hooksPath=/dev/null worktree add --detach ../jfl-try-<letter> HEAD`
  (no project hook runs) and remove each with `git worktree remove --force` at the end, also after a
  failure. Never `git worktree prune`. Note `git worktree list` before you start.
- **The report holds counts, times and yes/no only**: no source, no file, class, module or project
  names. What needs a name goes to `~/jfl-field-test/notes-private.md`, which stays on this machine.
- Report what you saw, not what should happen. If you could not run a step, say so. An empty answer
  from the LSP tool is never proof that something is unused.

## 1. Check the setup

1. `jfl` prints a version with a commit (put both in the report), `claude --version` is 2.1.288 or later.
2. The `LSP` tool is available and answers for a `.java` file (`hover` on a class name). If it is not,
   stop and say so: start again with `claude --plugin-dir <jfastlsp>/plugin/lsp`, and turn off any
   other Java language server plugin, such as `jdtls-lsp`.
3. Note the number of worktrees (`git worktree list | wc -l`), of Java files, and of Kotlin files
   (`git ls-files '*.kt' | wc -l`).

Known today, so record them but do not call them new: with Kotlin files in the repository jfl marks
reference counts `incomplete: N files in other languages not indexed`, which lasts (only a reason after
`for now` passes when you ask again); `goToDefinition` often has no answer; `findReferences` returns every proven
use but only the 50 nearest unproven ones, and `hover` on the declaration gives the full count.

## 2. The measured part

```bash
python3 <jfastlsp>/tools/field-test/jfl_probe.py . --worktrees 10 --fresh
```

It needs Python 3.9 or later. It talks to `jfl` directly, reads up to ten existing worktrees without
writing to them, edits only a throwaway worktree that it removes, and with `--fresh` uses a daemon of
its own. Put its `summary-*.json` in the report. Look at each entry of `details-*-private.json` and
decide whether jfl was wrong. A "missed" use can be a false alarm: a class of the same name from a
library, or a method or variable with that name.

## 3. What agents do

Give each scenario to its own subagent, all at the same time, each in its own new worktree. Tell each
one: use the `LSP` tool with absolute paths inside your own worktree, and check its answers against
`rg` and by reading the code.

**A. Change a signature.** Pick a method with 5 to 40 uses. With the LSP tool only, list every place that
must change (`hover` on the declaration, then `findReferences`). Then do it again with `rg`. Record: uses
found by each, uses the LSP list missed, wrong ones it held, what `hover` said about completeness, tool calls
and rough tokens for each way.

**B. Follow the code.** Take 20 calls and type names from code you did not choose by hand (every tenth in
a large class). `goToDefinition` on each. Record: right, wrong, no answer. A wrong one matters much more
than no answer.

**C. Implementations.** Pick 3 interfaces with 2 or more implementations. `goToImplementation`, then
check with `rg "implements|extends"`. Record: found, missed, wrong.

**D. Edit from the shell.** Take one class with a few uses. One after another, with the LSP tool asked
straight after each: add a use with a shell command, rename the file that holds it, delete it, bring
it back with `git checkout`. Record for each: right at once, right after asking again, or wrong.

**E. Two worktrees at once** (two subagents). Both take the same method. One adds a use, the other
removes one, at the same time. Both ask for references, five times. Record whether either ever saw the
other's change or a path in the other's worktree. That must never happen.

**F. Break a file.** With the normal edit tool, delete a closing brace in a `.java` file. Record: did a jfl
diagnostic arrive by itself after the edit (yes or no), was it on the right line, and did it go away
after the fix?

**G. A very common name.** Ask for the references of a method used in hundreds of places. Record: how many
locations came back, whether the tool cut the text itself, whether anything said the list was cut, and
roughly how many tokens it cost. Then `hover` on the declaration: does it give the real count?

**H. Worktrees come and go.** Note the daemon's memory (`ps -axo rss,args | grep "jfl daemon"`). Five
times: add a worktree, ask one question in it, remove it. Note the memory again. It is known to grow
today (jfastlsp's task IDX-30); the number is what we want.

**I. A real task** (optional, the most useful). Take one small real change, for example a merged pull request
redone from its parent commit. Two subagents do it: one told to use the LSP tool, one told not to use it.
Record for each: finished and correct, minutes, tool calls, tokens, and files it missed.

## 4. On a Mac (optional)

A Mac's disk takes `Foo.java` and `foo.java` for one file, and keeps an accented letter in either of two
spellings. jfl has never been checked on one (tasks IDX-43 and IDX-46). One subagent, about ten minutes, in one
new worktree made as the rules above say; all the files below go in it, in a new directory `jflmac/`, and
leave with it. **Do not run `git config` to set anything**: every worktree shares that file.

1. **Which Git.** `git config core.ignoreCase` and `git config core.precomposeUnicode`: record both values
   (`true` is usual). `which -a git`, and for each its `--version`. Then the one the daemon finds: the first `git` on
   the path that `ps eww -p <pid> | tr ' ' '\n' | grep '^PATH='` prints, with the pid from
   `pgrep -f "jfl daemon"`. Record its version, whether it is Apple's (`/usr/bin/git`), Homebrew's or another, and whether
   it is the one your shell runs. Look at nothing else that `ps` prints there: it is the environment.
2. **The files.** Write `jflmac/Target.java` holding `package jflmac; class JflMacTarget {}`. Then write each file below as
   `package jflmac; class <a new name> { JflMacTarget t; }`, with a new class name each time:
   - `jflmac/Plain.java`
   - `jflmac/own/Keep.java` and `jflmac/own/Other.java`, with `jflmac/own/.gitignore` holding the two lines `*.java` and
     `!keep.java`
   - `jflmac/Gone/G.java`, with `jflmac/.gitignore` holding `gone/`
3. **Compare.** "Git's list" is `git ls-files -co --exclude-standard 'jflmac/*.java'` without `Target.java`; "jfl's list" is
   the files that `findReferences` on `JflMacTarget` in `Target.java` gives. They must be the same: with
   `core.ignoreCase` true, `Plain.java` and `own/Keep.java`. Record what only one of them has. Then the project itself:
   take 30 files spread over `git ls-files -co --exclude-standard '*.java'`, ask `workspaceSymbol` for the class
   each is named after, and record how many jfl has at that path. One more: ask `hover` in `Plain.java` with the path
   written `plain.java`, and record what comes back (no answer is expected today).
4. **A rename in case only.** `mv jflmac/Plain.java jflmac/plain.java`, then ask for the references again at once and
   once more after five seconds. The file must be there once each time, not twice and not missing. Do the same for a
   tracked class of the project with a few uses, renamed with plain `mv` (not `git mv`): `workspaceSymbol` must
   give it once.
5. **Accented names.** Python writes the exact spelling, so make them with it:

   ```bash
   python3 - <<'PY'
   import os, unicodedata
   for form in ("NFC", "NFD"):
       d = f"jflmac/accents{form}"
       os.makedirs(d)
       name = unicodedata.normalize(form, "\u00c9t\u00e9")
       open(f"{d}/{name}.java", "w").write(f"package jflmac; class JflMac{form} {{ JflMacTarget t; }}\n")
       rule = unicodedata.normalize("NFC", "!\u00c9t\u00e9.java")
       open(f"{d}/.gitignore", "w").write(f"*.java\n{rule}\n")
   PY
   ```

   Compare the two lists again, by directory. Then `git add -f jflmac/accentsNFC jflmac/accentsNFD` and compare once
   more. Record for each of the two directories and each time: in both lists, only in Git's, only in jfl's, or twice
   in jfl's. Only in Git's while `hover` on `JflMacTarget` says `complete` is the finding that matters most.

Remove the worktree with `git worktree remove --force`, as the rules say. Nothing was committed.

## 5. The report

Write `~/jfl-field-test/report.md`, following the rules above:

1. System, CPU count, `jfl` and Claude Code versions, worktrees, Java and Kotlin files.
2. The probe's summary.
3. One table row for each scenario: what was expected, what happened, the numbers.
4. **Wrong answers first**: anything jfl got wrong, most of all an answer marked `complete` that missed
   something, or a path from another worktree. Describe the kind of code, not the code.
5. What helped, what got in the way, and when you went back to `rg`.
6. The Mac section's numbers and yes/no answers, if it was run.
7. Anything not run, and why.

Then remove your worktrees, check that `git worktree list` shows what it did before you started, and show
the person the report. Sending it anywhere is their decision.
