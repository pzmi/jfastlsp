//! What the `lombok.config` files of a view say (IDX-68, IDX-64, PROJ-06). Lombok reads them from the directory of the
//! file it compiles and from each one above it, and these keys change what an answer may claim though no
//! Java file shows it:
//!
//! - `lombok.fieldDefaults.defaultPrivate = true` makes each package-private instance field `private`, **in a
//!   file that never names Lombok too**, so a class of the package no longer inherits it and a use of its name binds
//!   further out ([`Settings::may_be_private`]);
//! - `lombok.addNullAnnotations = CUSTOM:my.NonNull:my.Nullable` has Lombok write these annotations into the
//!   methods it makes ([`Settings::writes`]);
//! - `lombok.log.fieldName = LOG` names the field that `@Slf4j` and the like add, `log` without it
//!   ([`Settings::may_name_a_logger`]);
//! - `lombok.accessors.fluent` and `lombok.accessors.prefix` have an accessor named by its field alone, or by a part of
//!   the field's name ([`Settings::may_style_accessors`]). `lombok.accessors.capitalization` and `lombok.getter.noIsPrefix` change
//!   its name too, but to none that is not counted without them. Which *one* name it has is then not known
//!   ([`Settings::may_change_accessors`]), and with `lombok.fieldDefaults.defaultFinal` not whether a field has a setter.
//!
//! - `lombok.builder.className` names the class of a builder, which decides which written class it is
//!   ([`Settings::may_name_builders`]).
//!
//! **No other key changes a file that never names Lombok,** but `lombok.fieldDefaults.defaultFinal`: it makes a
//! field `final`, and so perhaps a constant, which changes no proof while overloads are chosen by the count of the
//! arguments. Run with 1.18.38: each of the 79 keys it knows, with every value it documents, over a file with every kind
//! of declaration, whose class files were compared. Of its handlers for `javac` only two visit code with
//! no annotation, and the other (`val`) needs Lombok's name.
//!
//! **The most that may hold, not what Lombok works out.** It takes the nearest file with a key, the last of two
//! lines, and stops at `config.stopBubbling`. Here every value that a file gives counts for all below its
//! directory, whatever another says: a mistake about an order could then only hide a value. A file is **not known**, and may
//! say anything, when it is not UTF-8, is longer than [`MAX_CONFIG_BYTES`], or has a line that is none of a blank
//! one, a comment and a setting of a key in `KEYS`: an `import`, which is not followed (it may name a file outside the
//! view or in a JAR), a key that a newer Lombok may have, a line that Lombok itself would skip.
//!
//! **Above the view's root** Lombok reads on, above a worktree's `.git` too: so does this, unless the root's own file
//! stops it, which has to be plain ([`LombokConfig::read`]). A worktree nested in its main checkout is then
//! answered as Lombok compiles it.
//!
//! **A premise:** Lombok goes up the path that `javac` was given. A project reached through a link has other
//! directories above it than its real path, and a file there is not seen.
//!
//! Pinned by: this module's tests, `tests/view_service.rs::should_read_the_settings_again_when_a_config_of_the_view_changes`
//! and those beside it, and `jfl-composition`'s `tests/definitions/lombok_config.rs`.

use std::collections::BTreeSet;

use jfl_domain::RelPath;

/// The name of the file, as Lombok opens it.
pub const CONFIG_FILE: &str = "lombok.config";

/// The most of one that is read: what Lombok's own `config -g --verbose` writes, with every key and its description,
/// has 22 KB.
pub const MAX_CONFIG_BYTES: usize = 1 << 16;

/// The key that makes fields `private`.
const PRIVATE_FIELDS: &str = "lombok.fielddefaults.defaultprivate";
/// The key that names annotations.
const NULL_ANNOTATIONS: &str = "lombok.addnullannotations";
/// The key that names a logger's field.
const LOGGER: &str = "lombok.log.fieldname";
/// The key that names accessors by their fields alone.
const FLUENT: &str = "lombok.accessors.fluent";
/// The key that takes a prefix from a field's name.
const PREFIX: &str = "lombok.accessors.prefix";
/// The keys that change an accessor's name to another that it may have, or leave a setter out.
const CAPITALIZATION: &str = "lombok.accessors.capitalization";
const NO_IS: &str = "lombok.getter.noisprefix";
const FINAL_FIELDS: &str = "lombok.fielddefaults.defaultfinal";
/// The key that names the class of a builder.
const BUILDER_CLASS: &str = "lombok.builder.classname";
/// The key that ends the way up.
const STOP: &str = "config.stopbubbling";

/// Every other key of Lombok 1.18.38, in lower case (it compares them without regard to case), and
/// `lombok.jacksonized.jacksonversion` of a newer one. None changes a proof or names a type that a file does not write
/// and [`crate::resolver::FileFacts::writes`] does not list. Sorted.
///
/// Pinned by: `lombok_config::tests::should_know_each_key_once_when_the_list_is_searched`.
const KEYS: [&str; 70] = [
    "checkerframework",
    "lombok.accessors.chain",
    "lombok.accessors.flagusage",
    "lombok.accessors.makefinal",
    "lombok.addgeneratedannotation",
    "lombok.addjakartageneratedannotation",
    "lombok.addjavaxgeneratedannotation",
    "lombok.addlombokgeneratedannotation",
    "lombok.addsuppresswarnings",
    "lombok.allargsconstructor.flagusage",
    "lombok.anyconstructor.addconstructorproperties",
    "lombok.anyconstructor.flagusage",
    "lombok.anyconstructor.suppressconstructorproperties",
    "lombok.builder.flagusage",
    "lombok.cleanup.flagusage",
    "lombok.copyableannotations",
    "lombok.data.flagusage",
    "lombok.delegate.flagusage",
    "lombok.equalsandhashcode.callsuper",
    "lombok.equalsandhashcode.donotusegetters",
    "lombok.equalsandhashcode.flagusage",
    "lombok.experimental.flagusage",
    "lombok.extensionmethod.flagusage",
    "lombok.extern.findbugs.addsuppressfbwarnings",
    "lombok.fielddefaults.flagusage",
    "lombok.fieldnameconstants.flagusage",
    "lombok.fieldnameconstants.innertypename",
    "lombok.fieldnameconstants.uppercase",
    "lombok.getter.flagusage",
    "lombok.getter.lazy.flagusage",
    "lombok.helper.flagusage",
    "lombok.jacksonized.flagusage",
    "lombok.jacksonized.jacksonversion",
    "lombok.locked.flagusage",
    "lombok.log.apachecommons.flagusage",
    "lombok.log.custom.declaration",
    "lombok.log.custom.flagusage",
    "lombok.log.fieldisstatic",
    "lombok.log.flagusage",
    "lombok.log.flogger.flagusage",
    "lombok.log.javautillogging.flagusage",
    "lombok.log.jbosslog.flagusage",
    "lombok.log.log4j.flagusage",
    "lombok.log.log4j2.flagusage",
    "lombok.log.slf4j.flagusage",
    "lombok.log.xslf4j.flagusage",
    "lombok.noargsconstructor.extraprivate",
    "lombok.noargsconstructor.flagusage",
    "lombok.nonnull.exceptiontype",
    "lombok.nonnull.flagusage",
    "lombok.onx.flagusage",
    "lombok.requiredargsconstructor.flagusage",
    "lombok.setter.flagusage",
    "lombok.singular.auto",
    "lombok.singular.useguava",
    "lombok.sneakythrows.flagusage",
    "lombok.standardexception.flagusage",
    "lombok.superbuilder.flagusage",
    "lombok.synchronized.flagusage",
    "lombok.tostring.callsuper",
    "lombok.tostring.donotusegetters",
    "lombok.tostring.flagusage",
    "lombok.tostring.includefieldnames",
    "lombok.tostring.onlyexplicitlyincluded",
    "lombok.utilityclass.flagusage",
    "lombok.val.flagusage",
    "lombok.value.flagusage",
    "lombok.var.flagusage",
    "lombok.with.flagusage",
    "lombok.withby.flagusage",
];

/// The words of [`NULL_ANNOTATIONS`], whose annotations the language lists itself.
const NULL_LIBRARIES: [&str; 13] = [
    "android.support",
    "androidx",
    "checkerframework",
    "eclipse",
    "findbugs",
    "jakarta",
    "javax",
    "jetbrains",
    "jml",
    "jspecify",
    "netbeans",
    "none",
    "spring",
];

/// What one `lombok.config` may say.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LombokConfig {
    /// It may say anything.
    unknown: bool,
    /// It makes package-private fields private.
    private_fields: bool,
    /// The annotations it names, qualified.
    names: BTreeSet<Box<str>>,
    /// The names it gives a logger's field, as written: one that Lombok 1.18.38 refuses counts too, since an earlier
    /// version checked less.
    loggers: BTreeSet<Box<str>>,
    /// It gives accessors a style of their own.
    styles: bool,
    /// It may change which of its names an accessor has, or leave a setter out.
    changes: bool,
    /// It names the class of a builder.
    builders: bool,
    /// No file above it counts.
    stops: bool,
}

impl LombokConfig {
    /// One that may say anything.
    #[must_use]
    pub fn unknown() -> Self {
        Self {
            unknown: true,
            ..Self::default()
        }
    }

    /// What the file with these bytes says. It stops the way up only when it is known and has the key on one line alone,
    /// given the value `true` by a plain `=`: a second line may undo the first, and Lombok reads on past `+= true` and
    /// `-= true` (run). For every other key a value counts however it is given, which can only say more.
    ///
    /// The lines end where Java's `^` and `$` take them to, at a lone carriage return, U+0085, U+2028 and U+2029 too
    /// (run). A comment that holds one of the keys acted on makes the file not known all the same: should Lombok
    /// end a line elsewhere, it is no comment.
    ///
    /// Pinned by: `lombok_config::tests::should_read_what_lombok_reads_when_a_line_is_written_in_any_way`.
    #[must_use]
    pub fn read(bytes: &[u8]) -> Self {
        let text = match core::str::from_utf8(bytes) {
            Ok(text) if bytes.len() <= MAX_CONFIG_BYTES => text,
            _ => return Self::unknown(),
        };
        let mut found = Self::default();
        let mut stops = Vec::new();
        for line in text.split(['\n', '\r', '\u{85}', '\u{2028}', '\u{2029}']) {
            let line = line.trim_matches(BLANKS);
            if line.is_empty() {
                continue;
            }
            if line.starts_with('#') {
                let line = line.to_ascii_lowercase();
                found.unknown |= [PRIVATE_FIELDS, NULL_ANNOTATIONS, LOGGER, FLUENT, PREFIX]
                    .iter()
                    .any(|key| line.contains(key));
                found.changes |= [CAPITALIZATION, NO_IS, FINAL_FIELDS]
                    .iter()
                    .any(|key| line.contains(key));
                found.builders |= line.contains(BUILDER_CLASS);
                continue;
            }
            let Some((key, given, value)) = setting(line) else {
                found.unknown = true;
                continue;
            };
            match key.to_ascii_lowercase().as_str() {
                PRIVATE_FIELDS => {
                    found.private_fields |=
                        value.is_some_and(|value| !value.eq_ignore_ascii_case("false"));
                }
                NULL_ANNOTATIONS => match value.map(annotations) {
                    Some(Some(names)) => found.names.extend(names),
                    Some(None) => found.unknown = true,
                    None => {}
                },
                LOGGER => found.loggers.extend(value.map(Box::<str>::from)),
                FLUENT => {
                    found.styles |= value.is_some_and(|value| !value.eq_ignore_ascii_case("false"));
                }
                PREFIX => found.styles |= value.is_some(),
                CAPITALIZATION => {
                    found.changes |=
                        value.is_some_and(|value| !value.eq_ignore_ascii_case("basic"));
                }
                NO_IS | FINAL_FIELDS => {
                    found.changes |=
                        value.is_some_and(|value| !value.eq_ignore_ascii_case("false"));
                }
                BUILDER_CLASS => found.builders |= value.is_some(),
                STOP => stops.push(
                    given == Given::Set
                        && value.is_some_and(|value| value.eq_ignore_ascii_case("true")),
                ),
                key => found.unknown |= KEYS.binary_search(&key).is_err(),
            }
        }
        found.stops = stops == [true] && !found.unknown;
        found
    }
}

/// What Lombok's pattern takes for no part of a line at its ends.
const BLANKS: [char; 2] = [' ', '\t'];

/// How a line gives its key a value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Given {
    /// `key = value`, or `clear key`.
    Set,
    /// `key += value` or `key -= value`, for a list.
    Listed,
}

/// The key of a line, and the value it is given and how; no value for `clear key`.
fn setting(line: &str) -> Option<(&str, Given, Option<&str>)> {
    let Some((key, value)) = line.split_once('=') else {
        let key = line.strip_prefix("clear")?.strip_prefix(BLANKS)?;
        return Some((key.trim_matches(BLANKS), Given::Set, None));
    };
    let (key, given) = key
        .strip_suffix(['+', '-'])
        .map_or((key, Given::Set), |key| (key, Given::Listed));
    let value = value.trim_matches(BLANKS);
    Some((key.trim_matches(BLANKS), given, Some(value)))
}

/// The annotations that a value of [`NULL_ANNOTATIONS`] names; `None` when it cannot be told.
fn annotations(value: &str) -> Option<Vec<Box<str>>> {
    let Some((kind, names)) = value.split_once(':') else {
        let value = value.to_ascii_lowercase();
        return NULL_LIBRARIES.contains(&value.as_str()).then(Vec::new);
    };
    if !kind.eq_ignore_ascii_case("custom") {
        return None;
    }
    let names = names.strip_prefix("TYPE_USE:").unwrap_or(names);
    names
        .split(':')
        .map(|name| {
            // One of the default package has no place in another, and nothing else is written without a dot.
            let whole = name.contains('.')
                && !name.contains(|c: char| c.is_whitespace() || c.is_control() || c == '\\')
                && name.split('.').all(|segment| !segment.is_empty());
            whole.then(|| name.into())
        })
        .collect()
}

/// What all of a view's files say, by directory.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Settings {
    /// The directories below which a package-private field may be private; `""` is the root.
    private_below: BTreeSet<Box<str>>,
    /// The annotations that any of the files names.
    names: BTreeSet<Box<str>>,
    /// The names that any of the files gives a logger's field.
    loggers: BTreeSet<Box<str>>,
    /// Whether one of the files gives accessors a style of their own.
    styles: bool,
    /// Whether one may change which of its names an accessor has, or leave a setter out.
    changes: bool,
    /// Whether one names the class of a builder.
    builders: bool,
    /// Whether one may name any.
    any_name: bool,
}

impl Settings {
    /// Of the view's files (`None`: one not read yet), and of those above its root, the nearest first, with `None` for one that
    /// is there and could not be read. `unseen`: there may be others that no listing shows.
    #[must_use]
    pub fn new<'a>(
        listed: impl IntoIterator<Item = (&'a RelPath, Option<&'a LombokConfig>)>,
        above: &[Option<Vec<u8>>],
        unseen: bool,
    ) -> Self {
        let mut found = Self::default();
        let unknown = LombokConfig::unknown();
        if unseen {
            found.add("", &unknown);
        }
        let mut stopped = false;
        for (path, config) in listed {
            let config = config.unwrap_or(&unknown);
            let dir = path.as_str().rsplit_once('/').map_or("", |(dir, _)| dir);
            found.add(dir, config);
            // A name in another case is no such file where the filesystem tells the two apart.
            stopped |= path.as_str() == CONFIG_FILE && config.stops;
        }
        for bytes in above {
            if stopped {
                break;
            }
            let config = bytes
                .as_deref()
                .map_or_else(LombokConfig::unknown, LombokConfig::read);
            found.add("", &config);
            stopped = config.stops;
        }
        found
    }

    fn add(&mut self, dir: &str, config: &LombokConfig) {
        if config.unknown || config.private_fields {
            self.private_below.insert(dir.into());
        }
        self.any_name |= config.unknown;
        self.names.extend(config.names.iter().cloned());
        self.loggers.extend(config.loggers.iter().cloned());
        self.styles |= config.styles;
        self.changes |= config.changes;
        self.builders |= config.builders;
    }

    /// Whether Lombok may make the package-private instance fields of the file at `path` private.
    #[must_use]
    pub fn may_be_private(&self, path: &RelPath) -> bool {
        self.private_below.iter().any(|dir| {
            dir.is_empty()
                || path
                    .as_str()
                    .strip_prefix(&**dir)
                    .is_some_and(|rest| rest.starts_with('/'))
        })
    }

    /// The qualified names of the annotations that Lombok's code may have by them, in any file that uses it: a
    /// union, for they are asked for by type, not by file.
    pub fn writes(&self) -> impl Iterator<Item = &str> {
        self.names.iter().map(|name| &**name)
    }

    /// Whether Lombok may name the field of a logger `name`, in any file of the view.
    ///
    /// Pinned by: `lombok_config::tests::should_name_a_logger_as_any_config_does_when_asked`.
    #[must_use]
    pub fn may_name_a_logger(&self, name: &str) -> bool {
        name == "log" || self.any_name || self.loggers.contains(name)
    }

    /// The names that Lombok may give the field of a logger, while every file is known.
    pub fn loggers(&self) -> impl Iterator<Item = &str> {
        core::iter::once("log").chain(self.loggers.iter().map(|name| &**name))
    }

    /// Whether an accessor may be named by its field alone, or by a part of the field's name, in any file of the view.
    ///
    /// Pinned by: `lombok_config::tests::should_style_accessors_when_any_config_asks_for_it`.
    #[must_use]
    pub const fn may_style_accessors(&self) -> bool {
        self.any_name || self.styles
    }

    /// Whether, in any file of the view, an accessor may have another name than Lombok gives it with no setting, or a field that is
    /// not written `final` no setter. Wider than [`Settings::may_style_accessors`], which asks for names that are not counted at all otherwise.
    ///
    /// Pinned by: `lombok_config::tests::should_change_accessors_when_any_config_may_name_one_otherwise`.
    #[must_use]
    pub const fn may_change_accessors(&self) -> bool {
        self.may_style_accessors() || self.changes
    }

    /// Whether, in any file of the view, the class of a builder may have another name than Lombok gives it with no setting.
    ///
    /// Pinned by: `lombok_config::tests::should_name_builders_when_any_config_may`.
    #[must_use]
    pub const fn may_name_builders(&self) -> bool {
        self.any_name || self.builders
    }

    /// Whether one of the files is not known: Lombok's code may then have any annotation of the view, and anything else
    /// that a setting can ask for.
    #[must_use]
    pub const fn may_write_any(&self) -> bool {
        self.any_name
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rel(path: &str) -> RelPath {
        RelPath::new(path).unwrap()
    }

    fn private() -> LombokConfig {
        LombokConfig {
            private_fields: true,
            ..LombokConfig::default()
        }
    }

    fn naming(names: &[&str]) -> LombokConfig {
        LombokConfig {
            names: names.iter().map(|name| (*name).into()).collect(),
            ..LombokConfig::default()
        }
    }

    #[test]
    fn should_name_a_logger_as_any_config_does_when_asked() {
        // given: values as written, one that Lombok 1.18.38 refuses among them, in two files and one above
        let a = LombokConfig::read(b"lombok.log.fieldName = LOG\nLOMBOK.Log.FieldName =\tLOGGER ");
        let b = LombokConfig::read(b"lombok.log.fieldName = my-log\nclear lombok.log.fieldName");
        let above = [Some(b"lombok.log.fieldName = top".to_vec())];
        let (in_a, in_b) = (rel("a/lombok.config"), rel("b/lombok.config"));
        let comment = LombokConfig::read(b"# lombok.log.fieldName = LOG");
        // when
        let none = Settings::default();
        let known = Settings::new([(&in_a, Some(&a)), (&in_b, Some(&b))], &above, false);
        let unknown = Settings::new([(&in_a, Some(&comment))], &[], false);
        let named = |settings: &Settings| {
            ["log", "LOG", "LOGGER", "my-log", "top", "Log", ""]
                .map(|name| settings.may_name_a_logger(name))
        };
        // then: `log` whatever is said, since a file may have no config above it
        assert_eq!(
            named(&none),
            [true, false, false, false, false, false, false]
        );
        assert_eq!(named(&known), [true, true, true, true, true, false, false]);
        assert_eq!(named(&unknown), [true; 7]);
    }

    #[test]
    fn should_style_accessors_when_any_config_asks_for_it() {
        // given
        let cases = [
            ("", false),
            ("lombok.accessors.fluent = true", true),
            ("LOMBOK.Accessors.FLUENT=TRUE", true),
            ("lombok.accessors.fluent = false", false),
            ("clear lombok.accessors.fluent", false),
            ("lombok.accessors.prefix += m", true),
            ("lombok.accessors.prefix -= m", true),
            ("clear lombok.accessors.prefix", false),
            ("lombok.accessors.chain = true", false),
            ("lombok.accessors.capitalization = beanspec", false),
            // not known
            ("# lombok.accessors.fluent = true", true),
            ("import other.config", true),
        ];
        let (below, quiet) = (rel("a/lombok.config"), rel("lombok.config"));
        let nothing = LombokConfig::default();
        // when
        let styles = cases.map(|(text, _)| {
            let config = LombokConfig::read(text.as_bytes());
            let listed = [(&quiet, Some(&nothing)), (&below, Some(&config))];
            Settings::new(listed, &[], false).may_style_accessors()
        });
        // then
        assert_eq!(styles, cases.map(|(_, styles)| styles));
    }

    #[test]
    fn should_change_accessors_when_any_config_may_name_one_otherwise() {
        // given
        let cases = [
            ("lombok.accessors.chain = true", false),
            ("lombok.accessors.fluent = true", true),
            ("lombok.accessors.capitalization = beanspec", true),
            ("lombok.accessors.capitalization = basic", false),
            ("Lombok.Getter.noIsPrefix = TRUE", true),
            ("lombok.getter.noIsPrefix = false", false),
            ("lombok.fieldDefaults.defaultFinal = true", true),
            ("clear lombok.fieldDefaults.defaultFinal", false),
            ("# lombok.getter.noIsPrefix = true", true),
            ("import other.config", true),
        ];
        let below = rel("a/lombok.config");
        // when
        let changes = cases.map(|(text, _)| {
            let config = LombokConfig::read(text.as_bytes());
            Settings::new([(&below, Some(&config))], &[], false).may_change_accessors()
        });
        // then
        assert_eq!(changes, cases.map(|(_, changes)| changes));
    }

    #[test]
    fn should_name_builders_when_any_config_may() {
        // given
        let cases = [
            ("lombok.builder.flagUsage = warning", false),
            ("lombok.builder.className = *Maker", true),
            ("Lombok.Builder.classname = *Builder", true),
            ("clear lombok.builder.className", false),
            ("# lombok.builder.className = Maker", true),
            ("import other.config", true),
        ];
        let below = rel("a/lombok.config");
        // when
        let names = cases.map(|(text, _)| {
            let config = LombokConfig::read(text.as_bytes());
            Settings::new([(&below, Some(&config))], &[], false).may_name_builders()
        });
        // then
        assert_eq!(names, cases.map(|(_, names)| names));
    }

    #[test]
    fn should_know_each_key_once_when_the_list_is_searched() {
        // given
        let sorted = |list: &[&str]| list.windows(2).all(|w| w[0] < w[1]);
        // when
        let acted_on = [
            PRIVATE_FIELDS,
            NULL_ANNOTATIONS,
            LOGGER,
            FLUENT,
            PREFIX,
            CAPITALIZATION,
            NO_IS,
            FINAL_FIELDS,
            BUILDER_CLASS,
            STOP,
        ];
        let twice: Vec<&&str> = acted_on.iter().filter(|key| KEYS.contains(key)).collect();
        let upper: Vec<&&str> = KEYS
            .iter()
            .chain(&acted_on)
            .filter(|key| key.contains(|c: char| c.is_ascii_uppercase()))
            .collect();
        // then
        assert!(sorted(&KEYS));
        assert_eq!((twice, upper), (Vec::new(), Vec::new()));
    }

    #[test]
    fn should_read_what_lombok_reads_when_a_line_is_written_in_any_way() {
        // given: each run with Lombok 1.18.38, but where it says that one is taken for more than it is
        let key = "lombok.fieldDefaults.defaultPrivate";
        let nulls = "lombok.addNullAnnotations";
        let known: [(String, LombokConfig); 14] = [
            (String::new(), LombokConfig::default()),
            ("# a comment\n\n \t\n".to_owned(), LombokConfig::default()),
            (format!("{key} = true"), private()),
            (format!("\t{key}=TRUE \r\n"), private()),
            (format!("{} = true", key.to_uppercase()), private()),
            (format!("{key} = false"), LombokConfig::default()),
            (format!("clear {key}"), LombokConfig::default()),
            // Lombok takes the last line of two, and skips a value it cannot read
            (format!("{key} = true\n{key} = false"), private()),
            (format!("{key} = true # yes"), private()),
            (format!("# x\r{key} = true"), private()),
            (format!("# x\u{85}{key} = true"), private()),
            (format!("# x\u{2028}{key} = true"), private()),
            (
                format!("{nulls} = CUSTOM:my.NonNull:my.Nullable"),
                naming(&["my.NonNull", "my.Nullable"]),
            ),
            (
                format!("{nulls} = jspecify\nlombok.jacksonized.jacksonVersion += 3"),
                LombokConfig::default(),
            ),
        ];
        let unknown = [
            "import other.config".to_owned(),
            "lombok.some.newKey = true".to_owned(),
            "no setting".to_owned(),
            format!("\u{feff}{key} = false"),
            format!("# {key} = false"),
            "lombok.fieldDefault\u{17f}.defaultPrivate = false".to_owned(),
            format!("{nulls} = newlibrary"),
            format!("{nulls} = CUSTOM:NonNull"),
            format!("{nulls} = CUSTOM:my.Non Null"),
        ];
        // when
        let wrong: Vec<_> = known
            .iter()
            .map(|(text, says)| (text, says.clone()))
            .chain(unknown.iter().map(|text| (text, LombokConfig::unknown())))
            .filter(|(text, says)| {
                let read = LombokConfig::read(text.as_bytes());
                if says.unknown {
                    !read.unknown
                } else {
                    read != *says
                }
            })
            .collect();
        // then
        assert!(wrong.is_empty(), "{wrong:?}");
    }

    #[test]
    fn should_not_be_known_when_a_config_is_too_long_or_no_utf8() {
        // given
        let (fits, long) = (
            vec![b' '; MAX_CONFIG_BYTES],
            vec![b' '; MAX_CONFIG_BYTES + 1],
        );
        // when
        let read = [&fits[..], &long, b"# caf\xE9"].map(LombokConfig::read);
        // then
        let unknown = LombokConfig::unknown();
        assert_eq!(read, [LombokConfig::default(), unknown.clone(), unknown]);
    }

    #[test]
    fn should_stop_at_the_root_only_when_one_plain_line_says_so() {
        // given
        let above = [Some(b"lombok.fieldDefaults.defaultPrivate = true".to_vec())];
        let root = rel(CONFIG_FILE);
        let cases = [
            ("", false),
            ("config.stopBubbling = true", true),
            ("CONFIG.stopbubbling=True", true),
            ("config.stopBubbling = yes", false),
            // Lombok reads on past both; beside a plain line either counts as a second one
            ("config.stopBubbling += true", false),
            ("config.stopBubbling -= true", false),
            (
                "config.stopBubbling = true\nconfig.stopBubbling += true",
                false,
            ),
            ("config.stopBubbling = false", false),
            (
                "config.stopBubbling = true\nclear config.stopBubbling",
                false,
            ),
            (
                "config.stopBubbling = true\nconfig.stopBubbling = false",
                false,
            ),
            ("import x.config\nconfig.stopBubbling = true", false),
        ];
        // when
        let stops = cases.map(|(text, _)| {
            let config = LombokConfig::read(text.as_bytes());
            !Settings::new([(&root, Some(&config))], &above, false).may_be_private(&rel("A.java"))
        });
        // one that is not known counts whether it stops or not, so the names above are asked for too
        let imports = LombokConfig::read(b"import x.config\nconfig.stopBubbling = true");
        // then
        assert_eq!(stops, cases.map(|(_, stops)| stops));
        assert!(!imports.stops);
    }

    #[test]
    fn should_count_a_config_for_what_is_below_it_when_it_is_in_a_directory() {
        // given: one that says it, one not read yet, and one that says nothing
        let (says, unread, quiet) = (
            rel("a/b/lombok.config"),
            rel("c/lombok.config"),
            rel("lombok.config"),
        );
        let (private, nothing) = (private(), LombokConfig::default());
        let listed = || {
            [
                (&says, Some(&private)),
                (&unread, None),
                (&quiet, Some(&nothing)),
            ]
        };
        let paths = [
            "a/b/A.java",
            "a/b/x/A.java",
            "a/bc/A.java",
            "a/A.java",
            "c/A.java",
        ]
        .map(rel);
        // when
        let seen = Settings::new(listed(), &[], false);
        let unseen = Settings::new(listed(), &[], true);
        let unreadable = Settings::new([], &[None], false);
        let below = paths.each_ref().map(|path| seen.may_be_private(path));
        // then
        assert_eq!(below, [true, true, false, false, true]);
        for settings in [&unseen, &unreadable] {
            assert!(paths.iter().all(|path| settings.may_be_private(path)));
            assert!(settings.may_write_any());
        }
    }

    #[test]
    fn should_go_up_from_the_nearest_when_a_config_above_the_root_stops() {
        // given
        let stop = Some(b"config.stopBubbling = true".to_vec());
        let names =
            |name: &str| Some(format!("lombok.addNullAnnotations = CUSTOM:{name}").into_bytes());
        // when
        let settings = Settings::new([], &[names("a.Near"), stop, names("a.Far")], false);
        // then
        assert_eq!(settings.writes().collect::<Vec<_>>(), ["a.Near"]);
        assert!(!settings.may_write_any());
    }
}
