//! A model written by someone else: refused whole, with its reason, and never a panic.

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::LazyLock;

    use jfl_adapter_gradle::count::BOUNDS;
    use jfl_adapter_gradle::parse::parse;
    use jfl_application::{Bound, MTime, ModelRefused, Place, ProjectModel};
    use proptest::prelude::*;
    use serde_json::{Value, json};

    use crate::support::{fixture, written};

    static GOLDEN: LazyLock<Vec<u8>> =
        LazyLock::new(|| fs::read(fixture("golden/multi-9.9.json")).unwrap());

    /// The golden with the value at `pointer` replaced.
    fn with(pointer: &str, value: Value) -> Result<ProjectModel, ModelRefused> {
        let mut model: Value = serde_json::from_slice(&GOLDEN).unwrap();
        *model.pointer_mut(pointer).unwrap() = value;
        parse(model.to_string().as_bytes()).map(|(model, _)| model)
    }

    /// The pointers of every value of the golden, and what else a value may be.
    static VALUES: LazyLock<(Vec<String>, Vec<Value>)> = LazyLock::new(|| {
        let model: Value = serde_json::from_slice(&GOLDEN).unwrap();
        let (mut pointers, mut values) = (Vec::new(), Vec::new());
        let mut open = vec![(String::new(), model)];
        while let Some((at, value)) = open.pop() {
            match &value {
                Value::Object(members) => {
                    let below = members
                        .iter()
                        .map(|(k, v)| (format!("{at}/{k}"), v.clone()));
                    open.extend(below);
                }
                Value::Array(all) => {
                    let below = all.iter().enumerate();
                    open.extend(below.map(|(i, v)| (format!("{at}/{i}"), v.clone())));
                }
                _ => {}
            }
            // The whole is no value of its own.
            if !at.is_empty() {
                pointers.push(at);
                values.push(value);
            }
        }
        let odd = [
            "", ".", "..", "a/../b", "/", "//a", "a\u{0}", "\u{202e}", "%2e", "é", "C:\\a",
        ];
        values.extend(odd.map(Value::from));
        values.extend([-1, 0, i64::MIN, i64::MAX].map(Value::from));
        values.extend([
            json!(u64::MAX),
            json!(1.5),
            json!(1e300),
            json!([]),
            json!({}),
            json!(true),
        ]);
        (pointers, values)
    });

    /// The members of the golden's objects, each name with each of its values once.
    static MEMBERS: LazyLock<Vec<(String, Value)>> = LazyLock::new(|| {
        let named = VALUES.0.iter().zip(&VALUES.1).filter_map(|(at, value)| {
            let name = at.rsplit('/').next()?;
            let named = name.parse::<usize>().is_err() && !value.is_array() && !value.is_object();
            named.then(|| (name.to_owned(), value.clone()))
        });
        let mut members: Vec<(String, Value)> = Vec::new();
        for member in named {
            if !members.contains(&member) {
                members.push(member);
            }
        }
        members
    });

    /// One change to a value.
    #[derive(Debug, Clone, Copy)]
    enum Change {
        Other(prop::sample::Index),
        /// The object, or the one that the value is in, has one more of the model's members, or another in its place.
        Member(prop::sample::Index),
        Gone,
        Null,
        Twice,
    }

    fn change() -> impl Strategy<Value = Change> {
        prop_oneof![
            4 => any::<prop::sample::Index>().prop_map(Change::Other),
            4 => any::<prop::sample::Index>().prop_map(Change::Member),
            1 => Just(Change::Gone),
            1 => Just(Change::Null),
            1 => Just(Change::Twice),
        ]
    }

    fn apply(model: &mut Value, at: &str, change: Change) {
        let Some((above, last)) = at.rsplit_once('/') else {
            return;
        };
        let index: Option<usize> = last.parse().ok();
        if let Change::Member(of) = change {
            let (name, value) = of.get(&MEMBERS).clone();
            let at = [at, above].into_iter();
            let mut objects = at.filter(|at| model.pointer(at).is_some_and(Value::is_object));
            if let Some(object) = objects.next().and_then(|at| model.pointer_mut(at)) {
                object[&name] = value;
            }
            return;
        }
        match (change, model.pointer_mut(above)) {
            (Change::Gone, Some(Value::Object(members))) => _ = members.remove(last),
            (Change::Gone, Some(Value::Array(all))) if index.is_some_and(|i| i < all.len()) => {
                all.remove(index.unwrap());
            }
            (Change::Twice, Some(Value::Array(all))) if index.is_some_and(|i| i < all.len()) => {
                all.push(all[index.unwrap()].clone());
            }
            _ => {
                // An earlier change may have taken the value away.
                if let Some(value) = model.pointer_mut(at) {
                    *value = match change {
                        Change::Other(index) => index.get(&VALUES.1).clone(),
                        _ => Value::Null,
                    };
                }
            }
        }
    }

    /// `value` without the members that say nothing: `null`, and `false`, which the script leaves out of an entry.
    fn said(value: &Value) -> Value {
        match value {
            Value::Object(members) => (members.iter())
                .filter(|(_, v)| !matches!(v, Value::Null | Value::Bool(false)))
                .map(|(k, v)| (k.clone(), said(v)))
                .collect(),
            Value::Array(all) => all.iter().map(said).collect(),
            other => other.clone(),
        }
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
                "/inputs/0",
                json!({"path": "a", "sha256": "0".repeat(64), "link": "b"}),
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
                json!({"path": "a", "sha256": "0".repeat(64)}),
                "an entry's size and time",
            ),
            (
                "/files/0",
                json!({"path": "a", "size": 1, "mtime": 1, "absent": true}),
                "an entry's size and time",
            ),
            (
                "/files/0",
                json!({"path": "a", "runs": ["processor", "processor"]}),
                "what of an entry is run",
            ),
            (
                "/files/0",
                json!({"path": "a", "runs": ["plugin", "processor"]}),
                "what of an entry is run",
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
    fn should_keep_the_time_of_a_jar_when_it_is_before_the_epoch() {
        for (nanos, secs, of_second) in [(-1, -1, 999_999_999), (1_000_000_001, 1, 1)] {
            // given
            let jar = json!({"path": "a", "size": 1, "mtime": nanos});

            // when
            let read = with("/files/0", jar).unwrap();

            // then
            let mtime = MTime {
                secs,
                nanos: of_second,
            };
            assert_eq!(read.entries[0].jar.unwrap().mtime, mtime);
        }
    }

    #[test]
    fn should_lose_nothing_when_a_jar_has_the_earliest_or_the_latest_time() {
        for nanos in [i64::MIN, i64::MAX] {
            // given
            let mut model: Value = serde_json::from_slice(&GOLDEN).unwrap();
            model["files"][0] = json!({"path": "a", "size": 1, "mtime": nanos});

            // when
            let (read, inputs) = parse(model.to_string().as_bytes()).unwrap();

            // then
            assert_eq!(said(&written(&read, &inputs)), said(&model));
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
        fn should_lose_nothing_when_a_model_with_other_values_is_taken(
            changes in prop::collection::vec((any::<prop::sample::Index>(), change()), 1..4),
        ) {
            // given
            let mut model: Value = serde_json::from_slice(&GOLDEN).unwrap();
            for (at, change) in changes {
                apply(&mut model, at.get(&VALUES.0), change);
            }

            // when
            let read = parse(model.to_string().as_bytes());

            // then: it is refused, or the model has every value that the text has, as it is there
            if let Ok((read, inputs)) = read {
                prop_assert_eq!(said(&written(&read, &inputs)), said(&model));
            }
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
