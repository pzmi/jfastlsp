//! The `project_model` contract suite (`jfl_testkit::contracts::project_model`, ver §5) against the
//! models in a state directory, and what only a disk can do to them.

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _, symlink};

    use jfl_adapter_gradle::disk::{DiskModels, digest};
    use jfl_application::{
        Bound, Content, JarStat, MTime, ModelRefused, ProjectModel, ProjectModelSource as _,
        RunInputs, Sha256,
    };
    use jfl_domain::{FileUri, RelPath};
    use jfl_testkit::contracts::project_model::{Harness, check};
    use jfl_testkit::exec::{InlinePool, block_on};

    use crate::support::{Scratch, fixture, written};

    struct Disk {
        base: Scratch,
        models: DiskModels<InlinePool>,
    }

    fn disk() -> Disk {
        let base = Scratch::new("contract");
        let models = DiskModels::new(base.path(), InlinePool);
        Disk { base, models }
    }

    impl Harness for Disk {
        type Source = DiskModels<InlinePool>;

        fn source(&self) -> &Self::Source {
            &self.models
        }

        fn uri(&self, path: &str) -> FileUri {
            FileUri::from_path(self.base.path().join(path).to_str().unwrap()).unwrap()
        }

        fn write(
            &mut self,
            root: &FileUri,
            model: &ProjectModel,
            inputs: &RunInputs,
        ) -> Result<(), String> {
            let path = self.models.path_of(root);
            fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
            // As the script does: beside it, then renamed.
            let temp = path.with_extension("tmp");
            fs::write(&temp, written(model, inputs).to_string()).map_err(|e| e.to_string())?;
            fs::rename(temp, path).map_err(|e| e.to_string())
        }

        fn cut(&mut self, root: &FileUri) -> Result<(), String> {
            let path = self.models.path_of(root);
            let text = fs::read(&path).map_err(|e| e.to_string())?;
            fs::write(path, &text[..text.len() / 2]).map_err(|e| e.to_string())
        }

        fn jar(&mut self, path: &str, bytes: &[u8]) -> Result<JarStat, String> {
            let path = self.base.path().join(path);
            fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
            fs::write(&path, bytes).map_err(|e| e.to_string())?;
            let meta = fs::metadata(path).map_err(|e| e.to_string())?;
            Ok(JarStat {
                size: meta.len(),
                mtime: MTime {
                    secs: meta.mtime(),
                    nanos: u32::try_from(meta.mtime_nsec()).unwrap(),
                },
                sha256: Some(digest(bytes)),
            })
        }

        fn remove_jar(&mut self, path: &str) -> Result<(), String> {
            fs::remove_file(self.base.path().join(path)).map_err(|e| e.to_string())
        }

        fn settings(&mut self, path: &str, text: &str) -> Result<(FileUri, Sha256), String> {
            let file = self.base.path().join(path);
            fs::create_dir_all(file.parent().unwrap()).map_err(|e| e.to_string())?;
            fs::write(file, text).map_err(|e| e.to_string())?;
            Ok((self.uri(path), digest(text.as_bytes())))
        }

        fn file(&mut self, path: &str, text: &str) -> Result<Content, String> {
            let file = self.base.path().join(path);
            fs::create_dir_all(file.parent().unwrap()).map_err(|e| e.to_string())?;
            fs::write(file, text).map_err(|e| e.to_string())?;
            Ok(Content::Digest(digest(text.as_bytes())))
        }

        fn link(&mut self, path: &str, target: &str) -> Result<(), String> {
            symlink(target, self.base.path().join(path)).map_err(|e| e.to_string())
        }

        fn remove_settings(&mut self, path: &str) -> Result<(), String> {
            fs::remove_file(self.base.path().join(path)).map_err(|e| e.to_string())
        }
    }

    /// The model of the fixture build `edges`, written where a model of `/work/edges` belongs.
    fn with_edges() -> (Disk, FileUri, std::path::PathBuf) {
        let disk = disk();
        let root = FileUri::from_path("/work/edges").unwrap();
        let path = disk.models.path_of(&root);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::copy(fixture("golden/edges-9.9.json"), &path).unwrap();
        (disk, root, path)
    }

    #[test]
    fn should_keep_the_project_model_contract_when_the_state_directory_answers() {
        // given
        let fresh = disk;

        // when
        let violations = check(fresh);

        // then
        assert!(violations.is_empty(), "{violations:#?}");
    }

    #[test]
    fn should_call_a_place_free_only_when_the_disk_says_that_nothing_is_there() {
        // given: a link that leads to itself, a name longer than any file's, and a link to a directory
        let mut disk = disk();
        disk.file("repo/dir/T.class", "").unwrap();
        disk.link("repo/round", "round").unwrap();
        disk.link("repo/to", "dir").unwrap();
        let root = disk.uri("repo");
        let long = format!("{}/T.class", "n".repeat(300));

        for (path, free) in [
            ("round/p/T.class", false),
            (&*long, false),
            ("to", false),
            ("to/T.class", false),
            ("to/U.class", true),
        ] {
            // when
            let paths = [RelPath::new(path).unwrap()].into();
            let said = block_on(disk.source().are_free(&root, paths));

            // then
            assert_eq!(said, Ok(free), "{path}");
        }
    }

    #[test]
    fn should_know_nothing_of_a_source_directory_when_it_is_a_link() {
        // given: a source directory, and a link to it
        let disk = disk();
        let root = disk.uri("repo");
        fs::create_dir_all(disk.base.path().join("repo/a/p")).unwrap();
        fs::write(disk.base.path().join("repo/a/p/A.java"), "").unwrap();
        symlink("a", disk.base.path().join("repo/b")).unwrap();

        // when
        let known = ["a", "b"].map(|dir| {
            let below = block_on(disk.models.java_below(&root, dir.into()));
            below.unwrap().is_some()
        });

        // then
        assert_eq!(known, [true, false]);
    }

    /// Only Linux takes such a name.
    #[cfg(target_os = "linux")]
    #[test]
    fn should_know_nothing_of_a_source_directory_when_a_name_in_it_is_no_text() {
        use std::os::unix::ffi::OsStrExt as _;

        // given
        let disk = disk();
        let dir = disk.base.path().join("repo/a");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(std::ffi::OsStr::from_bytes(b"\xe9.java")), "").unwrap();

        // when
        let below = block_on(disk.models.java_below(&disk.uri("repo"), "a".into()));

        // then
        assert!(below.unwrap().is_none());
    }

    #[test]
    fn should_refuse_a_model_when_another_may_write_it_or_it_is_no_plain_file() {
        // given
        let faults: [fn(&std::path::Path); 3] = [
            |path| fs::set_permissions(path, fs::Permissions::from_mode(0o620)).unwrap(),
            |path| {
                let real = path.with_extension("real");
                fs::rename(path, &real).unwrap();
                symlink(real, path).unwrap();
            },
            |path| {
                fs::remove_file(path).unwrap();
                fs::create_dir(path).unwrap();
            },
        ];

        for fault in faults {
            let (disk, root, path) = with_edges();
            fault(&path);

            // when
            let read = block_on(disk.models.read(&root));

            // then
            assert_eq!(read, Err(ModelRefused::NotOurs));
        }
    }

    #[test]
    fn should_refuse_a_model_when_it_is_of_another_root() {
        // given
        let (disk, _, path) = with_edges();
        let other = FileUri::from_path("/work/other").unwrap();
        fs::rename(path, disk.models.path_of(&other)).unwrap();

        // when
        let read = block_on(disk.models.read(&other));

        // then
        assert_eq!(read, Err(ModelRefused::OtherRoot));
    }

    #[test]
    fn should_refuse_a_model_without_reading_it_when_its_file_is_over_the_bound() {
        // given
        let (disk, root, path) = with_edges();
        fs::File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_len(1 << 40)
            .unwrap();

        // when
        let read = block_on(disk.models.read(&root));

        // then
        assert_eq!(read, Err(ModelRefused::TooMuch(Bound::Bytes)));
    }
}
