//! The name in a static import of several members (PREC-27): it means each static one that the file may use (JLS 7.5.3), so
//! however many there are none is a wrong place, where of a call's overloads one is meant.

use jfl_application::QueryCache;
use jfl_domain::{Envelope, MAX_LIKELY, Reason};

use super::given::World;
use super::layout::last;

const COINS: &str = "m/src/main/java/a/Coins.java";
const SHOP: &str = "m/src/main/java/b/Shop.java";

/// The definitions of `ring` in the import of `a.Coins.ring` and in a call `ring(1)` of a class of another package, where
/// `a.Coins` is `coins`.
fn asked(coins: &str) -> [Envelope; 2] {
    let shop = "package b;\nimport static a.Coins.ring;\nclass Shop {\n  int n = ring(1);\n}\n";
    let mut world = World::new(vec![
        (COINS.to_owned(), coins.as_bytes().to_vec()),
        (SHOP.to_owned(), shop.as_bytes().to_vec()),
    ]);
    let cache = QueryCache::new(jfl_composition::languages::resolvers());
    [".ring", "= ring"].map(|at| world.def(SHOP, last(&world, SHOP, at), &cache))
}

/// `count` static overloads of `ring`, each taking one argument.
fn overloads(count: usize) -> String {
    let each = (0..count).map(|n| format!("  public static int ring(T{n} a) {{ return {n}; }}\n"));
    format!(
        "package a;\npublic class Coins {{\n{}}}\n",
        each.collect::<String>()
    )
}

#[test]
fn should_lead_to_what_an_import_names_when_it_has_more_overloads_than_a_call_may() {
    for count in [2, MAX_LIKELY, MAX_LIKELY + 1, 40] {
        // given
        let coins = overloads(count);
        // when
        let [import, call] = asked(&coins);
        // then: each is named, and as many are led to as make a likely definition; of the call one is meant
        let likely = import.likely_definition();
        assert_eq!(
            likely,
            &import.possible()[..count.min(MAX_LIKELY)],
            "{count}"
        );
        assert_eq!(import.possible().len(), count);
        let why = format!("imported by name (one of {count})");
        assert!(
            import
                .possible()
                .iter()
                .all(|hit| hit.why.to_string() == why)
        );
        assert!(import.exact().is_empty() && !import.complete(), "{count}");
        assert_eq!(call.possible().len(), count);
        let few = if count > MAX_LIKELY { 0 } else { count };
        assert_eq!(call.likely_definition().len(), few, "{count}");
        let of_a_call = |reason| reason == Reason::OverloadNotProved;
        assert!(
            call.possible()
                .iter()
                .all(|hit| of_a_call(hit.why.reason()))
        );
    }
}

/// What `a.Coins` is, the lines of `ring` that its import names, and why.
const CASES: &[(&str, &[u32], &str)] = &[
    // no static one, and none that another package may use
    (
        "public class Coins {\n  int ring() { return 0; }\n  public static int ring(int a) { return 0; }\n  static int ring(long a) { return 0; }\n  private static int ring(char a) { return 0; }\n  public static int ring;\n}\n",
        &[4, 7],
        "imported by name (one of 2)",
    ),
    (
        "public class Coins {\n  public int ring() { return 0; }\n  public static int ring(int a) { return 0; }\n}\n",
        &[4],
        "imported by name",
    ),
    // what a type above has that is not read is not counted
    (
        "public class Coins extends lib.Kept {\n  public static int ring() { return 0; }\n  public static int ring(int a) { return 0; }\n}\n",
        &[3, 4],
        "imported by name (one of 2 or more)",
    ),
    // a generator makes the first one static, and may add another
    (
        "@lombok.experimental.UtilityClass\npublic class Coins {\n  public int ring() { return 0; }\n  public static int ring(int a) { return 0; }\n}\n",
        &[4, 5],
        "imported by name (one of 2 or more)",
    ),
    // nothing that it can name: what has the name is offered as before, one of them perhaps to be made static
    (
        "public class Coins {\n  public int ring() { return 0; }\n  public int ring(int a) { return 0; }\n}\n",
        &[3, 4],
        "overload not proved (owner bound by scope rules read from syntax, not proved)",
    ),
];

#[test]
fn should_name_what_the_import_takes_when_some_of_the_name_are_no_static_ones() {
    for (coins, lines, why) in CASES {
        // given
        let coins = format!("package a;\n{coins}");
        // when
        let [import, _] = asked(&coins);
        // then
        let likely = import.likely_definition();
        let named: Vec<u32> = likely
            .iter()
            .map(|hit| hit.location.range.start().line().saturating_add(1))
            .collect();
        assert_eq!(named, *lines, "{coins}");
        assert_eq!(import.possible().len(), lines.len(), "{coins}");
        assert!(
            likely.iter().all(|hit| hit.why.to_string() == *why),
            "{likely:?}"
        );
    }
}
