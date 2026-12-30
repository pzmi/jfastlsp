//! The models that the script wrote for the fixture builds, against the arguments that a recording
//! `javac` was started with in a normal build of the same (`fixtures/gradle/README.md`). No Gradle
//! runs here.

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};
    use std::fs;
    use std::sync::Arc;

    use jfl_adapter_gradle::disk::digest;
    use jfl_adapter_gradle::parse::parse;
    use jfl_application::project_model::tasks::{CompileTasks, TaskOf};
    use jfl_application::{
        CompileTask, Content, ModelRefused, NoClaim, Place, ProjectModel, Reason, RunInputs,
    };
    use jfl_domain::RelPath;

    use crate::support::{fixture, written};

    const BUILDS: [&str; 2] = ["multi", "edges"];
    const GRADLES: [&str; 2] = ["8.14", "9.9"];

    fn golden(build: &str, gradle: &str) -> Vec<u8> {
        fs::read(fixture(&format!("golden/{build}-{gradle}.json"))).unwrap()
    }

    fn runs() -> impl Iterator<Item = (&'static str, ProjectModel, RunInputs)> {
        BUILDS.into_iter().flat_map(|build| {
            GRADLES.map(|gradle| {
                let (model, inputs) = parse(&golden(build, gradle)).unwrap();
                (build, model, inputs)
            })
        })
    }

    fn models() -> impl Iterator<Item = (&'static str, ProjectModel)> {
        runs().map(|(build, model, _)| (build, model))
    }

    /// The arguments of each run of `javac`, by the directory it wrote classes to.
    fn recorded(build: &str) -> BTreeMap<String, Vec<String>> {
        let text = fs::read_to_string(fixture(&format!("golden/{build}.javac.txt"))).unwrap();
        text.split("== javac\n")
            .skip(1)
            .map(|run| {
                let args: Vec<String> = run
                    .lines()
                    .map(|line| line.trim_matches('"').to_owned())
                    .collect();
                (after(&args, &["-d"]).unwrap().to_owned(), args)
            })
            .collect()
    }

    fn after<'a>(args: &'a [String], names: &[&str]) -> Option<&'a str> {
        let mut args = args.iter();
        args.find(|arg| names.contains(&arg.as_str()))?;
        args.next().map(String::as_str)
    }

    fn list<'a>(args: &'a [String], names: &[&str]) -> Vec<&'a str> {
        let value = after(args, names).unwrap_or("");
        value.split(':').filter(|path| !path.is_empty()).collect()
    }

    fn at(model: &ProjectModel, place: &Place) -> String {
        match place {
            Place::Root => model.root.path().to_owned(),
            Place::Inside(path) => model.root.join(path).unwrap().path().to_owned(),
            Place::Outside(uri) => uri.path().to_owned(),
        }
    }

    /// What `javac` was given that the model of `task` does not say.
    fn differences(model: &ProjectModel, task: &CompileTask, args: &[String]) -> Vec<&'static str> {
        let entries = |ids: &[jfl_application::EntryId]| -> Vec<String> {
            ids.iter()
                .map(|id| at(model, &model.entries[id.0 as usize].place))
                .collect()
        };
        let sources: BTreeSet<&str> = args
            .iter()
            .map(String::as_str)
            .filter(|arg| arg.ends_with(".java"))
            .collect();
        let roots: Vec<String> = task
            .roots
            .iter()
            .map(|root| at(model, root) + "/")
            .collect();
        let stray: BTreeSet<String> = task.stray.iter().map(|file| at(model, file)).collect();
        let below = |file: &str| roots.iter().any(|root| file.starts_with(root));
        let only = task.only.as_ref().is_none_or(|only| {
            let said: BTreeSet<String> = only.iter().map(|file| at(model, file)).collect();
            let given = sources.iter().filter(|file| below(file));
            said.iter().map(String::as_str).eq(given.copied())
        });
        let outside: BTreeSet<String> = sources
            .iter()
            .filter(|file| !below(file))
            .map(|file| (*file).to_owned())
            .collect();
        // `-s`, `-d` and the like are Gradle's own; those of the build's here are these.
        let more = args.iter().any(|arg| {
            let of = ["-A", "-Xlint", "--module-path=", "-parameters"];
            of.iter().any(|start| arg.starts_with(start))
        });
        let given = |arg: &str| {
            args.iter()
                .any(|given| given.split(' ').next() == Some(arg))
        };
        let release = task.release.map(|release| release.to_string());
        [
            (
                "class path",
                entries(&task.class_path) == list(args, &["-classpath"]),
            ),
            (
                "processors",
                entries(&task.processors) == list(args, &["-processorpath"]),
            ),
            ("release", release.as_deref() == after(args, &["--release"])),
            (
                "source",
                release.is_some() || task.source.as_deref() == after(args, &["-source"]),
            ),
            (
                "generated",
                task.generated.as_ref().map(|to| at(model, to)).as_deref() == after(args, &["-s"]),
            ),
            (
                "arguments",
                task.args.iter().all(|arg| given(arg)) && task.other_args == more,
            ),
            (
                "bootstrap",
                task.bootstrap == after(args, &["-bootclasspath"]).is_some(),
            ),
            ("sources", outside == stray && only),
        ]
        .into_iter()
        .filter_map(|(what, same)| (!same).then_some(what))
        .collect()
    }

    /// Takes from `model` what the whole run says against every task, and gives it back: what each task says for itself is
    /// seen only so.
    fn one_by_one(model: &mut ProjectModel) -> Vec<NoClaim> {
        let whole = std::mem::take(&mut model.no_claim);
        whole.iter().map(|reason| reason.why).collect()
    }

    #[test]
    fn should_say_what_javac_was_given_when_a_task_is_modelled() {
        for (build, model) in models() {
            // given
            let mut runs = recorded(build);

            // when
            let mut different = Vec::new();
            for task in &model.compiles {
                let output = at(&model, task.output.as_ref().unwrap());
                let Some(args) = runs.remove(&output) else {
                    continue;
                };
                let found = differences(&model, task, &args);
                if !found.is_empty() {
                    let claims = task.no_claim.is_empty();
                    different.push((task.task.to_string(), found, claims));
                }
            }

            // then
            let known: &[(&str, &[&str], bool)] = match build {
                "multi" => &[
                    // An action before the compile: reported, so nothing is claimed.
                    (
                        ":latefirst:compileJava",
                        &["class path", "arguments"],
                        false,
                    ),
                    // The same entries, split into class path and module path.
                    (":modular:compileJava", &["class path"], true),
                ],
                // Another task changes this one while the build runs: neither seen nor reported,
                // the premise of ADR 0048.
                _ => &[(":othertask:compileJava", &["class path"], true)],
            };
            let known: Vec<_> = known
                .iter()
                .map(|(task, found, claims)| ((*task).to_owned(), found.to_vec(), *claims))
                .collect();
            assert_eq!(different, known, "{build} on Gradle {}", model.gradle);
            assert!(
                runs.is_empty(),
                "compiled and not modelled: {:?}",
                runs.keys()
            );
        }
    }

    #[test]
    fn should_split_one_list_into_module_and_class_path_when_a_task_is_modular() {
        // given
        let args = recorded("multi")
            .remove("/work/multi/modular/build/classes/java/main")
            .unwrap();
        let split: BTreeSet<&str> = list(&args, &["--module-path"])
            .into_iter()
            .chain(list(&args, &["-classpath"]))
            .collect();

        for gradle in GRADLES {
            // when
            let (model, _) = parse(&golden("multi", gradle)).unwrap();

            // then
            let task = model
                .compiles
                .iter()
                .find(|t| &*t.task == ":modular:compileJava")
                .unwrap();
            let whole: BTreeSet<String> = task
                .class_path
                .iter()
                .map(|id| at(&model, &model.entries[id.0 as usize].place))
                .collect();
            assert!(task.modular);
            assert!(whole.iter().map(String::as_str).eq(split.iter().copied()));
        }
    }

    #[test]
    fn should_say_which_task_has_a_bootstrap_class_path_when_the_build_sets_one() {
        for (build, model) in models() {
            // given
            let expected: &[&str] = match build {
                "multi" => &[],
                _ => &[":bootpath:compileJava"],
            };

            // when
            let set = model.compiles.iter().filter(|task| task.bootstrap);

            // then
            assert!(set.map(|task| &*task.task).eq(expected.iter().copied()));
        }
    }

    #[test]
    fn should_claim_nothing_when_a_task_has_an_entry_that_is_not_compared() {
        for (build, mut model) in models() {
            // given: one that a task makes, a bootstrap class path; those with a reason of the script's own are not among them
            let expected: &[&str] = match build {
                "multi" => &[
                    ":repack:compileJava",
                    ":repack:compileTestJava",
                    ":usesrepack:compileJava",
                    ":usesrepack:compileTestJava",
                ],
                _ => &[":bootpath:compileJava"],
            };
            let whole = one_by_one(&mut model);
            let model = Arc::new(model);

            // when
            let tasks = CompileTasks::of(Arc::clone(&model), &[]);

            // then: the projects of `edges` that resolve a range themselves count for the whole run
            let resolved: &[NoClaim] = match build {
                "multi" => &[],
                _ => &[NoClaim::Resolved],
            };
            assert_eq!(whole, resolved);
            let silent = model.compiles.iter().filter(|task| {
                let file = task.stray.first().or(task.roots.first()).unwrap();
                let Place::Inside(at) = file else {
                    panic!("{file:?}")
                };
                let file = if task.stray.is_empty() {
                    format!("{at}/New.java")
                } else {
                    at.to_string()
                };
                task.no_claim.is_empty()
                    && matches!(
                        tasks.task(&RelPath::new(&file).unwrap()),
                        TaskOf::NoClaim(_)
                    )
            });
            let names: Vec<&str> = silent.map(|task| &*task.task).collect();
            assert_eq!(names, expected, "{build} on Gradle {}", model.gradle);
        }
    }

    #[test]
    fn should_write_no_argument_that_no_rule_reads_when_one_may_be_a_secret() {
        for gradle in GRADLES {
            // given
            let text = golden("edges", gradle);

            // when
            let (model, _) = parse(&text).unwrap();

            // then
            let task = model
                .compiles
                .iter()
                .find(|task| &*task.task == ":arguments:compileJava")
                .unwrap();
            let args: Vec<&str> = task.args.iter().map(|arg| &**arg).collect();
            assert_eq!(args, ["--patch-module", "java.base=patch", "-Xplugin:Made"]);
            assert!(task.other_args);
            assert_eq!(task.release, Some(17));
            assert!(!String::from_utf8(text).unwrap().contains("secret"));
        }
    }

    #[test]
    fn should_be_refused_with_the_names_alone_when_the_run_was_no_plain_one() {
        for gradle in GRADLES {
            // given
            let made = ["command", "environment"].map(|how| golden(how, gradle));

            // when
            let refused = made.map(|text| parse(&text).unwrap_err());

            // then
            let of = |why, names: &[&str]| Reason {
                why,
                of: names.iter().map(|name| Box::from(*name)).collect(),
            };
            let given = [
                "-Pbelow",
                "-Pinc",
                "-Pname",
                "-Pwhere",
                "-Dz",
                "another init script",
                "an included build",
                "tasks left out",
                "other tasks or options",
            ];
            assert_eq!(
                refused,
                [
                    ModelRefused::Bare(Box::new([of(NoClaim::Command, &given)])),
                    ModelRefused::Bare(Box::new([of(
                        NoClaim::Properties,
                        &["below", "inc", "name", "where"]
                    )])),
                ]
            );
        }
    }

    /// The members one by one, so that another one is a decision made here too.
    #[test]
    fn should_hold_no_other_member_when_a_model_is_bare() {
        for text in GRADLES
            .into_iter()
            .flat_map(|g| [golden("command", g), golden("environment", g)])
        {
            // given
            let model: serde_json::Value = serde_json::from_slice(&text).unwrap();

            // when
            let members: Vec<&str> = model
                .as_object()
                .unwrap()
                .keys()
                .map(String::as_str)
                .collect();

            // then
            assert_eq!(
                members,
                ["bare", "format", "gradle", "root", "script", "why"]
            );
            assert_eq!(model["root"], "/work/whole");
        }
    }

    #[test]
    fn should_claim_something_when_the_own_configuration_gave_a_jar_and_the_arguments_are_harmless()
    {
        for gradle in GRADLES {
            // given: `fixed` shares its JAR with tasks that have it from elsewhere
            let (mut model, _) = parse(&golden("edges", gradle)).unwrap();
            one_by_one(&mut model);
            // Another project's class path has a range here, which counts against each that a rule steered.
            for task in &mut model.compiles {
                let own = std::mem::take(&mut task.no_claim).into_iter();
                task.no_claim = own.filter(|of| of.why != NoClaim::Resolved).collect();
            }
            let model = Arc::new(model);

            // when
            let tasks = CompileTasks::of(Arc::clone(&model), &[]);

            // then
            for (module, jars, release) in [
                ("fixed", 1, None),
                ("harmless", 0, Some(17)),
                // A tool that only its own task resolves.
                ("tool", 0, None),
                // One fixed version, by a rule, by force, a substitution and an enforced platform.
                ("ruledfixed", 1, None),
                ("ruledearly", 1, None),
                ("forcedfixed", 1, None),
                ("substitutedfixed", 1, None),
                ("enforced", 1, None),
            ] {
                let file = RelPath::new(&format!("{module}/src/main/java/A.java")).unwrap();
                let TaskOf::One(task) = tasks.task(&file) else {
                    panic!("{module}")
                };
                assert_eq!(task.release, release);
                assert_eq!(task.class_path.len(), jars, "{module}");
            }
        }
    }

    #[test]
    fn should_give_the_reason_when_nothing_may_rest_on_a_task() {
        for (build, model) in models() {
            // given
            let expected: &[(&str, NoClaim)] = match build {
                "multi" => &[
                    (":broken:", NoClaim::Unresolved),
                    (":changingflag:", NoClaim::Changing),
                    (":dynamic:", NoClaim::Changing),
                    (":extratask:compileMore", NoClaim::Origin),
                    (":lateafter:compileJava", NoClaim::Origin),
                    (":latefirst:compileJava", NoClaim::Actions),
                    (":lateready:compileJava", NoClaim::Origin),
                    (":locked:", NoClaim::Changing),
                    // On Gradle's own API, which no configuration gives by a name.
                    (":logic:", NoClaim::Origin),
                    (":snapshot:", NoClaim::Changing),
                ],
                _ => &[
                    (":alone:compile_append", NoClaim::Arguments),
                    (":alone:compile_file", NoClaim::Arguments),
                    (":alone:compile_hidden", NoClaim::Arguments),
                    (":alone:compile_level", NoClaim::Arguments),
                    (":alone:compile_modules", NoClaim::Arguments),
                    (":alone:compile_patch", NoClaim::Arguments),
                    (":alone:compile_path", NoClaim::Arguments),
                    (":alone:compile_plugin", NoClaim::Arguments),
                    (":alone:compile_system", NoClaim::Arguments),
                    (":alone:compile_unknown", NoClaim::Arguments),
                    (":alone:compile_value", NoClaim::Arguments),
                    (":arguments:compileJava", NoClaim::Arguments),
                    (":beforetask:compileJava", NoClaim::Origin),
                    (":custom:compileCustom", NoClaim::Changing),
                    // `fixed` has the same JAR by its own configuration, and `explained` by another of its own.
                    (":detached:compileJava", NoClaim::Origin),
                    // Steered, though to a fixed version, and another project's class path has a range.
                    (":enforced:", NoClaim::Resolved),
                    (":forcedfixed:", NoClaim::Resolved),
                    (":metadataelse:", NoClaim::Resolved),
                    (":ruledearly:compileJava", NoClaim::Resolved),
                    (":ruledfixed:", NoClaim::Resolved),
                    (":substitutedfixed:", NoClaim::Resolved),
                    (":enforcedrange:", NoClaim::Rule),
                    (":jdkhome:compileJava", NoClaim::Executable),
                    (":jvmargs:compileJava", NoClaim::JvmArguments),
                    (":metadata:", NoClaim::Changing),
                    (":metadatalate:", NoClaim::Metadata),
                    (":ruledchanging:", NoClaim::Changing),
                    (":ruledlast:", NoClaim::Rule),
                    (":ruledsnapshot:", NoClaim::Changing),
                    (":dolast:compileJava", NoClaim::Actions),
                    (":elsewhere:compileJava", NoClaim::Changing),
                    (":explained:compileJava", NoClaim::Origin),
                    (":forced:", NoClaim::Rule),
                    (":hastask:compileJava", NoClaim::Origin),
                    (":later:", NoClaim::Origin),
                    (":odd:", NoClaim::Error),
                    (":preferred:", NoClaim::Changing),
                    (":processor:compileJava", NoClaim::Origin),
                    (":ruled:", NoClaim::Rule),
                    (":substituted:", NoClaim::Rule),
                ],
            };

            // when
            let silent = model
                .compiles
                .iter()
                .filter(|task| !task.no_claim.is_empty());

            // then
            let mut met = BTreeSet::new();
            for task in silent {
                let row = expected
                    .iter()
                    .find(|(name, _)| task.task.starts_with(name));
                let (name, why) = row.unwrap_or_else(|| panic!("{} claims nothing", task.task));
                assert!(
                    task.no_claim.iter().any(|reason| reason.why == *why),
                    "{task:?}"
                );
                met.insert(*name);
            }
            assert_eq!(met.len(), expected.len(), "{build}: {met:?}");
        }
    }

    #[test]
    fn should_list_the_sources_one_by_one_when_the_build_leaves_some_out() {
        for (build, model) in models() {
            // given
            let filtered = ":filtered:compileJava";

            // when
            let listed: Vec<&CompileTask> = model
                .compiles
                .iter()
                .filter(|task| task.only.is_some())
                .collect();

            // then
            let names: Vec<&str> = listed.iter().map(|task| &*task.task).collect();
            assert_eq!(
                names,
                if build == "multi" {
                    vec![filtered]
                } else {
                    vec![]
                }
            );
            for task in listed {
                let only = task.only.as_deref().unwrap();
                assert_eq!(only.len(), 1, "{only:?}");
                assert!(
                    at(&model, &only[0]).ends_with("/Main_filtered.java"),
                    "{only:?}"
                );
            }
        }
    }

    /// The run's checkout had `settings.gradle` tracked, `ignored.properties` and `local.properties` ignored, and
    /// everything else untracked. The last of the ignored is listed apart.
    #[test]
    fn should_list_an_untracked_input_and_no_ignored_one_when_git_is_asked() {
        for (build, model, inputs) in runs() {
            // given
            let has = |name: &str| {
                inputs
                    .inputs
                    .iter()
                    .any(|input| input.path.as_str() == name)
            };

            // when
            let untracked = if build == "multi" {
                "versions.properties"
            } else {
                "typed/build.gradle"
            };

            // then
            assert!(has("settings.gradle"));
            assert!(has(untracked));
            assert!(!has("ignored.properties"));
            assert!(!has("local.properties"));
            let unlisted = model.unlisted.iter().map(|input| input.path.as_str());
            assert_eq!(unlisted.collect::<Vec<_>>(), ["local.properties"]);
        }
    }

    #[test]
    fn should_digest_the_build_s_files_when_git_lists_them() {
        for (build, _, inputs) in runs() {
            for input in &inputs.inputs {
                // given
                if [".gitignore", "libs/lib/a.jar"].contains(&input.path.as_str()) {
                    continue; // The test makes them beside the copied fixture.
                }
                let bytes = fs::read(fixture(&format!("{build}/{}", input.path))).unwrap();

                // when
                let content = &input.content;

                // then
                assert_eq!(
                    *content,
                    Content::Digest(digest(&bytes)),
                    "{build}/{}",
                    input.path
                );
            }
        }
    }

    #[test]
    fn should_lose_nothing_when_a_model_is_read_and_written_again() {
        for build in BUILDS {
            for gradle in GRADLES {
                // given
                let text = golden(build, gradle);
                let before: serde_json::Value = serde_json::from_slice(&text).unwrap();

                // when
                let (model, inputs) = parse(&text).unwrap();
                let after = written(&model, &inputs);

                // then
                assert_eq!(after, before);
            }
        }
    }
}
