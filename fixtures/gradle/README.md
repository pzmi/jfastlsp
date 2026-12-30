# Gradle fixtures (PROJ-01)

Synthetic builds for the init script `crates/jfl-adapter-gradle/gradle/jfl-model.gradle` and for the reader of what it writes.

| Path | What it holds |
|:--|:--|
| `multi/` | Several modules, main and test, two versions of one JAR, an included build, a build with plugins, a `buildSrc` plugin that reads a file, a lock file, a module path, changing and missing versions, class paths changed late |
| `edges/` | A compile task changed by a task listener, by another task, by an argument provider; a bootstrap class path; files of a configuration of the build's own or of none, of a directory, or not there yet; an error with a control character; arguments that name a secret or a path, each alone too, and those that do no harm; the same JAR by a module's own configuration and from elsewhere; a version by a rule, a substitution, by force or only preferred, by an enforced platform, each as one fixed version and as one that may change, and by a rule that comes after ours; generated sources; an action after the compile; another JDK and arguments for the compiler's own JVM; a metadata rule that calls a module changing, one of another module, one that comes late; a configuration that is resolved only when its task runs |
| `whole/` | What decides on the whole run: plugins with a version that may change, of the settings, a project, `buildSrc`, a script that is applied, one by a rule; metadata rules of the settings; a configuration that is resolved while the build is configured, and one on the way to a class path; a wrapper's address with a planted `secret`, which the test plants on the command line too |
| `apart/` | One project's class path that rests on a range, and others that a consistent resolution, a rule, a dependency added late or a file took from it, or a file that is left out; a module that is called changing in another project; one that rests on what it asks for alone. No golden: the test names each reason |
| `once/` | Two configurations of the root that two projects each ask for, which Gradle resolves once; class paths that are asked for only by a version that a provider gives; a plugin that is called changing. No golden either |
| `jars/<artifact>/<version>/` | The sources of the made-up JARs; the test compiles them into a local repository beside the builds |
| `golden/<build>-<Gradle>.json` | The model that the script wrote, with paths, sizes, times and the JARs' digests normalised |
| `golden/<build>.javac.txt` | The arguments that a recording `javac` was started with in a normal build, the same on both Gradle versions; all in their order but the source files that end them, which are sorted, for Gradle lists a directory as the file system does |

`othertask` is the one case that the model gets wrong without a word (ADR 0048), and `latefirst` one that it reports. Both stay.
The goldens are made by a run of Gradle (`just gradle-tests write`), never by hand, in a checkout where `settings.gradle` is tracked, an `ignored.properties` is
ignored, and everything else is untracked.
