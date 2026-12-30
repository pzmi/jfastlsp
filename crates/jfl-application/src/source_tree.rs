//! The `SourceTree` port (plan §6.4): a worktree's source files of the indexed languages (the
//! `languages` registry, IDX-17; `.java` today), listed with the exclusions of
//! plan §4.2, read with a bound, stat'ed, and watched for hints (plan §4.3).
//!
//! The exclusion rules are pure functions here, so the testkit fake and the filesystem adapter
//! apply the same rules and the `source_tree` contract suite (`jfl_testkit::contracts`) checks
//! that each does. What a listing could not see is reported ([`Listing::unlisted`]), never
//! dropped: a view built from an incomplete listing cannot answer `complete=true` (ADR 0014).
//! Nor is what it cannot index: other JVM languages' sources and Gradle build scripts are
//! classified by name ([`source_kind`], the `languages` registry) and counted
//! ([`Listing::other`]), so an answer they may contradict says so (IDX-16).

use core::future::Future;
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::mem;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use jfl_domain::{DeclKind, FileUri, RelPath, SyntaxKey};

use crate::class_tools::ToolSigns;
use crate::languages::{Reading, reading};
use crate::names::NameRules;
use crate::other_names::{Mention, NamedTarget, OtherNames, TypeNames};
use crate::root::RootSeen;

pub use crate::languages::{
    BUILD_SCRIPT_SUFFIXES, OTHER_JVM_EXTENSIONS, OtherLanguage, SourceKind, is_indexed_file_name,
    is_other_source_name, is_settings_name, source_kind,
};

/// Directory names that hold a build's output when they sit beside a build file (Gradle's
/// `build`, Maven's `target`, IntelliJ's `out`, Eclipse's `bin`). Only beside a build file: a
/// package may be called `build` (spring-framework's `org/springframework/build` is one).
pub const BUILD_OUTPUT_DIRS: [&str; 4] = ["build", "target", "out", "bin"];

/// The files that make a sibling [`BUILD_OUTPUT_DIRS`] directory a build's output.
pub const BUILD_FILES: [&str; 5] = [
    "build.gradle",
    "build.gradle.kts",
    "settings.gradle",
    "settings.gradle.kts",
    "pom.xml",
];

/// Directories that only ever hold tool state, wherever they are: Gradle's project cache.
pub const TOOL_STATE_DIRS: [&str; 1] = [".gradle"];

/// The most entries [`Listing::unlisted`] keeps; [`Listing::unlisted_count`] counts them all.
pub const MAX_REPORTED_UNLISTED: usize = 1024;

/// The directory Gradle builds, by this fixed name, before the build beside it: its classes are on
/// that build's scripts' classpath and on no source set's.
pub const BUILD_SRC_DIR: &str = "buildSrc";

/// The directory that holds a project's source sets, by the convention of Gradle and Maven.
const SOURCE_DIR: &str = "src";

/// The directories `path` is in, from the root down.
fn dirs(path: &RelPath) -> impl Iterator<Item = &str> {
    let dirs = path.as_str().rsplit_once('/').map_or("", |(dirs, _)| dirs);
    dirs.split('/')
}

/// Whether `path` is under the [`BUILD_SRC_DIR`] of the view's root or of one of `roots`, the only ones
/// Gradle knows; any other directory of the name may be a package, whose files are sources.
fn in_build_src(path: &RelPath, roots: &[RelPath]) -> bool {
    let holds = |path: &str| {
        path.strip_prefix(BUILD_SRC_DIR)
            .is_some_and(|rest| rest.starts_with('/'))
    };
    let path = path.as_str();
    holds(path)
        || roots.iter().any(|root| {
            path.strip_prefix(root.as_str())
                .and_then(|rest| rest.strip_prefix('/'))
                .is_some_and(holds)
        })
}

/// The files that make a directory a Gradle build's root; one below the view's root is an
/// included or nested build, whose classes may be on another build's scripts' classpath.
pub const SETTINGS_FILES: [&str; 2] = ["settings.gradle", "settings.gradle.kts"];

/// The most paths [`Listing::other`] keeps; [`Listing::other_count`] counts them all.
pub const MAX_LISTED_OTHER: usize = 1 << 16;

/// The other JVM languages' sources and the build scripts of a view (IDX-16, IDX-34): what may use a
/// Java declaration, or declare what a Java name binds to, and is not indexed. Made from a
/// generation's entries, so what it says is as current as they are. Counted per view, which before
/// M3 is the module (plan §2.1).
///
/// Pinned by: `source_tree::tests::should_count_build_logic_only_for_a_path_in_it_when_other_sources_are_summed`.
#[derive(Debug, Clone, Default)]
pub struct OtherSources {
    files: Vec<OtherFile>,
    /// The files that only tell a tool ([`SourceKind::Tools`]), in path order: none of them names a declaration.
    builds: Vec<OtherFile>,
    /// Files the last listing counted and has no entry for (past its cap, or a name no path can
    /// hold): each may be of any of these languages, see any path and name anything.
    unlisted: u32,
    /// The directories strictly below the root that hold a [`SETTINGS_FILES`] file, sorted.
    build_roots: Vec<RelPath>,
    /// The files' indexes by directory, in the order of its text; made when first asked for.
    by_directory: OnceLock<Vec<u32>>,
    /// Files of the indexed language that have no summary: unread still, or not to be read; in path order.
    unread: Vec<RelPath>,
    /// Their indexes by the file's name, in the order of its text; made when first asked for.
    unread_by_name: OnceLock<Vec<u32>>,
    /// The types that [`Self::may_declare_in`] was asked for, and whether any file is seen to declare it.
    declared: Arc<Mutex<BTreeMap<String, bool>>>,
    /// The types, by qualified name, that [`Self::seen_to_declare`] was asked for, each for a file in build logic
    /// (`true`) or for one that is not, and what it said.
    seen: Arc<Mutex<BTreeMap<(bool, String), bool>>>,
    /// What [`Self::compiled`] gives for an aspect's names.
    aspect: OnceLock<OtherNames>,
}

/// A file as [`OtherSources::new`] takes it: its path and, once read, the key of its content (`None`:
/// it could not be read whole) and the names it holds.
pub type OtherEntry<'a> = (
    &'a RelPath,
    Option<(Option<SyntaxKey>, &'a Arc<OtherNames>)>,
);

/// One of [`OtherSources`].
#[derive(Debug, Clone)]
pub struct OtherFile {
    path: RelPath,
    key: Option<SyntaxKey>,
    /// Whether no names of it are known yet.
    unread: bool,
    /// A build script that is no source ([`BUILD_SCRIPT_SUFFIXES`]), or under a build's `buildSrc`
    /// (`in_build_src`): it sees only build logic.
    build_logic: bool,
    /// What it holds, hidden until it is read.
    names: Arc<OtherNames>,
}

impl OtherFile {
    /// Its path.
    #[must_use]
    pub const fn path(&self) -> &RelPath {
        &self.path
    }

    /// The key of its content, when it could be read whole.
    #[must_use]
    pub const fn key(&self) -> Option<&SyntaxKey> {
        self.key.as_ref()
    }

    /// The names it holds.
    #[must_use]
    pub fn names(&self) -> &OtherNames {
        &self.names
    }

    /// Whether it may declare a type that `types` has, or name one. A Groovy script's class has the name of
    /// its file, which its text need not hold (`Big.groovy`: `void area() {}` is `Big.area()`), with
    /// `_` for a character no name has (Groovy 5; 3 leaves it, which nothing can name).
    ///
    /// Any language's file counts so, though only Groovy's is known to need it: what Kotlin names by the file
    /// (`BigKt`, `@file:JvmName`, a script) is a `final` class or has `static` methods only (2.0.21), so
    /// no type inherits from it. The names a file holds are shared by content, so its path's cannot be among
    /// them.
    fn may_declare(&self, types: &TypeNames<'_>) -> bool {
        types.has(&self.own_name(), self.names.reading()) || self.names.mention_any(types)
    }

    /// The name of its file as a class's.
    fn own_name(&self) -> Cow<'_, str> {
        own_name(self.stem())
    }

    fn stem(&self) -> &str {
        let file = self.path.file_name();
        file.rsplit_once('.').map_or(file, |(stem, _)| stem)
    }

    /// The directory, with its `/`, of all that this build file may configure; empty for every file. `parent`: other
    /// modules may name it as theirs, wherever they are.
    fn configured(&self, parent: bool) -> &str {
        let directory = self.path.directory();
        let last = directory.rsplit('/').next().unwrap_or("");
        let stem = self.path.file_name().split('.').next().unwrap_or("");
        let own = stem == "build" || stem == "pom" || stem == last;
        let within = self.path.as_str().get(..directory.len().saturating_add(1));
        within
            .filter(|_| own && !parent && !directory.is_empty() && !self.is_a_source())
            .unwrap_or("")
    }

    /// Whether it is a script among the sources of a plugin.
    fn is_a_source(&self) -> bool {
        dirs(&self.path).any(|dir| dir == SOURCE_DIR)
    }

    /// Whether it is a script that configures a build and is no source of one.
    fn configures_a_build(&self) -> bool {
        self.build_logic && source_kind(self.path.file_name()) == Some(SourceKind::BuildScript)
    }

    /// Whether it is seen to declare the top-level type `name` of `package` ([`OtherNames::declares`]), by its own name
    /// too: a Groovy script is a class of it, and Kotlin makes one ([`kotlin_class`]). A file not read yet is passed over.
    ///
    /// None is taken from a BeanShell script or a page, which no Java file is compiled against, nor from a build script.
    /// One that Gradle applies is of the build's own class loader. One among `buildSrc`'s sources is compiled with them (a
    /// precompiled script plugin): Gradle refuses a `package` in a Groovy one, and no import names a type of no package;
    /// what a Kotlin one declares is inside its script's class. **A premise:** that no Java file of the build imports that
    /// class, or the plugin's that Gradle writes beside it, by a name that one of the view's own types has.
    fn declares(&self, package: &str, name: &str) -> bool {
        if self.unread || self.configures_a_build() {
            return false;
        }
        let by_file = match self.names.reading() {
            Reading::Groovy => self.own_name() == name,
            Reading::Kotlin => {
                let file = self.path.file_name();
                let script = file
                    .rsplit('.')
                    .next()
                    .is_some_and(|e| e.eq_ignore_ascii_case("kts"));
                let class = if script {
                    Some(name)
                } else {
                    name.strip_suffix("Kt")
                };
                class.is_some_and(|class| kotlin_class(self.stem()).is_none_or(|own| own == class))
            }
            // Run or compiled by a server, after the Java it uses.
            Reading::BeanShell | Reading::Jsp | Reading::Gsp | Reading::Jte => return false,
            _ => false,
        };
        self.names.declares(package, name, by_file)
    }
}

/// The name that Kotlin makes of a file's stem: the class of a script, and with `Kt` behind it that of a file's functions
/// (`my-utils.kt`: `My_utilsKt`; `1st.kt`: `_1stKt`; compiled with 2.0.21). `None` for a stem with a character that is not
/// ASCII, which may become one that is.
///
/// Pinned by: `source_tree::tests::should_see_a_kotlin_file_s_own_class_when_its_name_is_no_identifier`.
fn kotlin_class(stem: &str) -> Option<String> {
    if !stem.is_ascii() {
        return None;
    }
    let mut made = own_name(stem).into_owned();
    if made.starts_with(|c: char| c.is_ascii_alphabetic()) {
        if let Some(first) = made.get_mut(..1) {
            first.make_ascii_uppercase();
        }
    } else if !made.starts_with('_') {
        made.insert(0, '_');
    }
    Some(made)
}

/// The name that Groovy gives the class of a script whose file's stem is `stem` ([`OtherFile::may_declare`]).
pub(crate) fn own_name(stem: &str) -> Cow<'_, str> {
    let plain = |c: char| c.is_ascii_alphanumeric() || c == '_';
    if stem.chars().all(plain) {
        Cow::Borrowed(stem)
    } else {
        let made = stem.chars().map(|c| if plain(c) { c } else { '_' });
        Cow::Owned(made.collect())
    }
}

/// What a file of another language may do with a Java method where it does not write its name
/// ([`OtherSources::hiding`]).
#[derive(Debug, Default)]
pub struct Lenders<'a> {
    /// The types through which a type of another language may inherit it
    /// ([`crate::resolver::NameResolver::heirs`]).
    pub types: TypeNames<'a>,
    /// Whether it is known to be closed to an interface's callers in the languages of
    /// [`Reading::lends_only_public`].
    pub closed: bool,
}

/// The files whose classes a tool may change while they are compiled ([`OtherSources::altered`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Altered {
    /// None.
    #[default]
    None,
    /// By AspectJ, those below these directories, each with its `/`, in order.
    Below(Vec<Box<str>>),
    /// By AspectJ, every one.
    All,
    /// By a plugin of javac, every one: it may do anything to a class.
    ByPlugin,
}

/// The directory, with its `/`, of the project that has the source `path`: what is above its first `src`. Empty, so every
/// file, where there is none.
fn project_of(path: &RelPath) -> &str {
    let path = path.as_str();
    let at = path.find("/src/").map(|at| at.saturating_add(1));
    at.and_then(|at| path.get(..at)).unwrap_or("")
}

/// Whether `path` is below the resources of a source set.
fn is_a_resource(path: &RelPath) -> bool {
    let mut before = [""; 2];
    dirs(path).any(|dir| {
        let is = before[0] == SOURCE_DIR && dir == "resources";
        before = [before[1], dir];
        is
    })
}

/// A file of another language that a compiler reads ([`OtherSources::compiled`]).
#[derive(Debug, Clone)]
pub(crate) struct Compiled<'a> {
    /// The name its file gives a class ([`OtherFile::may_declare`]).
    pub(crate) own_name: Cow<'a, str>,
    pub(crate) names: &'a OtherNames,
}

impl OtherSources {
    /// What each of these files holds, but for the build scripts, which no processor reads: a script names a
    /// processor as a dependency.
    ///
    /// An aspect gives none of its names, which are kept for [`Self::seen_to_declare`]: it may use every target, so no
    /// answer that it can see is complete, and a processor's code that follows its names would withhold no more.
    ///
    /// Pinned by: `source_tree::tests::should_follow_none_of_an_aspect_s_names_when_it_is_seen_to_declare_a_type`.
    pub(crate) fn compiled(&self) -> impl Iterator<Item = Compiled<'_>> {
        self.files
            .iter()
            .filter(|file| !file.configures_a_build())
            .map(|file| Compiled {
                own_name: file.own_name(),
                names: match file.names.reading() {
                    Reading::AspectJ => self
                        .aspect
                        .get_or_init(|| OtherNames::hidden(Reading::AspectJ)),
                    _ => &file.names,
                },
            })
    }

    /// From the view's files of these languages in path order, each with the names it holds
    /// (`None`: not read yet, so it may name anything), and how many more the listing counted
    /// without an entry. A path no listing counts is left out.
    #[must_use]
    pub fn new<'a>(listed: impl IntoIterator<Item = OtherEntry<'a>>, unlisted: u32) -> Self {
        let listed: Vec<_> = listed.into_iter().collect();
        let mut build_roots: Vec<RelPath> = listed
            .iter()
            .filter(|(path, _)| SETTINGS_FILES.contains(&path.file_name()))
            .filter_map(|(path, _)| path.parent())
            .collect();
        build_roots.sort_unstable();
        build_roots.dedup();
        let (mut files, mut builds) = (Vec::new(), Vec::new());
        for (path, read) in listed {
            let name = path.file_name();
            let Some(reading) = reading(name) else {
                continue;
            };
            let unread = read.is_none();
            let hidden = || (None, Arc::new(OtherNames::hidden(reading)));
            let (key, names) = read.map_or_else(hidden, |(key, names)| (key, Arc::clone(names)));
            let of_a_tool = source_kind(name) == Some(SourceKind::Tools);
            let kept = if of_a_tool { &mut builds } else { &mut files };
            kept.push(OtherFile {
                path: path.clone(),
                key,
                unread,
                build_logic: in_build_src(path, &build_roots)
                    || (source_kind(name) == Some(SourceKind::BuildScript)
                        && !dirs(path).any(|dir| dir == SOURCE_DIR)),
                names,
            });
        }
        Self {
            files,
            builds,
            unlisted,
            build_roots,
            by_directory: OnceLock::new(),
            unread: Vec::new(),
            unread_by_name: OnceLock::new(),
            declared: Arc::default(),
            seen: Arc::default(),
            aspect: OnceLock::new(),
        }
    }

    /// With the builds in `directories` too, whose settings file has no entry.
    #[must_use]
    pub fn with_builds(mut self, directories: &[RelPath]) -> Self {
        if directories.is_empty() {
            return self;
        }
        self.build_roots.extend(directories.iter().cloned());
        self.build_roots.sort_unstable();
        self.build_roots.dedup();
        for file in self.files.iter_mut().chain(&mut self.builds) {
            file.build_logic |= in_build_src(&file.path, &self.build_roots);
        }
        self
    }

    /// These and the view's other files that have no summary, or one that a syntax error may have left without a type, in
    /// path order, those of [`Self::new`]'s languages and a `lombok.config` left out: what one of them declares may be
    /// in no table.
    #[must_use]
    pub fn with_unread<'a>(self, paths: impl IntoIterator<Item = &'a RelPath>) -> Self {
        let unread = paths
            .into_iter()
            .filter(|path| !is_other_source_name(path.file_name()))
            .cloned()
            .collect();
        Self {
            unread,
            unread_by_name: OnceLock::new(),
            ..self
        }
    }

    /// Whether a file of the indexed language has no whole summary ([`Self::with_unread`]).
    #[must_use]
    pub fn has_unread(&self) -> bool {
        !self.unread.is_empty()
    }

    /// Whether such a file, in whatever directory, is named `name`, `but` for one: the file that is known to be there.
    ///
    /// Pinned by: `source_tree::tests::should_find_an_unread_file_by_its_whole_name_when_it_is_in_any_directory`.
    #[must_use]
    pub fn has_unread_named(&self, name: &str, but: &RelPath) -> bool {
        let file = |at: &u32| usize::try_from(*at).ok().and_then(|at| self.unread.get(at));
        let of = |at: &u32| file(at).map_or("", |path| path.file_name());
        let by_name = self.unread_by_name.get_or_init(|| {
            let mut every: Vec<u32> = (0_u32..).take(self.unread.len()).collect();
            every.sort_by(|a, b| of(a).cmp(of(b)));
            every
        });
        let from = by_name.partition_point(|at| of(at) < name);
        let mut named = by_name.get(from..).unwrap_or(&[]).iter().map_while(|at| {
            let path = file(at)?;
            (path.file_name() == name).then_some(path)
        });
        named.any(|path| path != but)
    }

    /// The files that can see `path` and have an entry, in path order.
    pub fn seeing(&self, path: &RelPath) -> impl Iterator<Item = &OtherFile> {
        let build_logic = self.in_build_logic(path);
        self.files
            .iter()
            .filter(move |f| build_logic || !f.build_logic)
    }

    /// How many of the files that can see `path` `counts`, those without an entry among them.
    fn count(&self, path: &RelPath, counts: impl Fn(&OtherNames) -> bool) -> u32 {
        let files = self.seeing(path).filter(|f| counts(&f.names)).count();
        u32::try_from(files)
            .unwrap_or(u32::MAX)
            .saturating_add(self.unlisted)
    }

    /// Every file, whatever it can see: what may declare a symbol a workspace symbol search does
    /// not list.
    #[must_use]
    pub fn total(&self) -> u32 {
        u32::try_from(self.files.len())
            .unwrap_or(u32::MAX)
            .saturating_add(self.unlisted)
    }

    /// How many AspectJ files can weave `path`'s declarations (as [`Self::seen_from`]): an
    /// inter-type declaration or `declare parents` can change even a proved binding there.
    #[must_use]
    pub fn aspects_seen_from(&self, path: &RelPath) -> u32 {
        self.count(path, |names| names.reading() == Reading::AspectJ)
    }

    /// Which files' classes a tool may change while they are compiled, `adds` when a file of the indexed language adds to the
    /// classes of others by an aspect.
    ///
    /// **A plugin of javac** may change any. Where one is turned on is not followed: a script may be applied by any other.
    ///
    /// **AspectJ** changes what it compiles, and only where the view has a declaration that adds to a class, in whichever
    /// project: an aspect path brings it from another. A project is compiled with it when its build file, or one above it, turns
    /// the compiler on, or when it has files that only that compiler reads. A script that is no project's own may be applied
    /// by any, and a `pom.xml` for other modules may be the parent of any.
    ///
    /// What is below `src/<set>/resources` builds nothing here: a test's own projects. A file that is not read yet says yes, and
    /// a file of the indexed language that has no summary ([`Self::has_unread`]) may add to a class. That such a file may be
    /// written for a plugin is not said: every view with a source in another encoding would then prove nothing.
    ///
    /// **A premise:** no file that the last listing has no entry for turns on either.
    ///
    /// Pinned by: `source_tree::tests::should_know_whose_classes_a_tool_may_change_when_a_build_turns_it_on`.
    #[must_use]
    pub fn altered(&self, adds: bool) -> Altered {
        let says = |file: &OtherFile| {
            if file.unread {
                ToolSigns::UNKNOWN
            } else {
                file.names.tools()
            }
        };
        let of_builds = || {
            let scripts = self.files.iter().filter(|file| {
                source_kind(file.path.file_name()) == Some(SourceKind::BuildScript)
                    || (matches!(file.names.reading(), Reading::Kotlin | Reading::Groovy)
                        && self.in_build_logic(&file.path))
            });
            let every = scripts.chain(&self.builds);
            every.filter(|file| {
                // Where javac finds a plugin's file is a resource.
                file.names.reading() == Reading::PluginService || !is_a_resource(&file.path)
            })
        };
        if of_builds().any(|file| says(file).plugin) {
            return Altered::ByPlugin;
        }
        let aspects = || {
            let files = self.files.iter();
            files.filter(|file| file.names.reading() == Reading::AspectJ)
        };
        let adds = adds || self.has_unread();
        if !adds && !aspects().any(|file| says(file).adds_to_classes) {
            return Altered::None;
        }
        let built = of_builds()
            .filter(|file| says(file).compiles_aspects)
            .map(|file| file.configured(says(file).is_parent));
        let own = aspects().map(|file| project_of(&file.path));
        let mut within: Vec<Box<str>> = Vec::new();
        for directory in built.chain(own) {
            if directory.is_empty() {
                return Altered::All;
            }
            within.push(directory.into());
        }
        within.sort_unstable();
        // One below another is in it.
        within.dedup_by(|below, above| below.starts_with(&**above));
        if within.is_empty() {
            Altered::None
        } else {
            Altered::Below(within)
        }
    }

    /// Whether `path` lies in build logic: under a `buildSrc` directory, or in an included or
    /// nested build (below a directory with a [`SETTINGS_FILES`] file other than the root).
    #[must_use]
    pub fn in_build_logic(&self, path: &RelPath) -> bool {
        // Any `buildSrc`, even below a `src`: the doubt falls on counting a script.
        dirs(path).any(|dir| dir == BUILD_SRC_DIR)
            || self.build_roots.iter().any(|root| {
                path.as_str()
                    .strip_prefix(root.as_str())
                    .is_some_and(|rest| rest.starts_with('/'))
            })
    }

    /// Whether `a` and `b` are of one Gradle build: the nearest directory at or above each that holds a [`SETTINGS_FILES`]
    /// file is the same, the view's root standing for the last. A `buildSrc` is a build by itself, with such a file or
    /// without. A build that has only a `pom.xml` is not told from what is around it.
    ///
    /// Pinned by: `source_tree::tests::should_tell_two_builds_apart_when_a_settings_file_stands_between_them`.
    #[must_use]
    pub fn are_of_one_build(&self, a: &RelPath, b: &RelPath) -> bool {
        self.build_of(a) == self.build_of(b)
    }

    /// The directory of the build that `path` is of, and whether it is that build's `buildSrc`.
    fn build_of(&self, path: &RelPath) -> (&str, bool) {
        let below = |root: &str| {
            let rest = path.as_str().strip_prefix(root)?;
            rest.strip_prefix('/')
        };
        let nearest = self
            .build_roots
            .iter()
            .filter_map(|root| Some((root.as_str(), below(root.as_str())?)))
            .max_by_key(|(root, _)| root.len());
        let (root, rest) = nearest.unwrap_or(("", path.as_str()));
        let logic = rest.strip_prefix(BUILD_SRC_DIR);
        (root, logic.is_some_and(|rest| rest.starts_with('/')))
    }

    /// How many of these files can see a declaration in `path`, or declare what a name in
    /// `path` binds to: every source, and for a path in build logic the build scripts and
    /// `buildSrc`'s sources too.
    #[must_use]
    pub fn seen_from(&self, path: &RelPath) -> u32 {
        self.count(path, |_| true)
    }

    /// Whether a file in `path`'s own directory may declare the type `name`, or name it in a header: one that
    /// cannot be told apart counts, as does each that the last listing has no entry for, which may be in any
    /// directory. `cut` is read before each file; once it says to stop, one may.
    ///
    /// Pinned by: `source_tree::tests::should_ask_only_the_files_beside_when_a_type_may_be_declared_there`.
    #[must_use]
    pub fn may_declare_beside(&self, path: &RelPath, name: &str, cut: impl Fn() -> bool) -> bool {
        if self.unlisted > 0 {
            return true;
        }
        if self.files.is_empty() {
            return false;
        }
        let file = |at: &u32| usize::try_from(*at).ok().and_then(|at| self.files.get(at));
        let of = |at: &u32| file(at).map_or("", |f| f.path.directory());
        let by_directory = self.by_directory.get_or_init(|| {
            let mut every: Vec<u32> = (0_u32..).take(self.files.len()).collect();
            every.sort_by(|a, b| of(a).cmp(of(b)));
            every
        });
        let directory = path.directory();
        let from = by_directory.partition_point(|at| of(at) < directory);
        let types = TypeNames::new([(name, false)]);
        by_directory
            .get(from..)
            .unwrap_or(&[])
            .iter()
            .take_while(|at| of(at) == directory)
            .any(|at| cut() || file(at).is_none_or(|f| f.may_declare(&types)))
    }

    /// Whether a file of the view that no table holds may declare the type `name`, or name it in a header, wherever it
    /// is; one that cannot be told apart, and one of the indexed language without a summary
    /// ([`Self::with_unread`]), count only below the directory `within`, and each of another language that the last
    /// listing has no entry for counts. `cut` is read before each file; once it says to stop, one may.
    ///
    /// What the whole view says of a name is kept: a list asks it of every file that uses the name.
    ///
    /// Pinned by: `source_tree::tests::should_ask_the_whole_view_when_a_type_may_be_declared_in_a_module`.
    #[must_use]
    pub fn may_declare_in(&self, within: &str, name: &str, cut: impl Fn() -> bool) -> bool {
        let from = self.unread.partition_point(|f| f.as_str() < within);
        let unread = self.unread.get(from);
        if self.unlisted > 0 || unread.is_some_and(|f| f.as_str().starts_with(within)) {
            return true;
        }
        if self.files.is_empty() {
            return false;
        }
        let kept = || self.declared.lock().unwrap_or_else(PoisonError::into_inner);
        let known = kept().get(name).copied();
        let declared = match known {
            Some(declared) => declared,
            None => {
                let types = TypeNames::new([(name, false)]);
                for file in self.files.iter().filter(|f| !f.names.is_hidden()) {
                    if cut() {
                        return true;
                    }
                    if file.may_declare(&types) {
                        kept().insert(name.to_owned(), true);
                        return true;
                    }
                }
                kept().insert(name.to_owned(), false);
                false
            }
        };
        let by_path = |f: &OtherFile| f.path.as_str() < within;
        let below = self.files.partition_point(by_path);
        let below = self.files.get(below..).unwrap_or(&[]).iter();
        declared
            || below
                .take_while(|f| f.path.as_str().starts_with(within))
                .any(|f| cut() || f.names.is_hidden())
    }

    /// Whether a file of another language that can see `path` ([`Self::seeing`]) is seen to declare the top-level type
    /// `name` of `package` ([`OtherNames::declares`]): a name in `path` may then mean that one. One that is unread is
    /// passed over. `cut` is read before each file; once it says to stop, one is taken to.
    ///
    /// What the view says of a type is kept, apart for a path in build logic, which more files see: a list asks it of
    /// every file that imports the type.
    ///
    /// Pinned by: `source_tree::tests::should_see_a_type_declared_when_a_file_of_another_language_writes_it`,
    /// `::should_keep_what_it_said_apart_when_a_path_in_build_logic_asks_for_the_same_type` and `jfl-composition`'s
    /// `tests/definitions/unread.rs::should_ask_a_file_of_another_language_for_an_import_only_when_the_importing_file_sees_it`.
    #[must_use]
    pub fn seen_to_declare(
        &self,
        path: &RelPath,
        package: &str,
        name: &str,
        cut: impl Fn() -> bool,
    ) -> bool {
        if self.files.is_empty() {
            return false;
        }
        let kept = || self.seen.lock().unwrap_or_else(PoisonError::into_inner);
        let asked = (self.in_build_logic(path), format!("{package}.{name}"));
        let known = kept().get(&asked).copied();
        if let Some(seen) = known {
            return seen;
        }
        let mut seen = false;
        for file in self.seeing(path) {
            if cut() {
                return true;
            }
            if file.declares(package, name) {
                seen = true;
                break;
            }
        }
        kept().insert(asked, seen);
        seen
    }

    /// How many of the files that can see `path` could declare or name one of `types`, declared there
    /// ([`OtherNames::mention_any`]): one that names it and one that cannot be told apart count alike.
    /// `None` when `cut`, read before each file, said to stop.
    ///
    /// Pinned by: `source_tree::tests::should_count_only_the_files_that_could_name_the_target_when_it_is_asked_for`.
    #[must_use]
    pub fn mentioning(
        &self,
        path: &RelPath,
        types: &TypeNames<'_>,
        cut: impl Fn() -> bool,
    ) -> Option<u32> {
        self.count_until(path, cut, |file| file.may_declare(types))
    }

    /// How many of the files that can see `path` are seen to extend a type named as one of `types`
    /// ([`OtherNames::extends_any`]) and, if `method` is given, to declare one of that name. Evidence, where [`Self::mentioning`]
    /// counts each doubt: a file that cannot be told apart, and one that the last listing has no entry for, are none.
    /// `None` when `cut`, read before each file, said to stop.
    ///
    /// Pinned by: `jfl-composition`'s
    /// `tests/definitions/other_languages.rs::should_miss_an_implementation_only_when_a_file_is_seen_to_extend_the_type`.
    #[must_use]
    pub fn extending(
        &self,
        path: &RelPath,
        types: &TypeNames<'_>,
        method: Option<&str>,
        cut: impl Fn() -> bool,
    ) -> Option<u32> {
        let mut files = 0_u32;
        for file in self.seeing(path) {
            if cut() {
                return None;
            }
            let extends = file.names.extends_any(types)
                && method.is_none_or(|method| file.names.defines(method));
            files = files.saturating_add(u32::from(extends));
        }
        Some(files)
    }

    /// How many of the files that can see `path` may use `target`, declared there, where no name of
    /// theirs says so: their places are not the whole answer. Such a file reads so by itself
    /// ([`Mention::May`]), or could name one of the types that `lenders` has: a type of its own may
    /// lend the target to another supertype. The first type outside Java of such a chain writes the name of
    /// the Java type it extends, so no file counts for its own name here.
    ///
    /// A target that is `closed` is lent by none of them when each is in a language that refuses it; beside
    /// a file of any other language all count, since its type may be below one of theirs.
    ///
    /// `None` when `cut`, read before each file, said to stop.
    ///
    /// Pinned by: `source_tree::tests::should_count_only_the_files_that_could_name_the_target_when_it_is_asked_for`.
    #[must_use]
    pub fn hiding(
        &self,
        path: &RelPath,
        target: &NamedTarget<'_>,
        lenders: &Lenders<'_>,
        cut: impl Fn() -> bool,
    ) -> Option<u32> {
        let refused = lenders.closed
            && self
                .seeing(path)
                .all(|f| f.names.reading().lends_only_public());
        self.count_until(path, cut, |file| {
            file.names.mention(target) == Mention::May
                || (!refused && file.names.mention_any(&lenders.types))
        })
    }

    /// How many of the files that can see `path` may call one of `methods`, which no source declares (a field's generated
    /// accessors); 0 of no method.
    ///
    /// Pinned by: `jfl-composition`'s
    /// `tests/definitions/accessor_uses.rs::should_count_the_files_of_other_languages_when_they_may_call_an_accessor`.
    #[must_use]
    pub fn calling(&self, path: &RelPath, methods: &[String]) -> u32 {
        if methods.is_empty() {
            return 0;
        }
        self.count(path, |names| {
            methods.iter().any(|name| {
                let method = NamedTarget {
                    name,
                    kind: DeclKind::Method,
                    private: false,
                };
                names.mention(&method) != Mention::No
            })
        })
    }

    /// As [`Self::count`], by the file; `None` once `cut` says so.
    fn count_until(
        &self,
        path: &RelPath,
        cut: impl Fn() -> bool,
        counts: impl Fn(&OtherFile) -> bool,
    ) -> Option<u32> {
        let mut files = self.unlisted;
        for file in self.seeing(path) {
            if cut() {
                return None;
            }
            files = files.saturating_add(u32::from(counts(file)));
        }
        Some(files)
    }
}

/// What a listing returns for each file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListMode {
    /// Paths only: the walk reads directories and never stats a file.
    Paths,
    /// Paths and each file's [`FileStat`]: one more `lstat` per file.
    PathsAndStat,
}

/// A modification time: seconds and nanoseconds since the Unix epoch, as the filesystem keeps it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MTime {
    /// Whole seconds; negative before 1970.
    pub secs: i64,
    /// Nanoseconds within the second, below 1e9.
    pub nanos: u32,
}

/// What a stat tells freshness (plan §4.3): enough to see a write, a replacement or a truncation
/// without reading the file.
///
/// `ctime` is the part a user cannot set: a write, a `touch` that puts the mtime back and a new
/// link all move it, as Git relies on by default (`core.trustctime`). It is as good as the
/// system clock: set back, an old `ctime` can come again, and an equal stat then says no more than
/// size, mtime and inode do (ADR 0041). A filesystem that keeps none (FAT, exFAT) is not watched
/// ([`FsKind`]). It is no proof against a writable `mmap` (ADR 0037).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FileStat {
    /// Length in bytes.
    pub size: u64,
    /// Last modification.
    pub mtime: MTime,
    /// The inode number: an editor that saves by rename changes it.
    pub inode: u64,
    /// Last status change, set by the kernel.
    pub ctime: MTime,
    /// How many names the file has. Above one it can be written through a name no watch of the
    /// view covers, and no event says so (LSP-10).
    pub links: u64,
}

/// What [`SourceTree::stat_batch`] makes of a symbolic link.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Links {
    /// The stat of a link at the path itself (`lstat`); nothing is there when a directory on the way
    /// is a link.
    Keep,
    /// Nothing is there when the path or a directory on the way is a link: what
    /// [`SourceTree::stat`] and [`SourceTree::read`] see.
    Refuse,
}

/// One listed file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedFile {
    /// The path under the root.
    pub path: RelPath,
    /// Its stat, with [`ListMode::PathsAndStat`].
    pub stat: Option<FileStat>,
}

/// Why a directory (or a symbolic link) was left out on purpose. Not a gap: these are the rules
/// of plan §4.2 and §11.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Exclusion {
    /// It holds a `.git` file: a linked worktree, which is its own view (plan §4.2).
    NestedWorktree,
    /// It holds a `.git` directory: a nested repository, its own view.
    NestedRepository,
    /// `.claude/worktrees/`, where agent worktrees live, skipped whatever it holds (plan §4.2).
    AgentWorktrees,
    /// A build's output ([`BUILD_OUTPUT_DIRS`] beside a [`BUILD_FILES`] file) or tool state
    /// ([`TOOL_STATE_DIRS`]).
    BuildOutput,
    /// A symbolic link to a directory or a `.java` file, or that is a `lombok.config`: never followed, so nothing
    /// outside the root is listed (plan §11) and nothing inside it twice.
    Symlink,
}

/// Whether case counts when names are compared with the patterns of ignore files: what Git's `core.ignoreCase` says
/// (`RepoProbe::name_rules`), which `git init` turns on where the filesystem finds `a` under `A`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NameCase {
    /// Byte for byte.
    Exact,
    /// ASCII letters without regard to case, as Git folds no other.
    Ignored,
}

/// A path left out on purpose.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Skipped {
    /// The directory or link.
    pub path: RelPath,
    /// Which rule.
    pub why: Exclusion,
}

/// Why something under the root could not be listed: a gap in the listing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum UnlistedReason {
    /// A directory could not be read (permissions, or it vanished during the walk).
    Unreadable,
    /// A `.java` file whose name is not UTF-8: it has no [`RelPath`].
    NonUtf8Name,
    /// A path longer than [`jfl_domain::path::MAX_PATH_LEN`].
    PathTooLong,
    /// A file whose stat failed (it vanished between the directory read and the stat).
    StatFailed,
    /// The listing reached its file cap and stopped.
    TooManyFiles,
    /// A directory on another filesystem than the root's (a mount point): not walked, since
    /// the root's filesystem type says nothing about whether a watch sees its changes.
    OtherFilesystem,
    /// A listed file that Git may ignore: on its path is a name outside ASCII that Git composes before its rules
    /// see it, into what is not known ([`crate::names::composed`]), so no rule was asked. Listing again does not
    /// mend it ([`Listing::unsure_count`]).
    UnsureSpelling,
}

/// A gap in a listing.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Unlisted {
    /// The nearest path that names it, when there is one (a non-UTF-8 name has none).
    pub path: Option<RelPath>,
    /// What went wrong.
    pub why: UnlistedReason,
}

/// A listing of a root's files of the indexed languages (`languages`: `.java` today).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Listing {
    /// Every listed file, sorted by path, each once.
    pub files: Vec<ListedFile>,
    /// What the exclusion rules left out, sorted.
    pub skipped: Vec<Skipped>,
    /// The gaps, sorted, at most [`MAX_REPORTED_UNLISTED`].
    pub unlisted: Vec<Unlisted>,
    /// How many gaps there were in all.
    pub unlisted_count: u64,
    /// How many of those are [`UnlistedReason::UnsureSpelling`]: another listing of the same tree has them too.
    pub unsure_count: u64,
    /// Other JVM languages' sources, Gradle build scripts and `lombok.config`s ([`is_other_source_name`]), under
    /// the same exclusion rules as `.java` files and stat'ed as they are: never among `files`,
    /// sorted by path, at most [`MAX_LISTED_OTHER`] (IDX-16, IDX-34). A `lombok.config` that an ignore pattern hides is
    /// listed too, since Lombok reads it, unless a directory above it is hidden; one that is a link is in `skipped`
    /// (IDX-68).
    pub other: Vec<ListedFile>,
    /// How many there were in all, a name that is not a [`RelPath`] included.
    pub other_count: u64,
    /// Every directory below the root the rules admitted and the walk read, sorted: what a watch
    /// has to hold for the view's changes to be heard ([`Hints::uncovered`], LSP-10).
    pub dirs: Vec<RelPath>,
    /// The `.gitignore` files that decided this listing and can change with no event in the tree:
    /// a file with other names, or a mount point. Sorted.
    pub indirect_ignores: Vec<RelPath>,
    /// The `.gitignore` files that are symbolic links, sorted: none of their rules decided this
    /// listing, as Git from 2.32 has it. An older Git follows them
    /// (`RepoProbe::follows_linked_ignores`), and what one re-includes may then be missing here.
    pub linked_ignores: Vec<RelPath>,
    /// How many ignore files Git may read have rules this listing does not know. It hides nothing
    /// below one, so it holds more than Git shows, never less: no gap, but worth a warning.
    pub unknown_ignores: u64,
    /// The mount points below the root that are no directory and are on the root's own filesystem,
    /// sorted: a write to one raises no event, not even through the view's own path (the watch
    /// hears the directory the file is really in). One from another filesystem is a gap.
    pub mounted: Vec<RelPath>,
}

impl Listing {
    /// Whether the listing saw everything its rules let it see.
    #[must_use]
    pub fn is_complete(&self) -> bool {
        self.unlisted_count == 0
    }

    /// Records a gap, keeping at most [`MAX_REPORTED_UNLISTED`] of them.
    pub fn record_unlisted(&mut self, gap: Unlisted) {
        self.unlisted_count = self.unlisted_count.saturating_add(1);
        if gap.why == UnlistedReason::UnsureSpelling {
            self.unsure_count = self.unsure_count.saturating_add(1);
        }
        if self.unlisted.len() < MAX_REPORTED_UNLISTED {
            self.unlisted.push(gap);
        }
    }

    /// Moves `other`'s gaps here, keeping at most [`MAX_REPORTED_UNLISTED`] in all and counting every one.
    pub fn take_unlisted(&mut self, other: &mut Self) {
        self.unlisted_count = self
            .unlisted_count
            .saturating_add(mem::take(&mut other.unlisted_count));
        self.unsure_count = self
            .unsure_count
            .saturating_add(mem::take(&mut other.unsure_count));
        let room = MAX_REPORTED_UNLISTED.saturating_sub(self.unlisted.len());
        let gaps = mem::take(&mut other.unlisted);
        self.unlisted.extend(gaps.into_iter().take(room));
    }

    /// Counts a file [`is_other_source_name`] names, keeping its path while fewer than
    /// [`MAX_LISTED_OTHER`] are kept (`None`, counted only: a name that is not a [`RelPath`], or a
    /// file whose stat failed).
    pub fn record_other(&mut self, file: Option<ListedFile>) {
        self.other_count = self.other_count.saturating_add(1);
        if let Some(file) = file
            && self.other.len() < MAX_LISTED_OTHER
        {
            self.other.push(file);
        }
    }

    /// Sorts every part, so equal trees give equal listings.
    pub fn sort(&mut self) {
        self.files.sort_unstable_by(|a, b| a.path.cmp(&b.path));
        self.skipped.sort_unstable();
        self.unlisted.sort_unstable();
        self.other.sort_unstable_by(|a, b| a.path.cmp(&b.path));
        self.dirs.sort_unstable();
        self.indirect_ignores.sort_unstable();
        self.linked_ignores.sort_unstable();
        self.mounted.sort_unstable();
    }
}

/// A bounded read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadBytes {
    /// At most the limit's bytes, from the start of the file.
    pub bytes: Vec<u8>,
    /// The file held more than the limit.
    pub truncated: bool,
}

/// Why a watcher failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WatchErrorKind {
    /// None is left of something a watch needs. On Linux one of three, which the error does not
    /// always tell apart: the user's watches (`fs.inotify.max_user_watches`), the user's inotify
    /// instances (`fs.inotify.max_user_instances`) or the process's file descriptors (`ulimit -n`).
    /// On macOS the descriptors too, or the process's FSEvents root budget, about one root per
    /// twelve descriptors of `RLIMIT_NOFILE`.
    LimitReached,
    /// Any other I/O error.
    Io,
    /// The watcher reported something else.
    Other,
}

/// Why every path under the root may have changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RescanReason {
    /// The hint queue filled up; its paths were dropped and counted.
    QueueFull,
    /// The operating system's own event queue overflowed (inotify `IN_Q_OVERFLOW`, FSEvents'
    /// must-scan flag).
    WatcherOverflow,
    /// A change at a path with no name under the root: the root itself, a path outside it, or a
    /// name that is not UTF-8.
    Unnamed,
    /// The watcher reported an error, or a directory could not be watched: part of the tree may
    /// now be unwatched, so later changes there may go unhinted.
    WatcherError(WatchErrorKind),
    /// The watch ended (its backend stopped): nothing is hinted any more.
    WatchEnded,
}

impl RescanReason {
    const ALL: [Self; 7] = [
        Self::QueueFull,
        Self::WatcherOverflow,
        Self::Unnamed,
        Self::WatcherError(WatchErrorKind::LimitReached),
        Self::WatcherError(WatchErrorKind::Io),
        Self::WatcherError(WatchErrorKind::Other),
        Self::WatchEnded,
    ];

    fn bit(self) -> u8 {
        match self {
            Self::QueueFull => 1,
            Self::WatcherOverflow => 1 << 1,
            Self::Unnamed => 1 << 2,
            Self::WatcherError(WatchErrorKind::LimitReached) => 1 << 3,
            Self::WatcherError(WatchErrorKind::Io) => 1 << 4,
            Self::WatcherError(WatchErrorKind::Other) => 1 << 5,
            Self::WatchEnded => 1 << 6,
        }
    }

    /// Whether this reason means the watch may have stopped seeing part of the tree for good,
    /// not just lost some events: one rescan does not make the view safe again.
    #[must_use]
    pub fn degrades_the_watch(self) -> bool {
        matches!(self, Self::WatcherError(_) | Self::WatchEnded)
    }
}

/// Every reason a rescan was asked for since the last one was taken: none is ever hidden behind
/// another (a lost watch behind a full queue, say).
///
/// Pinned by: `hints::tests::should_keep_every_reason_when_rescans_pile_up`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct RescanReasons(u8);

impl RescanReasons {
    /// The set holding only `reason`.
    #[must_use]
    pub fn of(reason: RescanReason) -> Self {
        Self(reason.bit())
    }

    /// Adds `reason`.
    pub fn insert(&mut self, reason: RescanReason) {
        self.0 |= reason.bit();
    }

    /// Whether `reason` is in the set.
    #[must_use]
    pub fn contains(self, reason: RescanReason) -> bool {
        self.0 & reason.bit() != 0
    }

    /// The reasons, in a fixed order.
    pub fn iter(self) -> impl Iterator<Item = RescanReason> {
        RescanReason::ALL
            .into_iter()
            .filter(move |reason| self.contains(*reason))
    }

    /// Whether any reason [degrades the watch](RescanReason::degrades_the_watch).
    #[must_use]
    pub fn degrade_the_watch(self) -> bool {
        self.iter().any(RescanReason::degrades_the_watch)
    }
}

/// Everything may have changed: reconcile the whole view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rescan {
    /// Every reason since the last rescan was taken.
    pub reasons: RescanReasons,
    /// The path hints this rescan replaced.
    pub dropped: u64,
}

/// A watcher's hint (plan §4.3): a reason to reconcile early, never a fact; the reconcile decides
/// what changed. Hints are not a complete record of changes: a change no hint names and no rescan
/// covers (the gaps `jfl_adapter_fs::watch` lists) is seen only by a request's own stat of that
/// file or by the next full reconcile, so a view must not claim `complete=true` from hints alone
/// (IDX-09's obligations, in its card).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Hint {
    /// Something at this path changed: a file written, created, removed or renamed, or a
    /// directory created, removed or renamed. For a directory, anything under it may have changed
    /// too (a rename reports only the directory). A new directory's hint is handed out only once
    /// the directory is watched, so a scan of it on the hint misses nothing written later
    /// (watch, then scan).
    Changed(RelPath),
    /// Something may have changed anywhere under the root.
    Rescan(Rescan),
    /// Files changed that no view lists or reads ([`hint_excluded`] by their extension). What a look read of the build may be
    /// among them. Handed out before every path that waits, a cookie's too.
    Beside(Beside),
}

/// The files of a [`Hint::Beside`], merged until it is taken: a build that writes thousands is one hint.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Beside {
    /// The first of them, each once, at most [`Beside::NAMED`].
    pub paths: Vec<RelPath>,
    /// Whether there were more.
    pub more: bool,
}

impl Beside {
    /// How many are named: an editor that saves by a file of its own beside the source makes one or two.
    pub const NAMED: usize = 16;

    pub(crate) fn add(&mut self, path: RelPath) {
        if self.more || self.paths.contains(&path) {
            return;
        }
        if self.paths.len() < Self::NAMED {
            self.paths.push(path);
        } else {
            self.more = true;
        }
    }
}

/// What a change names, as far as the watcher knows: the extension rule of [`hint_excluded`]
/// applies only to files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HintSubject {
    /// A regular file (written, created, removed).
    File,
    /// A directory.
    Directory,
    /// Unknown: a rename, or an event that does not say.
    Unknown,
}

/// Why a `SourceTree` call failed. The values carry no part of a path (fnd §5 rule 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SourceTreeError {
    /// The root does not exist.
    #[error("the root does not exist")]
    RootNotFound,
    /// The root is not a directory.
    #[error("the root is not a directory")]
    RootNotADirectory,
    /// The file does not exist.
    #[error("the file does not exist")]
    NotFound,
    /// The path names something other than a regular file.
    #[error("the path is not a regular file")]
    NotAFile,
    /// The operating system refused access.
    #[error("permission denied")]
    PermissionDenied,
    /// Any other I/O error.
    #[error("I/O error: {0}")]
    Io(std::io::ErrorKind),
    /// The watcher could not be started.
    #[error("the watcher could not start")]
    WatchFailed(WatchErrorKind),
    /// The blocking job did not finish (the pool shut down).
    #[error("interrupted")]
    Interrupted,
}

impl From<crate::blocking::Interrupted> for SourceTreeError {
    fn from(_: crate::blocking::Interrupted) -> Self {
        Self::Interrupted
    }
}

/// What kind of filesystem a root lives on, as `statfs` names it: whether a watch on it can be
/// trusted to see every change (ADR 0037, `doc/formal-models.md`, IDX-09's obligation 4).
///
/// Only [`FsKind::Local`] is watched. The rule is an allowlist of local filesystems, never a list
/// of bad ones: a filesystem this list does not know (a new one, a stacked one) is
/// [`FsKind::Other`] and is opened unwatched, so its answers are incomplete rather than wrong.
///
/// Pinned by: `source_tree::tests::should_watch_only_a_known_local_filesystem_when_classifying`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FsKind {
    /// A local disk filesystem whose changes inotify or FSEvents report (ext4, xfs, btrfs,
    /// tmpfs, zfs, APFS, HFS+, …).
    Local,
    /// A network filesystem: changes made by another client raise no event here (NFS, SMB/CIFS,
    /// 9p, AFS, Ceph, …).
    Network,
    /// A FUSE filesystem (sshfs, virtiofs, macFUSE): the daemon behind it decides what is
    /// reported, often nothing.
    Fuse,
    /// An overlay filesystem: a change to a lower layer raises no event on the overlay.
    Overlay,
    /// Any other filesystem, or one whose type could not be read.
    Other,
}

/// Linux `statfs` magic numbers (`linux/magic.h`) of the local filesystems a watch can trust. FAT and
/// exFAT are left out: they keep no `ctime`, which is what proves a file unchanged where no event
/// comes (LSP-10), so a view on them is never complete.
const LINUX_LOCAL: [u64; 18] = [
    0xEF53,      // ext2, ext3, ext4
    0x5846_5342, // xfs
    0x9123_683E, // btrfs
    0x0102_1994, // tmpfs
    0x8584_58F6, // ramfs
    0x2FC1_2FC1, // zfs
    0xF2F5_2010, // f2fs
    0xCA45_1A4E, // bcachefs
    0x5265_4973, // reiserfs
    0x3153_464A, // jfs
    0x3434,      // nilfs2
    0x482B,      // hfsplus
    0x7366_746E, // ntfs3
    0x5346_544E, // ntfs
    0x1501_3346, // udf
    0x7371_7368, // squashfs
    0xE0F5_E1E2, // erofs
    0x9660,      // iso9660
];

/// Linux `statfs` magic numbers of the network filesystems.
const LINUX_NETWORK: [u64; 11] = [
    0x6969,      // nfs
    0x517B,      // smb
    0xFE53_4D42, // smb2
    0xFF53_4D42, // cifs
    0x0102_1997, // v9fs (9p)
    0x0BD0_0BD0, // lustre
    0x00C3_6400, // ceph
    0x5346_414F, // afs
    0x6B41_4653, // kafs
    0x7375_7245, // coda
    0x564C,      // ncp
];

impl FsKind {
    /// Whether a watch on this filesystem is trusted: only a local one.
    #[must_use]
    pub fn watchable(self) -> bool {
        self == Self::Local
    }

    /// The kind of a Linux `statfs` `f_type`.
    #[must_use]
    pub fn from_linux_magic(magic: u64) -> Self {
        match magic {
            0x6573_5546 => Self::Fuse,
            0x794C_7630 => Self::Overlay,
            m if LINUX_NETWORK.contains(&m) => Self::Network,
            m if LINUX_LOCAL.contains(&m) => Self::Local,
            _ => Self::Other,
        }
    }

    /// The kind of a BSD or macOS `statfs` `f_fstypename`.
    #[must_use]
    pub fn from_bsd_name(name: &str) -> Self {
        match name {
            "apfs" | "hfs" | "ufs" | "zfs" | "tmpfs" | "cd9660" => Self::Local,
            "nfs" | "smbfs" | "afpfs" | "webdav" | "ftp" => Self::Network,
            n if n.contains("fuse") => Self::Fuse,
            _ => Self::Other,
        }
    }
}

/// The name of a cookie file (ADR 0037): `.jfl-cookie-<owner>-<stamp>` in the view's root, where
/// `owner` names the daemon that writes it (so a second daemon's cookies, another user's on a
/// shared worktree, are never taken for this one's) and `stamp` the cookie's place on the clock;
/// `-<attempt>` follows when an earlier attempt found a file of that name already there (one is
/// never removed to make room). The name passes [`hint_excluded`] (one leading dot, no other)
/// and is never listed (not `.java`). `None` when `owner` holds anything but ASCII letters and
/// digits.
///
/// Pinned by: `source_tree::tests::should_read_back_a_cookie_stamp_when_the_owner_wrote_it`.
#[must_use]
pub fn cookie_name(owner: &str, stamp: u64, attempt: u32) -> Option<RelPath> {
    if !is_owner(owner) {
        return None;
    }
    let name = if attempt == 0 {
        format!("{COOKIE_PREFIX}{owner}-{stamp}")
    } else {
        format!("{COOKIE_PREFIX}{owner}-{stamp}-{attempt}")
    };
    RelPath::new(&name).ok()
}

fn is_owner(owner: &str) -> bool {
    !owner.is_empty() && owner.bytes().all(|b| b.is_ascii_alphanumeric())
}

fn is_digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}

/// Whether `name`, a file name in a view's root, is exactly a cookie of any daemon
/// ([`cookie_name`]'s shape): what a sweep of stale cookies may remove, and nothing else.
///
/// Pinned by: `source_tree::tests::should_read_back_a_cookie_stamp_when_the_owner_wrote_it`.
#[must_use]
pub fn is_cookie_name(name: &str) -> bool {
    let Some(rest) = name.strip_prefix(COOKIE_PREFIX) else {
        return false;
    };
    let mut parts = rest.split('-');
    let (Some(owner), Some(stamp)) = (parts.next(), parts.next()) else {
        return false;
    };
    let attempt_ok = parts.next().is_none_or(is_digits);
    is_owner(owner) && is_digits(stamp) && attempt_ok && parts.next().is_none()
}

/// What every cookie file's name starts with.
pub const COOKIE_PREFIX: &str = ".jfl-cookie-";

/// Whether `path` is a cookie file of any daemon: never a source change.
#[must_use]
pub fn is_cookie(path: &RelPath) -> bool {
    path.as_str().starts_with(COOKIE_PREFIX) && !path.as_str().contains('/')
}

/// The stamp of `path` when it is a cookie `owner` wrote ([`cookie_name`], any attempt).
#[must_use]
pub fn cookie_stamp(owner: &str, path: &RelPath) -> Option<u64> {
    if !is_cookie_name(path.as_str()) {
        return None;
    }
    let rest = path.as_str().strip_prefix(COOKIE_PREFIX)?;
    let after = rest.strip_prefix(owner)?.strip_prefix('-')?;
    after.split('-').next()?.parse().ok()
}

/// A stream of [`Hint`]s from one watch; dropping it stops the watch.
pub trait Hints: Send {
    /// The next hint, if one is waiting. May block to watch a new directory, or to read what the
    /// hint is checked against, before the hint is handed out: call it off the async runtime (an
    /// async caller uses [`Hints::next_ready`]).
    fn try_next(&mut self) -> Option<Hint>;

    /// The next hint, if one is waiting, without waiting for one: [`Hints::try_next`] for a caller
    /// on the async runtime. Whatever blocks before the hand-out runs off the runtime (the fs
    /// watch's `settle` and mount-table read run on its blocking pool, fnd §4.4 rule 3). No
    /// default: an implementation says how it keeps blocking work off the runtime, and only one
    /// that never blocks (a bare queue) may answer with `try_next`. Cancel-safe: a dropped future
    /// loses no hint.
    ///
    /// Pinned by the `source_tree` contract suite, whose hint cases run through both takes.
    fn next_ready(&mut self) -> impl Future<Output = Option<Hint>> + Send;

    /// The next hint, waiting for one; `None` once the watch has ended and its last hint (a
    /// [`RescanReason::WatchEnded`] rescan) was taken. Cancel-safe: a hint is taken only when the
    /// future resolves.
    fn next(&mut self) -> impl Future<Output = Option<Hint>> + Send;

    /// Those of `dirs`, directories below the root, whose changes this watch does not hear now. A
    /// directory it leaves out of the answer raises a hint for every change in it, from the moment
    /// it was first left out until it is gone from that path. The default is every one: a watch
    /// that does not say what it covers is never relied on (LSP-10).
    ///
    /// Pinned by the `source_tree` contract suite (`watch_hears_what_it_covers`).
    fn uncovered(&self, dirs: &[RelPath]) -> Vec<RelPath> {
        dirs.to_vec()
    }
}

/// What [`SourceTree::roots_seen`] answers.
pub type RootsSeen =
    core::pin::Pin<Box<dyn Future<Output = Vec<Result<RootSeen, SourceTreeError>>> + Send>>;

/// A worktree's source files (plan §6.4). Every call takes the worktree root; paths below it are
/// [`RelPath`]s, which cannot leave it by name.
///
/// **Nor through a symbolic link** (plan §11, IDX-39): a path is in the tree only if no component of
/// it below the root is a link. [`SourceTree::read`], [`SourceTree::stat`] and
/// [`SourceTree::prefetch`] find nothing at any other, in the call that would open it, so whoever
/// admitted the path (a listing, Git's index, a request) and whenever a link took its place, no text
/// behind one is ever a view's. A listing's links are [`Exclusion::Symlink`].
///
/// What any implementation must do is the `source_tree` contract suite
/// (`jfl_testkit::contracts::source_tree`).
pub trait SourceTree: Send + Sync {
    /// The live watch [`SourceTree::watch`] returns.
    type Watch: Hints;

    /// Lists the `.java` regular files under `root`, applying `.gitignore` and [`exclusion`].
    /// Symbolic links are never followed, one that is a `.gitignore` included. A tracked file that matches a `.gitignore` pattern is
    /// not listed, though Git still tracks it: a caller that must know every tracked file unions
    /// the listing with the repository's. Cancel-safe (it only reads).
    fn list(
        &self,
        root: &FileUri,
        mode: ListMode,
    ) -> impl Future<Output = Result<Listing, SourceTreeError>> + Send;

    /// [`SourceTree::list`] with names compared with ignore patterns as `names` says; the paths listed are the
    /// disk's either way. Where Git compares another spelling of a name, and it is not known which
    /// ([`crate::names::composed`]), no rule hides it or anything below it, and each file so listed is a gap
    /// ([`UnlistedReason::UnsureSpelling`]). The default knows only
    /// [`NameRules::BYTES`]: for any other its listing has a gap, since `!keep.java` would show
    /// `Keep.java` again. Cancel-safe.
    ///
    /// Pinned by the `source_tree` contract suite (`honours_gitignore_without_case`,
    /// `honours_gitignore_by_the_composed_name`).
    fn list_matching(
        &self,
        root: &FileUri,
        mode: ListMode,
        names: NameRules,
    ) -> impl Future<Output = Result<Listing, SourceTreeError>> + Send {
        async move {
            let mut listing = self.list(root, mode).await?;
            if names != NameRules::BYTES {
                listing.record_unlisted(Unlisted {
                    path: None,
                    why: UnlistedReason::Unreadable,
                });
            }
            Ok(listing)
        }
    }

    /// Reads at most `limit` bytes of the regular file `root/path`; `NotFound` when a link is on the
    /// way or at the path. Cancel-safe.
    ///
    /// Pinned by the `source_tree` contract suite (`reaches_nothing_through_a_link`).
    fn read(
        &self,
        root: &FileUri,
        path: &RelPath,
        limit: usize,
    ) -> impl Future<Output = Result<ReadBytes, SourceTreeError>> + Send;

    /// The file `name` of each directory above `root`, the nearest first and none where nothing is: its content,
    /// `None` when it is there and cannot be read whole within `limit` bytes, a link and what is no regular file
    /// among them. Of what is outside the root nothing else is ever read, and only for a `lombok.config`, which a
    /// build reads there too ([`crate::lombok_config`]). Cancel-safe.
    ///
    /// The default runs [`SourceTree::look_above`] here.
    ///
    /// Pinned by the `source_tree` contract suite (`reads_what_is_above_the_root`).
    fn read_above(
        &self,
        root: &FileUri,
        name: &'static str,
        limit: usize,
    ) -> impl Future<Output = Above> + Send {
        core::future::ready(self.look_above(root, name, limit)())
    }

    /// [`SourceTree::read_above`] for the caller to run where it may block: each pin looks there, in the job of
    /// [`RepoProbe::snapshot_and`](crate::RepoProbe::snapshot_and), since a job of its own costs more than the look
    /// (`doc/bench/README.md`, "The look above the root").
    ///
    /// The default knows nothing.
    ///
    /// Pinned by the `source_tree` contract suite (`reads_what_is_above_the_root`).
    fn look_above(&self, root: &FileUri, name: &'static str, limit: usize) -> LookAbove {
        let _ = (root, name, limit);
        Box::new(|| Err(SourceTreeError::Io(std::io::ErrorKind::Unsupported)))
    }

    /// What is at `root` now: what tells a view its directory is gone or another is there
    /// ([`RootSeen::fate`]). Nothing at the path is an answer; a root or a directory above it that
    /// cannot be asked (permissions, an I/O error) is an error. Cancel-safe.
    ///
    /// The default knows nothing: a view of such a tree is never closed.
    ///
    /// Pinned by the `source_tree` contract suite (`tells_a_root_from_the_next_at_its_path`).
    fn root_seen(
        &self,
        root: &FileUri,
    ) -> impl Future<Output = Result<RootSeen, SourceTreeError>> + Send {
        let _ = root;
        core::future::ready(Err(SourceTreeError::Io(std::io::ErrorKind::Unsupported)))
    }

    /// [`SourceTree::root_seen`] of each of `roots`, in order, in one job however many they are: the
    /// daemon's look at every open view. The future borrows nothing, so it can be kept and asked
    /// again later rather than awaited; it is empty when the job was lost.
    ///
    /// The default knows nothing, as [`SourceTree::root_seen`]'s.
    ///
    /// Pinned by the `source_tree` contract suite (`tells_a_root_from_the_next_at_its_path`).
    fn roots_seen(&self, roots: Vec<FileUri>) -> RootsSeen {
        let _ = roots;
        Box::pin(core::future::ready(Vec::new()))
    }

    /// Stats the regular file `root/path`; `NotFound` as [`SourceTree::read`] has it. Cancel-safe.
    ///
    /// Pinned by the `source_tree` contract suite (`reaches_nothing_through_a_link`).
    fn stat(
        &self,
        root: &FileUri,
        path: &RelPath,
    ) -> impl Future<Output = Result<FileStat, SourceTreeError>> + Send;

    /// Stats every one of `root/paths`, whatever is there, in one job on the blocking pool: a hand-off
    /// to the pool costs more than ten stats (`doc/bench/README.md`), so the caller cuts a long
    /// list into a few batches rather than one call per path. In `paths`' order: `Ok(None)` when
    /// nothing is there ([`Links`] says when a link is something), `Err` when it could not be told. The default cannot
    /// tell, so a caller proves nothing with it. Cancel-safe.
    ///
    /// Pinned by the `source_tree` contract suite (`stats_a_batch`).
    fn stat_batch(
        &self,
        root: &FileUri,
        paths: Vec<RelPath>,
        links: Links,
    ) -> impl Future<Output = Vec<Result<Option<FileStat>, SourceTreeError>>> + Send {
        let _ = (root, links);
        let unknown = || Err(SourceTreeError::Io(std::io::ErrorKind::Unsupported));
        core::future::ready(paths.iter().map(|_| unknown()).collect())
    }

    /// Asks the operating system to start reading at most the first `limit` bytes of each regular
    /// file `root/paths` (the limit of the [`SourceTree::read`]s to come) ahead of those reads,
    /// without waiting for the disk: a hint, never a fact. It returns nothing, and no stat, read or answer depends on it; a path that
    /// is missing, not a regular file or unreadable is passed over. The default does nothing.
    /// Cancel-safe.
    ///
    /// Pinned by the `source_tree` contract suite (`prefetch_is_only_a_hint`).
    fn prefetch(
        &self,
        root: &FileUri,
        paths: &[RelPath],
        limit: usize,
    ) -> impl Future<Output = ()> + Send {
        let _ = (root, paths, limit);
        core::future::ready(())
    }

    /// Whether each regular file `root/paths` may write `name` as a word of its code, by a look at its
    /// first `limit` bytes, unparsed: what a references question reads first of a view that is not
    /// indexed yet (LSP-09). In `paths`' order. `true` whenever it cannot be told: a file that holds
    /// more, spells something with a Unicode escape, or could not be read. The default cannot tell.
    /// Cancel-safe.
    ///
    /// Pinned by the `source_tree` contract suite (`misses_no_file_that_may_write_a_name`).
    fn may_write(
        &self,
        root: &FileUri,
        paths: Vec<RelPath>,
        name: &str,
        limit: usize,
    ) -> impl Future<Output = Vec<bool>> + Send {
        let _ = (root, name, limit);
        core::future::ready(vec![true; paths.len()])
    }

    /// Starts watching `root`: what the watch covers is established when the future resolves, so
    /// a caller watches first and lists second. Later changes are hinted, except those
    /// [`hint_excluded`] leaves out and those in a directory it does not cover
    /// ([`Hints::uncovered`]: a build's output, a nested root); a change is hinted as [`hinted_path`]
    /// names it; a new directory's hint is handed out only once it is watched;
    /// whatever the watch cannot cover is a [`Rescan`]. Cancel-safe: a dropped future's watch is
    /// dropped with it.
    fn watch(
        &self,
        root: &FileUri,
    ) -> impl Future<Output = Result<Self::Watch, SourceTreeError>> + Send;

    /// The kind of filesystem `root` lives on (`statfs`). The default, for an implementation
    /// that cannot tell, is [`FsKind::Other`]: a view it serves is never watched, so never
    /// claims `complete` (ADR 0037). Cancel-safe.
    fn filesystem(
        &self,
        root: &FileUri,
    ) -> impl Future<Output = Result<FsKind, SourceTreeError>> + Send {
        let _ = root;
        core::future::ready(Ok(FsKind::Other))
    }

    /// Removes the stale cookies in `root`: regular files directly in it whose name is exactly a
    /// cookie's ([`is_cookie_name`], any daemon's) and whose mtime is before `before`; never
    /// through a link, never anything else. A daemon stopped between creating a cookie and
    /// removing it leaves one, which `git status` would show and `git add -A` commit. Returns
    /// how many were removed. The default removes none. Cancel-safe.
    fn sweep_cookies(
        &self,
        root: &FileUri,
        before: MTime,
    ) -> impl Future<Output = Result<u64, SourceTreeError>> + Send {
        let _ = (root, before);
        core::future::ready(Ok(0))
    }

    /// Creates the file `root/name` and removes it again: a cookie (ADR 0037), whose events reach
    /// a live watch of `root` through the same in-order stream as every change made before it, as
    /// its hint or folded into a rescan that waits when they arrive, never neither (the
    /// `source_tree` contract's `cookie_follows_earlier_changes`).
    /// `name` is a [`cookie_name`]. A file already of that name is left alone and the call fails
    /// with `Io(AlreadyExists)`; the caller tries the next attempt's name. The default refuses
    /// (`Io(Unsupported)`): the cookie is then lost and the answer incomplete, never wrong.
    fn write_cookie(
        &self,
        root: &FileUri,
        name: &RelPath,
    ) -> impl Future<Output = Result<(), SourceTreeError>> + Send {
        let _ = (root, name);
        core::future::ready(Err(SourceTreeError::Io(std::io::ErrorKind::Unsupported)))
    }
}

/// [`SourceTree::look_above`]'s look. It blocks.
pub type LookAbove = Box<dyn FnOnce() -> Above + Send>;

/// What [`SourceTree::read_above`] found.
pub type Above = Result<Vec<Option<Vec<u8>>>, SourceTreeError>;

/// What sits at `<dir>/.git`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GitEntry {
    /// A file: `dir` is a linked worktree.
    File,
    /// A directory: `dir` is a repository.
    Dir,
}

/// What `lstat` found at `<dir>/.git`, symbolic links not followed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GitMarker {
    /// A directory.
    Dir,
    /// A regular file.
    File,
    /// A symbolic link, dangling or not.
    Symlink,
    /// Anything else: a FIFO, a socket, a device.
    Other,
}

impl GitMarker {
    /// The marker for an entry of this type (from `std::fs::FileType`, which this crate may not
    /// name).
    #[must_use]
    pub fn of(is_dir: bool, is_file: bool, is_symlink: bool) -> Self {
        match (is_dir, is_file, is_symlink) {
            (true, _, _) => Self::Dir,
            (_, true, _) => Self::File,
            (_, _, true) => Self::Symlink,
            _ => Self::Other,
        }
    }
}

/// Whether a directory holding `found` at `.git` is a nested root, and of which kind: **any**
/// entry counts, whatever its type and wherever a link points (plan §4.2). The one rule the
/// listing (`jfl-adapter-fs`, which skips such a directory) and root resolution
/// (`jfl-adapter-git`, which binds a request below it to it, never to the parent) share, so a file
/// a view never lists is never answered from that view. A directory is a repository; anything else
/// a linked worktree (or a broken one, which resolution refuses).
///
/// Pinned by: `source_tree::tests::should_call_any_git_entry_a_nested_root_when_one_is_found`.
#[must_use]
pub fn nested_root(found: Option<GitMarker>) -> Option<GitEntry> {
    found.map(|marker| match marker {
        GitMarker::Dir => GitEntry::Dir,
        GitMarker::File | GitMarker::Symlink | GitMarker::Other => GitEntry::File,
    })
}

/// The rule for one directory below the root (never the root itself): `None` to walk into it.
///
/// `parent` is its parent's name (`None` when the parent is the root, whose name is not part of
/// the tree); `git` says what `<dir>/.git` is, and `parent_has_build_file` whether a
/// [`BUILD_FILES`] file sits beside it. Both are asked only when the cheaper name rules have not
/// decided, so an adapter stats as little as it can.
///
/// The name `.git` itself is reported as `None` by this function: the caller never walks into a
/// `.git` directory and never lists a `.git` file, and neither is a skipped directory worth
/// reporting (see [`is_git_metadata`]).
///
/// Pinned by: `source_tree::tests::should_skip_a_directory_when_a_rule_of_plan_4_2_applies` and
/// the `source_tree` contract suite.
pub fn exclusion(
    parent: Option<&str>,
    name: &str,
    git: impl FnOnce() -> Option<GitEntry>,
    parent_has_build_file: impl FnOnce() -> bool,
) -> Option<Exclusion> {
    if TOOL_STATE_DIRS.contains(&name) {
        return Some(Exclusion::BuildOutput);
    }
    if parent == Some(".claude") && name == "worktrees" {
        return Some(Exclusion::AgentWorktrees);
    }
    match git() {
        Some(GitEntry::File) => return Some(Exclusion::NestedWorktree),
        Some(GitEntry::Dir) => return Some(Exclusion::NestedRepository),
        None => {}
    }
    if BUILD_OUTPUT_DIRS.contains(&name) && parent_has_build_file() {
        return Some(Exclusion::BuildOutput);
    }
    None
}

/// Whether `name` is Git's own metadata (`.git`), which a walk never enters or lists.
#[must_use]
pub fn is_git_metadata(name: &str) -> bool {
    name == ".git"
}

/// What a change at `path` is hinted as: a `.git` entry below the root as the directory it makes a
/// nested root, or one no longer ([`nested_root`]), since [`hint_excluded`] leaves out the entry
/// itself and what changed is who owns the directory's files; any other path as itself. The
/// root's own `.git` stays itself, and so left out.
///
/// Pinned by: `source_tree::tests::should_hint_the_directory_when_its_git_entry_changes`.
#[must_use]
pub fn hinted_path(path: RelPath) -> RelPath {
    path.as_str()
        .strip_suffix("/.git")
        .and_then(|dir| RelPath::new(dir).ok())
        .unwrap_or(path)
}

/// Whether a change at `path` is no view's and nothing of this one's build either: Git's own files, and the agents'
/// worktrees. Whatever else [`hint_excluded`] leaves out is told as [`Hint::Beside`].
#[must_use]
pub fn hint_outside(path: &RelPath) -> bool {
    let mut previous = "";
    for component in path.components() {
        if is_git_metadata(component) || (previous == ".claude" && component == "worktrees") {
            return true;
        }
        previous = component;
    }
    false
}

/// Whether every change of the file at `path` is told of, as a hint of either kind, while the root's watch lives. `git_lists`
/// says that Git lists the file for this worktree: then it is in no nested repository or worktree, which have no watch of this
/// root's, and behind no link. A directory that holds a build's output has none either, and by its name alone, for what lies
/// beside it is not asked here. What this says no to is to be stat'ed by whoever rests on the file.
///
/// Of a file with a second name nothing is said: it may be written through that one.
///
/// Pinned by: `source_tree::tests::should_say_that_a_change_is_told_of_only_when_the_watch_has_the_file`.
#[must_use]
pub fn is_told_of(path: &RelPath, git_lists: bool) -> bool {
    git_lists
        && !hint_outside(path)
        && !dirs(path).any(|dir| TOOL_STATE_DIRS.contains(&dir) || BUILD_OUTPUT_DIRS.contains(&dir))
}

/// Whether a change at `path` is left out of the hints: under a `.git` directory, under
/// `.claude/worktrees/`, or, for a [`HintSubject::File`] only, a file whose name has an extension
/// no listing or exclusion rule reads (a `.class` file a build writes, an editor's swap file).
/// `.java` files, other JVM languages' sources, build scripts and `lombok.config`s ([`source_kind`]: what they
/// hold is the view's, IDX-16), `.gitignore` and [`BUILD_FILES`] are always hinted, and so is every directory
/// and every change of unknown kind, whatever its name: `java.base` and `org.eclipse.core` are
/// directories. A build file is one in any case: where the filesystem ignores case, `Pom.xml` makes the
/// `build` beside it a build's output, so its going has to be heard.
///
/// Pinned by: `source_tree::tests::should_leave_out_a_hint_when_its_path_is_never_listed` and the
/// `source_tree` contract suite's dotted-directory cases.
#[must_use]
pub fn hint_excluded(path: &RelPath, subject: HintSubject) -> bool {
    if hint_outside(path) {
        return true;
    }
    if subject != HintSubject::File {
        return false;
    }
    let name = path.file_name();
    let is_build_file = BUILD_FILES.iter().any(|f| f.eq_ignore_ascii_case(name));
    if source_kind(name).is_some() || name == ".gitignore" || is_build_file {
        return false;
    }
    name.get(1..).is_some_and(|rest| rest.contains('.'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rel(path: &str) -> RelPath {
        RelPath::new(path).unwrap()
    }

    #[test]
    fn should_say_that_a_change_is_told_of_only_when_the_watch_has_the_file() {
        // given
        let told = ["build.gradle", "a/b/lib.jar", "a/.claude/x", "worktrees/x"];
        let untold = [
            "build/a.jar",
            "a/out/b/c.gradle",
            ".gradle/x",
            ".claude/worktrees/build.gradle",
            "a/.claude/worktrees/x",
            "a/.git/x",
        ];

        // when
        let is_told = |git_lists: bool| move |path: &&&str| is_told_of(&rel(path), git_lists);

        // then: and nothing that Git does not list
        assert_eq!(told.iter().find(|path| !is_told(true)(path)), None);
        assert_eq!(untold.iter().find(is_told(true)), None);
        assert_eq!(told.iter().find(is_told(false)), None);
    }

    #[test]
    fn should_know_whose_classes_a_tool_may_change_when_a_build_turns_it_on() {
        // given: build files that turn AspectJ on, one that turns on a plugin, and an aspect that adds to a class
        let read = |path: &str, text: &str| {
            let name = path.rsplit('/').next().unwrap_or(path);
            let names = crate::other_names::read_names(reading(name).unwrap(), text.as_bytes());
            (rel(path), Some(Arc::new(names)))
        };
        let aspects = "compileAspectj {}";
        let adds = "aspect X { void A.f() {} }";
        let below = |directories: &[&str]| {
            Altered::Below(directories.iter().map(|d| Box::from(*d)).collect())
        };
        let cases = [
            (vec![read("a/build.gradle", aspects)], false, Altered::None),
            (vec![read("a/build.gradle", aspects)], true, below(&["a/"])),
            (
                vec![read("a/b/b.gradle.kts", aspects)],
                true,
                below(&["a/b/"]),
            ),
            (vec![read("a/b/c.gradle.kts", aspects)], true, Altered::All),
            (vec![read("build.gradle", aspects)], true, Altered::All),
            (
                vec![
                    read("a/b/build.gradle", aspects),
                    read("a/build.gradle", aspects),
                    read("ab/pom.xml", "aspectj-maven-plugin"),
                ],
                true,
                below(&["a/", "ab/"]),
            ),
            (
                vec![read(
                    "a/pom.xml",
                    "aspectj-maven-plugin <packaging>pom</packaging>",
                )],
                true,
                Altered::All,
            ),
            (
                vec![read("a/src/main/java/X.aj", adds)],
                false,
                below(&["a/"]),
            ),
            (vec![read("src/main/java/X.aj", adds)], false, Altered::All),
            (
                vec![read("a/src/main/java/X.aj", "aspect X {}")],
                false,
                Altered::None,
            ),
            (
                vec![read("a/build.gradle", "'-Xplugin:Made'")],
                false,
                Altered::ByPlugin,
            ),
            (
                vec![read("a/src/test/resources/build.gradle", "'-Xplugin:Made'")],
                false,
                Altered::None,
            ),
            // Not read yet.
            (
                vec![(rel("a/src/main/java/X.aj"), None)],
                false,
                below(&["a/"]),
            ),
            // Not read yet, it may turn on a plugin of javac, which is more than AspectJ can do.
            (
                vec![(rel("a/build.gradle"), None)],
                false,
                Altered::ByPlugin,
            ),
            (vec![(rel("a/A.kt"), None)], true, Altered::None),
        ];
        for (files, java_adds, want) in cases {
            // when
            let listed = files
                .iter()
                .map(|(path, names)| (path, names.as_ref().map(|n| (None, n))));
            let others = OtherSources::new(listed, 0);
            // then
            assert_eq!(others.altered(java_adds), want, "{files:?}");
        }
    }

    #[test]
    fn should_count_build_logic_only_for_a_path_in_it_when_other_sources_are_summed() {
        // given: Kotlin beside the main sources, Groovy in buildSrc, build scripts, and an
        // included build's settings file; one more file counted without a path
        let listed = [
            rel("app/src/main/kotlin/a/Ledger.kt"),
            rel("buildSrc/src/main/groovy/Lock.groovy"),
            rel("build.gradle"),
            rel("settings.gradle"),
            rel("build-logic/settings.gradle.kts"),
            rel("build-logic/build.gradle.kts"),
        ];
        let others = OtherSources::new(listed.iter().map(|path| (path, None)), 1);
        let main = rel("app/src/main/java/a/Tally.java");
        let build_src = rel("buildSrc/src/main/java/b/Plugin.java");
        let included = rel("build-logic/src/main/java/c/Conventions.java");
        let lookalike = rel("build-logic-docs/A.java");
        // when
        let counts = [
            others.seen_from(&main),
            others.seen_from(&build_src),
            others.seen_from(&included),
            others.seen_from(&lookalike),
        ];
        // then: the main path sees the Kotlin file and the one without a path; build logic sees all
        assert_eq!(counts, [2, 7, 7, 2]);
        assert_eq!(others.total(), 7);
        assert_eq!(OtherSources::default().seen_from(&build_src), 0);
        let aspects = [
            rel("app/src/main/aspect/Audit.aj"),
            rel("buildSrc/src/main/aspect/Weave.aj"),
        ];
        let aspects = OtherSources::new(aspects.iter().map(|path| (path, None)), 0);
        assert_eq!(aspects.aspects_seen_from(&main), 1);
        assert_eq!(aspects.aspects_seen_from(&build_src), 2);
        // the one without an entry may be an aspect
        assert_eq!(others.aspects_seen_from(&build_src), 1);
    }

    #[test]
    fn should_tell_two_builds_apart_when_a_settings_file_stands_between_them() {
        // given: a sample with another inside it, one whose name starts as the first one's, and a fixture's settings file
        let listed = [
            "settings.gradle",
            "samples/one/settings.gradle",
            "samples/one/in/settings.gradle.kts",
            "samples/one-more/settings.gradle",
            "lib/src/test/resources/it/settings.gradle",
        ];
        let listed = listed.map(rel);
        let others = OtherSources::new(listed.iter().map(|path| (path, None)), 0);
        let java = |directory: &str| rel(&format!("{directory}/src/main/java/a/A.java"));
        let groups = [
            vec![
                java("lib"),
                java("samples/two"),
                java("lib/src/main/java/buildSrc"),
            ],
            vec![java("samples/one"), java("samples/one/lib")],
            vec![java("samples/one/in"), java("samples/one/in/lib")],
            vec![java("samples/one-more")],
            vec![java("lib/src/test/resources/it")],
            vec![java("buildSrc"), java("buildSrc/lib")],
            vec![java("samples/one/buildSrc")],
        ];
        for (at, group) in groups.iter().enumerate() {
            for (other, paths) in groups.iter().enumerate() {
                // when
                let pairs = group.iter().flat_map(|a| paths.iter().map(move |b| (a, b)));
                let one: Vec<bool> = pairs.map(|(a, b)| others.are_of_one_build(a, b)).collect();
                // then
                let same = at == other;
                assert!(one.iter().all(|one| *one == same), "{group:?} {paths:?}");
            }
        }
        let none = OtherSources::default();
        assert!(none.are_of_one_build(&java("a"), &java("samples/one")));
        assert!(!none.are_of_one_build(&java("a"), &java("buildSrc")));
    }

    #[test]
    fn should_ask_the_whole_view_when_a_type_may_be_declared_in_a_module() {
        // given: a type declared in another module, and a file that cannot be read in a third
        let read = |path: &str, text: &str| {
            let names = crate::other_names::read_names(Reading::Kotlin, text.as_bytes());
            (rel(path), Arc::new(names))
        };
        let files = [
            read("a/src/main/kotlin/p/A.kt", "class Size"),
            read("b/src/main/kotlin/p/B.kt", "fun f() = Weight()"),
        ];
        let pending = rel("c/src/main/kotlin/p/C.kt");
        let listed = || {
            files
                .iter()
                .map(|(path, names)| (path, Some((None, names))))
        };
        let others = OtherSources::new(listed().chain([(&pending, None)]), 0);
        let unlisted = OtherSources::new(listed(), 1);
        let asked = std::cell::Cell::new(0);
        let go = || {
            asked.set(asked.get() + 1);
            false
        };
        // when
        let cut = others.may_declare_in("b/src/", "Size", || true);
        let named =
            ["Size", "B", "Weight", "None"].map(|name| others.may_declare_in("b/src/", name, go));
        asked.set(0);
        let again = others.may_declare_in("b/src/", "Weight", go);
        let read_again = asked.get();
        // then: a name is asked of each file once, and only below the module's own directory again
        assert!(cut);
        assert_eq!(named, [true, true, false, false]);
        assert_eq!((again, read_again), (false, 1));
        assert!(others.may_declare_in("c/src/", "None", go));
        assert!(unlisted.may_declare_in("b/src/", "None", go));
    }

    #[test]
    fn should_ask_only_the_module_when_a_file_of_the_indexed_language_has_no_summary() {
        // given: unread files of three modules, `b` with several, and one of another language, which has its own rule
        let paths = [
            "a/src/test/java/p/A.java",
            "b/src/main/java/p/B.java",
            "b/src/main/java/p/C.java",
            "b/src/test/java/p/D.java",
            "c/src/main/kotlin/p/C.kt",
            "d/X.java",
        ]
        .map(rel);
        // when
        let others = OtherSources::default().with_unread(&paths);
        let asked = ["a/src/", "b/src/", "c/src/", "d/src/", "src/", "b-c/src/"]
            .map(|within| others.may_declare_in(within, "T", || false));
        // then: none counts as a file of another language
        assert_eq!(asked, [true, true, false, false, false, false]);
        assert_eq!((others.unread.len(), others.total()), (5, 0));
    }

    #[test]
    fn should_find_an_unread_file_by_its_whole_name_when_it_is_in_any_directory() {
        // given
        let paths = ["a/Z.java", "b/c/T.java", "d/A.java", "d/K.kt"].map(rel);
        // when
        let others = OtherSources::default().with_unread(&paths);
        let none = OtherSources::default();
        let elsewhere = rel("x/T.java");
        let asked = [
            "T.java", "A.java", "Z.java", "t.java", "T", "K.kt", "c/T.java",
        ]
        .map(|name| others.has_unread_named(name, &elsewhere));
        // then
        assert_eq!(asked, [true, true, true, false, false, false, false]);
        assert!(others.has_unread() && !none.has_unread());
        assert!(!none.has_unread_named("T.java", &elsewhere));
    }

    #[test]
    fn should_see_a_type_declared_when_a_file_of_another_language_writes_it() {
        // given: a class, a script, a file's functions, a build script, a script that is run, and a file not read yet
        let read = |path: &str, reading, text: &str| {
            let names = Arc::new(crate::other_names::read_names(reading, text.as_bytes()));
            (rel(path), Some(names))
        };
        let files = [
            read("a/Any.kt", Reading::Kotlin, "package p\nclass T"),
            read("a/some.kt", Reading::Kotlin, "package p\nfun f() = 1"),
            read("b/Run.groovy", Reading::Groovy, "package q\nf()"),
            read(
                "build.gradle.kts",
                Reading::Kotlin,
                "package p\nclass Build",
            ),
            read("d/s.bsh", Reading::BeanShell, "package p; class Shell {}"),
            (rel("c/K.kt"), None),
        ];
        let others = OtherSources::new(
            files
                .iter()
                .map(|(path, names)| (path, names.as_ref().map(|names| (None, names)))),
            0,
        );
        let user = rel("m/src/main/java/q/U.java");
        // when
        let asked = |cut: bool| {
            [
                ("p", "T"),
                ("q", "T"),
                ("q", "Run"),
                ("p", "Run"),
                ("p", "SomeKt"),
                ("p", "Any"),
                ("p", "K"),
                ("p", "Build"),
                ("p", "Shell"),
            ]
            .map(|(package, name)| others.seen_to_declare(&user, package, name, || cut))
        };
        // then: one cut short is taken for a yes, and is not kept
        assert_eq!(asked(true), [true; 9]);
        let says = [true, false, true, false, true, false, false, false, false];
        assert_eq!(asked(false), says);
        // and an answer that is kept needs no file
        assert_eq!(asked(true), says);
    }

    #[test]
    fn should_keep_what_it_said_apart_when_a_path_in_build_logic_asks_for_the_same_type() {
        // given: a type that only `buildSrc` declares, and paths that see it and do not
        let names = crate::other_names::read_names(Reading::Groovy, b"package p\nclass T {}");
        let (path, names) = (
            rel("buildSrc/src/main/groovy/p/Any.groovy"),
            Arc::new(names),
        );
        let paths = [
            rel("m/src/main/java/q/U.java"),
            rel("buildSrc/src/main/java/q/U.java"),
        ];
        for order in [[0, 1], [1, 0]] {
            let others = OtherSources::new([(&path, Some((None, &names)))], 0);
            // when: each is asked twice, the second time of what is kept
            let mut says = [[true, false]; 2];
            for turn in &mut says {
                for at in order {
                    turn[at] = others.seen_to_declare(&paths[at], "p", "T", || false);
                }
            }
            // then
            assert_eq!(says, [[false, true]; 2], "{order:?}");
        }
    }

    #[test]
    fn should_follow_none_of_an_aspect_s_names_when_it_is_seen_to_declare_a_type() {
        // given
        let text = "package p;\npublic aspect T { q.Bean b; }";
        let names = crate::other_names::read_names(Reading::AspectJ, text.as_bytes());
        let (path, names) = (rel("a/T.aj"), Arc::new(names));
        // when
        let others = OtherSources::new([(&path, Some((None, &names)))], 0);
        // then
        assert!(others.seen_to_declare(&rel("a/U.java"), "p", "T", || false));
        let followed: Vec<_> = others.compiled().map(|file| file.names.clone()).collect();
        assert_eq!(followed, [OtherNames::hidden(Reading::AspectJ)]);
    }

    #[test]
    fn should_see_a_kotlin_file_s_own_class_when_its_name_is_no_identifier() {
        let names = |text: &str| {
            Arc::new(crate::other_names::read_names(
                Reading::Kotlin,
                text.as_bytes(),
            ))
        };
        let kotlin = names("package p\nfun f() = 1");
        // given: each file with the class that Kotlin 2.0.21 makes of it
        for (file, class) in [
            ("some.kt", "SomeKt"),
            ("my-utils.kt", "My_utilsKt"),
            ("a.b.kt", "A_bKt"),
            ("1st.kt", "_1stKt"),
            ("_x.kt", "_xKt"),
            ("-x.kt", "_xKt"),
            ("s1.kts", "S1"),
            ("my-run.main.kts", "My_run_main"),
            // the letter's capital is two, `SS`
            ("\u{df}.kt", "SSKt"),
        ] {
            let path = rel(&format!("k/{file}"));
            let others = OtherSources::new([(&path, Some((None, &kotlin)))], 0);
            // when
            let user = rel("k/U.java");
            let seen = |package, name: &str| others.seen_to_declare(&user, package, name, || false);
            // then
            let says = [seen("p", class), seen("q", class), seen("p", "Other")];
            assert_eq!(says, [true, false, false], "{file}");
        }
    }

    #[test]
    fn should_ask_only_the_files_beside_when_a_type_may_be_declared_there() {
        // given: beside `a/B.java` a file that declares `size`, one that uses it and one of its own name; below,
        // above and in a directory that the text of `a` begins, others
        let read = |path: &str, text: &str| {
            let path = rel(path);
            let names = reading(path.file_name())
                .map(|reading| Arc::new(crate::other_names::read_names(reading, text.as_bytes())));
            (path, names)
        };
        let files = [
            read("Top.kt", "class top"),
            read("a/A.kt", "class size"),
            read("a/Depth.kt", "fun f() = weight()"),
            read("a/b/C.kt", "class below"),
            read("a-b/D.kt", "class near"),
        ];
        let listed = || {
            files
                .iter()
                .map(|(path, names)| (path, names.as_ref().map(|n| (None, n))))
        };
        let pending = rel("a/P.kt");
        let main = rel("a/B.java");
        let others = OtherSources::new(listed(), 0);
        let unread = OtherSources::new(listed().chain([(&pending, None)]), 0);
        let unlisted = OtherSources::new(listed(), 1);
        let asked = std::cell::Cell::new(0);
        let go = || {
            asked.set(asked.get() + 1);
            false
        };
        // when
        let named = ["size", "Depth", "weight", "below", "near", "top"]
            .map(|name| others.may_declare_beside(&main, name, go));
        asked.set(0);
        let none = others.may_declare_beside(&main, "none", go);
        let read_for_one = asked.get();
        // then
        assert_eq!(named, [true, true, false, false, false, false]);
        assert_eq!((none, read_for_one), (false, 2));
        assert!(others.may_declare_beside(&rel("B.java"), "top", go));
        assert!(!others.may_declare_beside(&rel("c/B.java"), "size", go));
        assert!(unread.may_declare_beside(&main, "none", go));
        assert!(unlisted.may_declare_beside(&rel("c/B.java"), "none", go));
        // and one may, once the time is up
        assert!(others.may_declare_beside(&main, "none", || true));
    }

    #[test]
    fn should_count_only_the_files_that_could_name_the_target_when_it_is_asked_for() {
        // given: a file that names `size` where a supertype is, one that does not, one that only uses `depth`,
        // one not read yet, a build script that names `size`, and an aspect
        let read = |path: &str, text: &str| {
            let path = rel(path);
            let names = reading(path.file_name())
                .map(|reading| Arc::new(crate::other_names::read_names(reading, text.as_bytes())));
            (path, names)
        };
        let files = [
            read("build.gradle", "class A extends size {}"),
            read("k/A.kt", "class C(b: B) : size(b)"),
            read("k/B.kt", "class C(b: B) : weight(b)"),
            read("k/D.kt", "fun f(d: depth) = depth(d)"),
        ];
        let target = |name| NamedTarget {
            name,
            kind: jfl_domain::DeclKind::Method,
            private: false,
        };
        let pending = rel("k/C.kt");
        let aspect = read("w/W.aj", "");
        let listed = || {
            files
                .iter()
                .map(|(path, names)| (path, names.as_ref().map(|n| (None, n))))
        };
        let main = rel("a/B.java");
        // when
        let read_all = OtherSources::new(listed(), 0);
        let some_unread = OtherSources::new(listed().chain([(&pending, None)]), 0);
        let woven = OtherSources::new(
            listed().chain([(&aspect.0, aspect.1.as_ref().map(|n| (None, n)))]),
            0,
        );
        let unlisted = OtherSources::new(listed(), 2);
        let types = |names: &[&'static str]| TypeNames::new(names.iter().map(|n| (*n, false)));
        let lenders = |names: &[&'static str]| Lenders {
            types: types(names),
            closed: false,
        };
        let go = || false;
        let naming = |others: &OtherSources, names: &[&'static str]| {
            others.mentioning(&main, &types(names), go).unwrap()
        };
        let hiding = |others: &OtherSources, name, heirs: &[&'static str]| {
            others
                .hiding(&main, &target(name), &lenders(heirs), go)
                .unwrap()
        };
        // then
        assert_eq!(naming(&read_all, &["size"]), 1);
        assert_eq!(naming(&read_all, &["depth"]), 0);
        assert_eq!(naming(&read_all, &["depth", "weight"]), 1);
        assert_eq!(naming(&some_unread, &["depth"]), 1);
        assert_eq!(naming(&woven, &["depth"]), 1);
        assert_eq!(naming(&unlisted, &["depth"]), 2);
        assert_eq!(hiding(&read_all, "size", &[]), 0);
        assert_eq!(hiding(&some_unread, "size", &[]), 1);
        assert_eq!(hiding(&unlisted, "size", &[]), 2);
        // and a file is counted once, for an heir it names or for either reason
        assert_eq!(hiding(&read_all, "depth", &["depth", "weight"]), 1);
        assert_eq!(hiding(&read_all, "depth", &["depth"]), 0);
        assert_eq!(hiding(&some_unread, "depth", &["depth", "weight"]), 2);
        let build_src = rel("buildSrc/src/main/java/b/B.java");
        assert_eq!(
            read_all.mentioning(&build_src, &types(&["size"]), go),
            Some(2)
        );
        // and a file counts by its own name only where it may declare the type
        assert_eq!(naming(&read_all, &["A"]), 1);
        assert_eq!(hiding(&read_all, "depth", &["A"]), 0);
        // and no file is asked once the deadline has passed
        let stop = || true;
        assert_eq!(read_all.mentioning(&main, &types(&["size"]), stop), None);
        let asked = read_all.hiding(&main, &target("size"), &lenders(&[]), stop);
        assert_eq!(asked, None);
    }

    #[test]
    fn should_watch_only_a_known_local_filesystem_when_classifying() {
        // given
        let linux = [
            0xEF53,
            0x9123_683E,
            0x0102_1994,
            0x6969,
            0xFF53_4D42,
            0x6573_5546,
        ];
        let bsd = ["apfs", "hfs", "nfs", "smbfs", "macfuse", "devfs"];

        // when
        let linux = linux.map(FsKind::from_linux_magic);
        let bsd = bsd.map(FsKind::from_bsd_name);

        // then
        assert_eq!(
            linux,
            [
                FsKind::Local,
                FsKind::Local,
                FsKind::Local,
                FsKind::Network,
                FsKind::Network,
                FsKind::Fuse
            ]
        );
        assert_eq!(FsKind::from_linux_magic(0x794C_7630), FsKind::Overlay);
        assert_eq!(FsKind::from_linux_magic(0x1234_5678), FsKind::Other);
        let no_ctime = [0x4D44, 0x2011_BAB0].map(FsKind::from_linux_magic);
        assert_eq!(no_ctime, [FsKind::Other; 2]);
        assert_eq!(
            ["msdos", "exfat"].map(FsKind::from_bsd_name),
            [FsKind::Other; 2]
        );
        assert_eq!(
            bsd,
            [
                FsKind::Local,
                FsKind::Local,
                FsKind::Network,
                FsKind::Network,
                FsKind::Fuse,
                FsKind::Other
            ]
        );
        assert!(FsKind::Local.watchable());
        assert!(!FsKind::Other.watchable() && !FsKind::Overlay.watchable());
    }

    #[test]
    fn should_read_back_a_cookie_stamp_when_the_owner_wrote_it() {
        // given
        let name = cookie_name("d42", 17, 0);

        // when
        let stamp = name.as_ref().and_then(|n| cookie_stamp("d42", n));
        let other = name.as_ref().and_then(|n| cookie_stamp("d4", n));

        // then
        assert_eq!(
            name.as_ref().map(RelPath::as_str),
            Some(".jfl-cookie-d42-17")
        );
        assert_eq!(stamp, Some(17));
        assert_eq!(other, None);
        assert!(name.as_ref().is_some_and(is_cookie));
        assert!(name.is_some_and(|n| !hint_excluded(&n, HintSubject::File)));
        assert_eq!(cookie_name("d.1", 1, 0), None);
        let retry = cookie_name("d42", 17, 2);
        assert_eq!(
            retry.as_ref().map(RelPath::as_str),
            Some(".jfl-cookie-d42-17-2")
        );
        assert_eq!(
            retry.as_ref().and_then(|n| cookie_stamp("d42", n)),
            Some(17)
        );
        assert!(is_cookie_name(".jfl-cookie-d42-17") && is_cookie_name(".jfl-cookie-x-1-2"));
        let not = [
            ".jfl-cookie-",
            ".jfl-cookie-d42",
            ".jfl-cookie-d.4-1",
            ".jfl-cookie-d-1-2-3",
            ".jfl-cookie-d-1x",
        ];
        assert!(not.iter().all(|n| !is_cookie_name(n)), "{not:?}");
        assert_eq!(cookie_stamp("d42", &rel(".jfl-cookie-d42-")), None);
        assert!(!is_cookie(&rel("A.java")));
    }

    #[test]
    fn should_skip_a_directory_when_a_rule_of_plan_4_2_applies() {
        // given
        let no_git = || None;
        let no_build = || false;

        // when
        let cases = [
            exclusion(Some("x"), ".gradle", no_git, no_build),
            exclusion(Some(".claude"), "worktrees", no_git, no_build),
            exclusion(Some("x"), "agent", || Some(GitEntry::File), no_build),
            exclusion(Some("x"), "vendored", || Some(GitEntry::Dir), no_build),
            exclusion(None, "build", no_git, || true),
            exclusion(Some("x"), "target", no_git, || true),
        ];

        // then
        assert_eq!(
            cases,
            [
                Some(Exclusion::BuildOutput),
                Some(Exclusion::AgentWorktrees),
                Some(Exclusion::NestedWorktree),
                Some(Exclusion::NestedRepository),
                Some(Exclusion::BuildOutput),
                Some(Exclusion::BuildOutput),
            ]
        );
    }

    #[test]
    fn should_call_any_git_entry_a_nested_root_when_one_is_found() {
        // given
        let found = [
            None,
            Some(GitMarker::of(true, false, false)),
            Some(GitMarker::of(false, true, false)),
            Some(GitMarker::of(false, false, true)),
            Some(GitMarker::of(false, false, false)),
        ];

        // when
        let roots = found.map(nested_root);

        // then
        assert_eq!(
            roots,
            [
                None,
                Some(GitEntry::Dir),
                Some(GitEntry::File),
                Some(GitEntry::File),
                Some(GitEntry::File)
            ]
        );
    }

    #[test]
    fn should_walk_a_directory_when_a_build_name_has_no_build_file_beside_it() {
        // given
        let spring_package = ("springframework", "build");

        // when
        let verdict = exclusion(Some(spring_package.0), spring_package.1, || None, || false);
        let worktrees_elsewhere = exclusion(Some("docs"), "worktrees", || None, || false);

        // then
        assert_eq!(verdict, None);
        assert_eq!(worktrees_elsewhere, None);
    }

    #[test]
    fn should_not_ask_for_a_stat_when_a_name_rule_decides() {
        // given
        let mut asked = false;

        // when
        let verdict = exclusion(
            Some(".claude"),
            "worktrees",
            || {
                asked = true;
                None
            },
            || false,
        );

        // then
        assert_eq!(verdict, Some(Exclusion::AgentWorktrees));
        assert!(!asked);
    }

    #[test]
    fn should_leave_out_a_hint_when_its_path_is_never_listed() {
        // given
        let left_out = [
            (".git/index", HintSubject::File),
            ("sub/.git", HintSubject::Directory),
            (".claude/worktrees/a/src", HintSubject::Unknown),
            ("build/classes/A.class", HintSubject::File),
            ("src/.A.java.swp", HintSubject::File),
        ];
        let kept = [
            ("src/A.java", HintSubject::File),
            ("src", HintSubject::Directory),
            (".gitignore", HintSubject::File),
            ("lib/build.gradle.kts", HintSubject::File),
            ("lib/conventions.gradle", HintSubject::File),
            ("lib/Pom.xml", HintSubject::File),
            ("src/main/kotlin/Ledger.kt", HintSubject::File),
            ("src/test/groovy/Spec.groovy", HintSubject::File),
            ("Makefile", HintSubject::File),
            ("modules/java.base", HintSubject::Directory),
            ("org.eclipse.core", HintSubject::Unknown),
            ("build/classes/A.class", HintSubject::Unknown),
        ];

        // when
        let out: Vec<bool> = left_out
            .iter()
            .map(|(p, s)| hint_excluded(&rel(p), *s))
            .collect();
        let kept: Vec<bool> = kept
            .iter()
            .map(|(p, s)| hint_excluded(&rel(p), *s))
            .collect();

        // then
        assert!(out.iter().all(|x| *x), "{out:?}");
        assert!(kept.iter().all(|x| !*x), "{kept:?}");
    }

    #[test]
    fn should_hint_the_directory_when_its_git_entry_changes() {
        // given
        let cases = [
            ("sub/.git", "sub"),
            ("a/b/.git", "a/b"),
            (".git", ".git"),
            ("sub/.git/index", "sub/.git/index"),
            ("sub/a.git", "sub/a.git"),
        ];

        // when
        let hinted = cases.map(|(path, _)| hinted_path(rel(path)));

        // then
        assert_eq!(hinted, cases.map(|(_, want)| rel(want)));
    }

    #[test]
    fn should_say_a_watch_is_degraded_when_a_watcher_error_is_among_the_reasons() {
        // given
        let mut reasons = RescanReasons::of(RescanReason::QueueFull);
        let before = reasons.degrade_the_watch();

        // when
        reasons.insert(RescanReason::WatcherError(WatchErrorKind::LimitReached));

        // then
        assert!(!before);
        assert!(reasons.degrade_the_watch());
        assert_eq!(
            reasons.iter().collect::<Vec<_>>(),
            [
                RescanReason::QueueFull,
                RescanReason::WatcherError(WatchErrorKind::LimitReached)
            ]
        );
    }

    #[test]
    fn should_list_a_file_when_its_name_ends_in_java() {
        // given
        let names = ["A.java", ".java", "A.javax", "A.JAVA", "java"];

        // when
        let listed: Vec<bool> = names.iter().map(|n| is_indexed_file_name(n)).collect();

        // then
        assert_eq!(listed, [true, false, false, false, false]);
    }

    #[test]
    fn should_keep_every_gap_counted_when_more_than_the_cap_are_recorded() {
        // given
        let mut listing = Listing::default();

        // when
        for _ in 0..MAX_REPORTED_UNLISTED + 5 {
            listing.record_unlisted(Unlisted {
                path: None,
                why: UnlistedReason::Unreadable,
            });
        }

        // then
        assert_eq!(listing.unlisted.len(), MAX_REPORTED_UNLISTED);
        assert_eq!(listing.unlisted_count, 1029);
        assert!(!listing.is_complete());

        // and: as many of another listing's, of another kind
        let mut whole = listing.clone();
        let mut unsure = Listing::default();
        for _ in 0..MAX_REPORTED_UNLISTED + 5 {
            unsure.record_unlisted(Unlisted {
                path: None,
                why: UnlistedReason::UnsureSpelling,
            });
        }
        whole.take_unlisted(&mut unsure);
        assert_eq!(whole.unlisted.len(), MAX_REPORTED_UNLISTED);
        assert_eq!((whole.unlisted_count, whole.unsure_count), (2058, 1029));
        assert_eq!(unsure, Listing::default());
    }
}
