//! The `project_model` contract (ver §5, plan §5.7): no model is `None` and never a refusal; what
//! was written is what is read, by its root and never another's; a broken one is refused, never
//! `None` and never a part; a new run replaces it; what a file below the root holds is said for each
//! that is asked for, in order, a link as its target, and when it changed; and what it names outside the worktree is
//! reported when, and only when, it changed: a JAR by its size or time, or gone; a file of the
//! user's settings changed, gone or new. Checked the same way against
//! [`crate::fakes::project_model::FakeModels`] (`project_model::tests` here) and against
//! `jfl-adapter-gradle` in `crates/jfl-adapter-gradle/tests/model/contract.rs`.

use std::sync::Arc;

use jfl_application::{
    CompileTask, Content, EntryId, Found, Input, JarStat, JavaBelow, ModelRefused, ModelRun,
    Origin, OutsideChanges, PathEntry, Place, ProjectModel, ProjectModelSource, RunInputs,
};
use jfl_domain::{FileUri, RelPath};

use crate::exec::block_on;

/// A case the implementation failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Violation {
    /// The case's name.
    pub case: &'static str,
    /// What was wrong.
    pub detail: String,
}

/// An implementation under test and its medium. Paths are `/`-separated and relative to a base
/// directory of the harness's.
pub trait Harness {
    /// The source.
    type Source: ProjectModelSource;

    /// The implementation.
    fn source(&self) -> &Self::Source;

    /// `base/path`.
    fn uri(&self, path: &str) -> FileUri;

    /// The build at `root` was run: `model` is written the way the script writes one.
    fn write(
        &mut self,
        root: &FileUri,
        model: &ProjectModel,
        inputs: &RunInputs,
    ) -> Result<(), String>;

    /// The model of the build at `root` is cut short.
    fn cut(&mut self, root: &FileUri) -> Result<(), String>;

    /// Writes a JAR and says how it is now.
    fn jar(&mut self, path: &str, bytes: &[u8]) -> Result<JarStat, String>;

    /// Removes a JAR.
    fn remove_jar(&mut self, path: &str) -> Result<(), String>;

    /// Writes a file of the user's settings and gives the entry a model has for it.
    fn settings(
        &mut self,
        path: &str,
        text: &str,
    ) -> Result<(FileUri, jfl_application::Sha256), String>;

    /// Writes a file below a build's root and gives what a model says it holds.
    fn file(&mut self, path: &str, text: &str) -> Result<Content, String>;

    /// Makes `path` a symbolic link to `target`, as written.
    fn link(&mut self, path: &str, target: &str) -> Result<(), String>;

    /// Removes a file of the user's settings.
    fn remove_settings(&mut self, path: &str) -> Result<(), String>;
}

type Case<H> = fn(&mut H) -> Result<(), String>;

/// Runs every case, each on a fresh harness; an empty list is a pass.
pub fn check<H: Harness>(mut fresh: impl FnMut() -> H) -> Vec<Violation> {
    let cases: [(&'static str, Case<H>); 12] = [
        ("gives_none_without_a_model", gives_none_without_a_model),
        ("gives_what_was_written", gives_what_was_written),
        ("refuses_a_cut_model", refuses_a_cut_model),
        ("gives_the_newest_run", gives_the_newest_run),
        ("says_what_files_hold", says_what_files_hold),
        ("says_when_files_changed", says_when_files_changed),
        ("says_where_nothing_is", says_where_nothing_is),
        ("finds_the_nearest_directory", finds_the_nearest_directory),
        ("walks_a_source_directory", walks_a_source_directory),
        ("sees_no_change_where_none_is", sees_no_change_where_none_is),
        ("sees_a_jar_that_changed", sees_a_jar_that_changed),
        (
            "sees_the_users_settings_change",
            sees_the_users_settings_change,
        ),
    ];
    cases
        .into_iter()
        .filter_map(|(case, run)| {
            run(&mut fresh())
                .err()
                .map(|detail| Violation { case, detail })
        })
        .collect()
}

/// A model of one module and its test, on one JAR.
fn model(
    root: &FileUri,
    home: FileUri,
    jar: Option<(FileUri, JarStat)>,
) -> Result<ProjectModel, String> {
    let inside = |path: &str| RelPath::new(path).map_err(|e| e.to_string());
    let task = |name: &str, set: &str, class_path: &[u32], roots: Place| CompileTask {
        task: name.into(),
        set: Some(set.into()),
        class_path: class_path.iter().copied().map(EntryId).collect(),
        processors: Box::default(),
        roots: Box::new([roots]),
        stray: Box::default(),
        only: None,
        generated: None,
        output: None,
        release: Some(17),
        source: Some("17".into()),
        target: Some("17".into()),
        args: Box::new(["-parameters".into()]),
        other_args: false,
        encoding: None,
        bootstrap: false,
        modular: false,
        jdk: None,
        no_claim: Box::default(),
    };
    let mut entries = vec![PathEntry {
        place: Place::Inside(inside("build/classes/java/main")?),
        origin: Origin::Module {
            project: ":".into(),
            set: Some("main".into()),
        },
        made_by: Some(":compileJava".into()),
        jar: None,
        absent: true,
        runs: None,
    }];
    let mut main = Vec::new();
    if let Some((uri, stat)) = jar {
        entries.push(PathEntry {
            place: Place::Outside(uri),
            origin: Origin::Library("made:lib:1".into()),
            made_by: None,
            jar: Some(stat),
            absent: false,
            runs: None,
        });
        main.push(1);
    }
    let test: Vec<u32> = core::iter::once(0).chain(main.iter().copied()).collect();
    Ok(ProjectModel {
        root: root.clone(),
        gradle: "9.9.1".into(),
        made_ms: 1,
        home,
        builds: Box::default(),
        projects: Box::default(),
        no_claim: Box::default(),
        unlisted: Box::default(),
        user: Box::default(),
        entries: entries.into_boxed_slice(),
        compiles: Box::new([
            task(
                ":compileJava",
                "main",
                &main,
                Place::Inside(inside("src/main/java")?),
            ),
            task(":compileTestJava", "test", &test, Place::Root),
        ]),
    })
}

/// What every model here rests on.
fn inputs() -> Result<RunInputs, String> {
    Ok(RunInputs {
        inputs: Box::new([Input {
            path: RelPath::new("build.gradle").map_err(|e| e.to_string())?,
            content: Content::Digest(jfl_application::Sha256([7; 32])),
        }]),
        changed: Box::default(),
    })
}

type Read = Result<Option<(ProjectModel, RunInputs)>, ModelRefused>;

/// What is read; its stamp must be the one that is given alone.
fn read<H: Harness>(h: &H, root: &FileUri) -> Result<Read, String> {
    let read = block_on(h.source().read(root));
    if let Ok(run) = &read {
        let stamp = block_on(h.source().stamp(root));
        want("the stamp", &stamp, &Ok(run.as_ref().map(|run| run.stamp)))?;
    }
    let parts = |run: ModelRun| ((*run.model).clone(), (*run.inputs).clone());
    Ok(read.map(|run| run.map(parts)))
}

fn outside<H: Harness>(h: &H, model: &ProjectModel) -> Result<OutsideChanges, String> {
    let model = Arc::new(model.clone());
    let changes = block_on(h.source().outside(Arc::clone(&model))).map_err(|e| e.to_string())?;
    let settings = block_on(h.source().settings(model));
    want(
        "the settings asked for alone",
        &settings,
        &Ok(changes.user.clone()),
    )?;
    Ok(changes)
}

fn want<T: PartialEq + core::fmt::Debug>(what: &str, got: &T, want: &T) -> Result<(), String> {
    if got == want {
        Ok(())
    } else {
        Err(format!("{what}: {got:?}, want {want:?}"))
    }
}

fn gives_none_without_a_model<H: Harness>(h: &mut H) -> Result<(), String> {
    let (root, other) = (h.uri("repo"), h.uri("repo/sub"));
    let model = model(&other, h.uri("home"), None)?;
    h.write(&other, &model, &inputs()?)?;
    want(
        "the model of a build never run",
        &read(h, &root)?,
        &Ok(None),
    )
}

fn gives_what_was_written<H: Harness>(h: &mut H) -> Result<(), String> {
    for name in ["repo", "repo/sub"] {
        let root = h.uri(name);
        let stat = h.jar("cache/lib.jar", name.as_bytes())?;
        let model = model(&root, h.uri("home"), Some((h.uri("cache/lib.jar"), stat)))?;
        h.write(&root, &model, &inputs()?)?;
        want("the model", &read(h, &root)?, &Ok(Some((model, inputs()?))))?;
    }
    let first = read(h, &h.uri("repo"))?.map(|run| run.map(|(model, _)| model.root));
    want("the first build's root", &first, &Ok(Some(h.uri("repo"))))
}

fn refuses_a_cut_model<H: Harness>(h: &mut H) -> Result<(), String> {
    let root = h.uri("repo");
    let model = model(&root, h.uri("home"), None)?;
    h.write(&root, &model, &inputs()?)?;
    h.cut(&root)?;
    match read(h, &root)? {
        Err(_) => Ok(()),
        Ok(model) => Err(format!("a cut model gave {model:?}")),
    }
}

fn gives_the_newest_run<H: Harness>(h: &mut H) -> Result<(), String> {
    let root = h.uri("repo");
    let mut model = model(&root, h.uri("home"), None)?;
    h.write(&root, &model, &inputs()?)?;
    let first = block_on(h.source().stamp(&root));
    let of_all = |h: &H| block_on(h.source().stamp_of_all());
    let (once, still) = (of_all(h), of_all(h));
    want("the stamp of all, unchanged", &once, &still)?;
    want("whether there is one", &matches!(once, Ok(Some(_))), &true)?;
    h.cut(&root)?;
    model.made_ms = 2;
    model.gradle = "8.14.3".into();
    h.write(&root, &model, &inputs()?)?;
    want(
        "the model after a second run",
        &read(h, &root)?,
        &Ok(Some((model, inputs()?))),
    )?;
    let second = block_on(h.source().stamp(&root));
    want("whether the stamp is another", &(first == second), &false)?;
    want(
        "whether the stamp of all is another",
        &(once == of_all(h)),
        &false,
    )
}

fn says_what_files_hold<H: Harness>(h: &mut H) -> Result<(), String> {
    let one = h.file("repo/one.gradle", "one")?;
    let two = h.file("repo/a/two.txt", "two")?;
    h.link("repo/link", "a/two.txt")?;
    let path = |path: &str| RelPath::new(path).map_err(|e| e.to_string());
    let paths = [
        path("a/two.txt")?,
        path("gone")?,
        path("link")?,
        path("one.gradle")?,
    ];
    let link = Content::Link("a/two.txt".into());
    let found = |content: Option<&Content>, text: Option<&str>| Found {
        content: content.cloned(),
        text: text.map(Into::into),
    };
    for text in [false, true] {
        let holds = |content, line| found(Some(content), text.then_some(line));
        let expected = [
            holds(&two, "two"),
            found(None, None),
            found(Some(&link), None),
            holds(&one, "one"),
        ];
        let got = block_on(
            h.source()
                .contents(&h.uri("repo"), Arc::from(paths.clone()), text),
        );
        want("the contents", &got.map(Vec::from), &Ok(expected.to_vec()))?;
    }
    Ok(())
}

fn says_when_files_changed<H: Harness>(h: &mut H) -> Result<(), String> {
    let path = |path: &str| RelPath::new(path).map_err(|e| e.to_string());
    let paths = [path("a/one.txt")?, path("a")?, path("gone")?, path("link")?];
    h.file("repo/a/one.txt", "one")?;
    h.link("repo/link", "a/one.txt")?;
    let root = h.uri("repo");
    let stats = |h: &H| {
        let stats = block_on(h.source().stats(&root, Arc::from(paths.clone())));
        stats.map_err(|e| e.to_string())
    };
    let first = stats(h)?;
    let there: Vec<bool> = first.iter().map(Option::is_some).collect();
    want("what is there", &there, &vec![true, false, false, true])?;
    want("the stats of what nobody touched", &stats(h)?, &first)?;
    h.file("repo/a/one.txt", "another")?;
    let changed: Vec<bool> = stats(h)?.iter().zip(&first).map(|(a, b)| a != b).collect();
    want("what changed", &changed, &vec![true, false, false, false])
}

fn says_where_nothing_is<H: Harness>(h: &mut H) -> Result<(), String> {
    h.file("repo/a/b/T.class", "one")?;
    h.file("repo/x.jar", "a JAR")?;
    h.link("repo/a/link", "nowhere")?;
    let root = h.uri("repo");
    let cases: [(&str, &[&str], bool); 10] = [
        ("none is asked for", &[], true),
        ("not there", &["a/b/U.class"], true),
        ("no directory there", &["no/such/T.class"], true),
        ("a directory", &["a/b"], true),
        ("a file", &["a/b/T.class"], false),
        ("a link that leads nowhere", &["a/link"], false),
        ("below that link", &["a/link/T.class"], true),
        ("below a file", &["x.jar/T.class"], false),
        ("further below a file", &["x.jar/a/b/T.class"], false),
        (
            "one of several",
            &["a/U.class", "x.jar/U.class", "a/V.class"],
            false,
        ),
    ];
    for (what, asked, free) in cases {
        let paths = asked.iter().map(|path| RelPath::new(path));
        let paths = paths.collect::<Result<Vec<_>, _>>();
        let paths = paths.map_err(|e| e.to_string())?;
        let said = block_on(h.source().are_free(&root, paths.into()));
        want(what, &said.map_err(|e| e.to_string())?, &free)?;
    }
    Ok(())
}

fn finds_the_nearest_directory<H: Harness>(h: &mut H) -> Result<(), String> {
    h.file("repo/a/b/one.txt", "one")?;
    let root = h.uri("repo");
    let dirs = ["", "a/b", "a/b/c/d", "a/no", "a/b/one.txt", "a"];
    let near = |h: &H| {
        let dirs: Vec<Box<str>> = dirs.iter().map(|dir| (*dir).into()).collect();
        let near = block_on(h.source().nearest(&root, dirs.into())).map_err(|e| e.to_string())?;
        let near = near.into_iter().map(|near| near.ok_or("no directory"));
        near.collect::<Result<Vec<_>, _>>().map_err(str::to_owned)
    };
    let first = near(h)?;
    let at: Vec<&str> = first.iter().map(|(dir, _)| &**dir).collect();
    want(
        "where they are",
        &at,
        &vec!["", "a/b", "a/b", "a", "a/b", "a"],
    )?;
    want("the stats of what nobody touched", &near(h)?, &first)?;
    h.file("repo/a/b/two.txt", "two")?;
    let same: Vec<bool> = near(h)?.iter().zip(&first).map(|(a, b)| a == b).collect();
    want(
        "what is the same",
        &same,
        &vec![true, false, false, true, false, true],
    )?;
    h.link("repo/a/gone", "nowhere")?;
    let behind: [Box<str>; 2] = ["a/gone".into(), "a/gone/c".into()];
    let near = block_on(h.source().nearest(&root, behind.into())).map_err(|e| e.to_string())?;
    let said: Vec<bool> = near.iter().map(Option::is_some).collect();
    want(
        "behind a link that leads nowhere",
        &said,
        &vec![false, false],
    )
}

fn walks_a_source_directory<H: Harness>(h: &mut H) -> Result<(), String> {
    for file in [
        "s/A.java",
        "s/p/B.java",
        "s/p/C.kt",
        "s/p/q/.java",
        "s/p/q/d.txt",
        "s/r/q/D.java",
        "sx/E.java",
    ] {
        h.file(&format!("repo/{file}"), "")?;
    }
    let root = h.uri("repo");
    let below = |h: &H, dir: &str| {
        let below = block_on(h.source().java_below(&root, dir.into()));
        below.map_err(|e| e.to_string())
    };
    let known = |below: Option<JavaBelow>| {
        let JavaBelow {
            mut dirs,
            mut files,
        } = below.ok_or("nothing is known")?;
        dirs.sort_unstable();
        files.sort_unstable();
        Ok::<_, &str>((dirs, files))
    };
    let (dirs, files) = known(below(h, "s")?)?;
    let names: Vec<&str> = dirs.iter().map(|(dir, _)| &**dir).collect();
    want(
        "the directories",
        &names,
        &vec!["s", "s/p", "s/p/q", "s/r", "s/r/q"],
    )?;
    let names: Vec<&str> = files.iter().map(RelPath::as_str).collect();
    let all = vec![
        "s/A.java",
        "s/p/B.java",
        "s/p/C.kt",
        "s/p/q/.java",
        "s/r/q/D.java",
    ];
    want("the files", &names, &all)?;
    let stats = |h: &H| {
        let asked: Vec<Box<str>> = dirs.iter().map(|(dir, _)| dir.clone()).collect();
        let near = block_on(h.source().nearest(&root, asked.into())).map_err(|e| e.to_string())?;
        near.into_iter()
            .collect::<Option<Vec<_>>>()
            .ok_or("no directory".to_owned())
    };
    want(
        "the stats of what nobody touched",
        &stats(h)?,
        &dirs.to_vec(),
    )?;
    let (not_there, none) = known(below(h, "s/p/no/such")?)?;
    let near: Vec<&str> = not_there.iter().map(|(dir, _)| &**dir).collect();
    want("the nearest to one that is not there", &near, &vec!["s/p"])?;
    want("and its files", &none.len(), &0)?;
    h.file("repo/s/p/q/New.java", "")?;
    let same: Vec<bool> = stats(h)?.iter().zip(&dirs).map(|(a, b)| a == b).collect();
    want(
        "what is the same",
        &same,
        &vec![true, true, false, true, true],
    )?;
    h.file("repo/s/r/.git/HEAD", "")?;
    want("a repository in it", &below(h, "s")?.is_some(), &false)?;
    want("beside it", &below(h, "s/p")?.is_some(), &true)?;
    h.link("repo/s/p/q/L.java", "../B.java")?;
    want("a link in it", &below(h, "s/p")?.is_some(), &false)
}

fn sees_no_change_where_none_is<H: Harness>(h: &mut H) -> Result<(), String> {
    let root = h.uri("repo");
    let stat = h.jar("cache/lib.jar", b"one")?;
    let mut model = model(&root, h.uri("home"), Some((h.uri("cache/lib.jar"), stat)))?;
    model.user = Box::new([
        h.settings("home/gradle.properties", "a=1")?,
        h.settings("home/init.d/x.gradle", "// x")?,
    ]);
    want(
        "the changes",
        &outside(h, &model)?,
        &OutsideChanges::default(),
    )
}

fn sees_a_jar_that_changed<H: Harness>(h: &mut H) -> Result<(), String> {
    let root = h.uri("repo");
    let stat = h.jar("cache/lib.jar", b"one")?;
    let model = model(&root, h.uri("home"), Some((h.uri("cache/lib.jar"), stat)))?;
    let changed = OutsideChanges {
        entries: Box::new([EntryId(1)]),
        user: Box::default(),
    };
    h.jar("cache/lib.jar", b"another")?;
    want(
        "after a JAR was written again",
        &outside(h, &model)?,
        &changed,
    )?;
    h.remove_jar("cache/lib.jar")?;
    want("after a JAR was removed", &outside(h, &model)?, &changed)
}

fn sees_the_users_settings_change<H: Harness>(h: &mut H) -> Result<(), String> {
    let root = h.uri("repo");
    let mut model = model(&root, h.uri("home"), None)?;
    model.user = Box::new([h.settings("home/gradle.properties", "a=1")?]);
    let changed = |uri: FileUri| OutsideChanges {
        entries: Box::default(),
        user: Box::new([uri]),
    };
    let (properties, script) = (
        h.uri("home/gradle.properties"),
        h.uri("home/init.d/new.gradle"),
    );
    h.settings("home/gradle.properties", "a=2")?;
    want(
        "after a change",
        &outside(h, &model)?,
        &changed(properties.clone()),
    )?;
    h.remove_settings("home/gradle.properties")?;
    want(
        "after a removal",
        &outside(h, &model)?,
        &changed(properties),
    )?;
    h.settings("home/gradle.properties", "a=1")?;
    h.settings("home/init.d/new.gradle", "// new")?;
    want(
        "after a new init script",
        &outside(h, &model)?,
        &changed(script),
    )
}

#[cfg(test)]
mod tests {
    use jfl_application::{FileStat, MTime, Sha256};
    use jfl_application::{JavaBelow, NearDir};

    use super::*;
    use crate::fakes::project_model::FakeModels;

    struct Fake {
        models: FakeModels,
        now: i64,
    }

    fn fake() -> Fake {
        Fake {
            models: FakeModels::default(),
            now: 0,
        }
    }

    fn uri(path: &str) -> FileUri {
        FileUri::from_path(&format!("/base/{path}")).unwrap()
    }

    /// Not a digest: it tells the short texts of the suite apart.
    fn digest(text: &str) -> Sha256 {
        let mut bytes = [0; 32];
        for (to, from) in bytes.iter_mut().zip(text.bytes()) {
            *to = from;
        }
        Sha256(bytes)
    }

    impl Harness for Fake {
        type Source = FakeModels;

        fn source(&self) -> &FakeModels {
            &self.models
        }

        fn uri(&self, path: &str) -> FileUri {
            uri(path)
        }

        fn write(
            &mut self,
            root: &FileUri,
            model: &ProjectModel,
            inputs: &RunInputs,
        ) -> Result<(), String> {
            self.models
                .put(root.clone(), Ok((model.clone(), inputs.clone())));
            Ok(())
        }

        fn cut(&mut self, root: &FileUri) -> Result<(), String> {
            self.models.put(
                root.clone(),
                Err(ModelRefused::Malformed { line: 1, column: 9 }),
            );
            Ok(())
        }

        fn jar(&mut self, path: &str, bytes: &[u8]) -> Result<JarStat, String> {
            self.now = self.now.saturating_add(1);
            let stat = JarStat {
                size: u64::try_from(bytes.len()).unwrap(),
                mtime: MTime {
                    secs: self.now,
                    nanos: 0,
                },
                sha256: None,
            };
            self.models.set_jar(uri(path), Some(stat));
            Ok(stat)
        }

        fn remove_jar(&mut self, path: &str) -> Result<(), String> {
            self.models.set_jar(uri(path), None);
            Ok(())
        }

        fn settings(&mut self, path: &str, text: &str) -> Result<(FileUri, Sha256), String> {
            self.models.set_settings(uri(path), Some(digest(text)));
            Ok((uri(path), digest(text)))
        }

        fn file(&mut self, path: &str, text: &str) -> Result<Content, String> {
            let content = Content::Digest(digest(text));
            self.models
                .set_file(uri(path), Some((content.clone(), text.into())));
            Ok(content)
        }

        fn link(&mut self, path: &str, target: &str) -> Result<(), String> {
            let content = Content::Link(target.into());
            self.models.set_file(uri(path), Some((content, "".into())));
            Ok(())
        }

        fn remove_settings(&mut self, path: &str) -> Result<(), String> {
            self.models.set_settings(uri(path), None);
            Ok(())
        }
    }

    /// The fake with one promise broken.
    struct Broken {
        inner: Fake,
        source: BrokenSource,
    }

    #[derive(Clone, Copy)]
    enum Fault {
        NoneForRefused,
        OneStamp,
        AnyRoot,
        DropsWhatIsGone,
        NeverChanged,
        AlwaysChanged,
        SettingsNeverChanged,
        OneDirectory,
        FreeWhereNoFileIs,
    }

    struct BrokenSource {
        models: FakeModels,
        fault: Fault,
    }

    impl ProjectModelSource for BrokenSource {
        async fn stamp(&self, root: &FileUri) -> Result<Option<FileStat>, ModelRefused> {
            match self.fault {
                Fault::OneStamp => self.models.stamp(&uri("one.gradle")).await,
                _ => self.models.stamp(root).await,
            }
        }

        async fn stamp_of_all(&self) -> Result<Option<FileStat>, ModelRefused> {
            self.models.stamp_of_all().await
        }

        async fn stats(
            &self,
            root: &FileUri,
            paths: Arc<[RelPath]>,
        ) -> Result<Box<[Option<FileStat>]>, ModelRefused> {
            let stats = self.models.stats(root, paths).await?;
            Ok(match self.fault {
                Fault::DropsWhatIsGone => stats.into_iter().filter(Option::is_some).collect(),
                _ => stats,
            })
        }

        async fn read(&self, root: &FileUri) -> Result<Option<ModelRun>, ModelRefused> {
            let read = self.models.read(root).await;
            match self.fault {
                Fault::NoneForRefused => Ok(read.unwrap_or(None)),
                Fault::AnyRoot if read == Ok(None) => self.models.read(&uri("repo/sub")).await,
                _ => read,
            }
        }

        async fn are_free(
            &self,
            root: &FileUri,
            paths: Arc<[RelPath]>,
        ) -> Result<bool, ModelRefused> {
            match self.fault {
                Fault::FreeWhereNoFileIs => {
                    let stats = self.models.stats(root, paths).await?;
                    Ok(stats.iter().all(Option::is_none))
                }
                _ => self.models.are_free(root, paths).await,
            }
        }

        async fn nearest(
            &self,
            root: &FileUri,
            dirs: Arc<[Box<str>]>,
        ) -> Result<Box<[Option<NearDir>]>, ModelRefused> {
            let near = self.models.nearest(root, dirs).await?;
            Ok(match self.fault {
                Fault::OneDirectory => near.iter().map(|_| near.last().cloned()?).collect(),
                _ => near,
            })
        }

        async fn java_below(
            &self,
            root: &FileUri,
            dir: Box<str>,
        ) -> Result<Option<JavaBelow>, ModelRefused> {
            let below = self.models.java_below(root, dir).await?;
            Ok(match self.fault {
                Fault::OneDirectory => below.map(|below| JavaBelow {
                    dirs: below.dirs.first().cloned().into_iter().collect(),
                    ..below
                }),
                _ => below,
            })
        }

        async fn contents(
            &self,
            root: &FileUri,
            paths: Arc<[RelPath]>,
            text: bool,
        ) -> Result<Box<[Found]>, ModelRefused> {
            let found = self.models.contents(root, paths, text).await?;
            Ok(match self.fault {
                Fault::DropsWhatIsGone => found
                    .into_iter()
                    .filter(|now| now.content.is_some())
                    .collect(),
                _ => found,
            })
        }

        async fn settings(&self, model: Arc<ProjectModel>) -> Result<Box<[FileUri]>, ModelRefused> {
            let outside = self.outside(model).await?;
            Ok(match self.fault {
                Fault::SettingsNeverChanged => Box::default(),
                _ => outside.user,
            })
        }

        async fn outside(&self, model: Arc<ProjectModel>) -> Result<OutsideChanges, ModelRefused> {
            match self.fault {
                Fault::NeverChanged => Ok(OutsideChanges::default()),
                Fault::AlwaysChanged => Ok(OutsideChanges {
                    entries: Box::new([EntryId(0)]),
                    user: Box::default(),
                }),
                _ => self.models.outside(model).await,
            }
        }
    }

    impl Harness for Broken {
        type Source = BrokenSource;

        fn source(&self) -> &BrokenSource {
            &self.source
        }

        fn uri(&self, path: &str) -> FileUri {
            uri(path)
        }

        fn write(
            &mut self,
            root: &FileUri,
            model: &ProjectModel,
            inputs: &RunInputs,
        ) -> Result<(), String> {
            self.inner.write(root, model, inputs)
        }

        fn cut(&mut self, root: &FileUri) -> Result<(), String> {
            self.inner.cut(root)
        }

        fn jar(&mut self, path: &str, bytes: &[u8]) -> Result<JarStat, String> {
            self.inner.jar(path, bytes)
        }

        fn remove_jar(&mut self, path: &str) -> Result<(), String> {
            self.inner.remove_jar(path)
        }

        fn settings(&mut self, path: &str, text: &str) -> Result<(FileUri, Sha256), String> {
            self.inner.settings(path, text)
        }

        fn file(&mut self, path: &str, text: &str) -> Result<Content, String> {
            self.inner.file(path, text)
        }

        fn link(&mut self, path: &str, target: &str) -> Result<(), String> {
            self.inner.link(path, target)
        }

        fn remove_settings(&mut self, path: &str) -> Result<(), String> {
            self.inner.remove_settings(path)
        }
    }

    #[test]
    fn should_keep_the_project_model_contract_when_the_fake_answers() {
        // given
        let fresh = fake;

        // when
        let violations = check(fresh);

        // then
        assert!(violations.is_empty(), "{violations:#?}");
    }

    #[test]
    fn should_fail_the_case_when_an_implementation_breaks_its_promise() {
        // given
        let faults = [
            (Fault::NoneForRefused, vec!["refuses_a_cut_model"]),
            (Fault::AnyRoot, vec!["gives_none_without_a_model"]),
            (
                Fault::OneStamp,
                vec!["gives_what_was_written", "gives_the_newest_run"],
            ),
            (
                Fault::DropsWhatIsGone,
                vec!["says_what_files_hold", "says_when_files_changed"],
            ),
            (
                Fault::NeverChanged,
                vec!["sees_a_jar_that_changed", "sees_the_users_settings_change"],
            ),
            (
                Fault::OneDirectory,
                vec!["finds_the_nearest_directory", "walks_a_source_directory"],
            ),
            (Fault::FreeWhereNoFileIs, vec!["says_where_nothing_is"]),
            (
                Fault::SettingsNeverChanged,
                vec!["sees_the_users_settings_change"],
            ),
            (
                Fault::AlwaysChanged,
                vec![
                    "sees_no_change_where_none_is",
                    "sees_a_jar_that_changed",
                    "sees_the_users_settings_change",
                ],
            ),
        ];

        for (fault, expected) in faults {
            // when
            let violations = check(|| {
                let inner = fake();
                let source = BrokenSource {
                    models: inner.models.clone(),
                    fault,
                };
                Broken { inner, source }
            });

            // then
            let failed: Vec<&str> = violations.iter().map(|v| v.case).collect();
            assert_eq!(failed, expected);
        }
    }
}
