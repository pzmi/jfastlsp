//! The init script under a real Gradle, both pinned versions (PROJ-01, ADR 0048): what `tests/model/goldens.rs` reads
//! is what a run writes today, and the run starts no program that the repository brings.
//!
//! The target compiles to nothing without the `gradle-tests` feature, and `just gradle-tests` puts Gradle and the JDK
//! where [`run`] looks, then runs it; ci.yml's `gradle` job runs that recipe. Without them the tests fail, never skip.
//! Every build is a synthetic one of `fixtures/gradle`, offline, with a Gradle home and an environment of its own.

#![cfg(all(target_os = "linux", feature = "gradle-tests"))]

/// One checkout of a fixture build, and the Gradle that runs in it.
#[cfg(test)]
mod run {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicUsize, Ordering};

    use jfl_testkit::fixtures;
    use serde_json::{Value, json};

    /// Where `just gradle-tests` puts `gradle-<version>/` and the link `jdk`, and takes what was made from `made/`.
    fn tools() -> PathBuf {
        Path::new(env!("CARGO_TARGET_TMPDIR")).join("jfl-gradle")
    }

    fn fixture(path: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/gradle")
            .join(path)
    }

    fn text(path: &Path) -> &str {
        path.to_str().unwrap()
    }

    fn names(dir: &Path) -> Vec<String> {
        let entries = fs::read_dir(dir).unwrap();
        let mut names: Vec<String> = entries
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    fn sh(dir: &Path, argv: &[&str]) {
        fixtures::run(dir, argv).unwrap();
    }

    static NEXT: AtomicUsize = AtomicUsize::new(0);

    pub(crate) struct Work {
        dir: PathBuf,
        gradle: PathBuf,
        jdk: PathBuf,
        build: &'static str,
    }

    impl Work {
        /// The fixture build `build` as the goldens' checkout is: `settings.gradle` tracked, `ignored.properties`
        /// ignored, everything else untracked; and beside it the repository of its JARs, and our script.
        pub(crate) fn new(build: &'static str, gradle: &str) -> Self {
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let dir = tools().join(format!("work-{}-{n}", std::process::id()));
            fs::create_dir_all(&dir).unwrap();
            let dir = fs::canonicalize(dir).unwrap();
            let work = Self {
                gradle: fs::canonicalize(tools().join(format!("gradle-{gradle}"))).unwrap(),
                jdk: fs::canonicalize(tools().join("jdk")).unwrap(),
                dir,
                build,
            };
            sh(&work.dir, &["cp", "-R", text(&fixture(build)), "."]);
            let ignored = "build/\n.gradle/\nignored.properties\n";
            work.write(".gitignore", ignored);
            work.write("ignored.properties", "a=1\n");
            sh(&work.root(), &["git", "init", "-q"]);
            sh(&work.root(), &["git", "add", "settings.gradle"]);
            work.make_jars();
            if build == "edges" {
                fs::create_dir(work.root().join("libs/lib")).unwrap();
                let jar = work.at("repo/com/made/lib/1.0/lib-1.0.jar");
                fs::copy(jar, work.root().join("libs/lib/a.jar")).unwrap();
            }
            fs::create_dir(work.state()).unwrap();
            jfl_adapter_gradle::script::install(&work.state()).unwrap();
            work
        }

        pub(crate) fn root(&self) -> PathBuf {
            self.dir.join(self.build)
        }

        pub(crate) fn at(&self, path: &str) -> PathBuf {
            self.dir.join(path)
        }

        fn state(&self) -> PathBuf {
            self.at("state")
        }

        /// Writes a file of the build.
        pub(crate) fn write(&self, path: &str, content: &str) {
            fs::write(self.root().join(path), content).unwrap();
        }

        /// Compiles `fixtures/gradle/jars` into a Maven repository.
        fn make_jars(&self) {
            let tool = |name: &str| text(&self.jdk.join("bin").join(name)).to_owned();
            let group = self.at("repo/com/made");
            let manifest = self.at("manifest");
            fs::write(&manifest, "Automatic-Module-Name: made.auto\n").unwrap();
            for name in names(&fixture("jars")) {
                let versions = names(&fixture("jars").join(&name));
                for version in &versions {
                    let classes = self.at(&format!("classes/{name}/{version}"));
                    let at = group.join(&name).join(version);
                    fs::create_dir_all(&classes).unwrap();
                    fs::create_dir_all(&at).unwrap();
                    let from = fixture("jars").join(&name).join(version);
                    let sources = fixtures::files_under(&from).unwrap();
                    let sources = sources.iter().map(|(path, _)| path.as_str());
                    let javac = tool("javac");
                    let mut argv = vec![&*javac, "--release", "17", "-d", text(&classes)];
                    argv.extend(
                        sources.filter(|path| {
                            Path::new(path).extension().is_some_and(|e| e == "java")
                        }),
                    );
                    sh(&from, &argv);
                    let jar = at.join(format!("{name}-{version}.jar"));
                    let (make, with) = (tool("jar"), text(&manifest));
                    let mut argv = vec![&*make, "cf", text(&jar)];
                    if name == "auto" {
                        argv = vec![&*make, "cfm", text(&jar), with];
                    }
                    argv.extend(["-C", text(&classes), "."]);
                    sh(&self.dir, &argv);
                    let pom = format!(
                        "<project><modelVersion>4.0.0</modelVersion><groupId>com.made</groupId>\
                         <artifactId>{name}</artifactId><version>{version}</version></project>"
                    );
                    fs::write(at.join(format!("{name}-{version}.pom")), pom).unwrap();
                }
                let versions: String = versions
                    .iter()
                    .map(|version| format!("<version>{version}</version>"))
                    .collect();
                let metadata = format!(
                    "<metadata><groupId>com.made</groupId><artifactId>{name}</artifactId>\
                     <versioning><versions>{versions}</versions></versioning></metadata>"
                );
                fs::write(group.join(&name).join("maven-metadata.xml"), metadata).unwrap();
            }
        }

        /// Runs Gradle in the build with `path` before the system's own on `PATH`, `more` in the environment, and nothing of
        /// this process's.
        fn gradle(&self, jdk: &Path, path: &str, more: &[&str], args: &[&str]) {
            let gradle = self.gradle.join("bin/gradle");
            let env = [
                format!("PATH={path}/usr/bin:/bin"),
                format!("HOME={}", text(&self.at("user"))),
                format!("JAVA_HOME={}", text(jdk)),
                "LC_ALL=C.UTF-8".to_owned(),
            ];
            let mut argv = vec!["env", "-i"];
            argv.extend(env.iter().map(String::as_str));
            argv.extend(more);
            let home = self.at("gradle-home");
            argv.extend([text(&gradle), "-g", text(&home)]);
            argv.extend(["--offline", "--no-daemon", "--console=plain"]);
            argv.extend(args);
            // Kept: it is searched for what must not be shown.
            let output = self.at("output");
            let keep = "\"$@\" > \"$0\" 2>&1 || { cat \"$0\" >&2; exit 1; }";
            let shell = ["sh", "-c", keep, text(&output)];
            sh(&self.root(), &[&shell, &*argv].concat());
        }

        /// All that the last run of Gradle printed.
        pub(crate) fn output(&self) -> String {
            fs::read_to_string(self.at("output")).unwrap()
        }

        /// [`Self::gradle`] on the JDK itself.
        pub(crate) fn gradle_with_the_jdk(&self, path: &str, args: &[&str]) {
            self.gradle(&self.jdk, path, &[], args);
        }

        /// Makes the model as the user is told to, with `path` first on `PATH`.
        pub(crate) fn make_model(&self, path: &str) {
            self.make_model_with(path, &[], &[]);
        }

        /// [`Self::make_model`] with more in the environment and on the command line.
        pub(crate) fn make_model_with(&self, path: &str, env: &[&str], more: &[&str]) {
            let script = self.state().join(jfl_adapter_gradle::script::FILE);
            let args = ["-I", text(&script), "--no-configuration-cache", "jflModel"];
            self.gradle(&self.jdk, path, env, &[&args, more].concat());
        }

        /// The model's text, of which there is one.
        pub(crate) fn model(&self) -> String {
            let models = self.state().join(jfl_adapter_gradle::script::MODELS);
            let made = names(&models);
            assert_eq!(made.len(), 1, "{made:?}");
            fs::read_to_string(models.join(&made[0])).unwrap()
        }

        /// The model with everything that differs from run to run replaced.
        pub(crate) fn golden_model(&self) -> Value {
            let mut model: Value = serde_json::from_str(&self.normal(&self.model())).unwrap();
            if model["bare"] == json!(true) {
                return model;
            }
            model["made"] = json!(0);
            for file in model["files"].as_array_mut().unwrap() {
                let file = file.as_object_mut().unwrap();
                for (key, value) in file {
                    match &**key {
                        "size" | "mtime" => *value = json!(1),
                        "sha256" => *value = json!("0".repeat(64)),
                        _ => {}
                    }
                }
            }
            for input in model["inputs"].as_array_mut().unwrap() {
                if input["path"].as_str().unwrap().ends_with(".jar") {
                    input["sha256"] = json!("0".repeat(64));
                }
            }
            for task in model["compiles"].as_array_mut().unwrap() {
                if !task["jdk"].is_null() {
                    task["jdk"] = json!({"home": "/jdk", "version": "21", "vendor": "made"});
                }
            }
            model
        }

        fn normal(&self, text_of: &str) -> String {
            let home = self.at("gradle-home");
            text_of
                .replace(text(&self.at("recording")), "/jdk")
                .replace(text(&home), "/gradle-home")
                .replace(text(&self.dir), "/work")
                .replace(text(&self.jdk), "/jdk")
                .replace(text(&self.gradle), "/gradle")
        }

        /// The arguments of every `javac` that a normal build starts, in the order of where they write, each with its source
        /// files sorted ([`sources_sorted`]).
        pub(crate) fn recorded(&self) -> String {
            let (jdk, record) = (self.at("recording"), self.at("javac.txt"));
            sh(&self.dir, &["cp", "-R", text(&self.jdk), text(&jdk)]);
            let javac = format!(
                "#!/bin/bash\n{{ echo '== javac'; for a in \"$@\"; do case $a in @*) cat \"${{a#@}}\";; \
                 *) echo \"$a\";; esac; done; }} >> '{}'\n",
                text(&record)
            );
            fs::remove_file(jdk.join("bin/javac")).unwrap();
            fixtures::executable(&jdk.join("bin/javac"), &javac).unwrap();
            // Not of the builds that make build logic, whose classes are needed.
            let script = self.at("record.gradle");
            let forks = format!(
                "gradle.taskGraph.whenReady {{ g -> if (gradle.rootProject.name != 'buildSrc' && \
                 gradle.rootProject.name != 'logic') g.allTasks.findAll {{ it instanceof JavaCompile }}.each {{ \
                 it.options.fork = true; it.options.forkOptions.javaHome = new File('{}') }} }}\n",
                text(&jdk)
            );
            fs::write(&script, forks).unwrap();
            let mut args = vec!["-I", text(&script), "--continue", "testClasses"];
            if self.build == "multi" {
                args.extend([":inc:testClasses", "compileMore"]);
                args.extend(["-x", ":broken:compileJava", "-x", ":broken:compileTestJava"]);
            } else {
                args.push("compileCustom");
                args.extend(["-x", ":odd:compileJava", "-x", ":odd:compileTestJava"]);
            }
            self.gradle(&jdk, "", &[], &args);
            let text_of = self.normal(&fs::read_to_string(&record).unwrap());
            let mut runs: Vec<&str> = text_of.split("== javac\n").skip(1).collect();
            runs.sort_by_key(|run| run.lines().skip_while(|line| *line != "-d").nth(1));
            runs.into_iter()
                .map(|run| format!("== javac\n{}", sources_sorted(run)))
                .collect()
        }

        /// What is in the checkout and was not at first, but for Gradle's own directories and the classes of the
        /// builds that make build logic.
        pub(crate) fn left(&self) -> Vec<String> {
            let argv = ["status", "--porcelain", "--ignored"];
            let status = fixtures::git::git(&self.root(), &argv).unwrap();
            let ignored = status.lines().filter_map(|line| line.strip_prefix("!! "));
            let own = |path: &&str| {
                path.ends_with(".gradle/")
                    || ["ignored.properties", "buildSrc/build/", "logic/build/"].contains(path)
            };
            ignored
                .filter(|path| !own(path))
                .map(str::to_owned)
                .collect()
        }

        /// Undoes what a build left, but for `ignored.properties`.
        pub(crate) fn clean(&self) {
            let argv = ["git", "clean", "-qfdX", "-e", "!ignored.properties"];
            sh(&self.root(), &argv);
        }
    }

    impl Drop for Work {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.dir);
        }
    }

    /// The arguments of one `javac`, a line each, with the source files that end them sorted and all others where they
    /// were. Gradle lists a directory as the file system does, so that two source files stand in another order on another
    /// disk. The model has source files as a set, and class paths in their order.
    pub(crate) fn sources_sorted(run: &str) -> String {
        let mut args: Vec<&str> = run.lines().collect();
        let is_source = |arg: &&&str| Path::new(arg).extension().is_some_and(|e| e == "java");
        let sources = args.iter().rev().take_while(is_source).count();
        let first = args.len().saturating_sub(sources);
        args[first..].sort_unstable();
        args.iter().map(|arg| format!("{arg}\n")).collect()
    }

    /// The golden `name`, once what was made for it is where `just gradle-tests write` takes it from.
    pub(crate) fn golden(name: &str, made: &str) -> String {
        let dir = tools().join("made");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(name), made).unwrap();
        fs::read_to_string(fixture("golden").join(name)).unwrap_or_default()
    }

    /// `value` as the goldens are written.
    pub(crate) fn pretty(value: &Value) -> String {
        let mut out = Vec::new();
        let format = serde_json::ser::PrettyFormatter::with_indent(b" ");
        let mut to = serde_json::Serializer::with_formatter(&mut out, format);
        serde::Serialize::serialize(value, &mut to).unwrap();
        out.push(b'\n');
        String::from_utf8(out).unwrap()
    }
}

#[cfg(test)]
mod daemon_or_jvm {
    use std::path::Path;

    use jfl_testkit::fixtures;
    use serde_json::Value;

    use crate::run::{Work, golden, pretty, sources_sorted};

    const WRITE: &str = "read the diff that `just gradle-tests write` makes of the goldens";

    /// What a run of Gradle `version` in the build made, of which goldens, that is not in them.
    fn differences(work: &Work, build: &str, version: &str) -> Vec<String> {
        let recorded = work.recorded();
        work.clean();
        work.make_model("");
        let mut different = work.left();
        different.extend(difference(work, build, version));
        let name = format!("{build}.javac.txt");
        different.extend(changed_lines(&name, &golden(&name, &recorded), &recorded));
        different
    }

    /// The first lines of what was made for the golden `name` that are not in it: a log of CI's is all that there is of a
    /// run on that machine.
    fn changed_lines(name: &str, kept: &str, made: &str) -> Vec<String> {
        const SHOWN: usize = 8;
        let (kept, made): (Vec<&str>, Vec<&str>) = (kept.lines().collect(), made.lines().collect());
        let line = |of: &[&str], at: usize| of.get(at).copied().unwrap_or("(no line)").to_owned();
        (0..kept.len().max(made.len()))
            .filter(|at| kept.get(*at) != made.get(*at))
            .take(SHOWN)
            .map(|at| {
                let (kept, made) = (line(&kept, at), line(&made, at));
                let at = at.saturating_add(1);
                format!("{name}:{at}: golden `{kept}`, made `{made}`")
            })
            .collect()
    }

    /// [`changed_lines`] of the model that Gradle `version` made, against the golden `name`.
    fn difference(work: &Work, name: &str, version: &str) -> Vec<String> {
        let (short, _) = version.rsplit_once('.').unwrap();
        let name = format!("{name}-{short}.json");
        let made = pretty(&work.golden_model());
        changed_lines(&name, &golden(&name, &made), &made)
    }

    #[test]
    fn should_move_nothing_but_source_files_when_a_recorded_run_is_put_in_order() {
        // given
        let run = "-classpath\n/z.jar:/a.jar\n-sourcepath\n/z.java\n-g\n/m/B.java\n/m/A.java\n";

        // when
        let sorted = sources_sorted(run);

        // then
        let expected =
            "-classpath\n/z.jar:/a.jar\n-sourcepath\n/z.java\n-g\n/m/A.java\n/m/B.java\n";
        assert_eq!(sorted, expected);
    }

    #[test]
    fn should_make_the_goldens_of_the_modules_when_gradle_8_runs() {
        // given
        let work = Work::new("multi", "8.14.3");

        // when
        let different = differences(&work, "multi", "8.14.3");

        // then
        assert_eq!(different, [""; 0], "{WRITE}");
    }

    #[test]
    fn should_make_the_goldens_of_the_edges_when_gradle_8_runs() {
        // given
        let work = Work::new("edges", "8.14.3");

        // when
        let different = differences(&work, "edges", "8.14.3");

        // then
        assert_eq!(different, [""; 0], "{WRITE}");
    }

    #[test]
    fn should_make_the_goldens_of_the_modules_when_gradle_9_runs() {
        // given
        let work = Work::new("multi", "9.9.1");

        // when
        let different = differences(&work, "multi", "9.9.1");

        // then
        assert_eq!(different, [""; 0], "{WRITE}");
    }

    #[test]
    fn should_make_the_goldens_of_the_edges_when_gradle_9_runs() {
        // given
        let work = Work::new("edges", "9.9.1");

        // when
        let different = differences(&work, "edges", "9.9.1");

        // then
        assert_eq!(different, [""; 0], "{WRITE}");
    }

    /// A `PATH` may hold `.`, `bin`, or the repository's directories themselves or through a link.
    #[test]
    fn should_start_no_git_of_the_repository_when_the_path_leads_there() {
        // given
        let work = Work::new("edges", "9.9.1");
        let started = work.at("started");
        let git = format!(
            "#!/bin/sh\n: > '{}'\nexec /usr/bin/git \"$@\"\n",
            started.display()
        );
        std::fs::create_dir(work.root().join("bin")).unwrap();
        for path in ["git", "bin/git"] {
            fixtures::executable(&work.root().join(path), &git).unwrap();
        }
        let link = work.at("link");
        fixtures::symlink(&work.root().join("bin"), &link).unwrap();
        let root = work.root();
        let shown = |path: &Path| path.display().to_string();
        let path = format!(
            ".:bin:{}/bin:{}:{}:",
            shown(&root),
            shown(&link),
            shown(&root)
        );

        // when
        work.make_model(&path);
        let by_ours = started.exists();
        let plain = work.at("plain.gradle");
        let text = "println providers.exec { commandLine 'git', '--version' }.standardOutput.asText.get()\n";
        std::fs::write(&plain, text).unwrap();
        work.gradle_with_the_jdk(&path, &["-I", plain.to_str().unwrap(), "help"]);

        // then: a script that names `git` alone does start it, so the trap was one
        assert!(work.model().contains("\"compiles\""));
        assert_eq!((by_ours, started.exists()), (false, true));
    }

    /// The build `whole`, with `sub` a repository of its own, which Git does not look into.
    fn whole(version: &str) -> Work {
        let work = Work::new("whole", version);
        fixtures::run(&work.root().join("sub"), &["git", "init", "-q"]).unwrap();
        work
    }

    /// Everything decides on every class path that is in a file and yet may change: plugins with a version that may (of the
    /// settings, a project, `buildSrc`, a script that is applied, and one by a rule), settings of the user's that change
    /// meanwhile, another Gradle than the wrapper's.
    #[test]
    fn should_say_why_nothing_rests_on_the_model_when_what_the_whole_run_had_may_change() {
        // given
        let mut different = Vec::new();
        for version in ["8.14.3", "9.9.1"] {
            let work = whole(version);
            if version.starts_with('9') {
                // An address with no file, whose last part is who may read it.
                let address = "distributionUrl=https\\://user:secret@made.example?secret\n";
                work.write("gradle/wrapper/gradle-wrapper.properties", address);
            } else {
                // Under another name than `classpath`; Gradle 9 refuses such a configuration in a `buildscript`.
                let build = std::fs::read_to_string(work.root().join("build.gradle")).unwrap();
                let tool = "configurations { tool }\n    dependencies { tool 'com.made:testkit:1.+' }\n    configurations.tool.files\n}\napply from";
                work.write("build.gradle", &build.replacen("}\napply from", tool, 1));
            }
            // Ours has looked at the user's settings when this one writes.
            let late = work.at("gradle-home/init.d/late.gradle");
            std::fs::create_dir_all(late.parent().unwrap()).unwrap();
            let writes = "if (gradle.parent == null) gradle.settingsEvaluated { new File(gradle.gradleUserHomeDir, 'init.gradle').text = '' }\n";
            std::fs::write(&late, writes).unwrap();

            // when
            work.make_model("");

            // then
            for text in [&work.model(), &work.output()] {
                assert!(!text.contains("secret"), "{version}: {text}");
            }
            different.extend(difference(&work, "whole", version));
        }
        assert_eq!(different, [""; 0], "{WRITE}");
    }

    /// What the build makes of a value: a project's name and directory, a build, a version, a file.
    const VALUES: [&str; 4] = [
        "name=secretproject",
        "where=../secret/out",
        "inc=../secret/inc",
        "below=2.0-secret",
    ];

    /// The goldens hold the reasons; `jfl-composition`'s `daemon::models` reads the same for what `status` says.
    #[test]
    fn should_write_the_names_of_properties_alone_when_the_run_was_no_plain_one() {
        // given: a `secret` in every place of the command line, then in the environment
        let mut different = Vec::new();
        for version in ["8.14.3", "9.9.1"] {
            for how in ["command", "environment"] {
                let work = whole(version);
                for dir in ["secret/out", "secret/inc", "secret/given"] {
                    let dir = work.at(dir);
                    std::fs::create_dir_all(&dir).unwrap();
                    std::fs::write(dir.join("settings.gradle"), "").unwrap();
                    std::fs::write(dir.join("build.gradle"), "plugins { id 'java' }\n").unwrap();
                }
                let link = work.at("secretlink");
                fixtures::symlink(&work.at("secret/given"), &link).unwrap();
                let script = work.at("secret/other.gradle");
                std::fs::write(&script, "").unwrap();
                let set = |before: &str| VALUES.map(|value| format!("{before}{value}"));
                let (given, inherited) = (set("-P"), set("ORG_GRADLE_PROJECT_"));
                let more = [
                    "-Dz=secret",
                    "-x",
                    "secretTask",
                    "-I",
                    script.to_str().unwrap(),
                    "--include-build",
                    link.to_str().unwrap(),
                    "help",
                    "--task",
                    "secret",
                ];
                let given: Vec<&str> = given.iter().map(String::as_str).chain(more).collect();
                let inherited: Vec<&str> = inherited.iter().map(String::as_str).collect();

                // when
                if how == "command" {
                    work.make_model_with("", &[], &given);
                } else {
                    work.make_model_with("", &inherited, &[]);
                }

                // then
                let output = work.output();
                assert!(output.contains("the model claims nothing"), "{output}");
                for text in [&work.model(), &output] {
                    assert!(!text.contains("secret"), "{version}: {text}");
                }
                different.extend(difference(&work, how, version));
            }
        }
        assert_eq!(different, [""; 0], "{WRITE}");
    }

    #[test]
    fn should_say_what_changed_when_a_build_writes_its_own_files() {
        // given
        let work = Work::new("edges", "9.9.1");
        let settings = std::fs::read_to_string(work.root().join("settings.gradle")).unwrap();
        let writes = "new File(rootDir, 'late.properties').text = 'a=1'\nnew File(rootDir, 'typed/build.gradle') << '//x\\n'\n";
        work.write("settings.gradle", &format!("{settings}\n{writes}"));

        // when
        work.make_model("");

        // then
        let model: Value = serde_json::from_str(&work.model()).unwrap();
        assert_eq!(
            model["changed"],
            serde_json::json!(["late.properties", "typed/build.gradle"])
        );
    }
}
