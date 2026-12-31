---
description: How to read the LSP tool's answers for Java from jfl. Use before finding a Java symbol's definition, references or implementations, and before changing or deleting a Java signature. Use LSP navigation before grep when the LSP tool is available; otherwise grep. References lists can be cut, so hover on the declaration for the counts; an empty or failed answer is not proof of no usages.
---

For Java symbols, use the `LSP` tool before grep when it is available; otherwise grep.

- **A definition can be a likely one, not proved:** nothing in the answer says so, but hover on the same use does
  (`likely, not proved`, not `exact`). Before you rely on it, read the declaration it gives.
  `the build has not confirmed it (standard source layout)` means: right if `src/test/java` is compiled against the same module's
  `src/main/java`, as is usual. It is wrong where the build does otherwise (a main file left out, tests against a published
  JAR, another class of the name generated or first on the class path). What else can stand in the brackets says what may be meant
  in place of this file: a published version of the class (`a published copy of this class is on this machine`, `a JAR that was not read`, or `ask again shortly` in the first seconds, while the caches are read,
  `Gradle's own API`, `another build of this worktree`), nothing that is compiled (`resources`), a member of a later JDK
  (`Enum`, `Record`), or a class that the build changed (`classes as written`). The build files tell: read those, not more Java.
  **`The build can confirm it`** in the same hover names a command. It runs the project's own Gradle scripts and compiles nothing: run it
  if you may, or tell the user, and hover again a few seconds after it ended. Then such uses are `exact`, or no longer offered as
  likely, until a build file changes.
  It may say instead that a version may change, and name the library: then the build cannot confirm these uses, and nothing is broken.
  `syntax error nearby (layout of a file with a syntax error)` means: a file does not compile as it stands, and its braces were paired by how its
  lines are indented. Mend that file, and ask again for a proof.
- **`target known by the current model of the build`** beside `exact`: the build said which classes the tests are compiled against. It
  is right if the build still behaves as in that run (same environment, same files outside the project), if no class of the same name
  is out of `jfl`'s sight (one that is not generated yet, say, or one in a source file that Git ignores, outside the tests' own directories), and if the build does not change the tests' class path while it runs.
- **References** lists the proven hits first, every one however many (over a thousand is no mistake), then every one that
  only the build has to confirm, then by default at most the 50 nearest unproven candidates (matched by name). The list does not mark where they
  start: **hover on the declaration after it**, and `259 proved, 134 possible` says that the first 259 are proven (260, if the
  list has the declaration itself).
- **An error in place of a list is on purpose:** the list would have been short. Do what it says. "Ask again shortly":
  the worktree is still being indexed, so try in a few seconds; a very common name can take several tries. "Search the
  text": asking again gives the same error, so grep for the name. "An older build": end that daemon as it says.
- **`partly indexed` that is not `for now`:** some files cannot be read (not UTF-8, too large), and no list has their uses: grep too.
- **Hover on the declaration** counts the references and says whether those counts are complete. Before a list was asked for, it
  has checked its own file alone: `393 places with this name in other files, not checked` is no finding. Ask for the references, which proves
  what it can. That `complete` is about the counts, never about the references list. A list shorter than the counts is not whole: grep for the name.
- **A reference in a Kotlin, Groovy, Scala, JSP or other JVM language's file** is a place that holds the
  name, or a property's (`url` for `getURL`), in code, a comment or a string: read it before counting
  it as a use. Implementations never list such files: ask the references of the type, and of each subtype listed.
- **`incomplete` says why:** what follows `for now` passes, so hover again shortly; any other reason lasts.
- **What `complete` covers:** every change made through the project's own paths, unsaved ones aside.
  A file edited in place through a hard link made elsewhere (a `cp -al` copy) can be missed: grep then.
  On macOS, a Java file that a program has written into and still holds open can be missed too.
- **Not in any answer, `complete` or not:** code that a build generates, files Git ignores, and Java files
  reachable only through a symbolic link.
- **`generated code is not searched`** below the counts: annotation processors write code here that may
  use the declaration. `0 proved, 0 possible, complete` then does not mean unused, so do not delete it for
  that alone: look first at what is annotated around it and at what builds, injects or maps its type.
- **A field in a file that uses Lombok** is also used through the accessors Lombok writes. Its references list the calls of
  `getX`, `isX` and `setX` that could be worked out, as unproven ones; hover names these accessors and counts none of their uses.
  Other calls, `A::getX`, `withX` and builders are in no answer for the field: grep for them too before changing it.
- **Before changing or deleting a signature**, hover on its declaration. If the counts say
  `incomplete`, or that references lists `at most` so many, or the list is shorter than they are, also
  grep for the name.
- **Implementations** lists proven subtypes or overrides first, then unproven ones. A **field** in the list of a method is
  one whose accessor, written by Lombok, may implement it: there is no method to open. In a new
  worktree it fails until every file is indexed. Subtypes that Kotlin or another language declares, or that a build
  generates (a mapper's `…Impl`), are in no list, and hover's `complete` does not speak of them: before relying on a list, grep
  for the type's or method's name and for the names of the subtypes listed.
- **`workspaceSymbol` and `documentSymbol` that fail did not look everywhere:** an error is never "there is none"; do what it says. A search
  lists the best 100 matches. In a new worktree it answers as soon as it has the exact name, so a second class of that name may
  be missing: ask again when it matters. Without the exact name (a prefix) it waits, and its error may name like classes with their files.
- **An empty `workspaceSymbol` means that no Java source here declares the name.** A library's or a generated type or
  method has none either: look at the imports of a file that uses it.
- **`documentSymbol` lists what the file's text declares,** without local and anonymous classes and without what Lombok adds.
- **`workspaceSymbol` searches one worktree:** that of the file this session last opened, edited or asked about, whoever
  did. Look at the paths of its hits. If they are in another worktree, or a symbol you expect is missing, hover on a
  file of yours and ask again at once.
- **An empty or failed answer is not proof of no usages.** Hover, then grep for the name.
