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

/// The worlds are compared in as many tests, side by side: together they would take longer with each recording.
const SHARES: usize = 4;

/// What makes each world: every recorded program, the generated corpus and the project of the proofs.
fn worlds() -> Vec<Box<dyn Fn() -> World>> {
    let mut worlds: Vec<Box<dyn Fn() -> World>> = Vec::new();
    for world in super::proof_programs::worlds() {
        worlds.push(Box::new(world));
    }
    worlds.push(Box::new(World::generated));
    worlds.push(Box::new(super::proofs::project));
    worlds
}

/// Which of `count` worlds are of `share`: one that is recorded later falls into a share by itself.
fn of_share(share: usize, count: usize) -> impl Iterator<Item = usize> {
    (share..count).step_by(SHARES)
}

/// Compares the worlds of `share`.
fn compared(share: usize) -> Compared {
    let mut compared = Compared::default();
    let worlds = worlds();
    for at in of_share(share, worlds.len()) {
        compare(&mut compared, &worlds[at]());
    }
    compared
}

/// Every name has the facts of the whole, over enough parts that leave something out: 10,000 in all the shares.
fn assert_same(compared: &Compared) {
    assert_eq!(compared.differ, Vec::<String>::new());
    assert_eq!(compared.refused, Vec::<String>::new());
    let least = 10_000_usize.div_ceil(SHARES);
    assert!(compared.cut > least, "{:?}", compared.kept);
}

#[test]
fn should_ask_each_world_once_when_the_shares_are_taken_together() {
    // given
    let count = worlds().len();
    let tests = include_str!("parts.rs");
    // when
    let mut asked: Vec<usize> = (0..SHARES).flat_map(|n| of_share(n, count)).collect();
    asked.sort_unstable();
    // then: each world is in one share, and each share has one test
    assert_eq!(asked, (0..count).collect::<Vec<_>>());
    let of = |share| tests.matches(&format!("= compared({share});")).count();
    assert_eq!((0..SHARES).map(of).collect::<Vec<_>>(), [1; SHARES]);
}

#[test]
fn should_give_the_whole_s_facts_when_a_part_of_a_recorded_program_of_the_first_share_is_parsed() {
    // given: the worlds of this share
    // when
    let compared = compared(0);
    // then
    assert_same(&compared);
}

#[test]
fn should_give_the_whole_s_facts_when_a_part_of_a_recorded_program_of_the_second_share_is_parsed() {
    // given: the worlds of this share
    // when
    let compared = compared(1);
    // then
    assert_same(&compared);
}

#[test]
fn should_give_the_whole_s_facts_when_a_part_of_a_recorded_program_of_the_third_share_is_parsed() {
    // given: the worlds of this share
    // when
    let compared = compared(2);
    // then
    assert_same(&compared);
}

#[test]
fn should_give_the_whole_s_facts_when_a_part_of_a_recorded_program_of_the_fourth_share_is_parsed() {
    // given: the worlds of this share
    // when
    let compared = compared(3);
    // then
    assert_same(&compared);
}
