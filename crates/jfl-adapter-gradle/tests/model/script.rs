//! The init script in the state directory: what is there is ours, whatever was there before.

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _, symlink};
    use std::path::Path;

    use jfl_adapter_gradle::script::{FILE, SCRIPT, install};

    use crate::support::Scratch;

    fn assert_ours(path: &Path) {
        let meta = fs::symlink_metadata(path).unwrap();
        assert!(meta.is_file());
        assert_eq!(meta.mode() & 0o777, 0o600);
        assert_eq!(fs::read_to_string(path).unwrap(), SCRIPT);
    }

    #[test]
    fn should_write_the_script_for_its_user_alone_when_none_is_there() {
        // given
        let dir = Scratch::new("script");

        // when
        let path = install(dir.path()).unwrap();

        // then
        assert_eq!(path, dir.path().join(FILE));
        assert_ours(&path);
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn should_leave_the_script_when_it_is_there_already() {
        // given
        let dir = Scratch::new("script");
        let path = install(dir.path()).unwrap();
        let before = fs::metadata(&path).unwrap().ino();

        // when
        install(dir.path()).unwrap();

        // then
        assert_eq!(fs::metadata(&path).unwrap().ino(), before);
    }

    #[test]
    fn should_replace_what_is_there_when_it_is_not_the_script() {
        // given
        let faults: [fn(&Path); 4] = [
            |path| fs::write(path, "an older script").unwrap(),
            |path| fs::write(path, format!("{SCRIPT}\nmore")).unwrap(),
            |path| fs::set_permissions(path, fs::Permissions::from_mode(0o666)).unwrap(),
            |path| {
                fs::remove_file(path).unwrap();
                symlink("nowhere", path).unwrap();
            },
        ];

        for fault in faults {
            let dir = Scratch::new("script");
            let path = install(dir.path()).unwrap();
            fault(&path);

            // when
            install(dir.path()).unwrap();

            // then
            assert_ours(&path);
        }
    }

    #[test]
    fn should_not_write_through_a_link_when_one_is_at_the_script_or_at_its_temporary_file() {
        // given
        let dir = Scratch::new("script");
        let outside = Scratch::new("outside");
        let target = outside.path().join("victim");
        fs::write(&target, "untouched").unwrap();
        symlink(&target, dir.path().join(FILE)).unwrap();
        symlink(&target, dir.path().join(format!("{FILE}.tmp"))).unwrap();

        // when
        let path = install(dir.path()).unwrap();

        // then
        assert_ours(&path);
        assert_eq!(fs::read_to_string(target).unwrap(), "untouched");
    }
}
