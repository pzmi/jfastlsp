//! Generated code beside an answer (IDX-52, ADR 0043): `complete` covers the view's files, so an answer
//! of a view with an annotation processor says that generated code is not among them; and `complete` is
//! withheld for the targets that code may use while no file of the view does.

use jfl_application::{QueryCache, QueryConfig};
use jfl_domain::{Envelope, IncompleteReason, NotCovered};

use super::given::World;

const MAPPER: &str = "package m;

import org.mapstruct.Mapper;
import v.Car;

@Mapper
public interface CarMapper extends Mapping {
    CarDto toDto(Car car);
}
";
/// The same interface with no processor.
const PLAIN_MAPPER: &str = "package m;

import v.Car;

public interface CarMapper extends Mapping {
    CarDto toDto(Car car);
}
";
const BENCH: &str = "package b;

import org.openjdk.jmh.annotations.Benchmark;
import u.Lone;

public class IdleBench {
    @Benchmark
    public void measure() {
        new Lone().idle();
    }
}
";
/// Injected with a `Car`, whose code no processor maps: its beans are not reached.
const GARAGE: &str = "package g;

import javax.inject.Inject;
import v.Car;

public class Garage {
    @Inject
    public Garage(Car car) {}
}
";
const CAR: &str = "package v;

public class Car extends Vehicle {
    Engine engine;
}
";
const VEHICLE: &str = "package v;

public class Vehicle {
    public int getWheels() {
        return 4;
    }
}
";
const ENGINE: &str = "package v;

public class Engine {
    public int getPower() {
        return 1;
    }
}
";
const DTO: &str = "package m;

public class CarDto {
    public void setWheels(int wheels) {}
}
";
const LONE: &str = "package u;

public class Lone {
    public void idle() {}
    private void hidden() {}
}
";

/// A view of beans, a type nothing maps, and `extra`.
fn world(extra: &[(&str, &str)]) -> World {
    let files = [
        ("m/CarDto.java", DTO),
        (
            "m/Mapping.java",
            "package m;\n\npublic interface Mapping {}\n",
        ),
        ("u/Lone.java", LONE),
        ("v/Car.java", CAR),
        ("v/Engine.java", ENGINE),
        ("v/Vehicle.java", VEHICLE),
    ];
    let mut files: Vec<(String, Vec<u8>)> = files
        .iter()
        .chain(extra)
        .map(|(path, text)| ((*path).to_owned(), text.as_bytes().to_vec()))
        .collect();
    files.sort();
    World::new(files)
}

fn cache() -> QueryCache {
    QueryCache::new(jfl_composition::languages::resolvers())
}

fn at(world: &World, path: &str, name: &str) -> u32 {
    u32::try_from(world.text(path).find(name).unwrap()).unwrap()
}

pub(super) fn refs(world: &mut World, path: &str, name: &str) -> Envelope {
    let at = at(world, path, name);
    world.refs(path, at, &cache())
}

pub(super) fn def(world: &mut World, path: &str, name: &str) -> Envelope {
    let at = at(world, path, name);
    world.def(path, at, &cache())
}

fn impls(world: &mut World, path: &str, name: &str) -> Envelope {
    let at = at(world, path, name);
    world.impls(path, at, &cache())
}

/// What an answer says of generated code.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Says {
    /// Incomplete for it, and for nothing else.
    Withheld(u32),
    /// Complete, with the statement.
    Beside(u32),
    /// Complete, with nothing to say.
    Nothing,
    /// Incomplete for it and for another reason too: `complete` would be withheld without it.
    WithheldAnyway(u32),
    /// Incomplete, but not for it.
    Incomplete,
}

fn says(answer: &Envelope) -> Says {
    match (answer.incomplete_because(), answer.not_covered()) {
        ([IncompleteReason::GeneratedSourcesUnknown { files }], []) => Says::Withheld(*files),
        ([], [NotCovered::GeneratedCode { files }]) => Says::Beside(*files),
        ([], []) => Says::Nothing,
        other => panic!("{other:?}"),
    }
}

#[test]
fn should_say_generated_code_beside_a_complete_answer_when_only_another_target_is_in_its_reach() {
    // given
    let mut plain = world(&[]);
    let mut mapped = world(&[("m/CarMapper.java", MAPPER)]);

    // when
    let without = refs(&mut plain, "u/Lone.java", "idle");
    let with = refs(&mut mapped, "u/Lone.java", "idle");
    let named_type = refs(&mut mapped, "v/Car.java", "Car extends");
    let hidden = refs(&mut mapped, "u/Lone.java", "hidden");
    let subtypes = impls(&mut mapped, "u/Lone.java", "Lone");

    // then: a type the mapper names has the mapper among its hits; and generated code, in files of
    // its own, cannot use a private member
    assert_eq!(says(&without), Says::Nothing);
    assert_eq!(says(&with), Says::Beside(1));
    assert_eq!(says(&named_type), Says::Beside(1));
    assert!(!named_type.exact().is_empty() || !named_type.possible().is_empty());
    assert_eq!(says(&hidden), Says::Nothing);
    assert_eq!(says(&subtypes), Says::Beside(1));
}

#[test]
fn should_withhold_complete_when_generated_code_may_use_the_target_itself() {
    // given: a mapper from `Car` to `CarDto`; the code MapStruct writes reads what `Car`, the type it
    // extends and its `Engine` hold, and calls the setters of `CarDto`
    let mut world = world(&[("m/CarMapper.java", MAPPER)]);
    let targets = [
        ("m/CarMapper.java", "CarMapper"),
        ("v/Car.java", "engine;"),
        ("v/Vehicle.java", "getWheels"),
        ("v/Engine.java", "getPower"),
        ("m/CarDto.java", "setWheels"),
    ];

    for (path, name) in targets {
        // when
        let answer = refs(&mut world, path, name);

        // then
        assert_eq!(says(&answer), Says::Withheld(1), "{name}");
    }
}

#[test]
fn should_reach_a_named_type_and_no_bean_of_it_when_the_processor_is_no_mapper() {
    // given
    let mut world = world(&[("g/Garage.java", GARAGE)]);

    // when
    let injected = refs(&mut world, "g/Garage.java", "Garage(Car");
    let named = refs(&mut world, "v/Car.java", "engine;");
    let above = refs(&mut world, "v/Vehicle.java", "getWheels");
    let bean = refs(&mut world, "v/Engine.java", "getPower");

    // then
    assert_eq!(
        [injected, named, above, bean].map(|answer| says(&answer)),
        [
            Says::Withheld(1),
            Says::Withheld(1),
            Says::Withheld(1),
            Says::Beside(1)
        ]
    );
}

#[test]
fn should_withhold_complete_from_an_override_when_generated_code_may_call_what_it_overrides() {
    // given: `Van` is named by no file with a processor; `Car`, which it extends, is, and a call of
    // `getWheels` on a `Car` may run `Van`'s
    let van = "package w;

import v.Car;

public class Van extends Car {
    public int getWheels() {
        return 6;
    }

    public void load() {}
}
";
    // and a benchmark's method overridden in a file that names no harness
    let quick = "package b;

public class QuickBench extends IdleBench {
    public void measure() {}
}
";
    let mut world = world(&[
        ("b/IdleBench.java", BENCH),
        ("b/QuickBench.java", quick),
        ("g/Garage.java", GARAGE),
        ("w/Van.java", van),
    ]);

    // when
    let overriding = refs(&mut world, "w/Van.java", "getWheels");
    let benchmark = refs(&mut world, "b/QuickBench.java", "measure");
    let its_own = refs(&mut world, "w/Van.java", "load");

    // then: an override may have other reasons too (`ImplicitUses`); a benchmark's code is no reason to say
    // that generated code may use another file's method
    let withheld = IncompleteReason::GeneratedSourcesUnknown { files: 2 };
    for answer in [&overriding, &benchmark] {
        assert!(answer.incomplete_because().contains(&withheld));
        assert!(answer.not_covered().is_empty());
    }
    assert!(!its_own.incomplete_because().contains(&withheld));
    assert_eq!(
        its_own.not_covered(),
        [NotCovered::GeneratedCode { files: 1 }]
    );
}

#[test]
fn should_withhold_complete_from_implementations_when_a_type_below_uses_a_processor() {
    // given
    let mut world = world(&[("m/CarMapper.java", MAPPER)]);

    // when
    let mapper = impls(&mut world, "m/CarMapper.java", "CarMapper");
    let above = impls(&mut world, "m/Mapping.java", "Mapping");

    // then: `CarMapperImpl` is below both
    assert_eq!(says(&mapper), Says::Withheld(1));
    assert_eq!(says(&above), Says::Withheld(1));
}

#[test]
fn should_guard_a_harness_s_own_file_only_when_it_is_a_benchmark() {
    // given: a benchmark, which only generated code calls
    let mut world = world(&[("b/IdleBench.java", BENCH)]);

    // when
    let benchmark = refs(&mut world, "b/IdleBench.java", "measure");
    let measured = refs(&mut world, "u/Lone.java", "idle");

    // then: no use of it, and not called unused; what it measures is called from it in plain sight, and the
    // harness has no more to add
    assert!(benchmark.exact().is_empty() && benchmark.possible().is_empty());
    assert_eq!(says(&benchmark), Says::Withheld(1));
    assert_eq!(measured.exact().len() + measured.possible().len(), 1);
    assert_eq!(says(&measured), Says::Nothing);
}

#[test]
fn should_follow_the_pinned_generation_when_a_file_starts_or_stops_using_a_processor() {
    // given: one cache for every question, so that each generation's tables are made from the last's
    let mut world = world(&[("m/CarMapper.java", PLAIN_MAPPER)]);
    let cache = cache();
    let getter = at(&world, "v/Vehicle.java", "getWheels");
    let says_now = |world: &mut World| says(&world.refs("v/Vehicle.java", getter, &cache));

    // when
    let plain = says_now(&mut world);
    world
        .tree
        .write("m/m/CarMapper.java", MAPPER.as_bytes())
        .unwrap();
    let mapped = says_now(&mut world);
    world
        .tree
        .write("m/v/Car.java", b"package v;\n\npublic class Car {}\n")
        .unwrap();
    let parted = says_now(&mut world);
    world
        .tree
        .write("m/m/CarMapper.java", PLAIN_MAPPER.as_bytes())
        .unwrap();
    let plain_again = says_now(&mut world);

    // then: `Vehicle` is reached through `Car` only while `Car` extends it
    assert_eq!(
        [plain, mapped, parted, plain_again],
        [
            Says::Nothing,
            Says::Withheld(1),
            Says::Beside(1),
            Says::Nothing
        ]
    );
}

#[test]
fn should_carry_what_the_counts_do_not_cover_when_hovering_a_declaration() {
    // given
    let mut world = world(&[("m/CarMapper.java", MAPPER)]);
    let config = QueryConfig::default();
    let (idle, wheels) = (
        at(&world, "u/Lone.java", "idle"),
        at(&world, "v/Vehicle.java", "getWheels"),
    );

    // when
    let beside = world
        .hover_config("u/Lone.java", idle, &config)
        .references
        .unwrap();
    let withheld = world
        .hover_config("v/Vehicle.java", wheels, &config)
        .references
        .unwrap();

    // then
    assert!(beside.complete);
    assert_eq!(beside.not_covered, [NotCovered::GeneratedCode { files: 1 }]);
    assert!(!withheld.complete);
    assert!(withheld.not_covered.is_empty());
}

/// What an answer says of generated code, and whether `complete` hangs on it.
pub(super) fn generated(answer: &Envelope) -> Says {
    let reason = answer.incomplete_because().iter().find_map(|r| match r {
        IncompleteReason::GeneratedSourcesUnknown { files } => Some(*files),
        _ => None,
    });
    let alone = answer.incomplete_because().len() == 1;
    match (reason, answer.complete(), answer.not_covered()) {
        (Some(files), false, []) if alone => Says::Withheld(files),
        (Some(files), false, []) => Says::WithheldAnyway(files),
        (None, true, [NotCovered::GeneratedCode { files }]) => Says::Beside(*files),
        (None, true, []) => Says::Nothing,
        (None, false, _) => Says::Incomplete,
        other => panic!("{other:?}"),
    }
}

/// A program, and what is said of generated code at the first `name` of `path`.
type Case = (
    &'static [(&'static str, &'static str)],
    &'static str,
    &'static str,
    Says,
);

pub(super) fn view(files: &[(&str, &str)]) -> World {
    let mut files: Vec<(String, Vec<u8>)> = files
        .iter()
        .map(|(path, text)| ((*path).to_owned(), text.as_bytes().to_vec()))
        .collect();
    files.sort();
    World::new(files)
}

fn unlike(cases: &[Case], ask: fn(&mut World, &str, &str) -> Envelope) -> Vec<String> {
    let mut found = Vec::new();
    for (files, path, name, expected) in cases {
        let answer = ask(&mut view(files), path, name);
        let says = generated(&answer);
        if says != *expected {
            let because = answer.incomplete_because();
            found.push(format!(
                "{name} of {path}: {says:?}, not {expected:?}, for {because:?}, in {files:?}"
            ));
        }
    }
    found
}

const RES: &str = "package p;

public class Res {
    public void close() {}
    public void dispose() {}
    public void open(String name) {}
    public void sync(Object... all) {}
    void near() {}
    private void hidden() {}
    int size;
}
";
const FACTORY: &str = "package p;

public class Factory {
    public static Res open(int at) { return new Res(); }
    public Res make(int at) { return new Res(); }
}
";

#[test]
fn should_withhold_complete_when_lombok_calls_what_its_file_does_not_name() {
    // given: `User` names neither `Res` nor what is called on it; javac with Lombok writes
    // `invokevirtual p/Res.close` for the first, `p/Res.dispose` for the second
    const CLEANUP: &str = "package u;\n\nimport lombok.Cleanup;\nimport p.Factory;\n\npublic class User {\n    \
        void f() { @Cleanup var r = Factory.open(1); }\n}\n";
    const NAMED: &str = "package u;\n\nimport p.Factory;\n\npublic class User {\n    void f() { \
        @lombok.Cleanup(\"dispose\") var r = Factory.open(1); }\n}\n";
    const LOG: &str =
        "package u;\n\nimport lombok.CustomLog;\n\n@CustomLog\npublic class User {}\n";
    const GETTER: &str = "package u;\n\nimport lombok.Getter;\n\n@Getter\npublic class User {}\n";
    const FILES: &[(&str, &str)] = &[
        ("p/Factory.java", FACTORY),
        ("p/Res.java", RES),
        ("u/User.java", CLEANUP),
    ];
    const QUALIFIED: &[(&str, &str)] = &[
        ("p/Factory.java", FACTORY),
        ("p/Res.java", RES),
        ("u/User.java", NAMED),
    ];
    const LOGGED: &[(&str, &str)] = &[
        ("p/Factory.java", FACTORY),
        ("p/Res.java", RES),
        ("u/User.java", LOG),
    ];
    const PLAIN: &[(&str, &str)] = &[
        ("p/Factory.java", FACTORY),
        ("p/Res.java", RES),
        ("u/User.java", GETTER),
    ];
    // when
    let unlike = unlike(
        &[
            (FILES, "p/Res.java", "close", Says::Withheld(1)),
            (FILES, "p/Res.java", "sync", Says::Withheld(1)),
            (FILES, "p/Res.java", "near", Says::Withheld(1)),
            // with an argument, a field, and what only its own file can call
            (FILES, "p/Res.java", "open", Says::Beside(1)),
            (FILES, "p/Res.java", "size", Says::Beside(1)),
            (FILES, "p/Res.java", "hidden", Says::Nothing),
            (QUALIFIED, "p/Res.java", "dispose", Says::Withheld(1)),
            // the factory a `lombok.config` names
            (LOGGED, "p/Factory.java", "open", Says::Withheld(1)),
            (LOGGED, "p/Factory.java", "Factory", Says::Withheld(1)),
            (LOGGED, "p/Factory.java", "make", Says::Beside(1)),
            (LOGGED, "p/Res.java", "close", Says::Beside(1)),
            (PLAIN, "p/Res.java", "close", Says::Beside(1)),
            (PLAIN, "p/Factory.java", "open", Says::Beside(1)),
        ],
        refs,
    );

    // then
    assert_eq!(unlike, Vec::<String>::new());
}

/// An annotation's element is called as a method is. javac with Lombok 1.18.38 writes `invokeinterface p/Tag.close` for the first,
/// `p/Tag.lock` and `p/Tag.unlock` for the other two.
#[test]
fn should_withhold_complete_when_lombok_calls_an_annotation_s_element() {
    // given: `User` names neither `Tag` nor what is called on it
    const TAG: &str = "package p;

public @interface Tag {
    int close();
    int lock();
    int unlock();
}
";
    const TAGS: &str = "package p;

public class Tags {
    public static Tag open() { return null; }
    public Tag readLock() { return null; }
    public Tag writeLock() { return null; }
}
";
    const CLEANUP: &str = "package u;\n\nimport p.Tags;\n\npublic class User {\n    \
        void f() { @lombok.Cleanup var r = Tags.open(); }\n}\n";
    const LOCKED: &str = "package u;\n\nimport p.Tags;\n\npublic class User {\n    private final Tags tags = null;\n    \
        @lombok.Locked.Read(\"tags\") void f() {}\n}\n";
    const GETTER: &str = "package u;\n\n@lombok.Getter\npublic class User {}\n";
    const CLEANED: &[(&str, &str)] = &[
        ("p/Tag.java", TAG),
        ("p/Tags.java", TAGS),
        ("u/User.java", CLEANUP),
    ];
    const LOCKS: &[(&str, &str)] = &[
        ("p/Tag.java", TAG),
        ("p/Tags.java", TAGS),
        ("u/User.java", LOCKED),
    ];
    const PLAIN: &[(&str, &str)] = &[
        ("p/Tag.java", TAG),
        ("p/Tags.java", TAGS),
        ("u/User.java", GETTER),
    ];
    // when
    let unlike = unlike(
        &[
            (CLEANED, "p/Tag.java", "close", Says::Withheld(1)),
            (LOCKS, "p/Tag.java", "lock", Says::Withheld(1)),
            (LOCKS, "p/Tag.java", "unlock", Says::Withheld(1)),
            (PLAIN, "p/Tag.java", "close", Says::Beside(1)),
        ],
        refs,
    );
    // then
    assert_eq!(unlike, Vec::<String>::new());
}

#[test]
fn should_withhold_complete_when_a_lombok_feature_calls_a_type_its_file_names() {
    // given: the features whose code calls another type's methods, and one whose string names the class's own
    const HELD: &str = "package p;

public class Held extends Base {}
";
    const BASE: &str = "package p;

public class Base {
    public int inherited(int at) { return at; }
}
";
    const TEXTS: &str = "package p;

public class Texts {
    public static String twice(String s) { return s + s; }
}
";
    const DELEGATE: &str = "package u;\n\nimport lombok.experimental.Delegate;\nimport p.Held;\n\npublic class User {\n    \
        @Delegate private Held held;\n}\n";
    const EXTENSION: &str = "package u;\n\nimport lombok.experimental.ExtensionMethod;\nimport p.Texts;\n\n\
        @ExtensionMethod(Texts.class)\npublic class User {}\n";
    const OBTAIN: &str = "package u;\n\nimport lombok.Builder;\nimport p.Base;\n\n@Builder(toBuilder = true)\npublic class User \
        extends Base {\n    @Builder.ObtainVia(method = \"inherited\") int at;\n}\n";
    // and a private field of a class with accessors, whose uses are of the accessors
    const FIELD: &str = "package u;\n\nimport lombok.Getter;\n\n@Getter\npublic class User {\n    private int plate;\n}\n";
    // when
    let unlike = unlike(
        &[
            (
                &[
                    ("p/Base.java", BASE),
                    ("p/Held.java", HELD),
                    ("u/User.java", DELEGATE),
                ],
                "p/Base.java",
                "inherited",
                Says::Withheld(1),
            ),
            (
                &[("p/Texts.java", TEXTS), ("u/User.java", EXTENSION)],
                "p/Texts.java",
                "twice",
                Says::Withheld(1),
            ),
            (
                &[("p/Base.java", BASE), ("u/User.java", OBTAIN)],
                "p/Base.java",
                "inherited",
                Says::Withheld(1),
            ),
            (
                &[("u/User.java", FIELD)],
                "u/User.java",
                "plate",
                // its accessor's uses are not all known either
                Says::WithheldAnyway(1),
            ),
        ],
        refs,
    );

    // then
    assert_eq!(unlike, Vec::<String>::new());
}

#[test]
fn should_withhold_complete_when_lombok_calls_a_member_behind_a_type_its_file_names() {
    // given: each program compiled with Lombok 1.18.38 and read back with `javap`. `@Delegate` calls
    // `Held.far`, which only `Base` declares, and `IHeld.near`, a default of `INear`
    const HELD: &str = "package p;\n\npublic class Held extends Mid {}\n";
    const MID: &str = "package p;\n\npublic class Mid extends Base {}\n";
    const BASE: &str = "package p;\n\npublic class Base {\n    public int far(int at) { return at; }\n    public int size;\n}\n";
    const IHELD: &str = "package p;\n\npublic interface IHeld extends INear {}\n";
    const INEAR: &str =
        "package p;\n\npublic interface INear {\n    default int near(int at) { return at; }\n}\n";
    const FIELD: &str = "package u;\n\nimport p.Held;\n\npublic class User {\n    \
        @lombok.experimental.Delegate private Held held;\n}\n";
    const TYPES: &str = "package u;\n\nimport lombok.experimental.Delegate;\nimport p.IHeld;\n\n\
        public class User<T extends IHeld> {\n    @Delegate(types = IHeld.class) private T held;\n}\n";
    // the same through a Kotlin class between the two
    const KHELD: &str = "package p;\n\npublic class Held extends k.KMid {}\n";
    const MAPS: &str =
        "package u;\n\n@org.mapstruct.Mapper public interface Maps { String name(p.Held h); }\n";
    const KMID: &str = "package k\n\nopen class KMid : p.Base()\n";
    // `@Locked.Read` calls `lock` and `unlock` on the `Guard` that `readLock` returns
    const GUARD: &str = "package p;\n\npublic class Guard {\n    public void lock() {}\n    public void unlock() {}\n    \
        public void seize(int at) {}\n}\n";
    const RW: &str =
        "package p;\n\npublic class Rw {\n    public Guard readLock() { return null; }\n}\n";
    const LOCKED: &str = "package u;\n\nimport lombok.*;\nimport p.Rw;\n\npublic class User {\n    private final Rw rw = \
        new Rw();\n    @Locked.Read(\"rw\") void f() {}\n}\n";
    // `@SuperBuilder` extends the superclass's `BaseBuilder`, here written by hand, and calls its members
    const BUILT: &str = "package p;

public class Built {
    protected Built(BaseBuilder<?, ?> b) {}
    public static abstract class BaseBuilder<C extends Built, B extends BaseBuilder<C, B>> extends Root {
        public BaseBuilder() {}
        protected B $fillValuesFrom(C c) { return null; }
    }
}
";
    const ROOT: &str = "package p;\n\npublic class Root {\n    public int deep;\n}\n";
    const SUPER: &str = "package u;\n\nimport lombok.experimental.SuperBuilder;\nimport p.Built;\n\n\
        @SuperBuilder(toBuilder = true)\npublic class User extends Built {}\n";
    const FIELDS: &[(&str, &str)] = &[
        ("p/Base.java", BASE),
        ("p/Held.java", HELD),
        ("p/Mid.java", MID),
        ("u/User.java", FIELD),
    ];
    const DEFAULTS: &[(&str, &str)] = &[
        ("p/IHeld.java", IHELD),
        ("p/INear.java", INEAR),
        ("u/User.java", TYPES),
    ];
    const KOTLIN: &[(&str, &str)] = &[
        ("k/KMid.kt", KMID),
        ("p/Base.java", BASE),
        ("p/Held.java", KHELD),
        ("u/Maps.java", MAPS),
    ];
    const LOCKS: &[(&str, &str)] = &[
        ("p/Guard.java", GUARD),
        ("p/Rw.java", RW),
        ("u/User.java", LOCKED),
    ];
    const BUILDS: &[(&str, &str)] = &[
        ("p/Built.java", BUILT),
        ("p/Root.java", ROOT),
        ("u/User.java", SUPER),
    ];
    // when
    let unlike = unlike(
        &[
            (FIELDS, "p/Base.java", "far", Says::Withheld(1)),
            (DEFAULTS, "p/INear.java", "near", Says::Withheld(1)),
            // read by a mapper: a Kotlin file below withholds `complete` from a method by itself
            (KOTLIN, "p/Base.java", "size", Says::Withheld(1)),
            (LOCKS, "p/Guard.java", "lock", Says::Withheld(1)),
            (LOCKS, "p/Guard.java", "unlock", Says::Withheld(1)),
            (LOCKS, "p/Guard.java", "seize", Says::Beside(1)),
            (BUILDS, "p/Built.java", "$fillValuesFrom", Says::Withheld(1)),
            (BUILDS, "p/Root.java", "deep", Says::Withheld(1)),
        ],
        refs,
    );

    // then
    assert_eq!(unlike, Vec::<String>::new());
}

#[test]
fn should_withhold_complete_when_a_mapper_reaches_a_type_only_inside_another() {
    // given: `Car` names `Engine` as a type argument of its supertype, `Box` as a bound; and `User` imports the
    // statics of `Tool` on demand, which no site of it names
    const ENGINE: &str = "package v;

public class Engine {
    public int power;
}
";
    const HOLDER: &str = "package v;

public class Holder<T> {
    public T part;
}
";
    const CAR: &str = "package v;

public class Car extends Holder<Engine> {}
";
    const BOUND: &str = "package v;

public class Car<T extends Engine> {
    public T part;
}
";
    const TOOL: &str = "package m;\n\nimport org.mapstruct.Mapper;\nimport static v.Engine.*;\n\n@Mapper\npublic interface Tool {}\n";
    // when
    let unlike = unlike(
        &[
            (
                &[
                    ("m/CarMapper.java", MAPPER),
                    ("v/Car.java", CAR),
                    ("v/Engine.java", ENGINE),
                    ("v/Holder.java", HOLDER),
                ],
                "v/Engine.java",
                "power",
                Says::Withheld(1),
            ),
            (
                &[
                    ("m/CarMapper.java", MAPPER),
                    ("v/Car.java", BOUND),
                    ("v/Engine.java", ENGINE),
                ],
                "v/Engine.java",
                "power",
                Says::Withheld(1),
            ),
            (
                &[("m/Tool.java", TOOL), ("v/Engine.java", ENGINE)],
                "v/Engine.java",
                "power",
                Says::Withheld(1),
            ),
        ],
        refs,
    );

    // then
    assert_eq!(unlike, Vec::<String>::new());
}

#[test]
fn should_withhold_complete_when_an_annotation_only_looks_like_the_jdk_s() {
    // given: `User` is annotated with one of the project's own, which carries a processor's: in a package
    // named as the JDK's, and by the name of one of the JDK's that no import of it says is
    const SERVICE: &str = "package java.mine;\n\nimport javax.inject.Singleton;\n\n@Singleton\npublic @interface Service {}\n";
    const USER: &str = "package u;\n\n@java.mine.Service\npublic class User {\n    public void run(int at) {}\n}\n";
    const TARGET: &str =
        "package p;\n\nimport org.mapstruct.*;\n\n@Target\npublic @interface Mapped {}\n";
    const MAPPED: &str =
        "package u;\n\n@p.Mapped\npublic class User {\n    public void run(int at) {}\n}\n";
    // and one that carries the JDK's alone, beside a type of the processor's in its file
    const PLAIN: &str = "package p;\n\nimport java.lang.annotation.*;\nimport org.mapstruct.*;\n\n\
        @Target(ElementType.TYPE)\npublic @interface Mapped {}\n";
    // when
    let unlike = unlike(
        &[
            (
                &[("java/mine/Service.java", SERVICE), ("u/User.java", USER)],
                "u/User.java",
                "run",
                Says::Withheld(2),
            ),
            (
                &[("p/Mapped.java", TARGET), ("u/User.java", MAPPED)],
                "u/User.java",
                "run",
                Says::Withheld(2),
            ),
            (
                &[("p/Mapped.java", PLAIN), ("u/User.java", MAPPED)],
                "u/User.java",
                "run",
                Says::Beside(1),
            ),
        ],
        refs,
    );

    // then
    assert_eq!(unlike, Vec::<String>::new());
}

#[test]
fn should_withhold_complete_from_an_enum_s_constants_when_a_harness_runs_each() {
    // given: `@Param` with no value runs every constant of `Mode`, which only the field names
    const MODE: &str = "package b;\n\npublic enum Mode { FAST, SLOW }\n";
    const PARAM: &str = "package b;\n\nimport org.openjdk.jmh.annotations.Param;\n\npublic class ModeBench {\n    \
        @Param public Mode mode;\n    Idle idle;\n}\n";
    const IDLE: &str = "package b;\n\npublic class Idle {\n    public int rest;\n}\n";
    const KOTLIN: &str = "package b\n\nimport org.openjdk.jmh.annotations.Param\n\nopen class ModeBench {\n    \
        @Param lateinit var mode: Mode\n    val idle = Idle()\n}\n";
    const FILES: &[(&str, &str)] = &[
        ("b/Idle.java", IDLE),
        ("b/Mode.java", MODE),
        ("b/ModeBench.java", PARAM),
    ];
    const OTHER: &[(&str, &str)] = &[
        ("b/Idle.java", IDLE),
        ("b/Mode.java", MODE),
        ("b/ModeBench.kt", KOTLIN),
    ];
    // when
    let unlike = unlike(
        &[
            (FILES, "b/Mode.java", "SLOW", Says::Withheld(1)),
            (FILES, "b/Idle.java", "rest", Says::Nothing),
            (OTHER, "b/Mode.java", "SLOW", Says::Withheld(1)),
            (OTHER, "b/Idle.java", "rest", Says::Nothing),
        ],
        refs,
    );

    // then
    assert_eq!(unlike, Vec::<String>::new());
}

#[test]
fn should_withhold_complete_when_a_type_below_lends_the_method_to_one_generated_code_knows() {
    // given: a mapper knows `HasColour`, and a `HasColour` may be a `Sub`, whose `getColour` is `Base`'s
    const COLOUR: &str = "package v;\n\npublic interface HasColour {\n    int getColour();\n}\n";
    const BASE: &str = "package v;

public class Base {
    public int getColour() { return 1; }
    public static int getShade() { return 1; }
    public int getSize() { return 1; }
}
";
    const SUB: &str = "package v;\n\npublic class Sub extends Base implements HasColour {}\n";
    const LOCAL: &str = "package v;\n\npublic class Main {\n    Object f() {\n        class Sub extends Base implements \
        HasColour {}\n        return new Sub();\n    }\n}\n";
    const FAR: &str = "package v;\n\npublic class Far extends Mid implements HasColour {}\n";
    const MID: &str = "package v;\n\npublic class Mid extends Base {}\n";
    const MAPS: &str = "package m;\n\nimport org.mapstruct.Mapper;\nimport v.HasColour;\n\n@Mapper\npublic interface \
        Maps {\n    String name(HasColour c);\n}\n";
    const FILES: &[(&str, &str)] = &[
        ("m/Maps.java", MAPS),
        ("v/Base.java", BASE),
        ("v/HasColour.java", COLOUR),
        ("v/Sub.java", SUB),
    ];
    const CHAIN: &[(&str, &str)] = &[
        ("m/Maps.java", MAPS),
        ("v/Base.java", BASE),
        ("v/Far.java", FAR),
        ("v/HasColour.java", COLOUR),
        ("v/Mid.java", MID),
    ];
    const INSIDE: &[(&str, &str)] = &[
        ("m/Maps.java", MAPS),
        ("v/Base.java", BASE),
        ("v/HasColour.java", COLOUR),
        ("v/Main.java", LOCAL),
    ];
    const APART: &[(&str, &str)] = &[
        ("m/Maps.java", MAPS),
        ("v/Base.java", BASE),
        ("v/HasColour.java", COLOUR),
        ("v/Mid.java", MID),
    ];
    // Lent, the method is withheld for a use without its name too (`lent.rs`)
    // when
    let unlike = unlike(
        &[
            (FILES, "v/Base.java", "getColour", Says::WithheldAnyway(1)),
            (CHAIN, "v/Base.java", "getColour", Says::WithheldAnyway(1)),
            (INSIDE, "v/Base.java", "getColour", Says::WithheldAnyway(1)),
            (FILES, "v/Base.java", "getShade", Says::Beside(1)),
            (FILES, "v/Base.java", "getSize", Says::Beside(1)),
            (APART, "v/Base.java", "getColour", Says::Beside(1)),
        ],
        refs,
    );

    // then
    assert_eq!(unlike, Vec::<String>::new());
}

#[test]
fn should_count_a_file_when_it_uses_an_annotation_of_the_project_that_carries_a_processor_s() {
    // given: `@Service` is a `@Singleton` and `@Web` a `@Service`; `@Plain`, declared beside them, is neither
    const SERVICE: &str = "package a;

import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import javax.inject.Singleton;

@Retention(RetentionPolicy.RUNTIME)
@Singleton
public @interface Service {
    @Retention(RetentionPolicy.RUNTIME)
    @interface Plain {}
}
";
    const WEB: &str = "package a;\n\n@Service\npublic @interface Web {}\n";
    const PAGE: &str =
        "package u;\n\nimport a.Web;\n\n@Web\npublic class Page {\n    public Page(Dep d) {}\n}\n";
    const DEP: &str =
        "package u;\n\npublic class Dep {\n    public Dep() {}\n    public void warm() {}\n}\n";
    const NOTED: &str = "package w;\n\nimport a.Service.Plain;\n\n@Plain\npublic class Noted {\n    public Noted(int at) {}\n}\n";
    const KOTLIN: &str = "package u\n\nimport a.Web\n\n@Web class Page(d: Dep)\n";
    const FILES: &[(&str, &str)] = &[
        ("a/Service.java", SERVICE),
        ("a/Web.java", WEB),
        ("u/Dep.java", DEP),
        ("u/Page.java", PAGE),
        ("w/Noted.java", NOTED),
    ];
    const OTHER: &[(&str, &str)] = &[
        ("a/Service.java", SERVICE),
        ("a/Web.java", WEB),
        ("u/Dep.java", DEP),
        ("u/Page.kt", KOTLIN),
    ];
    // when
    let unlike = unlike(
        &[
            (FILES, "u/Page.java", "Page(", Says::Withheld(3)),
            (FILES, "u/Dep.java", "warm", Says::Withheld(3)),
            (FILES, "w/Noted.java", "Noted(", Says::Beside(3)),
            (OTHER, "u/Dep.java", "warm", Says::Withheld(3)),
        ],
        refs,
    );

    // then
    assert_eq!(unlike, Vec::<String>::new());
}

#[test]
fn should_count_a_file_of_another_language_when_it_uses_a_processor() {
    // given
    const CAR: &str = "package v;\n\npublic final class Car {\n    public int wheels;\n    public Engine engine;\n}\n";
    const ENGINE: &str = "package v;\n\npublic final class Engine {\n    public int power;\n}\n";
    const LONE: &str = "package u;\n\npublic final class Lone {\n    public int rest;\n}\n";
    const KOTLIN: &str = "package b\n\nimport org.mapstruct.Mapper\nimport v.Car\n\n@Mapper\ninterface CarMapper {\n    \
        fun toDto(car: Car): String\n}\n";
    const GROOVY: &str = "package b\n\nimport javax.inject.Inject\nimport v.Car\n\nclass Garage {\n    @Inject Garage(Car \
        car) {}\n}\n";
    const PLAIN: &str = "package b\n\nimport v.Car\n\nclass Garage(val car: Car)\n";
    // a Kotlin bean between the mapper and the engine
    const VAN: &str = "package b\n\nimport v.Engine\n\nclass Van(val engine: Engine)\n";
    const VANS: &str = "package m;\n\nimport org.mapstruct.Mapper;\nimport b.Van;\n\n@Mapper\npublic interface VanMapper {\n    \
        String toDto(Van van);\n}\n";
    const BUILD: &str =
        "dependencies { annotationProcessor 'org.mapstruct:mapstruct-processor:1.6.3' }\n";
    const FILES: &[(&str, &str)] = &[
        ("b/CarMapper.kt", KOTLIN),
        ("u/Lone.java", LONE),
        ("v/Car.java", CAR),
        ("v/Engine.java", ENGINE),
    ];
    const INJECTED: &[(&str, &str)] = &[
        ("b/Garage.groovy", GROOVY),
        ("v/Car.java", CAR),
        ("v/Engine.java", ENGINE),
    ];
    const NONE: &[(&str, &str)] = &[("b/Garage.kt", PLAIN), ("v/Car.java", CAR)];
    const BETWEEN: &[(&str, &str)] = &[
        ("b/Van.kt", VAN),
        ("m/VanMapper.java", VANS),
        ("v/Engine.java", ENGINE),
    ];
    // the same bean, which an injector's code comes to before the mapper's does
    const INJECTED_VAN: &str = "package a;\n\nimport javax.inject.Inject;\nimport b.Van;\n\npublic class Depot {\n    \
                                @Inject public Depot(Van van) {}\n}\n";
    const TWICE: &[(&str, &str)] = &[
        ("a/Depot.java", INJECTED_VAN),
        ("b/Van.kt", VAN),
        ("m/VanMapper.java", VANS),
        ("v/Engine.java", ENGINE),
    ];
    const SCRIPT: &[(&str, &str)] = &[("build.gradle", BUILD), ("v/Car.java", CAR)];
    // when
    let unlike = unlike(
        &[
            (FILES, "v/Car.java", "wheels", Says::Withheld(1)),
            (FILES, "v/Engine.java", "power", Says::Withheld(1)),
            (FILES, "u/Lone.java", "rest", Says::Beside(1)),
            (INJECTED, "v/Car.java", "wheels", Says::Withheld(1)),
            (INJECTED, "v/Engine.java", "power", Says::Beside(1)),
            (NONE, "v/Car.java", "wheels", Says::Nothing),
            (BETWEEN, "v/Engine.java", "power", Says::Withheld(1)),
            (TWICE, "v/Engine.java", "power", Says::Withheld(2)),
            // a build script names the processor as a dependency
            (SCRIPT, "v/Car.java", "wheels", Says::Nothing),
        ],
        refs,
    );

    // then
    assert_eq!(unlike, Vec::<String>::new());
}

#[test]
fn should_withhold_complete_when_only_a_benchmark_s_harness_uses_the_target() {
    // given: what nothing in the view uses and the harness does that JMH's generator (jmh-core 1.37) writes for these
    // very files, compiled and read back: it calls `measure`, and `Mode.valueOf` with the name of each constant
    const IDLE: &str = "package b;\n\nimport org.openjdk.jmh.annotations.Benchmark;\n\npublic class IdleBench {\n    \
                        @Benchmark\n    public int measure() {\n        return 1;\n    }\n}\n";
    const MODE: &str = "package v;\n\npublic enum Mode {\n    FAST,\n    SLOW\n}\n";
    const KOTLIN: &str = "package b\n\nimport org.openjdk.jmh.annotations.*\n\n@State(Scope.Benchmark)\nopen class ModeBench \
                          {\n    @Param\n    @JvmField\n    var mode: v.Mode? = null\n\n    @Benchmark\n    open fun read(): \
                          Any? = mode\n}\n";
    const FILES: &[(&str, &str)] = &[
        ("b/IdleBench.java", IDLE),
        ("b/ModeBench.kt", KOTLIN),
        ("v/Mode.java", MODE),
    ];
    // when
    let unlike = unlike(
        &[
            (FILES, "b/IdleBench.java", "measure", Says::Withheld(2)),
            (FILES, "v/Mode.java", "FAST", Says::Withheld(2)),
            (FILES, "v/Mode.java", "SLOW", Says::Withheld(2)),
        ],
        refs,
    );

    // then
    assert_eq!(unlike, Vec::<String>::new());
}

#[test]
fn should_follow_a_file_of_another_language_when_it_may_declare_what_generated_code_names() {
    // given: `v.Base.size`, which nothing calls but what Lombok writes into `u/User.java`: a call through a class
    // of another language that has it from `v.Base`. Compiled and run with Lombok 1.18.38, Kotlin 2.0.21, Groovy 3.0.24
    const BASE: &str =
        "package v;\n\npublic class Base {\n    public int size() {\n        return 3;\n    }\n}\n";
    const USER: &str = "package u;\n\npublic class User {\n    @lombok.experimental.Delegate private final k.Mid held = new \
                        k.Mid();\n}\n";
    let cases = [
        (
            "Kotlin",
            "k/All.kt",
            "package k\nopen class Mid : v.Base()\n",
            true,
        ),
        (
            "Groovy",
            "k/All.groovy",
            "package k\nclass Mid extends v.Base {}\n",
            true,
        ),
        (
            "a Groovy script",
            "k/Mid.groovy",
            "package k\n@groovy.transform.BaseScript v.Base base\n",
            true,
        ),
        (
            "Scala",
            "k/All.scala",
            "package k\nclass Mid extends v.Base\n",
            true,
        ),
        (
            "through two",
            "k/All.kt",
            "package k\nopen class Mid : Low()\nopen class Low : v.Base()\n",
            true,
        ),
        (
            "a class of another name",
            "k/All.kt",
            "package k\nopen class Other : v.Base()\n",
            false,
        ),
        (
            "a use",
            "k/All.kt",
            "package k\nfun f(mid: Mid, base: v.Base) {}\n",
            false,
        ),
    ];
    for (what, path, text, want) in cases {
        let mut world = world(&[("v/Base.java", BASE), ("u/User.java", USER), (path, text)]);
        // when
        let answer = refs(&mut world, "v/Base.java", "size");
        // then
        let said = answer
            .incomplete_because()
            .iter()
            .any(|why| matches!(why, IncompleteReason::GeneratedSourcesUnknown { .. }));
        assert_eq!(said, want, "{what}: {:?}", answer.incomplete_because());
    }
}

#[test]
fn should_count_each_name_outside_the_comments_when_a_kotlin_file_uses_a_processor() {
    // given: a Kotlin file with a processor's import, and in it one more line
    let cases = [
        ("a type", "class K(car: Car)", true),
        ("an infix call's object", "val a = b to Car", true),
        ("another", "fun f() { x shouldBe Car }", true),
        ("a template", "val a = \"$Car\"", true),
        ("a template's code", "val a = \"${Car.x} // \"", true),
        ("a quoted name", "val a = `Car`", true),
        ("a string", "val a = \"v.Car\"", true),
        ("behind a string", "val a = \"/*\"; val b = Car", true),
        ("before a comment", "val b = Car // a", true),
        ("behind a comment", "/* a */ val b = Car", true),
        ("a comment and code", "/** A [Car]. */ val b = Car", true),
        ("a comment that has no end", "/* Car", true),
        ("a line's comment", "// the Car class", false),
        ("a comment", "/** The [Car] /* class */ of Car */", false),
    ];
    for (what, line, want) in cases {
        let text = format!("package b\n\nimport javax.inject.Inject\n\n{line}\n");
        let mut world = world(&[("b/K.kt", &text)]);
        // when
        let answer = refs(&mut world, "v/Vehicle.java", "getWheels");
        // then
        let said = answer
            .incomplete_because()
            .iter()
            .any(|why| matches!(why, IncompleteReason::GeneratedSourcesUnknown { .. }));
        assert_eq!(said, want, "{what}: {:?}", answer.incomplete_because());
    }
}

#[test]
fn should_withhold_complete_from_implementations_when_generated_code_can_extend_the_type() {
    // given: a factory told to implement `Shapes`; types nothing can extend, and one only its file can
    const FACTORY: &str = "package f;\n\nimport com.google.auto.factory.AutoFactory;\nimport v.Shapes;\n\n\
        @AutoFactory(implementing = Shapes.class)\npublic class Disc {}\n";
    const SHAPES: &str = "package v;\n\npublic interface Shapes {\n    Object make();\n}\n";
    const TYPES: &str = "package v;

public class Types {
    public static final class Fixed {}
    public enum Kind { ONE }
    public record Pair(int a) {}
    private static class Inner {}
    public static class Free {
        public void open() {}
        public final void shut() {}
    }
}
";
    const OWN: &str = "package v;\n\nimport lombok.Getter;\n\npublic class Own {\n    private static class Inner {}\n    \
        @Getter private static final class Fixed {}\n}\n";
    const FILES: &[(&str, &str)] = &[
        ("f/Disc.java", FACTORY),
        ("v/Shapes.java", SHAPES),
        ("v/Types.java", TYPES),
    ];
    const INSIDE: &[(&str, &str)] = &[("v/Own.java", OWN)];
    // when
    let unlike = unlike(
        &[
            (FILES, "v/Shapes.java", "Shapes", Says::Withheld(1)),
            (FILES, "v/Shapes.java", "make", Says::Withheld(1)),
            (FILES, "v/Types.java", "Free", Says::Beside(1)),
            (FILES, "v/Types.java", "open", Says::Beside(1)),
            (FILES, "v/Types.java", "shut", Says::Nothing),
            (FILES, "v/Types.java", "Fixed", Says::Nothing),
            (FILES, "v/Types.java", "Kind", Says::Nothing),
            (FILES, "v/Types.java", "Pair", Says::Nothing),
            (FILES, "v/Types.java", "Inner", Says::Nothing),
            (INSIDE, "v/Own.java", "Inner", Says::Withheld(1)),
            (INSIDE, "v/Own.java", "Fixed", Says::Nothing),
        ],
        impls,
    );

    // then
    assert_eq!(unlike, Vec::<String>::new());
}

#[test]
fn should_withhold_complete_when_generated_code_in_a_class_above_may_implement_the_method() {
    // given: `Q` declares no method; each program but the last was compiled with Lombok 1.18.38 and run, and
    // calls the method of `Shape` on a `Q`, which has it from the code in its superclass
    const GETTER: &str = "package a;\n\nimport lombok.Getter;\n\npublic class P { @Getter private double area = 2; }\n";
    const DATA: &str = "package a;\n\n@lombok.Data public class P { private double area = 2; }\n";
    const FLUENT: &str = "package a;\n\nimport lombok.*;\nimport lombok.experimental.Accessors;\n\n\
        @Getter @Accessors(fluent = true, prefix = \"m\") public class P { private double mArea = 2; }\n";
    const WITH_BY: &str = "package a;\n\nimport lombok.experimental.WithBy;\n\n@lombok.AllArgsConstructor public class P { \
        @WithBy private double area; public P() { area = 1; } }\n";
    const BOOLEAN: &str = "package a;\n\n@lombok.Data public class P { private boolean isOpen; }\n";
    const BUILDER: &str = "package a;\n\n@lombok.Builder(toBuilder = true) @lombok.NoArgsConstructor \
        @lombok.AllArgsConstructor public class P { private double area; }\n";
    const DELEGATE: &str = "package a;\n\npublic class P { @lombok.experimental.Delegate private \
        java.util.List<String> all = new java.util.ArrayList<>(); }\n";
    const LOGGER: &str =
        "package a;\n\n@lombok.extern.java.Log public class P { private double area = 2; }\n";
    const Q: &str = "package a;\n\npublic class Q extends P implements Shape {}\n";
    const BUILT: &str = "package a;\n\npublic class Q extends P.PBuilder implements Shape {}\n";
    const LOCAL: &str = "package a;\n\npublic class P { void f() { @lombok.Getter class Q implements Shape { \
        private double area = 2; } } }\n";
    let cases = [
        ("a getter", "double getArea();", GETTER, Q, true),
        ("a setter", "void setArea(double a);", DATA, Q, true),
        ("a prefix left out", "double area();", FLUENT, Q, true),
        (
            "a changer",
            "P withAreaBy(java.util.function.DoubleUnaryOperator f);",
            WITH_BY,
            Q,
            true,
        ),
        (
            "a field named like its getter",
            "boolean isOpen();",
            BOOLEAN,
            Q,
            true,
        ),
        ("of every object", "String toString();", DATA, Q, true),
        ("a builder's", "Object toBuilder();", BUILDER, Q, true),
        ("a delegate's", "int size();", DELEGATE, Q, true),
        (
            "in a builder no file declares",
            "P build();",
            BUILDER,
            BUILT,
            true,
        ),
        ("in a local class", "double getArea();", LOCAL, "", true),
        // and what the code above cannot be
        ("another name", "double getWidth();", GETTER, Q, false),
        (
            "too many arguments",
            "double getArea(int a, int b);",
            DATA,
            Q,
            false,
        ),
        ("no method added", "double getArea();", LOGGER, Q, false),
    ];
    // when
    let mut unlike = Vec::new();
    for (what, method, above, below, withheld) in cases {
        let shape = format!("package a;\n\npublic interface Shape {{ {method} }}\n");
        let name = method
            .split('(')
            .next()
            .and_then(|m| m.split(' ').next_back());
        let files = [
            ("a/P.java", above),
            ("a/Q.java", below),
            ("a/Shape.java", &shape),
        ];
        let answer = impls(&mut view(&files), "a/Shape.java", name.unwrap_or(method));
        let expected = if withheld {
            Says::Withheld(1)
        } else {
            Says::Beside(1)
        };
        if generated(&answer) != expected {
            unlike.push(format!("{what}: {:?}", generated(&answer)));
        }
    }

    // then
    assert_eq!(unlike, Vec::<String>::new());
}

/// A logger's field that is not static has an accessor like any other, though no file writes the field (each compiled with
/// Lombok 1.18.38): `Q` has the method of `Shape` from `P`.
#[test]
fn should_withhold_complete_when_a_logger_s_accessor_in_a_class_above_may_implement_the_method() {
    // given: the method, what is on `P`, the settings, and whether `P` may have it
    let own = "lombok.log.fieldIsStatic = false\n";
    let named = "lombok.log.fieldIsStatic = false\nlombok.log.fieldName = audit\n";
    let fluent = "@Log @Getter @Accessors(fluent = true)";
    let cases = [
        ("getLog", "@Log @Getter", own, true),
        ("getLog", "@Log @Data", own, true),
        ("log", fluent, own, true),
        ("getAudit", "@Log @Getter", named, true),
        ("audit", fluent, named, true),
        // `P` may hold any member of a builder's too, and its logger is one more
        ("getAudit", "@Log @Getter @Builder", named, true),
        // the settings may name it in a file that is not read
        ("getAudit", "@Log @Getter", "import other.config\n", true),
        ("getAudit", "@Log", "import other.config\n", false),
        // no accessor, no logger, another name
        ("getLog", "@Log", own, false),
        ("getLog", "@Getter", own, false),
        ("getAudit", "@Log @Getter", own, false),
    ];
    let mut unlike = Vec::new();
    for (name, on, settings, withheld) in cases {
        let shape = format!("package a;\n\npublic interface Shape {{ Object {name}(); }}\n");
        let above = format!(
            "package a;\n\nimport lombok.*;\nimport lombok.experimental.Accessors;\nimport lombok.extern.java.Log;\n\n\
             {on} public abstract class P {{ int x; }}\n"
        );
        let files = [
            ("a/P.java", above.as_str()),
            (
                "a/Q.java",
                "package a;\n\npublic abstract class Q extends P implements Shape {}\n",
            ),
            ("a/Shape.java", &shape),
            ("lombok.config", settings),
        ];
        // when
        let answer = impls(&mut view(&files), "a/Shape.java", name);
        let expected = if withheld {
            Says::Withheld(1)
        } else {
            Says::Beside(1)
        };
        if generated(&answer) != expected {
            unlike.push(format!("{name}, {on}: {:?}", generated(&answer)));
        }
    }
    // then
    assert_eq!(unlike, Vec::<String>::new());
}

#[test]
fn should_count_a_kotlin_file_when_it_names_a_processor_by_an_alias() {
    // given: programs that kapt ran (Dagger 2.52, Micronaut 4.7): `DaggerC` calls `provideIt`, and Micronaut's code
    // the methods marked `@PostConstruct`, which nothing in the sources does
    const ENGINE: &str = "package a;\npublic class Engine {}\n";
    const DEP: &str = "package a;\npublic interface Dep { Engine provideIt(); }\n";
    const COMPONENT: &str = "package k\n\n@Comp(dependencies = [a.Dep::class])\ninterface C { fun engine(): a.Engine }\n";
    const COMP: &str = "package k\n\ntypealias Comp = dagger.Component\n";
    const PART: &str = "package k\n\ntypealias Part = dagger.Component\n";
    const COMP_OF_PART: &str = "package k\n\ntypealias Comp = Part\n";
    const LIST: &str = "package k\n\ntypealias Comp = kotlin.collections.List<Int>\n";
    const LIFE: &str =
        "package a;\npublic class Life { @jakarta.annotation.PostConstruct void warmUp() {} }\n";
    const JAVAX: &str =
        "package a\n\nimport javax.inject.Singleton\n\n@Singleton\nclass Car : Life()\n";
    const JAKARTA: &str =
        "package a\n\nimport jakarta.inject.Singleton\n\n@Singleton\nclass Car : Life()\n";
    const ONE: &str = "package k\n\ntypealias One = jakarta.inject.Singleton\n";
    const ALIASED: &str = "package a\n\n@k.One\nclass Car : Life()\n";
    const OWN: &str = "package a;\n\n@jakarta.inject.Singleton\npublic @interface Service {}\n";
    const OF_OWN: &str = "package k\n\ntypealias One = a.Service\n";
    // when
    let unlike = unlike(
        &[
            (
                &[
                    ("a/Dep.java", DEP),
                    ("a/Engine.java", ENGINE),
                    ("k/C.kt", COMPONENT),
                    ("k/T.kt", COMP),
                ],
                "a/Dep.java",
                "provideIt",
                Says::Withheld(2),
            ),
            (
                &[
                    ("a/Dep.java", DEP),
                    ("a/Engine.java", ENGINE),
                    ("k/A.kt", COMP_OF_PART),
                    ("k/C.kt", COMPONENT),
                    ("k/T.kt", PART),
                ],
                "a/Dep.java",
                "provideIt",
                Says::Withheld(3),
            ),
            (
                &[
                    ("a/Dep.java", DEP),
                    ("a/Engine.java", ENGINE),
                    ("k/C.kt", COMPONENT),
                    ("k/T.kt", LIST),
                ],
                "a/Dep.java",
                "provideIt",
                Says::Nothing,
            ),
            (
                &[("a/Car.kt", JAVAX), ("a/Life.java", LIFE)],
                "a/Life.java",
                "warmUp",
                Says::Withheld(1),
            ),
            (
                &[("a/Car.kt", JAKARTA), ("a/Life.java", LIFE)],
                "a/Life.java",
                "warmUp",
                Says::Withheld(1),
            ),
            (
                &[
                    ("a/Car.kt", ALIASED),
                    ("a/Life.java", LIFE),
                    ("k/T.kt", ONE),
                ],
                "a/Life.java",
                "warmUp",
                Says::Withheld(2),
            ),
            (
                &[
                    ("a/Car.kt", ALIASED),
                    ("a/Life.java", LIFE),
                    ("a/Service.java", OWN),
                    ("k/T.kt", OF_OWN),
                ],
                "a/Life.java",
                "warmUp",
                Says::Withheld(3),
            ),
        ],
        refs,
    );

    // then
    assert_eq!(unlike, Vec::<String>::new());
}

#[test]
fn should_follow_a_type_when_its_name_is_not_one_that_other_languages_files_hold_whole() {
    // given: MapStruct 1.6.3 writes `engine.getPower()` for the first, compiled and run; it reads a public field as it
    // does a getter (its documentation). The field is asked for, since the files of another language withhold
    // `complete` from a method of these names by themselves
    const MAPPER_OF: &str = "package m;\n\nimport org.mapstruct.Mapper;\n\n@Mapper public interface M { Out map(k.Höhe g); }\n";
    const OUT: &str = "package m;\npublic class Out { public In e; }\n";
    const IN: &str = "package m;\npublic class In { public int power; }\n";
    const HEIGHT: &str = "package k\n\nclass Höhe { val e: a.Engine = a.Engine() }\n";
    const POWER: &str = "package a;\npublic class Engine { public int size; public int getPower() { return 7; } }\n";
    // the other way: the Kotlin file uses the processor, and the Java type has the name
    const KOTLIN_MAPPER: &str = "package k\n\nimport org.mapstruct.Mapper\n\n@Mapper interface M { fun map(g: a.Höhe): a.Out }\n";
    const JAVA_HEIGHT: &str =
        "package a;\npublic class Höhe { public int size; public int getPower() { return 7; } }\n";
    const DOLLAR_MAPPER: &str = "package k\n\nimport org.mapstruct.Mapper\n\n@Mapper interface M { fun map(g: a.`A$B`): a.Out }\n";
    const BARE_MAPPER: &str = "package k\n\nimport org.mapstruct.Mapper\n\n@Mapper interface M { fun map(g: a.`$`): a.Out }\n";
    const HIGH_MAPPER: &str = "package k\n\nimport org.mapstruct.Mapper\n\n@Mapper interface M { fun map(g: a.高): a.Out }\n";
    const HIGH: &str =
        "package a;\npublic class 高 { public int size; public int getPower() { return 7; } }\n";
    const ESCAPED_MAPPER: &str = "package g\n\nimport org.mapstruct.Mapper\n\n@Mapper interface M { a.Out map(a.H\\u00f6he g) }\n";
    const OTHER: &str = "package k\n\nclass Other { val e: a.Engine = a.Engine() }\n";
    const CARRIER: &str = "package a;\n\n@org.mapstruct.Mapper public @interface Höhe {}\n";
    const CARRIED: &str = "package k\n\n@a.Höhe interface M { fun map(g: a.Engine): a.Out }\n";
    const KOTLIN_ESCAPE: &str = "package k\n\nimport org.mapstruct.Mapper\n\n@Mapper interface M { fun map(g: a.Out): a.Out\n val s: String get() = \"H\\u00f6he\" }\n";
    const BARE: &str =
        "package a;\npublic class $ { public int size; public int getPower() { return 7; } }\n";
    // a Groovy script's class has its file's name
    const SCRIPT: &str = "package a\n\nEngine getE() { new Engine() }\n";
    const MAPPER_OF_SCRIPT: &str = "package m;\n\nimport org.mapstruct.Mapper;\n\n@Mapper public interface M { Out map(a.Höhe g); }\n";
    const DOLLAR: &str =
        "package a;\npublic class A$B { public int size; public int getPower() { return 7; } }\n";
    // when
    let unlike = unlike(
        &[
            (
                &[
                    ("a/Engine.java", POWER),
                    ("k/All.kt", HEIGHT),
                    ("m/In.java", IN),
                    ("m/M.java", MAPPER_OF),
                    ("m/Out.java", OUT),
                ],
                "a/Engine.java",
                "size",
                Says::Withheld(1),
            ),
            (
                &[("a/Höhe.java", JAVA_HEIGHT), ("k/M.kt", KOTLIN_MAPPER)],
                "a/Höhe.java",
                "size",
                Says::Withheld(1),
            ),
            (
                &[("a/A$B.java", DOLLAR), ("k/M.kt", DOLLAR_MAPPER)],
                "a/A$B.java",
                "size",
                Says::Withheld(1),
            ),
            // another file, which holds no such name, is not come to
            (
                &[
                    ("a/Engine.java", POWER),
                    ("k/Other.kt", OTHER),
                    ("m/In.java", IN),
                    ("m/M.java", MAPPER_OF),
                    ("m/Out.java", OUT),
                ],
                "a/Engine.java",
                "size",
                Says::Beside(1),
            ),
            // the project's own annotation that carries the processor's, so its file uses it too
            (
                &[
                    ("a/Höhe.java", CARRIER),
                    ("a/Engine.java", POWER),
                    ("k/M.kt", CARRIED),
                ],
                "a/Engine.java",
                "size",
                Says::Withheld(2),
            ),
            (
                &[("a/Höhe.java", JAVA_HEIGHT), ("k/M.kt", KOTLIN_ESCAPE)],
                "a/Höhe.java",
                "size",
                Says::Beside(1),
            ),
            // a name with no part, and a file that holds none of its kind
            (
                &[("a/$.java", BARE), ("k/M.kt", BARE_MAPPER)],
                "a/$.java",
                "size",
                Says::Withheld(1),
            ),
            (
                &[("a/$.java", BARE), ("k/M.kt", DOLLAR_MAPPER)],
                "a/$.java",
                "size",
                Says::Beside(1),
            ),
            // the character written as an escape, which Groovy reads in a name and Kotlin does not
            (
                &[("a/Höhe.java", JAVA_HEIGHT), ("g/M.groovy", ESCAPED_MAPPER)],
                "a/Höhe.java",
                "size",
                Says::Withheld(1),
            ),
            (
                &[("a/$.java", BARE), ("k/M.kt", KOTLIN_MAPPER)],
                "a/$.java",
                "size",
                Says::Beside(1),
            ),
            (
                &[("a/高.java", HIGH), ("k/M.kt", HIGH_MAPPER)],
                "a/高.java",
                "size",
                Says::Withheld(1),
            ),
            (
                &[("a/高.java", HIGH), ("k/M.kt", BARE_MAPPER)],
                "a/高.java",
                "size",
                Says::Beside(1),
            ),
            (
                &[("a/Höhe.java", JAVA_HEIGHT), ("k/M.kt", BARE_MAPPER)],
                "a/Höhe.java",
                "size",
                Says::Beside(1),
            ),
            (
                &[
                    ("a/Engine.java", POWER),
                    ("a/Höhe.groovy", SCRIPT),
                    ("m/In.java", IN),
                    ("m/M.java", MAPPER_OF_SCRIPT),
                    ("m/Out.java", OUT),
                ],
                "a/Engine.java",
                "size",
                Says::Withheld(1),
            ),
        ],
        refs,
    );

    // then
    assert_eq!(unlike, Vec::<String>::new());
}

#[test]
fn should_reach_what_a_row_s_type_holds_when_a_dao_returns_it() {
    // given: Room 2.6.1 writes `case "FAST": return Kind.FAST;`, the only use of the constant
    const DAO: &str = "package a;\n\nimport androidx.room.Dao;\nimport androidx.room.Query;\n\n\
        @Dao public interface PetDao { @Query(\"SELECT kind FROM Pet\") java.util.List<Row> rows(); }\n";
    const ROW: &str = "package a;\npublic class Row { public Kind kind; }\n";
    const KIND: &str = "package a;\npublic enum Kind { FAST, SLOW }\n";
    const FILES: &[(&str, &str)] = &[
        ("a/Kind.java", KIND),
        ("a/PetDao.java", DAO),
        ("a/Row.java", ROW),
    ];
    // when
    let unlike = unlike(&[(FILES, "a/Kind.java", "FAST", Says::Withheld(1))], refs);

    // then
    assert_eq!(unlike, Vec::<String>::new());
}

#[test]
fn should_withhold_complete_when_a_type_above_uses_a_processor() {
    // given: an annotation may be inherited. Micronaut 4.7 calls `new Life(Dep)` and JMH's harness extends `Sub`, both
    // compiled and run; what Lombok puts into `Point` calls the `getX` that `Far` overrides
    const SVC: &str = "package a;\n@jakarta.inject.Singleton @java.lang.annotation.Inherited public @interface Svc {}\n";
    const BASE: &str = "package a;\n@Svc abstract class Base {}\n";
    const LIFE: &str = "package a;\nclass Life extends Base { int near; void warm() {} }\n";
    const DEP: &str = "package a;\nclass Low extends Life { Dep dep; }\n";
    const OF_LOW: &str = "package a;\nclass Dep { void used() {} }\n";
    const STATE: &str = "package a;\n@org.openjdk.jmh.annotations.State(org.openjdk.jmh.annotations.Scope.Thread) public abstract class Runs { @org.openjdk.jmh.annotations.Benchmark public void run() {} }\n";
    const SUB: &str = "package a;\npublic class Sub extends Runs { public void setUp() {} }\n";
    const POINT: &str = "package a;\n@lombok.Data public class Point { private int x; }\n";
    const FAR: &str = "package a;\npublic class Far extends Point { @Override public int getX() { return 7; } }\n";
    const KOTLIN: &str = "package k\n\nopen class Mid : a.Base()\n";
    const BELOW_KOTLIN: &str = "package a;\nclass Late extends k.Mid { void warm() {} }\n";
    const PUBLIC_BASE: &str = "package a;\n@Svc public abstract class Base {}\n";
    const KOTLIN_BASE: &str =
        "package k\n\n@io.micronaut.context.annotation.Prototype open class Mid\n";
    const ODD_BASE: &str =
        "package k\n\n@io.micronaut.context.annotation.Prototype open class 高\n";
    const BELOW_ODD: &str = "package a;\nclass Late extends k.高 { void warm() {} }\n";
    // when
    let unlike = unlike(
        &[
            (
                &[
                    ("a/Base.java", BASE),
                    ("a/Life.java", LIFE),
                    ("a/Svc.java", SVC),
                ],
                "a/Life.java",
                "warm",
                Says::Withheld(2),
            ),
            (
                &[
                    ("a/Base.java", BASE),
                    ("a/Life.java", LIFE),
                    ("a/Svc.java", SVC),
                ],
                "a/Life.java",
                "near",
                Says::Withheld(2),
            ),
            (
                &[
                    ("a/Base.java", BASE),
                    ("a/Life.java", LIFE),
                    ("a/Svc.java", SVC),
                ],
                "a/Life.java",
                "Life",
                Says::Withheld(2),
            ),
            // the types that such a file names, however far below
            (
                &[
                    ("a/Base.java", BASE),
                    ("a/Dep.java", OF_LOW),
                    ("a/Life.java", LIFE),
                    ("a/Low.java", DEP),
                    ("a/Svc.java", SVC),
                ],
                "a/Dep.java",
                "used",
                Says::Withheld(2),
            ),
            (
                &[("a/Runs.java", STATE), ("a/Sub.java", SUB)],
                "a/Sub.java",
                "Sub",
                Says::Withheld(1),
            ),
            (
                &[("a/Runs.java", STATE), ("a/Sub.java", SUB)],
                "a/Sub.java",
                "setUp",
                Says::Withheld(1),
            ),
            (
                &[("a/Far.java", FAR), ("a/Point.java", POINT)],
                "a/Far.java",
                "getX",
                // Lombok's file withholds it by itself: what it adds to `Point` is not known
                Says::WithheldAnyway(1),
            ),
            // through a class of another language, or from one
            (
                &[
                    ("a/Base.java", PUBLIC_BASE),
                    ("a/Late.java", BELOW_KOTLIN),
                    ("a/Svc.java", SVC),
                    ("k/Mid.kt", KOTLIN),
                ],
                "a/Late.java",
                "Late",
                Says::Withheld(2),
            ),
            (
                &[("a/Late.java", BELOW_KOTLIN), ("k/Mid.kt", KOTLIN_BASE)],
                "a/Late.java",
                "Late",
                Says::Withheld(1),
            ),
            (
                &[("a/Late.java", BELOW_ODD), ("k/Mid.kt", ODD_BASE)],
                "a/Late.java",
                "Late",
                Says::Withheld(1),
            ),
            // no type above uses one
            (
                &[("a/Dep.java", OF_LOW), ("a/Svc.java", SVC)],
                "a/Dep.java",
                "used",
                Says::Beside(1),
            ),
        ],
        refs,
    );

    // then
    assert_eq!(unlike, Vec::<String>::new());
}

#[test]
fn should_say_generated_code_beside_when_a_type_above_passes_no_annotation_on() {
    // given: a type says something of one below it only by an annotation that is `@Inherited`, and by those on or in
    // the type itself
    const BEAN: &str = "package a;\n@jakarta.inject.Singleton class Base {}\n";
    const ENTITY: &str = "package a;\n@javax.persistence.Entity class Base {}\n";
    const LOMBOK: &str = "package a;\n@lombok.Getter class Base { int x; }\n";
    const LIFE: &str = "package a;\nclass Life extends Base { int near; void warm() {} }\n";
    const SVC: &str = "package a;\n@jakarta.inject.Singleton public @interface Svc {}\n";
    const BY_SVC: &str = "package a;\n@Svc class Base {}\n";
    const INHERITED: &str =
        "package a;\n@Svc @java.lang.annotation.Inherited public @interface Two {}\n";
    const CARRIES: &str = "package a;\n@Two public @interface Three {}\n";
    const BY_THREE: &str = "package a;\n@Three class Base {}\n";
    const BENCH: &str = "package a;\nimport org.openjdk.jmh.annotations.*;\npublic abstract class Bench { @Benchmark public void run() {} static class Base {} }\n";
    const SUB: &str = "package a;\npublic class Sub extends Bench {}\n";
    const KOTLIN: &str = "package k\n\n@javax.inject.Singleton open class Mid\n";
    const LATE: &str = "package a;\nclass Late extends k.Mid { void warm() {} }\n";
    const KOTLIN_SVC: &str = "package k\n\n@java.lang.annotation.Inherited @javax.inject.Singleton annotation class Svc\n";
    const BY_KOTLIN: &str = "package a;\n@k.Svc class Base {}\n";
    // when
    let unlike = unlike(
        &[
            (
                &[("a/Base.java", BEAN), ("a/Life.java", LIFE)],
                "a/Life.java",
                "warm",
                Says::Beside(1),
            ),
            (
                &[("a/Base.java", ENTITY), ("a/Life.java", LIFE)],
                "a/Life.java",
                "near",
                Says::Beside(1),
            ),
            (
                &[("a/Base.java", LOMBOK), ("a/Life.java", LIFE)],
                "a/Life.java",
                "near",
                Says::Beside(1),
            ),
            (
                &[
                    ("a/Base.java", BY_SVC),
                    ("a/Life.java", LIFE),
                    ("a/Svc.java", SVC),
                ],
                "a/Life.java",
                "warm",
                Says::Beside(2),
            ),
            (
                &[("a/Late.java", LATE), ("k/Mid.kt", KOTLIN)],
                "a/Late.java",
                "Late",
                Says::Beside(1),
            ),
            // `Base` of another class than the benchmark's own
            (
                &[("a/Bench.java", BENCH), ("a/Life.java", LIFE)],
                "a/Life.java",
                "Life",
                Says::Nothing,
            ),
            // and these do: an annotation above that is inherited, a harness's, one that another language declares
            (
                &[
                    ("a/Base.java", BY_THREE),
                    ("a/Life.java", LIFE),
                    ("a/Svc.java", SVC),
                    ("a/Three.java", CARRIES),
                    ("a/Two.java", INHERITED),
                ],
                "a/Life.java",
                "warm",
                Says::Withheld(4),
            ),
            (
                &[("a/Bench.java", BENCH), ("a/Sub.java", SUB)],
                "a/Sub.java",
                "Sub",
                Says::Withheld(1),
            ),
            (
                &[
                    ("a/Base.java", BY_KOTLIN),
                    ("a/Life.java", LIFE),
                    ("k/Svc.kt", KOTLIN_SVC),
                ],
                "a/Life.java",
                "warm",
                Says::Withheld(2),
            ),
        ],
        refs,
    );

    // then
    assert_eq!(unlike, Vec::<String>::new());
}

#[test]
fn should_withhold_complete_when_a_class_above_is_none_the_view_declares() {
    // given: Lombok 1.18.38's `P$Maker.build()` and MapStruct 1.6.3's `PImpl.map` are the only bodies of the
    // interface's method, each compiled and run
    const SHAPE: &str = "package a;\npublic interface Shape { P build(); }\n";
    const MAKER: &str = "package a;\n@lombok.Builder(builderClassName = \"Maker\") public class P { double area; }\n";
    const OF_MAKER: &str = "package a;\npublic class Q extends P.Maker implements Shape {}\n";
    const IMPORTED: &str =
        "package b;\nimport a.P.Maker;\npublic class Q extends Maker implements a.Shape {}\n";
    const P2: &str = "package a;\npublic class P2 extends P {}\n";
    const INHERITED: &str = "package a;\npublic class Q extends P2.Maker implements Shape {}\n";
    const MAPPER_P: &str =
        "package a;\n@org.mapstruct.Mapper public interface P { Out map(In i); }\n";
    const MAPS: &str = "package a;\npublic interface Shape { Out map(In i); }\n";
    const OF_IMPL: &str = "package a;\npublic class Q extends PImpl implements Shape {}\n";
    // a class of the name in another package is not this one
    const OTHER_IMPL: &str = "package z;\npublic class PImpl {}\n";
    // nor when an on-demand import has it: the package's, which is generated, comes first
    const ON_DEMAND: &str =
        "package a;\nimport z.*;\npublic class Q extends PImpl implements Shape {}\n";
    const LOW: &str = "package a;\npublic class Low extends Mid implements Shape {}\n";
    const MID: &str = "package a;\npublic class Mid extends PImpl {}\n";
    const LOCAL: &str =
        "package a;\nclass Uses { void go() { class Q extends PImpl implements Shape {} } }\n";
    // the JDK's, by its import
    const OF_JDK: &str = "package a;\nimport java.util.ArrayList;\npublic class Q extends ArrayList implements Shape { public Out map(In i) { return null; } }\n";
    const OWN: &str = "package a;\npublic class Q extends Near implements Shape { public Out map(In i) { return null; } }\n";
    const NEAR: &str = "package a;\npublic class Near {}\n";
    const FAR_MAPPER: &str = "package m;\n@org.mapstruct.Mapper public interface M { }\n";
    // when
    let unlike = unlike(
        &[
            // the build's source layout names the class, and is no proof that it is the one
            (
                &[
                    ("m/src/main/java/a/Near.java", NEAR),
                    ("m/src/main/java/a/P.java", MAPPER_P),
                    ("m/src/main/java/a/Shape.java", MAPS),
                    ("m/src/test/java/a/Q.java", OWN),
                ],
                "m/src/main/java/a/Shape.java",
                "map",
                Says::Withheld(1),
            ),
            // with no processor in the view nothing is generated
            (
                &[("a/Q.java", OF_IMPL), ("a/Shape.java", MAPS)],
                "a/Shape.java",
                "map",
                Says::Nothing,
            ),
            (
                &[
                    ("a/P.java", MAKER),
                    ("a/Q.java", OF_MAKER),
                    ("a/Shape.java", SHAPE),
                ],
                "a/Shape.java",
                "build",
                Says::Withheld(1),
            ),
            (
                &[
                    ("a/P.java", MAKER),
                    ("a/Shape.java", SHAPE),
                    ("b/Q.java", IMPORTED),
                ],
                "a/Shape.java",
                "build",
                Says::Withheld(1),
            ),
            (
                &[
                    ("a/P.java", MAKER),
                    ("a/P2.java", P2),
                    ("a/Q.java", INHERITED),
                    ("a/Shape.java", SHAPE),
                ],
                "a/Shape.java",
                "build",
                Says::Withheld(1),
            ),
            (
                &[
                    ("a/P.java", MAPPER_P),
                    ("a/Q.java", OF_IMPL),
                    ("a/Shape.java", MAPS),
                ],
                "a/Shape.java",
                "map",
                Says::Withheld(1),
            ),
            (
                &[
                    ("a/P.java", MAPPER_P),
                    ("a/Q.java", OF_IMPL),
                    ("a/Shape.java", MAPS),
                    ("z/PImpl.java", OTHER_IMPL),
                ],
                "a/Shape.java",
                "map",
                Says::Withheld(1),
            ),
            (
                &[
                    ("a/P.java", MAPPER_P),
                    ("a/Q.java", ON_DEMAND),
                    ("a/Shape.java", MAPS),
                    ("z/PImpl.java", OTHER_IMPL),
                ],
                "a/Shape.java",
                "map",
                Says::Withheld(1),
            ),
            (
                &[
                    ("a/Low.java", LOW),
                    ("a/Mid.java", MID),
                    ("a/P.java", MAPPER_P),
                    ("a/Shape.java", MAPS),
                ],
                "a/Shape.java",
                "map",
                Says::Withheld(1),
            ),
            (
                &[
                    ("a/P.java", MAPPER_P),
                    ("a/Shape.java", MAPS),
                    ("a/Uses.java", LOCAL),
                ],
                "a/Shape.java",
                "map",
                Says::Withheld(1),
            ),
            (
                &[
                    ("a/Q.java", OF_JDK),
                    ("a/Shape.java", MAPS),
                    ("m/M.java", FAR_MAPPER),
                ],
                "a/Shape.java",
                "map",
                Says::Beside(1),
            ),
            (
                &[
                    ("a/Near.java", NEAR),
                    ("a/Q.java", OWN),
                    ("a/Shape.java", MAPS),
                    ("m/M.java", FAR_MAPPER),
                ],
                "a/Shape.java",
                "map",
                Says::Beside(1),
            ),
        ],
        impls,
    );

    // then
    assert_eq!(unlike, Vec::<String>::new());
}

#[test]
fn should_not_be_complete_when_only_a_generated_class_above_calls_the_method() {
    // given: compiled with Lombok 1.18.38 and run, `new Q().area(3)` runs `Q.self`: javac with Lombok writes
    // `invokevirtual self` into `P$PBuilder.area`, and no file of the view calls it.
    // The class above is in no table, so the answer has `ImplicitUses`, with a processor in the view or without
    const P: &str =
        "package a;\n@lombok.experimental.SuperBuilder public class P { public double area; }\n";
    const Q: &str = "package a;\npublic class Q extends P.PBuilder<P, Q> { @Override protected Q self() { return this; } \
        @Override public P build() { return new P(this); } static void near() {} }\n";
    const MAIN: &str = "package a;\npublic class Main { public static void main(String[] x) { new Q().area(3); } }\n";
    const LOW: &str = "package a;\npublic class Low extends Q { void hook() {} }\n";
    const PLAIN: &str = "package a;\npublic class Plain { void hook() {} }\n";
    // when
    let unlike = unlike(
        &[
            (
                &[("a/Main.java", MAIN), ("a/P.java", P), ("a/Q.java", Q)],
                "a/Q.java",
                "self",
                Says::Incomplete,
            ),
            // however far above
            (
                &[("a/Low.java", LOW), ("a/P.java", P), ("a/Q.java", Q)],
                "a/Low.java",
                "hook",
                Says::Incomplete,
            ),
            // no object is behind a static method, and no class is above this one
            (
                &[("a/P.java", P), ("a/Q.java", Q)],
                "a/Q.java",
                "near",
                Says::Beside(1),
            ),
            (
                &[("a/P.java", P), ("a/Plain.java", PLAIN)],
                "a/Plain.java",
                "hook",
                Says::Beside(1),
            ),
            (&[("a/Q.java", Q)], "a/Q.java", "self", Says::Incomplete),
        ],
        refs,
    );

    // then
    assert_eq!(unlike, Vec::<String>::new());
}

#[test]
fn should_withhold_complete_when_a_kotlin_alias_of_inherited_passes_an_annotation_on() {
    // given: kotlinc 2.0.21 writes `java.lang.annotation.Inherited` into `Svc.class` for the alias, compiled; Micronaut
    // 4.7 calls `new Life(Dep)` below a class with such an annotation, run with `@Inherited` written plainly
    const BASE: &str = "package a;\n@k.Svc abstract class Base {}\n";
    const LIFE: &str = "package a;\nclass Life extends Base { Life(Dep d) {} int near; }\n";
    const SVC: &str = "package k\n\n@jakarta.inject.Singleton @Inh annotation class Svc\n";
    const ALIAS: &str = "package k\n\ntypealias Inh = java.lang.annotation.Inherited\n";
    const OF_IT: &str = "package k\n\ntypealias Inh = Far\n";
    const FAR: &str = "package k\n\ntypealias Far = java.lang.annotation.Inherited\n";
    const ODD_SVC: &str = "package k\n\n@jakarta.inject.Singleton @高 annotation class Svc\n";
    const ODD: &str = "package k\n\ntypealias 高 = java.lang.annotation.Inherited\n";
    const ANOTHER: &str = "package k\n\ntypealias Inh = java.lang.annotation.Documented\n";
    const OF_ODD: &str = "package k\n\ntypealias Inh = 高\n";
    const NOTE: &str = "package k\n\n@java.lang.annotation.Inherited annotation class Note\n";
    const NOTED: &str = "package k\n\n@jakarta.inject.Singleton @Note annotation class Svc\n";
    // carries one of Java's that is passed on
    const JAVA_SVC: &str = "package a;\n@jakarta.inject.Singleton @java.lang.annotation.Inherited public @interface One {}\n";
    const OF_JAVA: &str = "package k\n\n@a.One annotation class Svc\n";
    // when
    let unlike = unlike(
        &[
            (
                &[
                    ("a/Base.java", BASE),
                    ("a/Life.java", LIFE),
                    ("k/Svc.kt", SVC),
                    ("k/T.kt", ALIAS),
                ],
                "a/Life.java",
                "Life(",
                Says::Withheld(2),
            ),
            (
                &[
                    ("a/Base.java", BASE),
                    ("a/Life.java", LIFE),
                    ("k/Z.kt", FAR),
                    ("k/Svc.kt", SVC),
                    ("k/T.kt", OF_IT),
                ],
                "a/Life.java",
                "near",
                Says::Withheld(2),
            ),
            (
                &[
                    ("a/Base.java", BASE),
                    ("a/Life.java", LIFE),
                    ("k/Svc.kt", ODD_SVC),
                    ("k/T.kt", ODD),
                ],
                "a/Life.java",
                "near",
                // the alias may be the annotation type that its file names
                Says::Withheld(3),
            ),
            (
                &[
                    ("a/Base.java", BASE),
                    ("a/Life.java", LIFE),
                    ("k/Svc.kt", SVC),
                    ("k/T.kt", OF_ODD),
                    ("k/Z.kt", ODD),
                ],
                "a/Life.java",
                "near",
                Says::Withheld(2),
            ),
            (
                &[
                    ("a/Base.java", BASE),
                    ("a/Life.java", LIFE),
                    ("a/One.java", JAVA_SVC),
                    ("k/Svc.kt", OF_JAVA),
                ],
                "a/Life.java",
                "near",
                Says::Withheld(3),
            ),
            // an annotation that is inherited is no other name for `Inherited`
            (
                &[
                    ("a/Base.java", BASE),
                    ("a/Life.java", LIFE),
                    ("k/Note.kt", NOTE),
                    ("k/Svc.kt", NOTED),
                ],
                "a/Life.java",
                "near",
                Says::Beside(2),
            ),
            // of another annotation, or in a file that the annotation does not name
            (
                &[
                    ("a/Base.java", BASE),
                    ("a/Life.java", LIFE),
                    ("k/Svc.kt", SVC),
                    ("k/T.kt", ANOTHER),
                ],
                "a/Life.java",
                "near",
                Says::Beside(2),
            ),
            (
                &[
                    ("a/Base.java", BASE),
                    ("a/Life.java", LIFE),
                    ("k/Svc.kt", SVC),
                    ("k/T.kt", ODD),
                ],
                "a/Life.java",
                "near",
                Says::Beside(2),
            ),
        ],
        refs,
    );

    // then
    assert_eq!(unlike, Vec::<String>::new());
}

#[test]
fn should_withhold_complete_when_an_accessor_s_field_is_not_ascii() {
    // given: Lombok 1.18.38 gives `getÖlstand()` and `getЦена()`, each compiled and run
    const OIL: &str = "package a;\npublic class P { @lombok.Getter private int ölstand; }\n";
    const PRICE: &str = "package a;\n@lombok.Data public class P { private int цена; }\n";
    const SHAPE: &str =
        "package a;\npublic interface Shape { int getÖlstand(); int getЦена(); int other(); }\n";
    const Q: &str = "package a;\npublic class Q extends P implements Shape {}\n";
    const PLAIN: &str = "package a;\npublic class P { @lombok.Getter private int level; }\n";
    // when
    let unlike = unlike(
        &[
            (
                &[("a/P.java", OIL), ("a/Q.java", Q), ("a/Shape.java", SHAPE)],
                "a/Shape.java",
                "getÖlstand",
                Says::Withheld(1),
            ),
            (
                &[
                    ("a/P.java", PRICE),
                    ("a/Q.java", Q),
                    ("a/Shape.java", SHAPE),
                ],
                "a/Shape.java",
                "getЦена",
                Says::Withheld(1),
            ),
            (
                &[
                    ("a/P.java", PLAIN),
                    ("a/Q.java", Q),
                    ("a/Shape.java", SHAPE),
                ],
                "a/Shape.java",
                "other",
                Says::Beside(1),
            ),
        ],
        impls,
    );

    // then
    assert_eq!(unlike, Vec::<String>::new());
}

#[test]
fn should_see_an_annotation_when_its_qualified_name_has_blanks_or_comments_in_it() {
    // given: `@lombok. Getter` and `@lombok/**/.Getter` were compiled and run with Lombok 1.18.38
    const SHAPE: &str = "package a;\npublic interface Shape { double getArea(); }\n";
    const Q: &str = "package a;\npublic class Q extends P implements Shape {}\n";
    const LIFE: &str = "package b;\n@a.Svc public class Life { void warm() {} }\n";
    const RES: &str = "package a;\npublic class Res { public void close() {} }\n";
    let mut found = Vec::new();
    for name in [
        "lombok. Getter",
        "lombok .Getter",
        "lombok.\nGetter",
        "lombok/**/.Getter",
        "lombok . // x.y\n Getter",
    ] {
        let on_field = format!("package a;\npublic class P {{ @{name} double area; }}\n");
        let on_class = format!("package a;\n@{name} public class P {{ double area; }}\n");
        for p in [on_field, on_class] {
            // when
            let answer = impls(
                &mut view(&[("a/P.java", &p), ("a/Q.java", Q), ("a/Shape.java", SHAPE)]),
                "a/Shape.java",
                "getArea",
            );
            let says = generated(&answer);
            if says != Says::Withheld(1) {
                found.push(format!("{says:?} for {p}"));
            }
        }
    }
    // on a local, which no declaration holds
    for name in [
        "lombok. Cleanup",
        "lombok/* a.b */.Cleanup",
        "lombok\n.\nCleanup",
    ] {
        let uses =
            format!("package b;\nclass Uses {{ void go() {{ @{name} var r = Make.res(); }} }}\n");
        let answer = refs(
            &mut view(&[("a/Res.java", RES), ("b/Uses.java", &uses)]),
            "a/Res.java",
            "close",
        );
        let says = generated(&answer);
        if says != Says::Withheld(1) {
            found.push(format!("{says:?} for {uses}"));
        }
    }

    // and on an annotation type, which then stands for the processor's
    for name in [
        "jakarta. inject.Singleton",
        "jakarta/**/.inject . Singleton",
    ] {
        let svc = format!("package a;\n@{name} public @interface Svc {{}}\n");
        let answer = refs(
            &mut view(&[("a/Svc.java", &svc), ("b/Life.java", LIFE)]),
            "b/Life.java",
            "warm",
        );
        let says = generated(&answer);
        if says != Says::Withheld(2) {
            found.push(format!("{says:?} for {svc}"));
        }
    }

    // then
    assert_eq!(found, Vec::<String>::new());
}

#[test]
fn should_count_an_annotation_when_a_file_of_another_language_declares_it() {
    // given: `@k.Svc class Life` with `@PostConstruct void warmUp()`, which Micronaut 4.7 calls; the annotation in
    // Kotlin and in Groovy, one of Java's that carries it, each compiled and run
    const LIFE: &str = "package a;\n@k.Svc public class Life { @jakarta.annotation.PostConstruct void warmUp() {} }\n";
    const KOTLIN: &str = "package k\n\n@jakarta.inject.Singleton annotation class Svc\n";
    const GROOVY: &str = "package k\n\n@jakarta.inject.Singleton @interface Svc {}\n";
    const TWO: &str = "package a;\n@k.Svc public @interface Two {}\n";
    const BY_TWO: &str = "package a;\n@Two public class Life { void warmUp() {} }\n";
    // Kotlin's of Java's of Kotlin's
    const THREE: &str = "package k\n\n@a.Two annotation class Three\n";
    const BY_THREE: &str = "package a;\n@k.Three public class Life { void warmUp() {} }\n";
    const BASE: &str = "package a;\npublic class Life1 { void warmUp() {} }\n";
    const ODD_ALIAS: &str = "package k\n\ntypealias 高 = jakarta.inject.Singleton\n";
    const OF_ODD_ALIAS: &str = "package k\n\n@高 class K1 : a.Life1()\n";
    const ODD: &str = "package k\n\n@jakarta.inject.Singleton annotation class `-`\n";
    const OF_ODD: &str = "package k\n\n@`-` class K1 : a.Life1()\n";
    const HIGH: &str = "package k\n\n@jakarta.inject.Singleton annotation class 高\n";
    const BY_HIGH: &str = "package a;\n@k.高 public class Life { void warmUp() {} }\n";
    const NONE: &str = "package k\n\nannotation class Svc\n";
    const FAR: &str = "package m;\n@org.mapstruct.Mapper public interface M {}\n";
    // when
    let unlike = unlike(
        &[
            (
                &[("a/Life.java", LIFE), ("k/Svc.kt", KOTLIN)],
                "a/Life.java",
                "warmUp",
                Says::Withheld(2),
            ),
            (
                &[("a/Life.java", LIFE), ("k/Svc.groovy", GROOVY)],
                "a/Life.java",
                "Life",
                Says::Withheld(2),
            ),
            (
                &[
                    ("a/Life.java", BY_TWO),
                    ("a/Two.java", TWO),
                    ("k/Svc.kt", KOTLIN),
                ],
                "a/Life.java",
                "warmUp",
                Says::Withheld(3),
            ),
            (
                &[
                    ("a/Life.java", BY_THREE),
                    ("a/Two.java", TWO),
                    ("k/Svc.kt", KOTLIN),
                    ("k/Three.kt", THREE),
                ],
                "a/Life.java",
                "warmUp",
                Says::Withheld(4),
            ),
            (
                &[
                    ("a/Life1.java", BASE),
                    ("k/A.kt", ODD_ALIAS),
                    ("k/K1.kt", OF_ODD_ALIAS),
                ],
                "a/Life1.java",
                "warmUp",
                Says::Withheld(2),
            ),
            (
                &[("a/Life1.java", BASE), ("k/A.kt", ODD), ("k/K1.kt", OF_ODD)],
                "a/Life1.java",
                "warmUp",
                Says::Withheld(2),
            ),
            (
                &[("a/Life.java", BY_HIGH), ("k/A.kt", HIGH)],
                "a/Life.java",
                "warmUp",
                Says::Withheld(2),
            ),
            (
                &[("a/Life.java", LIFE), ("k/Svc.kt", NONE), ("m/M.java", FAR)],
                "a/Life.java",
                "warmUp",
                Says::Beside(1),
            ),
        ],
        refs,
    );

    // then
    assert_eq!(unlike, Vec::<String>::new());
}

#[test]
fn should_follow_a_kotlin_type_when_its_name_has_no_ascii_letter() {
    // given: kapt with MapStruct 1.6.3 writes `in.power = engine.getPower()`, compiled and run; a public field is read as well
    const POWER: &str = "package a;\npublic class Engine { public int size; public int getPower() { return 7; } }\n";
    let mut found = Vec::new();
    for name in ["高い", "高", "高さ", "Öl", "`-`"] {
        let mapper = format!(
            "package k\n\nimport org.mapstruct.Mapper\n\n@Mapper interface M {{ fun map(g: k.{name}): a.Out }}\n"
        );
        let bean = format!("package k\n\nclass {name} {{ val e: a.Engine = a.Engine() }}\n");
        // when
        let answer = refs(
            &mut view(&[
                ("a/Engine.java", POWER),
                ("k/All.kt", &bean),
                ("k/M.kt", &mapper),
            ]),
            "a/Engine.java",
            "getPower",
        );
        let says = generated(&answer);
        if says != Says::Withheld(1) {
            found.push(format!("{name}: {says:?}"));
        }
    }
    // a type that a processor's class only names, whose file spells the name otherwise or not
    let bean = "package k\n\n@jakarta.inject.Singleton class S(g: k.高)\n";
    let by_name = "package k\n\nopen class 高 : a.Engine()\n";
    let spelled = "package k\n\nclass \\u9ad8 extends a.Engine {}\n";
    for (path, held) in [("k/All.kt", by_name), ("k/All.groovy", spelled)] {
        let answer = refs(
            &mut view(&[("a/Engine.java", POWER), (path, held), ("k/S.kt", bean)]),
            "a/Engine.java",
            "size",
        );
        let says = generated(&answer);
        if says != Says::Withheld(1) {
            found.push(format!("{path}: {says:?}"));
        }
    }
    // named by a Java class, which shares no other word with the file that spells the name
    let spelled = "class \\u9ad8 extends a.Engine {}\n";
    let bean = "@jakarta.inject.Singleton class S { 高 held; }\n";
    let answer = refs(
        &mut view(&[
            ("a/Engine.java", POWER),
            ("All.groovy", spelled),
            ("S.java", bean),
        ]),
        "a/Engine.java",
        "size",
    );
    let says = generated(&answer);
    if says != Says::Withheld(1) {
        found.push(format!("named by Java: {says:?}"));
    }
    // a comment names nothing
    let mapper = "package k\n\nimport org.mapstruct.Mapper\n\n/* für */ @Mapper interface M { fun map(g: a.In): a.Out }\n";
    let bean = "package k\n\n// für\nclass Other { val e: a.Engine = a.Engine() }\n";
    let answer = refs(
        &mut view(&[
            ("a/Engine.java", POWER),
            ("k/All.kt", bean),
            ("k/M.kt", mapper),
        ]),
        "a/Engine.java",
        "getPower",
    );
    if generated(&answer) != Says::Beside(1) {
        found.push(format!("comments: {:?}", generated(&answer)));
    }

    // then
    assert_eq!(found, Vec::<String>::new());
}

/// The logging library, declared by the view itself.
const FACTORY_OF_LOGS: &str = "package org.slf4j;

public class LoggerFactory extends base.Shared {
    public static Logger getLogger(Class<?> type) { return null; }
    public static class Held { public void nested(int at) {} }
}
";
const LOGS: &str = "package org.slf4j;\n\npublic interface Logger {}\n";
const SHARED: &str =
    "package base;\n\npublic class Shared {\n    public static void above(int at) {}\n}\n";
/// javac with Lombok writes `invokestatic org/slf4j/LoggerFactory.getLogger` into it.
const LOGGED_USER: &str =
    "package u;\n\nimport lombok.extern.slf4j.Slf4j;\n\n@Slf4j\npublic class User {}\n";

#[test]
fn should_withhold_complete_when_the_view_declares_a_type_that_lombok_s_code_names() {
    // given: no file of the view writes `LoggerFactory` or `getLogger`, and the compiled `User` calls it
    const FILES: &[(&str, &str)] = &[
        ("base/Shared.java", SHARED),
        ("org/slf4j/Logger.java", LOGS),
        ("org/slf4j/LoggerFactory.java", FACTORY_OF_LOGS),
        ("u/User.java", LOGGED_USER),
    ];
    // the same class in another package, and a method of that name in a type that no such code calls
    const ELSEWHERE: &[(&str, &str)] = &[
        (
            "q/LoggerFactory.java",
            "package q;\n\npublic class LoggerFactory {\n    public static Object getLogger(Class<?> type) { return null; }\n}\n",
        ),
        ("u/User.java", LOGGED_USER),
    ];
    const UNRELATED: &[(&str, &str)] = &[
        ("base/Shared.java", SHARED),
        ("org/slf4j/Logger.java", LOGS),
        ("org/slf4j/LoggerFactory.java", FACTORY_OF_LOGS),
        (
            "q/Other.java",
            "package q;\n\npublic class Other {\n    public static Object getLogger(Class<?> type) { return null; }\n}\n",
        ),
        ("u/User.java", LOGGED_USER),
    ];
    // both: the type is told apart, its members are by simple name
    const BOTH: &[(&str, &str)] = &[
        ("base/Shared.java", SHARED),
        ("org/slf4j/Logger.java", LOGS),
        ("org/slf4j/LoggerFactory.java", FACTORY_OF_LOGS),
        ELSEWHERE[0],
        ("u/User.java", LOGGED_USER),
    ];
    // a feature that names none of them
    const GETTER: &[(&str, &str)] = &[
        ("base/Shared.java", SHARED),
        ("org/slf4j/LoggerFactory.java", FACTORY_OF_LOGS),
        (
            "u/User.java",
            "package u;\n\nimport lombok.Getter;\n\n@Getter\npublic class User {}\n",
        ),
    ];
    const FACTORY: &str = "org/slf4j/LoggerFactory.java";
    // when
    let unlike = unlike(
        &[
            (FILES, FACTORY, "getLogger", Says::Withheld(1)),
            (FILES, FACTORY, "LoggerFactory", Says::Withheld(1)),
            (FILES, FACTORY, "Held", Says::Withheld(1)),
            (FILES, FACTORY, "nested", Says::Withheld(1)),
            (FILES, "org/slf4j/Logger.java", "Logger", Says::Withheld(1)),
            (FILES, "base/Shared.java", "above", Says::Withheld(1)),
            // named by the header of `LoggerFactory`, which the answer lists
            (FILES, "base/Shared.java", "Shared", Says::Beside(1)),
            (
                ELSEWHERE,
                "q/LoggerFactory.java",
                "getLogger",
                Says::Beside(1),
            ),
            (
                ELSEWHERE,
                "q/LoggerFactory.java",
                "LoggerFactory",
                Says::Beside(1),
            ),
            (
                BOTH,
                "q/LoggerFactory.java",
                "LoggerFactory",
                Says::Beside(1),
            ),
            (BOTH, "q/LoggerFactory.java", "getLogger", Says::Withheld(1)),
            (UNRELATED, "q/Other.java", "getLogger", Says::Beside(1)),
            (GETTER, FACTORY, "getLogger", Says::Beside(1)),
            (GETTER, FACTORY, "LoggerFactory", Says::Beside(1)),
        ],
        refs,
    );

    // then
    assert_eq!(unlike, Vec::<String>::new());
}

#[test]
fn should_withhold_complete_when_a_file_of_another_language_declares_a_type_that_lombok_s_code_names()
 {
    // given: the member is declared in Java, behind the library's class in Kotlin or Groovy
    let kotlin = "package org.slf4j\n\nopen class LoggerFactory : base.Shared()\n";
    let elsewhere = "package q\n\nopen class LoggerFactory : base.Shared()\n";
    // when
    let mut found = Vec::new();
    for (path, text) in [
        ("k/Log.kt", kotlin),
        (
            "k/Log.groovy",
            "package org.slf4j\n\nclass LoggerFactory extends base.Shared {}\n",
        ),
        ("k/Other.kt", elsewhere),
    ] {
        let mut view = view(&[
            ("base/Shared.java", SHARED),
            (path, text),
            ("u/User.java", LOGGED_USER),
        ]);
        found.push(generated(&refs(&mut view, "base/Shared.java", "above")));
    }

    // then
    assert_eq!(
        found,
        [Says::Withheld(1), Says::Withheld(1), Says::Beside(1)]
    );
}

/// A class `User` with one use of each feature of Lombok whose code names types, and those types, as
/// `delombok` of 1.18.38 writes them.
const NAMED_BY_FEATURE: [(&str, &str); 26] = [
    (
        "@lombok.extern.slf4j.Slf4j class User {}",
        "org.slf4j.Logger org.slf4j.LoggerFactory lombok.Generated java.lang.SuppressWarnings",
    ),
    (
        "@lombok.extern.slf4j.XSlf4j class User {}",
        "org.slf4j.ext.XLogger org.slf4j.ext.XLoggerFactory",
    ),
    (
        "@lombok.extern.log4j.Log4j class User {}",
        "org.apache.log4j.Logger",
    ),
    (
        "@lombok.extern.log4j.Log4j2 class User {}",
        "org.apache.logging.log4j.LogManager org.apache.logging.log4j.Logger",
    ),
    (
        "@lombok.extern.apachecommons.CommonsLog class User {}",
        "org.apache.commons.logging.Log org.apache.commons.logging.LogFactory",
    ),
    (
        "@lombok.extern.jbosslog.JBossLog class User {}",
        "org.jboss.logging.Logger",
    ),
    (
        "@lombok.extern.flogger.Flogger class User {}",
        "com.google.common.flogger.FluentLogger",
    ),
    (
        "@lombok.extern.java.Log class User {}",
        "java.util.logging.Logger",
    ),
    (
        "class User { void f() { @lombok.Cleanup var r = open(); } }",
        "java.util.Collections",
    ),
    (
        "class User { @lombok.Getter(lazy = true) private final int i = 1; }",
        "java.util.concurrent.atomic.AtomicReference java.lang.Integer java.lang.Boolean java.lang.Byte java.lang.Character java.lang.Double java.lang.Float java.lang.Long java.lang.Short java.lang.Object",
    ),
    (
        "class User { @lombok.Locked void f() {} }",
        "java.util.concurrent.locks.Lock java.util.concurrent.locks.ReentrantLock",
    ),
    (
        "class User { @lombok.Locked.Read void f() {} }",
        "java.util.concurrent.locks.ReadWriteLock java.util.concurrent.locks.ReentrantReadWriteLock",
    ),
    (
        "class User { @lombok.SneakyThrows void f() {} }",
        "lombok.Lombok java.lang.Throwable",
    ),
    (
        "class User { void f(@lombok.NonNull Object o) {} }",
        "java.lang.NullPointerException java.lang.IllegalArgumentException java.util.Objects com.google.common.base.Preconditions",
    ),
    (
        "class User { @lombok.Synchronized void f() {} }",
        "java.lang.Object",
    ),
    (
        "@lombok.ToString class User { int[] a; }",
        "java.util.Arrays java.lang.Override java.lang.String org.jspecify.annotations.NonNull org.checkerframework.dataflow.qual.SideEffectFree",
    ),
    (
        "@lombok.EqualsAndHashCode class User { double d; }",
        "java.util.Arrays java.lang.Double java.lang.Float java.lang.Object org.jspecify.annotations.Nullable",
    ),
    (
        "@lombok.Data class User { double d; }",
        "java.util.Arrays java.lang.Double java.lang.Float java.beans.ConstructorProperties",
    ),
    (
        "@lombok.Value class User { double d; }",
        "java.util.Arrays java.lang.Double java.lang.Float java.beans.ConstructorProperties",
    ),
    (
        "@lombok.AllArgsConstructor class User { int a; }",
        "java.beans.ConstructorProperties edu.umd.cs.findbugs.annotations.SuppressFBWarnings javax.annotation.Generated jakarta.annotation.Generated",
    ),
    (
        "@lombok.Builder class User { int[] a; }",
        "java.util.Arrays org.checkerframework.common.aliasing.qual.Unique",
    ),
    (
        "@lombok.Builder class User { @lombok.Singular(\"a\") Object a; }",
        "java.util.ArrayList java.util.Collections java.util.LinkedHashMap java.util.LinkedHashSet java.util.TreeMap java.util.TreeSet java.util.Map java.lang.Integer java.lang.Iterable com.google.common.collect.ImmutableList com.google.common.collect.ImmutableSet com.google.common.collect.ImmutableMap com.google.common.collect.ImmutableSortedSet com.google.common.collect.ImmutableSortedMap com.google.common.collect.ImmutableBiMap com.google.common.collect.ImmutableTable com.google.common.collect.Table",
    ),
    (
        "@lombok.extern.jackson.Jacksonized @lombok.Builder class User { int a; }",
        "com.fasterxml.jackson.databind.annotation.JsonDeserialize com.fasterxml.jackson.databind.annotation.JsonPOJOBuilder",
    ),
    (
        "@lombok.experimental.WithBy class User { int a; }",
        "java.util.function.Function java.util.function.UnaryOperator java.util.function.IntUnaryOperator java.util.function.LongUnaryOperator java.util.function.DoubleUnaryOperator java.lang.Boolean",
    ),
    (
        "@lombok.experimental.StandardException class User extends Exception {}",
        "java.beans.ConstructorProperties java.lang.Throwable java.lang.String",
    ),
    (
        "@lombok.experimental.UtilityClass class User {}",
        "java.lang.UnsupportedOperationException",
    ),
];

#[test]
fn should_withhold_complete_when_the_view_declares_any_type_a_lombok_feature_names() {
    // given
    let mut unlike = Vec::new();
    for (user, names) in NAMED_BY_FEATURE {
        let user = format!("package u;\n\n{user}\n");
        for name in names.split(' ') {
            let path = format!("{}.java", name.replace('.', "/"));
            let (package, simple) = name.rsplit_once('.').unwrap_or_default();
            let text = format!(
                "package {package};\n\npublic class {simple} {{\n    public static void call(int at) {{}}\n}}\n"
            );
            // when
            let mut view = view(&[(path.as_str(), text.as_str()), ("u/User.java", &user)]);
            for target in [simple, "call"] {
                let says = generated(&refs(&mut view, &path, target));
                if says != Says::Withheld(1) {
                    unlike.push(format!("{user}: {name}, {target}: {says:?}"));
                }
            }
        }
    }

    // then
    assert_eq!(unlike, Vec::<String>::new());
}
