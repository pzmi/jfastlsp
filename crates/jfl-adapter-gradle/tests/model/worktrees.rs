//! One model, two worktrees: made in the one, read for the other, whose source directories hold
//! other files.

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::Arc;
    use std::time::Duration;

    use jfl_adapter_gradle::disk::{DiskModels, digest};
    use jfl_adapter_gradle::parse::parse;
    use jfl_application::project_model::current::{
        Listed, Looker, Parts, Stale, Standing, standing,
    };
    use jfl_application::project_model::tasks::{CompileTasks, TaskOf};
    use jfl_application::{
        Content, Input, Place, ProjectModel, ProjectModelSource as _, RunInputs,
    };
    use jfl_domain::{FileUri, RelPath};
    use jfl_testkit::exec::{InlinePool, block_on};
    use jfl_testkit::fakes::clock::FakeWallClock;

    use crate::support::{Scratch, fixture, written};

    const BUILD: &str = "plugins { id 'java' }";

    fn path(text: &str) -> RelPath {
        RelPath::new(text).unwrap()
    }

    /// A worktree with these files, each with its own name as its text but for the build file.
    fn worktree(state: &Scratch, name: &str, files: &[&str]) -> (FileUri, Arc<Listed>) {
        let dir = state.path().join(name);
        for file in files {
            let at = dir.join(file);
            fs::create_dir_all(at.parent().unwrap()).unwrap();
            fs::write(at, if *file == "build.gradle" { BUILD } else { file }).unwrap();
        }
        let root = FileUri::from_path(dir.to_str().unwrap()).unwrap();
        let listed = Listed::new(files.iter().map(|file| path(file)), 0);
        (root, Arc::new(listed))
    }

    fn standing_in(
        source: &DiskModels<InlinePool>,
        (model, inputs): (&ProjectModel, &RunInputs),
        root: &FileUri,
        listed: &Arc<Listed>,
    ) -> Standing {
        let looker = Looker {
            source: source.clone(),
            clock: FakeWallClock::at(0),
            pool: InlinePool,
            granularity: Duration::ZERO,
            late_events: false,
        };
        let seen = block_on(looker.look(root, listed, Parts::of([model]), None)).unwrap();
        standing(model, inputs, listed, &seen)
    }

    #[test]
    fn should_answer_for_each_worktree_s_own_files_when_they_share_a_model() {
        // given
        let state = Scratch::new("worktrees");
        let (one, one_lists) =
            worktree(&state, "one", &["build.gradle", "src/main/java/a/Old.java"]);
        let (two, two_lists) = worktree(
            &state,
            "two",
            &[
                "build.gradle",
                "src/main/java/b/New.java",
                "src/other/java/b/New.java",
            ],
        );
        let source = DiskModels::new(state.path(), InlinePool);
        let golden = fs::read(fixture("golden/edges-9.9.json")).unwrap();
        let (mut model, mut inputs) = parse(&golden).unwrap();
        (model.projects, model.entries) = (Box::default(), Box::default());
        model.unlisted = Box::default();
        // What other projects of the build look up themselves.
        model.no_claim = Box::default();
        model.root = one.clone();
        inputs.inputs = Box::new([Input {
            path: path("build.gradle"),
            content: Content::Digest(digest(BUILD.as_bytes())),
        }]);
        let mut tasks = model.compiles.iter();
        let plain = tasks.find(|task| &*task.task == ":typed:compileJava");
        model.compiles = Box::new([plain.unwrap().clone()]);
        model.compiles[0].roots = Box::new([Place::Inside(path("src/main/java"))]);
        fs::create_dir_all(source.path_of(&one).parent().unwrap()).unwrap();
        fs::write(source.path_of(&one), written(&model, &inputs).to_string()).unwrap();

        // when
        let own = block_on(source.read(&two)).unwrap();
        let shared = block_on(source.read(&one)).unwrap().unwrap();

        // then
        assert_eq!(own, None, "no run was made in the second worktree");
        for (root, listed) in [(&one, &one_lists), (&two, &two_lists)] {
            let run = (&*shared.model, &*shared.inputs);
            assert_eq!(standing_in(&source, run, root, listed), Standing::Current);
        }
        let tasks = CompileTasks::of(shared.model, &[]);
        assert!(matches!(
            tasks.task(&path("src/main/java/b/New.java")),
            TaskOf::One(_)
        ));
        assert_eq!(tasks.task(&path("src/other/java/b/New.java")), TaskOf::None);
    }

    #[test]
    fn should_not_share_a_model_when_the_other_worktree_has_another_build_file() {
        // given
        let state = Scratch::new("worktrees");
        let (two, listed) = worktree(&state, "two", &["build.gradle", "app/build.gradle"]);
        let golden = fs::read(fixture("golden/edges-9.9.json")).unwrap();
        let (mut model, mut inputs) = parse(&golden).unwrap();
        (model.projects, model.entries) = (Box::default(), Box::default());
        model.unlisted = Box::default();
        inputs.inputs = Box::new([Input {
            path: path("build.gradle"),
            content: Content::Digest(digest(BUILD.as_bytes())),
        }]);
        let source = DiskModels::new(state.path(), InlinePool);

        // when
        let standing = standing_in(&source, (&model, &inputs), &two, &listed);

        // then
        let expected = Standing::NotCurrent {
            reasons: Box::new([Stale::Added(path("app/build.gradle"))]),
            more: 0,
        };
        assert_eq!(standing, expected);
    }
}
