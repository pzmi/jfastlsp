//! The init script under a real Gradle, each pinned version (PROJ-01, ADR 0048): what `tests/model/goldens.rs` reads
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

    /// The versions of Gradle that are there, of the two that are pinned: `just gradle-tests` unpacks both unless it is told
    /// one, and ci.yml's `gradle` job tells each of its two runners one (`GRADLE_STRATEGY` of `tools/jfl-architecture`).
    pub(crate) fn versions() -> Vec<&'static str> {
        let there = |version: &&str| tools().join(format!("gradle-{version}")).is_dir();
        let versions: Vec<_> = ["8.14.3", "9.9.1"].into_iter().filter(there).collect();
        assert!(!versions.is_empty(), "no Gradle: run `just gradle-tests`");
        versions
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
            let ignored = "build/\n.gradle/\nignored.properties\nlocal.properties\n";
            work.write(".gitignore", ignored);
            work.write("ignored.properties", "a=1\n");
            work.write("local.properties", "b=1\n");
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

        /// Leaves only `modules` in the build.
        pub(crate) fn only(&self, modules: &[&str]) {
            let modules = modules.join("', '");
            let settings = format!("rootProject.name='{}'\ninclude '{modules}'\n", self.build);
            self.write("settings.gradle", &settings);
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
                    let mut argv = vec![
                        &*javac,
                        "-proc:none",
                        "--release",
                        "17",
                        "-d",
                        text(&classes),
                    ];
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
                    if from.join("META-INF").is_dir() {
                        argv.extend(["-C", text(&from), "META-INF"]);
                    }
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

        /// Our script as it would be under a Gradle that has none of these private fields.
        pub(crate) fn without_fields(&self, fields: &[&str]) {
            let mut script = jfl_adapter_gradle::script::SCRIPT.to_owned();
            for field in fields {
                let named = format!(", '{field}')");
                assert!(script.contains(&named), "{field}");
                script = script.replace(&named, &format!(", '{field}Moved')"));
            }
            self.write_script(&script);
        }

        /// Another text in the place of our script.
        pub(crate) fn write_script(&self, text_of: &str) {
            fs::write(self.state().join(jfl_adapter_gradle::script::FILE), text_of).unwrap();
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
                    || ["ignored.properties", "local.properties"].contains(path)
                    || ["buildSrc/build/", "logic/build/"].contains(path)
            };
            ignored
                .filter(|path| !own(path))
                .map(str::to_owned)
                .collect()
        }

        /// Undoes what a build left, but for `ignored.properties` and `local.properties`.
        pub(crate) fn clean(&self) {
            let kept = ["-e", "!ignored.properties", "-e", "!local.properties"];
            sh(
                &self.root(),
                &[&["git", "clean", "-qfdX"][..], &kept].concat(),
            );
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

    use crate::run::{Work, golden, pretty, sources_sorted, versions};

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
    fn should_make_the_goldens_of_the_modules_when_gradle_runs() {
        let mut different = Vec::new();
        for version in versions() {
            // given
            let work = Work::new("multi", version);

            // when
            different.extend(differences(&work, "multi", version));
        }

        // then
        assert_eq!(different, [""; 0], "{WRITE}");
    }

    #[test]
    fn should_make_the_goldens_of_the_edges_when_gradle_runs() {
        let mut different = Vec::new();
        for version in versions() {
            // given
            let work = Work::new("edges", version);

            // when
            different.extend(differences(&work, "edges", version));
        }

        // then
        assert_eq!(different, [""; 0], "{WRITE}");
    }

    /// A `PATH` may hold `.`, `bin`, or the repository's directories themselves or through a link.
    #[test]
    fn should_start_no_git_of_the_repository_when_the_path_leads_there() {
        for version in versions() {
            // given
            let work = Work::new("edges", version);
            work.only(&["fixed"]);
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
            let text = "gradle.beforeSettings { s -> println s.providers.exec { commandLine 'git', '--version' }.standardOutput.asText.get() }\n";
            std::fs::write(&plain, text).unwrap();
            work.gradle_with_the_jdk(&path, &["-I", plain.to_str().unwrap(), "help"]);

            // then: a script that names `git` alone does start it, so the trap was one
            assert!(work.model().contains("\"compiles\""));
            assert_eq!((by_ours, started.exists()), (false, true));
        }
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
        for version in versions() {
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
        for version in versions() {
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

    /// The goldens of the edges say that all of these claim something with the fields that this Gradle has.
    #[test]
    fn should_keep_the_reason_when_gradle_has_a_private_field_elsewhere() {
        const RULES: &str = "componentMetadataRulesActions";
        const ELSE: &str = ":metadataelse:compileJava";
        const FIXED: &str = ":ruledfixed:compileJava";
        let both = [(ELSE, "metadata"), (FIXED, "rule")];
        let there = versions();
        let cases = [
            ("8.14.3", &[RULES] as &[_], &[(FIXED, "metadata")] as &[_]),
            (
                "8.14.3",
                &["metadataRuleContainer", "dependencySubstitutions"],
                &both,
            ),
            ("8.14.3", &["rules", "substitutionRules"], &both),
            (
                "9.9.1",
                &["metadataRuleContainer", "dependencySubstitutions"],
                &both,
            ),
            ("9.9.1", &["rules", "substitutionRules"], &both),
        ];
        for (version, fields, expected) in cases {
            if !there.contains(&version) {
                continue;
            }
            // given
            let work = Work::new("edges", version);
            work.only(&["metadataelse", "ruledfixed"]);
            work.without_fields(fields);

            // when
            work.make_model("");

            // then
            let model: Value = serde_json::from_str(&work.model()).unwrap();
            for (task, reason) in expected {
                let mut tasks = model["compiles"].as_array().unwrap().iter();
                let why = &tasks.find(|of| of["task"] == *task).unwrap()["why"];
                let mut reasons = why.as_array().unwrap().iter();
                assert!(
                    reasons.any(|why| why["reason"] == *reason),
                    "{version}, {fields:?}: {task} for {why}"
                );
            }
        }
    }

    /// Of what `why` of the model or of one task holds, the items of each reason.
    fn reasons(why: &Value) -> Vec<(String, Vec<String>)> {
        let text = |of: &Value| of.as_str().unwrap().to_owned();
        let items = |of: &Value| of.as_array().unwrap().iter().map(text).collect();
        let all = why.as_array().unwrap().iter();
        all.map(|why| (text(&why["reason"]), items(&why["of"])))
            .collect()
    }

    /// The reasons of the whole run, and of the task `:<module>:compileJava`.
    fn why(model: &Value, module: Option<&str>) -> Vec<(String, Vec<String>)> {
        let Some(module) = module else {
            return reasons(&model["why"]);
        };
        let task = format!(":{module}:compileJava");
        let mut tasks = model["compiles"].as_array().unwrap().iter();
        reasons(&tasks.find(|of| of["task"] == *task).unwrap()["why"])
    }

    fn one(reason: &str, items: &[&str]) -> Vec<(String, Vec<String>)> {
        let items = items.iter().map(|item| (*item).to_owned()).collect();
        vec![(reason.to_owned(), items)]
    }

    /// Another project's class path is read before, and Gradle is silent the second time: it is a reason for each that
    /// something steered, and for none that rests on what it asks for alone.
    #[test]
    fn should_name_another_project_s_class_path_when_it_may_have_decided_this_one() {
        for version in versions() {
            // given
            let work = Work::new("apart", version);

            // when
            work.make_model("");

            // then
            let model: Value = serde_json::from_str(&work.model()).unwrap();
            let asked = ["com.made:lib:1.+"];
            let found = [
                ":asks:compileClasspath: com.made:lib:1.+",
                ":asks:testCompileClasspath: com.made:lib:1.+",
                ":changed:compileClasspath: com.made:pinned:1.0",
                ":changed:testCompileClasspath: com.made:pinned:1.0",
                ":through:compileClasspath: com.made:pinned:1.0",
                ":through:testCompileClasspath: com.made:pinned:1.0",
            ];
            assert_eq!(why(&model, None), [], "{version}");
            assert_eq!(why(&model, Some("plain")), [], "{version}");
            assert_eq!(why(&model, Some("asks")), one("changing", &asked));
            for module in ["consistent", "chosen", "added", "put", "taken", "ruled"] {
                let why = why(&model, Some(module));
                assert_eq!(why, one("resolved", &found), "{version}: {module}");
            }
            // `changing = true` is in no graph that has the module through a project.
            let why = why(&model, Some("through"));
            assert_eq!(why, one("changing", &["com.made:pinned:1.0"]), "{version}");
        }
    }

    /// What is told to the first project alone is a reason for the whole run; and so is a plugin that is called changing.
    #[test]
    fn should_count_it_for_the_whole_run_when_projects_share_what_gradle_resolves_once() {
        for version in versions() {
            // given
            let work = Work::new("once", version);

            // when
            work.make_model("");

            // then
            let model: Value = serde_json::from_str(&work.model()).unwrap();
            let expected = [
                one("changing", &["com.made:pinned:1.0"]),
                one(
                    "resolved",
                    &[
                        ":chosen: com.made:lib:[1.0,2.0)",
                        // A provider asked for these before it was known what each class path rests on.
                        ":one:compileClasspath: com.made:lib:1.+",
                        ":three:compileClasspath: com.made:lib:1.+",
                        ":two:compileClasspath: com.made:lib:1.+",
                        ":versions: com.made:lib:1.+",
                    ],
                ),
            ];
            assert_eq!(why(&model, None), expected.concat(), "{version}");
        }
    }

    /// Fixed versions by a rule, by force, a substitution and an enforced platform, where nothing in the build may change. The
    /// settings' metadata rules are preferred here, so that Gradle warns of a project's; it must not of one of ours.
    #[test]
    fn should_claim_and_print_nothing_of_its_own_when_every_version_is_fixed() {
        const MODULES: [&str; 7] = [
            "ruledfixed",
            "ruledearly",
            "forcedfixed",
            "substitutedfixed",
            "platform",
            "enforced",
            "metadataelse",
        ];
        for version in versions() {
            // given
            let work = Work::new("edges", version);
            work.only(&MODULES);
            let settings = std::fs::read_to_string(work.root().join("settings.gradle")).unwrap();
            let prefer =
                "dependencyResolutionManagement { rulesMode = RulesMode.PREFER_SETTINGS }\n";
            work.write("settings.gradle", &format!("{settings}{prefer}"));

            // when
            work.make_model("");

            // then
            let model: Value = serde_json::from_str(&work.model()).unwrap();
            assert_eq!(why(&model, None), [], "{version}");
            for module in MODULES.iter().filter(|module| **module != "platform") {
                assert_eq!(why(&model, Some(module)), [], "{version}: {module}");
            }
            let output = work.output();
            assert!(!output.contains("Deprecated"), "{version}: {output}");
            let warned: Vec<&str> = output.lines().filter(|l| l.contains("rule '")).collect();
            assert!(
                !warned.is_empty(),
                "{version}: no warning of the build's own rule: {output}"
            );
            let ours = |line: &&&str| line.contains(jfl_adapter_gradle::script::FILE);
            assert_eq!(warned.iter().find(ours), None, "{version}");
        }
    }

    /// A field that is there and holds nothing, or is not changed by a rule that is added, says nothing of which rule is last.
    #[test]
    fn should_keep_the_reason_when_the_private_field_of_the_rules_is_empty_or_stays_the_same() {
        const HIDDEN: &str = "    static Object hidden(Object o, String name) {\n";
        for version in versions() {
            for value in ["null", "JflModel"] {
                // given
                let work = Work::new("edges", version);
                work.only(&["ruledlast"]);
                let same =
                    format!("{HIDDEN}        if (name == 'substitutionRules') return {value}\n");
                let script = jfl_adapter_gradle::script::SCRIPT.replacen(HIDDEN, &same, 1);
                assert_ne!(script, jfl_adapter_gradle::script::SCRIPT);
                work.write_script(&script);

                // when
                work.make_model("");

                // then
                let model: Value = serde_json::from_str(&work.model()).unwrap();
                let why = why(&model, Some("ruledlast"));
                let rule = why.iter().find(|(reason, _)| reason == "rule");
                let expected = one("rule", &["com.made:lib:1.1"]);
                assert_eq!(rule, expected.first(), "{version}: {value}");
            }
        }
    }

    /// The rule that asks for these is `jfl_application::project_model::current`'s.
    #[test]
    fn should_list_what_the_build_s_code_names_when_git_ignores_it_or_it_is_a_source() {
        for version in versions() {
            // given
            let work = Work::new("edges", version);
            work.only(&["typed"]);
            let settings = std::fs::read_to_string(work.root().join("settings.gradle")).unwrap();
            let names = "def d = 'secret'\n[new File(d, 'key.txt'), 'data/V.java', \"$rootDir/ignored.d/a/deep\", 'ignored.properties', 'build/a.txt', 'none.txt']\n";
            work.write("settings.gradle", &format!("{settings}\n{names}"));
            work.write(
                ".gitignore",
                "/build/\n.gradle/\nsecret/\nignored.d/\nignored.properties\nlocal.properties\n",
            );
            for (file, text) in [
                ("secret/key.txt", "k"),
                ("secret/other.txt", "o"),
                ("typed/src/data/V.java", "class V {}"),
                ("typed/src/data/W.java", "class W {}"),
                ("ignored.d/a/deep", "d"),
                ("build/a.txt", "b"),
            ] {
                let path = work.root().join(file);
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(path, text).unwrap();
            }

            // when
            work.make_model("");

            // then
            let model: Value = serde_json::from_str(&work.model()).unwrap();
            let paths = |of: &str| -> Vec<String> {
                let files = model[of].as_array().unwrap().iter();
                files
                    .map(|file| file["path"].as_str().unwrap().to_owned())
                    .collect()
            };
            let unlisted = [
                "ignored.d/a/deep",
                "ignored.properties",
                "local.properties",
                "secret/key.txt",
            ];
            assert_eq!(paths("unlisted"), unlisted, "{version}");
            let sources = paths("inputs")
                .into_iter()
                .filter(|path| path.contains("/src/data/"));
            assert_eq!(
                sources.collect::<Vec<_>>(),
                ["typed/src/data/V.java"],
                "{version}"
            );
            // `/build/` alone is ignored, and not the module's.
            let why = serde_json::json!([{"reason": "output", "of": ["typed/build"]}]);
            assert_eq!(model["why"], why, "{version}");
        }
    }

    #[test]
    fn should_say_what_changed_when_a_build_writes_its_own_files() {
        for version in versions() {
            // given
            let work = Work::new("edges", version);
            work.only(&["typed"]);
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
}
