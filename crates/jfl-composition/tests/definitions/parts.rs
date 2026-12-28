//! The scope facts of a part of a file against the whole's (PREC-14, `jfl_application::part`), over the programs that
//! the proofs are held against javac on. The rule itself, the fixtures and drawn layouts: `jfl-adapter-java`'s `tests/parts.rs`.

use jfl_testkit::parts::{Compared, kept};

use super::given::{World, indexer};

/// Compares every file of `world`.
fn compare(compared: &mut Compared, world: &World) {
    let indexer = indexer();
    for (path, bytes) in world.files() {
        let text = core::str::from_utf8(bytes).unwrap();
        let summary = kept(indexer.index_blocking(bytes).unwrap());
        compared.file(path, text, &summary, |names, part| {
            indexer.sites_syntax_blocking(text, names, part)
        });
    }
}

#[test]
fn should_give_the_whole_s_facts_when_a_part_of_a_recorded_program_is_parsed() {
    // given
    let mut compared = Compared::default();
    let mut worlds = super::proof_programs::worlds();
    worlds.push(World::generated());
    worlds.push(super::proofs::project());
    // when
    for world in &worlds {
        compare(&mut compared, world);
    }
    // then
    assert_eq!(compared.differ, Vec::<String>::new());
    assert_eq!(compared.refused, Vec::<String>::new());
    assert!(compared.cut > 10_000, "{:?}", compared.kept);
}
