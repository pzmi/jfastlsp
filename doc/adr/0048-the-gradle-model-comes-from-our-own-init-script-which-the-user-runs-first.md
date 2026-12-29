# 0048. The Gradle model comes from our own init script, which the user runs first

Date: 2026-12-29

## Status

Accepted (owner, 2026-12-29). Supersedes [0026](0026-gradle-model-by-wrapping-build-server-for-gradle.md).

## Context

ADR 0026 wraps microsoft/build-server-for-gradle: a JVM helper of ours, started by `jfl`, runs its action through the
Tooling API. That needs an opt-in, a background JVM, a helper to ship and its pinned JARs before the first answer
changes. It did not weigh an init script alone.

A trial on synthetic builds (2026-12-29) ran one of 86 lines, unchanged, on Gradle 8.14.3 and 9.9.1. For 25 compile tasks
its lists were compared with the arguments that a recording `javac` was started with. On both versions they held the same
entries in the same order, but for two tasks that were changed while the build ran; one of the two the script can name.
(With a `module-info.java`, `javac` gets the one list split into module path and class path.)

## Decision

- **An init script of ours** adds one task per project, which reads every `JavaCompile` task and writes the model as JSON to
  `jfl`'s state directory. It reads the compile task, not the source set, for that is what `javac` is given. The compile
  tasks are put in the task graph and disabled, so that nothing of the project's is compiled but its build logic.
- **The user runs it first**, with the project's own wrapper: a person, or an agent that the plugin's skill tells to when
  `status` says that the model is not current. `jfl` starts no Gradle. **Later** `jfl` runs the same script itself, in the
  background, for a repository that the user allowed (plan §5.7).
- **The model is evidence of its own kind**, named in the hit. It rests on one premise, said in the documentation:
  the build gives the same class path as when the script ran, unless a file that the fingerprint covers has changed.
  Two things can break it unseen, and an `exact` may then be wrong: a build that depends on an environment variable, the
  network or a file that the fingerprint leaves out; and **another task that changes a compile task while the build
  runs**, the one case of the trial that the script neither saw nor reported.
- **What is seen not to hold refuses:** a task with actions added to it, a changing version, a module that does not
  resolve, a JAR that is missing or has changed: one that a proof rests on is compared by digest, the others by size and time.

## Consequences

- PROJ-01 implements it in two slices, PROJ-08 is the first proof on it, PROJ-02 the first use of the modules.
- No helper JVM, no Tooling API and no third-party notice; `java/gradle-model/` is not made. The script is ours to keep
  working over Gradle's versions: each supported major version runs the fixtures.
- ADR 0015 stands: no request waits for a build. Until the second slice there is no opt-in setting, since the user runs the build.
- A model is as old as its last run, and the user has to run it again.

## Alternatives considered

- **build-server-for-gradle (0026):** more is done for us (composite builds, other languages), at the price above. The way
  back if Gradle's versions make the script costly.
- **The script in `~/.gradle/init.d`, recording during normal builds:** as an action before the compile it saw every case
  of the trial, but it makes each compile run again once and records nothing for one that is up to date. As a listener it
  fails a build that uses the configuration cache.
- **Gradle's own record of a build's inputs, for the fingerprint:** it has holes. A file that a plugin reads through
  `FileReader`, `Scanner` or `RandomAccessFile` is not in it: in the trial such a file was changed, and both versions
  reused their cached configuration. Nor does a public call give the record, and the report's format may change in any
  release, as it did between the two.
