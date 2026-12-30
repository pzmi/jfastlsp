//! The names of some types of the JDK, shipped with `jfl` (PROJ-04, plan §5.8): what a class of the view inherits from
//! them, where no JDK is read. `jdk/names.tsv` is made by `tools/jdk-names` and never by hand; `jdk/NOTICE` says where it
//! comes from.
//!
//! **What a line holds** is the union over the releases in the head: a name that one of them has is there, whichever the
//! project compiles for. So that a name is *not* there says that none of them has it.
//!
//! **What has no line is not known.** Only a package's line (PROJ-02) says what is not there: it has the names of all its
//! public types ([`JdkNames::declares`]). A table that cannot be read holds nothing, and so lends no proof.

use std::sync::LazyLock;

/// A type of the JDK by its binary name (`java/util/Map$Entry`), and what it declares itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JdkType {
    /// Whether the rules let a proof go through it. Another is here only for being above one, or above every type.
    pub open: bool,
    /// The binary name.
    pub name: &'static str,
    /// The types directly above it; `Object` above an interface is not said.
    pub supertypes: Box<[&'static str]>,
    /// The methods, static ones of an interface left out: no type inherits those.
    pub methods: Box<[&'static str]>,
    /// The fields.
    pub fields: Box<[&'static str]>,
    /// The member types.
    pub types: Box<[&'static str]>,
}

/// The table.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct JdkNames {
    releases: (u8, u8),
    /// By name.
    types: Vec<JdkType>,
    /// Each package and the text of its names, by package.
    packages: Vec<(&'static str, &'static str)>,
}

static NAMES: LazyLock<JdkNames> =
    LazyLock::new(|| JdkNames::parse(include_str!("../jdk/names.tsv")).unwrap_or_default());

impl JdkNames {
    /// The table that this build has, read at the first use.
    ///
    /// Pinned by: `jdk::tests::should_have_every_line_of_the_table_when_it_is_read`.
    #[must_use]
    pub fn shipped() -> &'static Self {
        &NAMES
    }

    /// The first and the last release that it knows.
    #[must_use]
    pub const fn releases(&self) -> (u8, u8) {
        self.releases
    }

    /// The type of the binary name `name`.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&JdkType> {
        let at = self.types.binary_search_by(|of| of.name.cmp(name)).ok()?;
        self.types.get(at)
    }

    /// Whether a release that it knows has a public type `name` at the top of a file in the package `package` (`java/util`);
    /// `None` for a package that it does not know.
    ///
    /// Pinned by: `jdk::tests::should_say_that_a_package_lacks_a_name_only_when_it_has_the_package_s_line`.
    #[must_use]
    pub fn declares(&self, package: &str, name: &str) -> Option<bool> {
        let at = self.packages.binary_search_by(|(of, _)| (*of).cmp(package));
        let (_, names) = self.packages.get(at.ok()?)?;
        Some(items(names).any(|of| of == name))
    }

    /// Whether a package that has no line may be one of the JDK's all the same, by its name: the name spaces of what a JDK has had since 8,
    /// what is no longer in it included. No other name is one, for the JDK adds packages below these alone.
    ///
    /// Pinned by: `jdk::tests::should_take_a_package_for_the_jdk_s_when_it_is_in_a_name_space_of_it`.
    #[must_use]
    pub fn may_be_of_the_jdk(package: &str) -> bool {
        const SPACES: [&str; 14] = [
            "com/oracle",
            "com/sun",
            "java",
            "javafx",
            "javax",
            "jdk",
            "netscape",
            "oracle",
            "org/ietf",
            "org/jcp",
            "org/omg",
            "org/w3c",
            "org/xml",
            "sun",
        ];
        SPACES.iter().any(|space| {
            let rest = package.strip_prefix(space);
            rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
        })
    }

    /// The table that `text` holds; `None` for one that the tool would not write, its order included.
    fn parse(text: &'static str) -> Option<Self> {
        let mut lines = text.lines().filter(|line| !line.starts_with('#'));
        let mut head = lines.next()?.split('\t');
        let (Some("releases"), Some(first), Some(last), None) =
            (head.next(), head.next(), head.next(), head.next())
        else {
            return None;
        };
        let (mut types, mut packages) = (Vec::new(), Vec::new());
        for line in lines {
            if let Some(package) = line.strip_prefix("=\t") {
                packages.push(package_of(package)?);
            } else if packages.is_empty() {
                types.push(JdkType::parse(line)?);
            } else {
                return None;
            }
        }
        let sorted = types.is_sorted_by(|a, b| a.name < b.name)
            && packages.is_sorted_by(|(a, _), (b, _)| a < b);
        sorted.then_some(Self {
            releases: (first.parse().ok()?, last.parse().ok()?),
            types,
            packages,
        })
    }
}

/// The items of a list, each without the release behind it.
fn items(list: &'static str) -> impl Iterator<Item = &'static str> {
    let items = list.split(',').filter(|item| !item.is_empty());
    items.map(|item| item.split_once('@').map_or(item, |(name, _)| name))
}

/// A package's line behind its mark: the release that brought it, its name, and those of its types.
fn package_of(line: &'static str) -> Option<(&'static str, &'static str)> {
    let mut parts = line.split('\t');
    let (Some(since), Some(name), Some(names), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return None;
    };
    let _: u8 = since.parse().ok()?;
    (!name.is_empty() && !names.is_empty()).then_some((name, names))
}

impl JdkType {
    fn parse(line: &'static str) -> Option<Self> {
        let mut parts = line.split('\t');
        let open = match parts.next()? {
            "+" => true,
            "." => false,
            _ => return None,
        };
        // The release that brought it: the tool's own check reads that, and so is `@release` behind an item.
        let _: u8 = parts.next()?.parse().ok()?;
        let name = parts.next().filter(|name| !name.is_empty())?;
        let mut items = || -> Option<Box<[&'static str]>> { Some(items(parts.next()?).collect()) };
        let read = Self {
            open,
            name,
            supertypes: items()?,
            methods: items()?,
            fields: items()?,
            types: items()?,
        };
        parts.next().is_none().then_some(read)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use jfl_domain::DeclKind;

    use super::JdkNames;
    use crate::resolve::{ENUM_METHODS, ENUM_TYPES, Member, OBJECT_METHODS, implicit};

    const TEXT: &str = include_str!("../jdk/names.tsv");

    /// What each kind of declaration extends without a word.
    const IMPLICIT: [(DeclKind, &str); 4] = [
        (DeclKind::Class, "java/lang/Object"),
        (DeclKind::Enum, "java/lang/Enum"),
        (DeclKind::Record, "java/lang/Record"),
        (DeclKind::Annotation, "java/lang/annotation/Annotation"),
    ];

    /// The methods and the member types of `of` and of all above it, and what of that has no line.
    fn inherited(table: &JdkNames, of: &'static str) -> [BTreeSet<&'static str>; 3] {
        let (mut methods, mut types, mut unknown) =
            (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
        let mut left = vec![of];
        while let Some(name) = left.pop() {
            let Some(at) = table.get(name) else {
                unknown.insert(name);
                continue;
            };
            methods.extend(&at.methods);
            types.extend(&at.types);
            left.extend(&at.supertypes);
        }
        [methods, types, unknown]
    }

    /// Where `resolve`'s lists and the table differ: a name that one has and the other has not, by the kind it is for.
    fn differ(table: &JdkNames) -> Vec<(DeclKind, &'static str)> {
        let mut out = Vec::new();
        for (kind, of) in IMPLICIT {
            let [methods, types, unknown] = inherited(table, of);
            let listed = OBJECT_METHODS.iter().chain(&ENUM_METHODS).copied();
            let of_methods = listed
                .chain(["annotationType"])
                .chain(methods.iter().copied());
            for name in of_methods.collect::<BTreeSet<_>>() {
                // An interface's type has `Object`'s without the table saying so, and the language gives an enum `values`.
                let known = methods.contains(name)
                    || kind == DeclKind::Annotation && OBJECT_METHODS.contains(&name)
                    || kind == DeclKind::Enum && name == "values";
                if known != implicit(kind, name, Member::Method) {
                    out.push((kind, name));
                }
            }
            for name in ENUM_TYPES.iter().chain(&types).collect::<BTreeSet<_>>() {
                if types.contains(name) != implicit(kind, name, Member::Type) {
                    out.push((kind, *name));
                }
            }
            out.extend(unknown.into_iter().map(|name| (kind, name)));
        }
        out
    }

    /// The table with `to` in place of `from`, which it has once.
    fn altered(from: &str, to: &str) -> Option<JdkNames> {
        assert_eq!(TEXT.matches(from).count(), 1, "{from}");
        JdkNames::parse(TEXT.replace(from, to).leak())
    }

    #[test]
    fn should_have_every_line_of_the_table_when_it_is_read() {
        // given
        let lines = TEXT.lines().filter(|l| l.starts_with(['+', '.'])).count();
        // when
        let names = JdkNames::shipped();
        // then: with an item's release left out
        assert_eq!((names.types.len(), names.releases()), (lines, (8, 27)));
        let of = names.get("java/lang/Enum").unwrap();
        assert!(!of.open && names.get("java/lang/Runnable").unwrap().open);
        assert!(of.supertypes.contains(&"java/lang/constant/Constable"));
        assert_eq!(&*of.types, ["EnumDesc"]);
        assert_eq!(names.get("java/util/Enumeration"), None);
    }

    #[test]
    fn should_take_a_package_for_the_jdk_s_when_it_is_in_a_name_space_of_it() {
        // given
        let others = [
            "q",
            "org/junit",
            "javaparser",
            "sunny/a",
            "com/sunny",
            "org/xmlunit",
            "",
        ];
        // when
        let own = JdkNames::shipped().packages.iter();
        let mut missed = own.filter(|(name, _)| !JdkNames::may_be_of_the_jdk(name));
        // then: each package of the table, and one that has no line
        assert_eq!(missed.next(), None);
        assert!(
            JdkNames::may_be_of_the_jdk("javax/sql") && JdkNames::may_be_of_the_jdk("sun/misc")
        );
        assert!(!others.iter().any(|name| JdkNames::may_be_of_the_jdk(name)));
    }

    #[test]
    fn should_say_that_a_package_lacks_a_name_only_when_it_has_the_package_s_line() {
        // given: the table, and it without one name
        let names = JdkNames::shipped();
        let without = altered(",StrictMath,", ",").unwrap();
        // when
        let asked = [
            ("java/lang", "StrictMath"),
            ("java/lang", "Compiler"),
            ("java/lang", "ScopedValue"),
            ("java/util", "List"),
            ("java/lang", "AbstractStringBuilder"),
            ("java/util", "Entry"),
            ("java/lang", "Account"),
            ("javax/sql", "DataSource"),
            ("java", "lang"),
        ];
        let said = asked.map(|(package, name)| names.declares(package, name));
        // then: a type that a release took away is there, one that only its package sees is not, nor a member type
        let (yes, no) = (Some(true), Some(false));
        assert_eq!(said, [yes, yes, yes, yes, no, no, no, None, None]);
        assert_eq!(without.declares("java/lang", "StrictMath"), no);
    }

    #[test]
    fn should_have_a_type_s_name_in_its_package_when_a_proof_may_go_through_the_type() {
        // given
        let names = JdkNames::shipped();
        // when
        let top = names
            .types
            .iter()
            .filter(|of| of.open && !of.name.contains('$'));
        let lacking: Vec<&str> = top
            .map(|of| of.name)
            .filter(|name| {
                let (package, simple) = name.rsplit_once('/').unwrap();
                names.declares(package, simple) != Some(true)
            })
            .collect();
        // then
        assert_eq!(lacking, [""; 0]);
    }

    #[test]
    fn should_have_all_that_is_above_a_type_when_it_has_the_type() {
        // given
        let names = JdkNames::shipped();
        // when
        let unknown: BTreeSet<&str> = names
            .types
            .iter()
            .flat_map(|of| &of.supertypes)
            .copied()
            .filter(|above| names.get(above).is_none())
            .collect();
        // then
        assert_eq!(unknown, BTreeSet::new());
    }

    #[test]
    fn should_name_what_the_resolver_lists_when_a_type_extends_it_without_a_word() {
        // given: the table, and it with a name that a release might add to each of the four
        let planted = [
            ("\tclone,equals,", "\tclone,equals,plant@28,"),
            ("\tclone,compareTo,", "\tclone,compareTo,plant@28,"),
            (
                "\tequals,hashCode,toString\t",
                "\tequals,hashCode,plant@28,toString\t",
            ),
            ("\tannotationType,", "\tannotationType,plant@28,"),
            ("\tEnumDesc@12", "\tEnumDesc@12,plant@28"),
        ];
        // when
        let shipped = differ(JdkNames::shipped());
        let found = planted.map(|(from, to)| differ(&altered(from, to).unwrap()));
        // then: what `Object` has, all but an annotation's walk meet
        assert_eq!(shipped, []);
        let [object, of_enum, record, annotation, types] = found;
        let plant = |kinds: &[DeclKind]| kinds.iter().map(|&k| (k, "plant")).collect::<Vec<_>>();
        assert_eq!(
            object,
            plant(&[DeclKind::Class, DeclKind::Enum, DeclKind::Record])
        );
        assert_eq!(of_enum, plant(&[DeclKind::Enum]));
        assert_eq!(record, plant(&[DeclKind::Record]));
        assert_eq!(annotation, plant(&[DeclKind::Annotation]));
        assert_eq!(types, plant(&[DeclKind::Enum]));
    }

    #[test]
    fn should_hold_nothing_when_the_table_is_not_as_the_tool_writes_it() {
        // given
        let line = "+\t8\ta/A\t\t\t\t\n";
        let texts = [
            String::new(),
            line.to_owned(),
            format!("releases\t8\n{line}"),
            format!("releases\t8\t300\n{line}"),
            format!("releases\t8\t27\n{line}{line}"),
            "releases\t8\t27\n?\t8\ta/A\t\t\t\t\n".to_owned(),
            "releases\t8\t27\n+\t8\t\t\t\t\t\n".to_owned(),
            "releases\t8\t27\n+\t8\ta/A\t\t\t\n".to_owned(),
            "releases\t8\t27\n+\t8\ta/A\t\t\t\t\t\n".to_owned(),
            format!("releases\t8\t27\n=\t8\ta\tA\n{line}"),
            "releases\t8\t27\n=\t8\ta\tA\n=\t8\ta\tB\n".to_owned(),
            "releases\t8\t27\n=\t8\ta\t\n".to_owned(),
            "releases\t8\t27\n=\ta\tA\n".to_owned(),
        ];
        // when
        let good = JdkNames::parse(format!("# a\nreleases\t8\t27\n{line}# b\n").leak());
        let read = texts.map(|text| JdkNames::parse(text.leak()));
        // then
        assert_eq!(good.map(|names| names.types.len()), Some(1));
        assert!(read.iter().all(Option::is_none), "{read:?}");
    }
}
