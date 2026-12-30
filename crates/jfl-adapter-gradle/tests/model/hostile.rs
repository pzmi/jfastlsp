//! A model written by someone else: refused whole, with its reason, and never a panic.

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::LazyLock;

    use jfl_adapter_gradle::count::BOUNDS;
    use jfl_adapter_gradle::parse::parse;
    use jfl_application::{Bound, ModelRefused, Place, ProjectModel};
    use proptest::prelude::*;
    use serde_json::{Value, json};

    use crate::support::fixture;

    static GOLDEN: LazyLock<Vec<u8>> =
        LazyLock::new(|| fs::read(fixture("golden/multi-9.9.json")).unwrap());

    /// The golden with the value at `pointer` replaced.
    fn with(pointer: &str, value: Value) -> Result<ProjectModel, ModelRefused> {
        let mut model: Value = serde_json::from_slice(&GOLDEN).unwrap();
        *model.pointer_mut(pointer).unwrap() = value;
        parse(model.to_string().as_bytes()).map(|(model, _)| model)
    }

    fn bad<T>(what: &'static str) -> Result<T, ModelRefused> {
        Err(ModelRefused::BadValue(what))
    }

    #[test]
    fn should_refuse_a_model_when_a_path_in_it_leaves_the_root_or_is_no_path() {
        // given
        let paths = ["../x", "a/../../x", "a//b", "a/./b", "", "a/"];

        for path in paths {
            for pointer in ["/inputs/0/path", "/compiles/0/roots/0", "/files/0/path"] {
                // when
                let read = with(pointer, json!(path));

                // then
                assert_eq!(read, bad("a path below the root"), "{pointer} {path:?}");
            }
        }
    }

    #[test]
    fn should_refuse_a_model_when_an_absolute_path_in_it_is_no_plain_one() {
        // given
        let paths = ["/a/../b", "/a//b", "/a/./b"];

        for path in paths {
            for pointer in ["/root", "/home", "/files/0/path"] {
                // when
                let read = with(pointer, json!(path));

                // then
                assert_eq!(read, bad("an absolute path"), "{pointer} {path:?}");
            }
        }
    }

    #[test]
    fn should_say_so_when_a_path_is_refused_for_a_control_character() {
        for path in ["a\u{0}b", "a\u{1b}[2Jb", "/a\nb"] {
            for pointer in ["/compiles/0/roots/0", "/files/0/path"] {
                // given
                let value = json!(path);

                // when
                let read = with(pointer, value);

                // then
                assert_eq!(read, bad("a path with a control character"), "{path:?}");
            }
        }
    }

    #[test]
    fn should_take_the_root_itself_when_a_source_root_is_the_root() {
        // given
        let root = json!(".");

        // when
        let model = with("/compiles/0/roots/0", root).unwrap();

        // then
        assert_eq!(model.compiles[0].roots[0], Place::Root);
    }

    #[test]
    fn should_refuse_a_model_when_a_value_in_it_is_out_of_range() {
        // given
        let count = with("/made", json!(0)).unwrap().entries.len();
        let cases = [
            ("/compiles/0/classpath", json!([count]), "an entry's number"),
            (
                "/compiles/0/processors",
                json!([u32::MAX]),
                "an entry's number",
            ),
            ("/inputs/0/sha256", json!("AB"), "a digest"),
            ("/inputs/0/sha256", json!("G".repeat(64)), "a digest"),
            ("/inputs/0", json!({"path": "a"}), "an input's content"),
            (
                "/inputs/0",
                json!({"path": "a", "size": 1, "link": "b"}),
                "an input's content",
            ),
            (
                "/files/0",
                json!({"path": "a", "library": "l", "module": ":m"}),
                "an entry's origin",
            ),
            (
                "/files/0",
                json!({"path": "a", "size": 1}),
                "an entry's size and time",
            ),
            (
                "/files/0",
                json!({"path": "a", "size": 1, "mtime": 1, "absent": true}),
                "an entry's size and time",
            ),
            (
                "/compiles/0/task",
                json!("a\u{7}"),
                "a name with a control character",
            ),
        ];

        for (pointer, value, what) in cases {
            // when
            let read = with(pointer, value.clone());

            // then
            assert_eq!(read, bad(what), "{pointer} {value}");
        }
    }

    #[test]
    fn should_refuse_a_model_when_its_user_files_are_not_gradle_s_own() {
        // given: each is digested at every look
        let home = with("/made", json!(0)).unwrap().home.path().to_owned();
        let file = |path: &str| json!({"path": path, "sha256": "0".repeat(64)});
        let at = |name: &str| file(&format!("{home}/{name}"));
        let scripts = |n: usize| {
            (0..n)
                .map(|n| at(&format!("init.d/{n}.gradle")))
                .collect::<Vec<_>>()
        };
        let own = [
            at("gradle.properties"),
            at("init.gradle"),
            at("init.gradle.kts"),
        ];
        let most = [&own[..], &scripts(64)].concat();
        let cases = [
            json!([file("/dev/zero")]),
            json!([at("caches/large.bin")]),
            json!([at("init.d/a/b.gradle")]),
            json!([at("gradle.properties"), at("gradle.properties")]),
            json!([&own[..], &scripts(65)].concat()),
        ];

        // when
        let accepted = with("/user", json!(most));
        let refused = cases.map(|user| with("/user", user));

        // then
        assert_eq!(accepted.unwrap().user.len(), 67);
        for read in refused {
            assert_eq!(read, bad("a file of the user's Gradle settings"));
        }
    }

    #[test]
    fn should_ask_for_another_run_when_the_model_is_of_another_version() {
        for (pointer, version) in [("/format", 1), ("/script", 2), ("/script", 4)] {
            // given
            let version = json!(version);

            // when
            let read = with(pointer, version);

            // then
            assert_eq!(read, Err(ModelRefused::OtherVersion));
        }
        // A later shape is not read as far as its first difference.
        assert_eq!(
            parse(br#"{"format":3,"script":2,"anything":[{}]}"#),
            Err(ModelRefused::OtherVersion)
        );
    }

    #[test]
    fn should_refuse_a_model_when_it_is_over_a_bound_within_one_list() {
        // given
        let long = "a".repeat(BOUNDS.string_bytes + 1);
        let cases = [
            (
                "/compiles/0/classpath",
                json!(vec![0; BOUNDS.values]),
                Bound::Values,
            ),
            (
                "/compiles/0/args",
                json!(vec!["a"; BOUNDS.strings]),
                Bound::Strings,
            ),
            ("/compiles/0/args", json!([long]), Bound::StringBytes),
        ];

        for (pointer, value, bound) in cases {
            // when
            let read = with(pointer, value);

            // then
            assert_eq!(read, Err(ModelRefused::TooMuch(bound)));
        }
    }

    #[test]
    fn should_refuse_a_model_when_it_is_nested_deep() {
        // given
        let deep = [
            "[".repeat(500_000),
            format!(r#"{{"format":2,"script":3,"x":{}"#, "[".repeat(500_000)),
        ];

        for text in deep {
            // when
            let read = parse(text.as_bytes());

            // then
            assert!(
                matches!(read, Err(ModelRefused::Malformed { .. })),
                "{read:?}"
            );
        }
    }

    #[test]
    fn should_refuse_a_model_when_it_has_a_member_that_the_script_does_not_write() {
        // given
        let input = json!({"path": "a", "size": 1, "more": 1});

        // when
        let read = with("/inputs/0", input);

        // then
        assert!(
            matches!(read, Err(ModelRefused::Malformed { .. })),
            "{read:?}"
        );
    }

    proptest! {
        #[test]
        fn should_never_give_a_part_of_a_model_when_it_is_cut(at in any::<prop::sample::Index>()) {
            // given
            let whole = GOLDEN.trim_ascii_end();
            let text = &whole[..at.index(whole.len())];

            // when
            let read = parse(text);

            // then
            let refused = matches!(read, Err(ModelRefused::Malformed { .. }));
            prop_assert!(refused, "{:?}", read);
        }

        #[test]
        fn should_never_panic_when_bytes_of_a_model_are_others(
            changes in prop::collection::vec((any::<prop::sample::Index>(), any::<u8>()), 1..8),
        ) {
            // given
            let mut text = GOLDEN.clone();
            for (at, byte) in changes {
                let at = at.index(text.len());
                text[at] = byte;
            }

            // when
            let read = parse(&text);

            // then
            if let Ok((model, _)) = read {
                let count = model.entries.len();
                let known = |id: &jfl_application::EntryId| (id.0 as usize) < count;
                prop_assert!(model.compiles.iter().all(|task| task.class_path.iter().all(known)));
            }
        }

        #[test]
        fn should_never_panic_when_the_bytes_are_anything(text in prop::collection::vec(any::<u8>(), 0..512)) {
            // given
            let bytes = text;

            // when
            let read = parse(&bytes);

            // then
            prop_assert!(read.is_err());
        }
    }
}
