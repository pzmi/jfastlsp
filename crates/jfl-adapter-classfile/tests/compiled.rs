//! Class files, as they are and changed (REL-03): what the reader says of each is what the JDK says of it.
//!
//! `just class-files` compiles the golden Java corpus and `fixtures/classes/Shapes.java` with the pinned JDK and asks its
//! reflection what each class is (`tools/javac-bindings/ClassMembers.java`); `just class-files fuzz <from> <seeds>` changes the
//! class files and asks the JDK of every one that it still loads. The gate has no JDK: it changes class files that a test
//! wrote, and asks what needs no JDK to know.

#[cfg(test)]
mod classes;

use std::collections::BTreeMap;

use classes::{PLENTY, changed, names_in, read, said, written};
use jfl_adapter_classfile::JarIndexer;
use jfl_application::library_indexer::{JarCaps, LibraryIndexer as _};
use jfl_testkit::fakes::library_files::MemoryFile;
use jfl_testkit::fixtures::jar::{Entry, jar};
use proptest::prelude::*;

proptest! {
    #[test]
    fn should_say_only_names_that_the_file_has_when_a_class_file_is_changed(seed in any::<u64>()) {
        // given
        let (name, bytes) = changed(&written(), seed);
        let names = names_in(&bytes);
        let len = bytes.len();
        // when
        let (said, took) = read(&name, bytes);
        // then: a name that the file has not is never an answer, and nothing takes more than the file could hold
        for line in said.iter().flatten() {
            let (_, name) = line.split_once('\t').unwrap();
            prop_assert!(names.contains(name), "{}", line);
        }
        prop_assert!(took.names() <= len.saturating_mul(100), "{:?} of {}", took, len);
    }

    #[test]
    fn should_say_of_each_type_what_it_says_of_it_alone_when_an_archive_has_several(
        seeds in proptest::collection::vec(any::<u64>(), 1..6),
        stored in any::<bool>(),
    ) {
        // given: changed class files of different types in one archive, and what is said of each in one of its own
        let changed: BTreeMap<String, Vec<u8>> = (seeds.into_iter())
            .map(|seed| changed(&written(), seed))
            .collect();
        let entries: Vec<Entry> = (changed.iter())
            .map(|(name, bytes)| Entry {
                deflated: (!stored).then(|| miniz_oxide::deflate::compress_to_vec(bytes, 6)),
                ..Entry::new(&format!("{name}.class"), bytes.clone())
            })
            .collect();
        let wanted = changed.keys().map(|name| Box::from(&**name)).collect();
        // when
        let file = MemoryFile::new(&jar(&entries));
        let together = JarIndexer.types(&file, &wanted, JarCaps::default(), &mut { PLENTY }).unwrap();
        // then
        for (name, bytes) in changed {
            let found = together.types.get(&*name).map(|of| said(&name, of));
            prop_assert_eq!(found.is_none(), together.unread.contains(&*name));
            prop_assert_eq!(found, read(&name, bytes).0);
        }
    }
}

/// The run of `just class-files fuzz`: one test writes the changed class files of the seeds that the recipe asks for, the
/// JDK says what it makes of each, and the other compares.
#[cfg(test)]
#[cfg(feature = "long-fuzz")]
mod fuzz {
    use std::fs;

    use super::classes::archives::changed_archive;
    use super::classes::compiled::{self, work};
    use super::classes::plain;
    use super::*;

    fn seeds() -> std::ops::Range<u64> {
        let asked = fs::read_to_string(work("seeds")).unwrap();
        let (from, count) = asked.trim().split_once(' ').unwrap();
        let from: u64 = from.parse().unwrap();
        let count: u64 = count.parse().unwrap();
        from..from.saturating_add(count)
    }

    #[test]
    fn should_say_what_the_jdk_says_when_javac_wrote_the_class_file() {
        // given: by class, what the JDK says, and every class of the JAR
        let told = fs::read_to_string(work("said.tsv")).unwrap();
        let mut recorded: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        for line in told.lines() {
            let (class, rest) = line.split_once('\t').unwrap();
            recorded.entry(class).or_default().push(rest.to_owned());
        }
        let wanted = compiled::all()
            .into_keys()
            .map(String::into_boxed_str)
            .collect();
        let file = MemoryFile::new(&compiled::jar());
        // when
        let read = JarIndexer.types(&file, &wanted, JarCaps::default(), &mut { PLENTY });
        // then
        assert!(recorded.len() > 100, "too few to say anything");
        let types = read.unwrap().types;
        assert!(
            types
                .keys()
                .map(|name| &**name)
                .eq(recorded.keys().copied())
        );
        for (name, of) in &types {
            assert_eq!(said(name, of), recorded[&**name], "{name}");
        }
    }

    #[test]
    fn should_write_the_changed_class_files_when_a_recipe_names_the_seeds() {
        // given
        let (classes, mut cases) = (compiled::all(), Vec::new());
        // when
        for seed in seeds() {
            let (_, bytes) = changed(&classes, seed);
            cases.extend(u32::try_from(bytes.len()).unwrap().to_be_bytes());
            cases.extend(bytes);
        }
        // then
        fs::write(work("cases"), cases).unwrap();
    }

    #[test]
    fn should_say_what_the_jdk_says_when_it_loads_a_changed_class_file() {
        // given: what the JDK says of the class file of each seed, by its place among them
        let told = fs::read_to_string(work("said.tsv")).unwrap();
        let mut by_case: BTreeMap<u64, Vec<&str>> = BTreeMap::new();
        for line in told.lines() {
            let (case, rest) = line.split_once('\t').unwrap();
            by_case.entry(case.parse().unwrap()).or_default().push(rest);
        }
        let classes = compiled::all();
        let (mut loaded, mut unread, mut wrong) = (0, Vec::new(), Vec::new());
        for (case, seed) in (0..).zip(seeds()) {
            let mut jdk = by_case[&case].clone();
            if jdk[0].starts_with("refused\t") {
                continue;
            }
            loaded += 1;
            let (name, bytes) = changed(&classes, seed);
            // when
            let (said, _) = read(&name, bytes);
            // then: one that is not understood may be unread, and one that is another type than its entry's always is
            let Some(mut said) = said else {
                unread.extend(jdk.contains(&&*format!("class\t{name}")).then_some(seed));
                continue;
            };
            // The JVM reads a member type from its own file, which is not the one that was changed.
            said.retain(|line| !line.starts_with("type\t") && !line.starts_with("private-type\t"));
            // It takes a field that is called `<init>`, and the reader leaves out every name that begins so, as a method's is a
            // constructor's. No source can write one, so no answer is asked for it.
            said.retain(|line| !line.contains("\t<"));
            jdk.retain(|line| !line.contains("\t<"));
            if said != jdk {
                wrong.push((seed, name, said, jdk));
            }
        }
        println!(
            "class-files: {} seeds, {loaded} that the JDK loads; unread, though of the right name: {unread:?}",
            by_case.len()
        );
        assert!(
            loaded > by_case.len().div_euclid(10),
            "too few are loaded to say anything"
        );
        assert!(
            wrong.is_empty(),
            "{} wrong, the first: {:#?}",
            wrong.len(),
            wrong.first()
        );
    }

    #[test]
    fn should_write_the_changed_archives_when_a_recipe_names_the_seeds() {
        // given
        let mut cases = Vec::new();
        // when
        for seed in seeds() {
            let bytes = changed_archive(seed);
            cases.extend(u32::try_from(bytes.len()).unwrap().to_be_bytes());
            cases.extend(bytes);
        }
        // then
        fs::write(work("cases"), cases).unwrap();
    }

    /// The names of the archive's types, and what is said of each that is read; `None` when it is refused.
    fn named(bytes: &[u8]) -> Option<BTreeMap<String, Option<Vec<String>>>> {
        let file = MemoryFile::new(bytes);
        let caps = JarCaps::default();
        let mut packages = JarIndexer.packages(&file, caps, &mut { PLENTY }).ok()?;
        packages.insert("".into());
        let names = JarIndexer.type_names(&file, &packages, caps, &mut { PLENTY });
        let names = names.unwrap();
        let types = JarIndexer
            .types(&file, &names, caps, &mut { PLENTY })
            .ok()?
            .types;
        let of = |name: &str| types.get(name).map(|of| said(name, of));
        Some(names.iter().map(|name| (plain(name), of(name))).collect())
    }

    #[test]
    fn should_find_the_classes_that_the_jdk_finds_when_an_archive_is_changed() {
        // given: by archive and by who opened it, the class files that were found
        let told = fs::read_to_string(work("said.tsv")).unwrap();
        let mut found: BTreeMap<(u64, &str), Option<BTreeMap<&str, &str>>> = BTreeMap::new();
        for line in told.lines() {
            let fields: Vec<&str> = line.split('\t').collect();
            let of = found.entry((fields[0].parse().unwrap(), fields[1]));
            match fields[2..] {
                ["class", name, bytes] => {
                    _ = of
                        .or_insert(Some(BTreeMap::new()))
                        .as_mut()
                        .unwrap()
                        .insert(name, bytes)
                }
                ["none"] => _ = of.or_insert(Some(BTreeMap::new())),
                _ => _ = of.or_insert(None),
            }
        }
        let mut wrong: BTreeMap<String, Vec<u64>> = BTreeMap::new();
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        for (case, seed) in (0..).zip(seeds()) {
            // when
            let ours = named(&changed_archive(seed));
            for who in ["javac", "java"] {
                let theirs = &found[&(case, who)];
                // then: what is not refused has the same types, each with what its class file says
                let word = |refused: bool| if refused { "refuses" } else { "opens" };
                let sum = format!(
                    "{who} {}, jfl {}",
                    word(theirs.is_none()),
                    word(ours.is_none())
                );
                let count = counts.entry(sum).or_default();
                *count = count.saturating_add(1);
                let (Some(ours), Some(theirs)) = (&ours, theirs) else {
                    continue;
                };
                let mut say = |what: &str| {
                    wrong
                        .entry(format!("{who}: {what}"))
                        .or_default()
                        .push(seed)
                };
                if theirs.keys().any(|name| !ours.contains_key(*name)) {
                    say("jfl misses a type");
                }
                if ours.keys().any(|name| !theirs.contains_key(&**name)) {
                    say("jfl has a type too many");
                }
                for (name, said) in ours {
                    let (Some(said), Some(bytes)) = (said, theirs.get(&**name)) else {
                        continue;
                    };
                    let bytes: Option<Vec<u8>> = (0..bytes.len().div_euclid(2))
                        .map(|at| {
                            u8::from_str_radix(
                                bytes.get(
                                    at.saturating_mul(2)..at.saturating_mul(2).saturating_add(2),
                                )?,
                                16,
                            )
                            .ok()
                        })
                        .collect();
                    match bytes.filter(|bytes| !bytes.is_empty()) {
                        None => say("jfl reads a class file that it cannot"),
                        Some(bytes) if read(name, bytes.clone()).0.as_ref() != Some(said) => {
                            say("jfl reads another class file")
                        }
                        Some(_) => {}
                    }
                }
            }
        }
        println!("class-files: {counts:#?}");
        let both = counts.get("javac opens, jfl opens");
        assert!(
            both.is_some_and(|both| *both > counts.values().sum::<usize>().div_euclid(20)),
            "too few are opened to say anything"
        );
        let first: Vec<_> = wrong
            .iter()
            .map(|(what, seeds)| (what, seeds.len(), seeds.iter().take(3)))
            .collect();
        assert!(wrong.is_empty(), "{first:?}");
    }
}
