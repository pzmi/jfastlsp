# Try jfl on a repository with many worktrees

For the lead agent. A person pointed you at this file from a Java repository. Run the steps below
there, with one subagent per scenario where it says so, and end with the report. It takes about 20 to
40 minutes, without the optional parts. `<jfastlsp>` below is the jfastlsp checkout this file is in.

**What to look for first: an answer marked `complete` that missed something.** jfl says `complete` only when
nothing it has not read could use the target. It reads the files of other JVM languages (Kotlin, Groovy, JSP and others)
as text: each place that holds the target's name is in `findReferences` as a possible use, and `complete` covers those places.

**`incomplete` is not a failure by itself; its reason says why.** Where Java files import a package whose annotation processor
generates code (Lombok, Dagger, `javax.inject` and others), expect `annotation processors may generate sources` for what that code
may use: what is declared in such a file, and the members of the types such a file names. Everything else is judged without it, and says
below the counts `generated code is not searched`: with no use found, that does not mean unused.
A file in another language can still be a reason too: one that may use the target without its name in sight, such as an operator in Kotlin,
a Groovy file for a constructor, an import that renames the target, a file that names a method's class (a class of its own may extend it),
or any AspectJ file, for every target.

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

## 0. On a Mac: jfl's own tests first (optional)

jfl's tests last ran on a Mac on 2026-12-23, at a46a768, and its macOS checks on GitHub are off. Run its tests here first, so
that a broken build is not taken for a fault that your repository shows. **In the jfastlsp checkout, not the project:**

```bash
bash scripts/bootstrap-tools.sh && PATH="$HOME/.local/bin:$PATH" just platform-tests
```

- It needs an Apple silicon Mac, `rustup`, the Xcode command line tools, Git 2.32 or later, and the network.
- The first command downloads the pinned `mise` and `just` into `~/.local/bin` and the other pinned tools into
  mise's own directory, and keeps them. If the person does not want that, skip this step and say so.
- The second builds jfl and runs its unit, integration, documentation and LSP transcript tests: what the GitHub job ran.
  There it took three and a half minutes with the dependencies built; a first build takes longer.
- Record passed, failed and minutes (the last run on GitHub passed 620, 676 and 5). If any test fails, put its name first in
  the report (it is jfl's test, not the project's), go on, and read every later failure with it in mind.

**Not part of this test: jfl's speed.** The person can hold it against its budgets on an idle Mac, with `just bench-rows` in the
jfastlsp checkout (`doc/bench/README.md`, "The rows on one machine"). Do not start it here: the agents of this test keep the machine busy.

## 1. Check the setup

1. `jfl` prints a version with a commit (put both in the report), `claude --version` is 2.1.288 or later.
2. The `LSP` tool is available and answers for a `.java` file (`hover` on a class name). If it is not,
   stop and say so: start again with `claude --plugin-dir <jfastlsp>/plugin/lsp`, and turn off any
   other Java language server plugin, such as `jdtls-lsp`.
3. Note the number of worktrees (`git worktree list | wc -l`) and of Java files.

Also known today, so record them but do not call them new: a reason such as `N files in other languages not indexed` lasts
(only one after `for now` passes when you ask again), and N counts the files that may use this target unseen, not all there are; a
place in another language can be a comment, a string or another thing of that name; `goToImplementation` never lists such
files; `goToDefinition` often has no answer; `findReferences` returns every proven use but only the 50 nearest
unproven ones, those in other languages last, and `hover` on the declaration gives the full count. Java that Git ignores, such as what a build
generated, is in no answer, and jfl does not always say so.

## 2. The measured part

```bash
python3 <jfastlsp>/tools/field-test/jfl_probe.py . --worktrees 10 --fresh
```

It needs Python 3.9 or later. It talks to `jfl` directly, reads up to ten existing worktrees without
writing to them, edits only a throwaway worktree that it removes, and with `--fresh` uses a daemon of
its own. Its `repository` part counts what can keep answers incomplete: files in other languages by extension, Java
files that import each package with a known annotation processor (public library names only), and build files that name
`annotationProcessor`, `kapt` or `ksp`. Put its `summary-*.json` in the report. Look at each entry of `details-*-private.json` and
decide whether jfl was wrong. A "missed" use can be a false alarm: a class of the same name from a
library, or a method or variable with that name. For an answer marked `complete` the probe also looks for the name in files of other
languages; one in a build that cannot see the class (`buildSrc`) is a false alarm too.

Two of its checks are about a project and a JAR of the probe's own, in a directory of their own: `a method that a JAR has is not taken
for the project's` and `a call that no JAR's method can take keeps its definition`. A fail there is a fault of jfl and never of your
project. It reads none of your Gradle or Maven caches for them, so **it does not measure how much of a real cache jfl can read**: a JAR that
jfl refuses, or a type it finds in none, shows only as a wrong answer in scenario B.

## 3. What agents do

Give each scenario to its own subagent, all at the same time, each in its own new worktree. Tell each
one: use the `LSP` tool with absolute paths inside your own worktree, and check its answers against
`rg` and by reading the code.

**A. Change a signature.** Pick a method with 5 to 40 uses, one that Kotlin, Groovy or a template uses too if there is one. With the LSP tool only, list every place that
must change (`hover` on the declaration, then `findReferences`). Then do it again with `rg`, over every language. Record: uses
found by each, uses the LSP list missed, wrong ones it held, both for Java and for the other languages apart, what `hover` said
about completeness, tool calls and rough tokens for each way. A use missed while `hover` said `complete`, and the list was as long as
its counts, is the worst finding there is. Record too whether you wanted `rg` before this told you to run it, and whether `hover` had said
`complete` or `incomplete`.

**B. Follow the code.** Take 20 calls and type names from code you did not choose by hand (every tenth in
a large class). `goToDefinition` on each. Record: right, wrong, no answer. A wrong one matters much more
than no answer. Then 20 more calls without a receiver (`foo(x)`, not `a.foo(x)`), in classes that extend or implement a type of a library
(test classes are the likely place). There the library's method may be meant: jfl looks into the JARs that Gradle and Maven have cached, and
is to answer nothing where one has the name. Record the same three counts apart, and for each wrong one whether the library's JAR is in the cache.

**C. Implementations.** Pick 3 interfaces with 2 or more implementations. `goToImplementation`, then
check with `rg "implements|extends"`. Record: found, missed, wrong.

**D. Edit from the shell.** Take one class with a few uses. One after another, with the LSP tool asked
straight after each: add a use with a shell command, add a line above the declaration
(`perl -pi -e 'print "// moved\n" if $. == 1' <file>`; `sed -i` differs between Macs and Linux), rename the file
that holds a use, delete it, bring it back with `git checkout`. Record for each: right at once, right after asking again, or wrong.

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
times: add a worktree, ask one question in it, remove it. Note the memory again. It should
stay about flat once a removed worktree has been noticed; if it grows with each one, record by how much.

**I. Real tasks** (optional, the most useful). Take three to five small real changes, for example merged pull requests
redone from their parent commits. Two subagents do each: one told to use the LSP tool, one told not to use it.
Record for each: finished and correct, minutes, tool calls, tokens, files it missed, and whether the one with the LSP
tool went to `rg`, and after what. So few tasks show a direction, not a statistic; report them as that.

**J. Beside jdtls** (optional, and only if `jdtls` is already installed: do not install it for this). **Ask the person first:
jdtls imports the project's build, so this runs its Gradle or Maven,** which may use the network and a lot of memory, and
leaves the build tool's caches and daemon behind.

```bash
python3 <jfastlsp>/tools/field-test/jdtls_compare.py .
```

It starts each server from nothing in one new worktree, then in three at once, and prints the seconds to the first
right definition and the memory held then. It removes its worktrees. Put the output in the report. The memory does not
count a Gradle daemon. `null` means no right answer within 15 minutes.

## 4. On a Mac (optional)

A Mac's disk takes `Foo.java` and `foo.java` for one file, and keeps an accented letter in either of two
spellings. The first round saw jfl leave out a file with an accented name (step 5 below); it is fixed, and neither has been
checked on a Mac since (tasks IDX-43 and IDX-46). One subagent, about ten minutes, in one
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
   # A Vietnamese name, in parts on the disk and composed in the rule.
   word = "Ti\u1ebfngVi\u1ec7t"
   os.makedirs("jflmac/viet")
   name = unicodedata.normalize("NFD", word)
   open(f"jflmac/viet/{name}.java", "w").write("package jflmac; class JflMacViet { JflMacTarget t; }\n")
   open("jflmac/viet/.gitignore", "w").write(f"*.java\n!{word}.java\n")
   PY
   ```

   Compare the two lists again, by directory. Then `git add -f jflmac/accentsNFC jflmac/accentsNFD jflmac/viet`
   and compare once more. Record for each of the three directories and each time: in both lists, only in Git's, only in
   jfl's, or twice in jfl's. Only in Git's while `hover` on `JflMacTarget` says `complete` is the finding that matters most.

   Last, a Hindi name, of which jfl does not know how Git spells it:

   ```bash
   python3 - <<'PY'
   name = "\u0939\u093f\u0928\u094d\u0926\u0940"
   open(f"jflmac/{name}.java", "w").write("package jflmac; class JflMacHindi { JflMacTarget t; }\n")
   PY
   ```

   It should be in both lists, and `hover` on `JflMacTarget` should not say `complete` while it is there. Record both,
   and what `hover` says after you delete that file.

Remove the worktree with `git worktree remove --force`, as the rules say. Nothing was committed.

## 5. The report

Write `~/jfl-field-test/report.md`, following the rules above:

1. System, CPU count, `jfl` and Claude Code versions, worktrees, Java files; on a Mac, the counts of step 0.
2. The probe's summary.
3. One table row for each scenario: what was expected, what happened, the numbers.
4. **Wrong answers first**: anything jfl got wrong, most of all an answer marked `complete` that missed
   something, or a path from another worktree. Describe the kind of code, not the code.
5. What helped, what got in the way, when you went back to `rg`, and how often that was because an answer said
   `incomplete` (a count).
6. The Mac section's numbers and yes/no answers, if it was run.
7. Anything not run, and why.

Then remove your worktrees, check that `git worktree list` shows what it did before you started, and show
the person the report. Sending it anywhere is their decision.
