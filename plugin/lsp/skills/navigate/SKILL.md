---
description: How to read the LSP tool's answers for Java from jfl. Use before finding a Java symbol's definition, references or implementations, and before changing or deleting a Java signature. Use LSP navigation before grep when the LSP tool is available; otherwise grep. References lists can be cut or miss sites, so hover on the declaration for the counts; an empty or failed answer is not proof of no usages.
---

For Java symbols, use the `LSP` tool before grep when it is available; otherwise grep.

- **References** lists the proven hits first, all it has, then by default at most the 50 nearest
  unproven candidates (matched by name; the list does not mark where they start).
- **Hover on the declaration** gives the reference counts and whether those counts are complete:
  `references: 1 exact, 53 possible, complete`. That `complete` is about the counts, never about
  the references list. A list shorter than exact plus possible is not whole: grep for the name.
- **A reference in a Kotlin, Groovy, Scala, JSP or other JVM language's file** is a place that holds the
  name, or a property's (`url` for `getURL`), in code, a comment or a string: read it before counting
  it as a use. Implementations never list such files: ask the references of the type.
- **`incomplete` says why:** what follows `for now` passes, so hover again shortly; any other reason lasts.
- **What `complete` covers:** every change made through the project's own paths, unsaved ones aside.
  A file edited in place through a hard link made elsewhere (a `cp -al` copy) can be missed: grep then.
- **Not in any answer, `complete` or not:** Java files reachable only through a symbolic link.
- **Before changing or deleting a signature**, hover on its declaration. If the counts say
  `incomplete`, or that references may cut the list, or the list is shorter than they are, also
  grep for the name.
- **Implementations** lists proven subtypes or overrides first, then unproven ones, and nothing
  says whether it is whole: before relying on it, grep for the type's or method's name.
- **An empty or failed answer is not proof of no usages.** Hover, then grep for the name.
