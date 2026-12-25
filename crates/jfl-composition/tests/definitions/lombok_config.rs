//! What a `lombok.config` changes in the files beside it (IDX-68, IDX-64), each case run with Lombok 1.18.38 and
//! javac.

use jfl_domain::{Envelope, Location};

use super::generated::{Says, def, generated, refs, view};

/// `new O().new Sub().read()` is 1, and 2 where Lombok makes `P.x` private: `x` is then `O.x`. `s` and `q` are the
/// inherited ones with the key too.
const OUTER: &str = "package p;

public class O {
    int x = 2;
    static int s = 2;
    int q = 2;

    class Sub extends P {
        int read() {
            return x
                + s
                + q;
        }
    }
}
";
const PARENT: &str = "package p;

public class P {
    int x = 1;
    static int s = 1;
    protected int q = 1;

    int own() {
        return x;
    }
}
";
const PRIVATE: &str = "lombok.fieldDefaults.defaultPrivate = true\n";
const STOP: &str = "config.stopBubbling = true\n";

/// What is said of a use among the references of a field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Use {
    Exact,
    Possible,
    /// Possible, and said to be another declaration's.
    Elsewhere,
    Missing,
}

pub(super) fn on_line(answer: &Envelope, file: &str, line: u32) -> Use {
    let here = |at: &Location| at.uri.path().ends_with(file) && at.range.start().line() == line;
    if answer.exact().iter().any(here) {
        return Use::Exact;
    }
    let found = answer.possible().iter().find(|hit| here(&hit.location));
    match found.map(|hit| hit.why.detail()) {
        Some(Some(detail)) if detail.contains("another declaration") => Use::Elsewhere,
        Some(_) => Use::Possible,
        None => Use::Missing,
    }
}

/// What is said of the uses of `x`, `s` and `q` in `Sub`, as `P`'s and as `O`'s.
fn uses(configs: &[(&str, &str)], above: Option<&str>) -> [(Use, Use); 3] {
    let files = [&[("p/O.java", OUTER), ("p/P.java", PARENT)][..], configs].concat();
    [("x = ", 9), ("s = ", 10), ("q = ", 11)].map(|(name, line)| {
        let mut world = view(&files);
        if let Some(above) = above {
            world.tree.write("lombok.config", above.as_bytes()).unwrap();
        }
        let of_parent = refs(&mut world, "p/P.java", name);
        let of_outer = refs(&mut world, "p/O.java", name);
        (
            on_line(&of_parent, "p/O.java", line),
            on_line(&of_outer, "p/O.java", line),
        )
    })
}

/// Each config's path and text.
type Configs = &'static [(&'static str, &'static str)];

#[test]
fn should_neither_prove_nor_pass_over_a_field_when_a_config_may_make_it_private() {
    // given
    let bound = (Use::Exact, Use::Elsewhere);
    let either = (Use::Possible, Use::Possible);
    let cases: [(Configs, Option<&str>, _); 10] = [
        (&[], None, bound),
        (&[("lombok.config", PRIVATE)], None, either),
        (&[("p/lombok.config", PRIVATE)], None, either),
        (
            &[("p/lombok.config", "import other.config\n")],
            None,
            either,
        ),
        (&[("q/lombok.config", PRIVATE)], None, bound),
        (
            &[(
                "lombok.config",
                "lombok.fieldDefaults.defaultPrivate = false\n",
            )],
            None,
            bound,
        ),
        // above the view's root, unless the root's own ends the way up
        (&[], Some(PRIVATE), either),
        (&[("lombok.config", STOP)], Some(PRIVATE), bound),
        (&[("p/lombok.config", STOP)], Some(PRIVATE), either),
        (&[], Some("lombok.log.fieldName = LOG\n"), bound),
    ];
    for (configs, above, x) in cases {
        // when
        let said = uses(configs, above);
        // then: a static field and one with an access written are never changed
        let (s, q) = ((Use::Exact, Use::Elsewhere), (Use::Exact, Use::Elsewhere));
        assert_eq!(said, [x, s, q], "{configs:?}, above {above:?}");
    }
}

/// The inherited field alone, `complete`, was a wrong answer with the key: the use is of `O`'s.
#[test]
fn should_not_give_the_inherited_field_as_the_definition_when_a_config_may_make_it_private() {
    // given
    let files = [("p/O.java", OUTER), ("p/P.java", PARENT)];
    let mut plain = view(&files);
    let mut private = view(&[&files[..], &[("lombok.config", PRIVATE)]].concat());
    // when
    let (plain, private) = (
        def(&mut plain, "p/O.java", "x\n"),
        def(&mut private, "p/O.java", "x\n"),
    );
    // then
    let of_parent = |answer| (on_line(answer, "p/P.java", 3), answer.complete());
    assert_eq!(of_parent(&plain), (Use::Exact, true));
    assert_eq!(of_parent(&private), (Use::Possible, false));
}

#[test]
fn should_prove_a_field_in_its_own_class_when_a_config_makes_it_private() {
    // given
    let mut world = view(&[("lombok.config", PRIVATE), ("p/P.java", PARENT)]);
    // when
    let answer = refs(&mut world, "p/P.java", "x = ");
    // then
    assert_eq!(on_line(&answer, "p/P.java", 8), Use::Exact);
}

#[test]
fn should_withhold_complete_when_a_config_names_the_annotation() {
    // given: an annotation that no file names, and one that no config does
    const NAMED: (&str, &str) = ("n/Named.java", "package n;\n\npublic @interface Named {}\n");
    const OTHER: (&str, &str) = ("n/Other.java", "package n;\n\npublic @interface Other {}\n");
    const USER: (&str, &str) = (
        "u/User.java",
        "package u;\n\nimport lombok.Singular;\nimport lombok.Builder;\n\n@Builder\npublic class User {\n    \
         @Singular java.util.List<String> names;\n}\n",
    );
    const PLAIN: (&str, &str) = ("u/User.java", "package u;\n\npublic class User {}\n");
    let custom = "lombok.addNullAnnotations = CUSTOM:n.Named\n";
    let cases = [
        (USER, "", Says::Beside(1), Says::Beside(1)),
        (USER, custom, Says::Withheld(1), Says::Beside(1)),
        (
            USER,
            "import x.config\n",
            Says::Withheld(1),
            Says::Withheld(1),
        ),
        (PLAIN, custom, Says::Nothing, Says::Nothing),
    ];
    for (user, config, named, other) in cases {
        let files = [NAMED, OTHER, user, ("u/lombok.config", config)];
        // when
        let mut world = view(&files);
        let said = [("n/Named.java", "Named"), ("n/Other.java", "Other")]
            .map(|(path, name)| generated(&refs(&mut world, path, name)));
        // then
        assert_eq!(said, [named, other], "{config:?} beside {user:?}");
    }
}
