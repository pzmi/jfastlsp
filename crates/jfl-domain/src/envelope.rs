//! The result envelope (plan §2.1, ADR 0014) and the completeness computation.
//!
//! Every navigation answer is one [`Envelope`]: `exact` hits bound to the target with evidence,
//! `possible` hits (a sound superset of the rest, each with its [`Why`]), and a completeness
//! statement. **`complete=true` is never wrong**: it means every module that can see the target's
//! module is indexed and fresh at the pinned generation, so `exact ∪ possible` holds every
//! reference in the view's files.
//!
//! The type makes the promise structural:
//!
//! - [`Completeness`] is either complete or carries a non-empty list of reasons; nothing else is
//!   representable, so `incomplete_because` is never empty when `complete` is false.
//! - The only way to obtain a complete value is [`completeness`], which checks every visible
//!   module against the [`IndexState`] at the pinned generation. Every other constructor
//!   ([`Completeness::because`], [`Completeness::and`], [`Completeness::deadline`]) can only make
//!   an answer *less* complete.
//! - An [`Envelope`] always carries one, so an answer with no hits and no completeness statement
//!   cannot be built.
//! - A complete value records the generation it was checked at, and [`Envelope::new`] demotes it
//!   when the view pinned another generation or changes are pending (`pending_events > 0`).
//! - A module not yet listed has no [`ModuleIndex`]; an empty one is [`ModuleIndex::empty`], so
//!   "not listed" never passes for "empty".
//!
//! What `complete` does not cover (code a build generates, ADR 0043) is said beside it
//! ([`NotCovered`]), never as a reason.
//!
//! Ordering (the card's rule, plan §2.1): `exact` and `possible` are each sorted by URI then
//! range, duplicates removed, and a location in `exact` is removed from `possible` (evidence
//! wins). The result depends only on the *set* of inputs, never their order
//! (`tests/properties.rs::should_build_the_same_envelope_when_inputs_are_shuffled`).
//!
//! Ranges are in the carrier's [`PositionEncoding`], which travels with the envelope; the query
//! engine converts its byte ranges with each file's [`LineIndex`](crate::LineIndex) at assembly.
//! The order is the same in every encoding, as conversion is monotonic within a file.

use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;

use crate::symbol::SymbolId;
use crate::text::{PositionEncoding, Range};
use crate::uri::FileUri;

/// A view's index generation (plan §4.5): strictly increasing per view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Generation(pub u64);

/// A Git object id: the `HEAD` commit of a view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ObjectId {
    /// A SHA-1 repository's id.
    Sha1([u8; 20]),
    /// A SHA-256 repository's id.
    Sha256([u8; 32]),
}

/// Why an object id is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ObjectIdError {
    /// Not 40 or 64 hexadecimal digits.
    #[error("object id is not 40 or 64 hexadecimal digits")]
    Malformed,
}

impl ObjectId {
    /// Parses 40 or 64 hexadecimal digits, as `git rev-parse` prints them.
    ///
    /// Pinned by: `envelope::tests::should_parse_an_object_id_when_it_is_40_or_64_hex_digits`.
    pub fn parse(hex: &str) -> Result<Self, ObjectIdError> {
        fn fill(hex: &str, out: &mut [u8]) -> Result<(), ObjectIdError> {
            let (pairs, _) = hex.as_bytes().as_chunks::<2>();
            for (byte, pair) in out.iter_mut().zip(pairs) {
                let text = core::str::from_utf8(pair).map_err(|_| ObjectIdError::Malformed)?;
                *byte = u8::from_str_radix(text, 16).map_err(|_| ObjectIdError::Malformed)?;
            }
            Ok(())
        }
        if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(ObjectIdError::Malformed);
        }
        match hex.len() {
            40 => {
                let mut bytes = [0; 20];
                fill(hex, &mut bytes)?;
                Ok(Self::Sha1(bytes))
            }
            64 => {
                let mut bytes = [0; 32];
                fill(hex, &mut bytes)?;
                Ok(Self::Sha256(bytes))
            }
            _ => Err(ObjectIdError::Malformed),
        }
    }

    fn bytes(&self) -> &[u8] {
        match self {
            Self::Sha1(bytes) => bytes,
            Self::Sha256(bytes) => bytes,
        }
    }
}

/// Lower-case hexadecimal, as Git prints it.
impl fmt::Display for ObjectId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for byte in self.bytes() {
            write!(f, "{byte:02x}")?;
        }
        Ok(())
    }
}

/// The longest module name accepted, in bytes.
pub const MAX_MODULE_NAME_LEN: usize = 1024;

/// A module of the project model: a Gradle project path such as `:payments`. Before the project
/// model exists (M3) a worktree is one module, [`ModuleName::worktree`] (plan §2.1).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ModuleName(Box<str>);

/// Why a module name is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ModuleNameError {
    /// Empty, longer than [`MAX_MODULE_NAME_LEN`], or holding a control character.
    #[error("module name is empty, too long or holds a control character")]
    Invalid,
}

impl ModuleName {
    /// The module named `name`.
    pub fn new(name: &str) -> Result<Self, ModuleNameError> {
        if name.is_empty() || name.len() > MAX_MODULE_NAME_LEN || name.chars().any(char::is_control)
        {
            return Err(ModuleNameError::Invalid);
        }
        Ok(Self(name.into()))
    }

    /// The whole worktree's source set as one module, `:` (Gradle's root project path).
    #[must_use]
    pub fn worktree() -> Self {
        Self(":".into())
    }

    /// The name.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ModuleName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// What the index holds of one module at one generation.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ModuleIndex {
    module: ModuleName,
    generation: Generation,
    files: u32,
    indexed: u32,
    stale: u32,
    missing_generated_roots: u32,
}

/// Why a module's index state is refused: counts that cannot all be true.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum IndexStateError {
    /// More files indexed than the module has, or more stale than indexed.
    #[error("module index counts are inconsistent")]
    InconsistentCounts,
    /// One module listed twice.
    #[error("a module is listed twice")]
    DuplicateModule,
    /// `files == 0` through [`ModuleIndex::new`]: an empty module is [`ModuleIndex::empty`].
    #[error("a module with no files is built with ModuleIndex::empty")]
    NoFiles,
}

impl ModuleIndex {
    /// `module` at `generation`: `files` source files, of which `indexed` have a summary in the
    /// generation and `stale` of those are known to have changed on disk since (a freshness stat
    /// or watcher saw it, plan §4.3); and `missing_generated_roots` generated-source roots the
    /// project model names but the disk does not hold.
    ///
    /// `files` counts a finished listing and is at least 1: a module not yet listed has no
    /// `ModuleIndex` (it reads "not indexed"), and a module listed and found empty is
    /// [`ModuleIndex::empty`], so "not listed yet" can never pass for "empty". Pinned by:
    /// `envelope::tests::should_refuse_index_state_when_it_cannot_be_true`.
    pub fn new(
        module: ModuleName,
        generation: Generation,
        files: u32,
        indexed: u32,
        stale: u32,
        missing_generated_roots: u32,
    ) -> Result<Self, IndexStateError> {
        if files == 0 {
            return Err(IndexStateError::NoFiles);
        }
        if indexed > files || stale > indexed {
            return Err(IndexStateError::InconsistentCounts);
        }
        Ok(Self {
            module,
            generation,
            files,
            indexed,
            stale,
            missing_generated_roots,
        })
    }

    /// `module` at `generation`, listed and found to hold no source file; it is complete unless
    /// `missing_generated_roots` is not 0 (its only sources may be generated). Pinned by:
    /// `envelope::tests::should_be_complete_only_when_every_visible_module_is_indexed_and_fresh`.
    #[must_use]
    pub const fn empty(
        module: ModuleName,
        generation: Generation,
        missing_generated_roots: u32,
    ) -> Self {
        Self {
            module,
            generation,
            files: 0,
            indexed: 0,
            stale: 0,
            missing_generated_roots,
        }
    }

    /// The module.
    #[must_use]
    pub const fn module(&self) -> &ModuleName {
        &self.module
    }

    /// The generation these counts are for.
    #[must_use]
    pub const fn generation(&self) -> Generation {
        self.generation
    }

    /// Source files in the module.
    #[must_use]
    pub const fn files(&self) -> u32 {
        self.files
    }

    /// Files with a summary in the generation.
    #[must_use]
    pub const fn indexed(&self) -> u32 {
        self.indexed
    }

    /// Indexed files known to have changed on disk since.
    #[must_use]
    pub const fn stale(&self) -> u32 {
        self.stale
    }

    /// Generated-source roots named but missing.
    #[must_use]
    pub const fn missing_generated_roots(&self) -> u32 {
        self.missing_generated_roots
    }
}

/// The index state of a view at the generation a request pinned.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct IndexState {
    pinned: Generation,
    /// Sorted by module, no duplicates.
    modules: Vec<ModuleIndex>,
}

impl IndexState {
    /// The state at `pinned`; a module listed twice is refused.
    pub fn new(pinned: Generation, mut modules: Vec<ModuleIndex>) -> Result<Self, IndexStateError> {
        modules.sort_unstable_by(|a, b| a.module.cmp(&b.module));
        if modules.windows(2).any(|pair| match pair {
            [a, b] => a.module == b.module,
            _ => false,
        }) {
            return Err(IndexStateError::DuplicateModule);
        }
        Ok(Self { pinned, modules })
    }

    /// The generation the request pinned.
    #[must_use]
    pub const fn pinned(&self) -> Generation {
        self.pinned
    }

    fn get(&self, module: &ModuleName) -> Option<&ModuleIndex> {
        self.modules
            .binary_search_by(|m| m.module.cmp(module))
            .ok()
            .and_then(|at| self.modules.get(at))
    }
}

/// What can change a view with no event, by why no event comes (LSP-10): the classes
/// [`IncompleteReason::UnheardPathsOverLimit`] names the largest of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum UnheardKind {
    /// Tracked files the listing leaves out: ignored, or in a build's output.
    TrackedUnlisted,
    /// Files with more than one name (hard links).
    SeveralNames,
    /// Places where a `.git` made or removed moves files into the view or out of it: one per
    /// nested root, and one per directory above a tracked file the listing leaves out.
    GitEntries,
    /// Ignore files with a second (hard) link or a mount of their own.
    IgnoreFiles,
    /// Files mounted alone over a path of the view.
    MountedFiles,
}

impl fmt::Display for UnheardKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::TrackedUnlisted => "tracked files that are ignored or build output",
            Self::SeveralNames => "files with several hard links",
            Self::GitEntries => "nested repository markers",
            Self::IgnoreFiles => "linked or mounted ignore files",
            Self::MountedFiles => "files mounted alone",
        })
    }
}

/// Why an answer is not complete: one entry of `incomplete_because`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum IncompleteReason {
    /// No module is known to see the target, so nothing proves the answer whole.
    NoVisibleModules,
    /// A visible module has no index at all.
    ModuleNotIndexed {
        /// The module.
        module: ModuleName,
    },
    /// A visible module is only partly indexed.
    ModulePartlyIndexed {
        /// The module.
        module: ModuleName,
        /// Files with a summary.
        indexed: u32,
        /// Files in the module.
        files: u32,
    },
    /// A visible module's index state is not the pinned generation's.
    ModuleAtOtherGeneration {
        /// The module.
        module: ModuleName,
        /// The generation its state is for.
        generation: Generation,
    },
    /// Files of a visible module changed on disk after their summaries.
    ModuleStale {
        /// The module.
        module: ModuleName,
        /// How many files.
        stale: u32,
    },
    /// A visible module's generated-source roots are missing (annotation processors not run).
    GeneratedSourcesMissing {
        /// The module.
        module: ModuleName,
        /// How many roots.
        roots: u32,
    },
    /// The completeness was computed at another generation than the answer's view pinned
    /// (plan §4.5: no answer mixes two generations).
    GenerationMismatch {
        /// The generation completeness was computed at.
        computed: Generation,
        /// The generation of the answer's view.
        view: Generation,
    },
    /// Changes were seen (a stat or a watcher) that no published generation holds yet.
    PendingChanges {
        /// How many.
        events: u32,
    },
    /// The index is still loading after start (plan §2.7).
    IndexLoading,
    /// The internal deadline passed; the answer holds what was found by then (plan §2.7).
    Deadline,
    /// The view's files are not watched (the watch is down, or its filesystem cannot be watched:
    /// network, FUSE or overlay), so no change is known to have been seen (ADR 0037).
    NotWatched,
    /// More paths of the view can change with no event than an answer checks (LSP-10), so changes
    /// in some may not have been seen.
    UnheardPathsOverLimit {
        /// How many there are.
        paths: u32,
        /// The class most of them are of.
        largest: UnheardKind,
        /// How many are of it.
        of_largest: u32,
        /// How many an answer checks.
        limit: u32,
    },
    /// The watcher lost events (an overflow, a lost watch) and no full scan started with the watch
    /// up has published since (ADR 0037).
    WatcherLostEvents,
    /// The syntax could not prove which declaration a name binds to (a receiver of unknown type,
    /// a supertype outside the index, an on-demand import): the declaration may lie outside
    /// `exact ∪ possible` (IDX-10, until the resolver of SEM-*).
    TargetUnresolved,
    /// Which declaration a name binds to rests on something about the build that no build was asked: the answer is
    /// likely, and a list is of the declaration that is likely meant (ADR 0049).
    TargetUnconfirmed(Premise),
    /// Which declaration a name binds to is proved, and rests on what the current model of the build says: it is as good as that
    /// model (ADR 0048), and `complete` rests on none.
    TargetByModel(Premise),
    /// Every place in the index the name could be declared was searched and none declares it: it
    /// is declared outside the indexed sources (a library, the JDK), if the code compiles.
    TargetNotIndexed,
    /// More results matched than the answer lists.
    ResultsCapped {
        /// How many are listed.
        limit: u32,
    },
    /// The target may be used where its name is not written, so no scan by name finds every
    /// use (references, IDX-11): a method a type outside the index may declare too (a library
    /// supertype's, `Object`'s: implicit calls and callers outside the view), a constructor
    /// called implicitly (by a subclass's constructor, an enum constant), an annotation's
    /// `value` element.
    ImplicitUses,
    /// The target is a field whose accessors a build generates (Lombok's), and `members` are their names. Uses of these lead to
    /// it, and not all of them are in the answer (references, PROJ-06). The names are given so that they can be searched for.
    AccessorUses {
        /// The names, in the order that they were worked out.
        members: Vec<String>,
        /// What the answer lacks.
        missing: AccessorUses,
    },
    /// Annotation processors may generate code that uses the target itself (its file uses a known
    /// one, or a file that does names its type), and generated code is not indexed; `files` files of
    /// the view use one. Where only other targets are in reach it is [`NotCovered::GeneratedCode`]
    /// (ADR 0043).
    GeneratedSourcesUnknown {
        /// How many files use one.
        files: u32,
    },
    /// The target's type is declared more than once in the view (two source sets, or a copy):
    /// the view does not tell apart which one each file sees (before the project model).
    TargetDeclaredTwice,
    /// `possible` was left out on request (`--exact-only`), and it held candidates.
    PossibleLeftOut {
        /// How many.
        count: u32,
    },
    /// Files the target's module sees had a syntax error when they were summarised: the parser's
    /// error recovery may have lost their declarations and reference sites (IDX-11).
    SyntaxErrors {
        /// How many files.
        files: u32,
    },
    /// Files of languages that are not indexed (plan §1.4) can see the target: any of them may use
    /// it, or declare what a name binds to (IDX-16). Only files that can matter are counted (for
    /// references and implementations, those whose text could name the target, IDX-34; for
    /// Java, the other JVM languages' sources and, for build logic, build scripts), and the words
    /// name no family of languages, which would be wrong for a target that is not Java (IDX-27).
    OtherLanguageSources {
        /// How many files.
        files: u32,
    },
    /// Declarations matched that have no symbol identity the wire can carry (`jfl/symbols`
    /// lists a symbol by its `SymbolId`), so they are left out: not a cap, which
    /// [`IncompleteReason::ResultsCapped`] says (LSP-03).
    SymbolsUnaddressed {
        /// How many were left out.
        count: u32,
    },
    /// Files hold a use of the type in a supertype clause the code does not show plainly, and a
    /// Unicode escape that may spell a class's declaration, so the local classes below it cannot
    /// be followed (implementations, LSP-03).
    LocalClassesUnfollowed {
        /// How many files.
        files: u32,
    },
    /// Files have a method or a field outside any type: compact source files, or ones in which a brace is misplaced. Which
    /// members they have is known, and not which type has which, so a hit may be missing (implementations, PREC-20).
    MembersUnplaced {
        /// How many files.
        files: u32,
    },
    /// A tool of the build may change the classes of files while it compiles them: a plugin of javac, or AspectJ where a
    /// declaration of the view adds a member or a supertype to a class. A build file that is not read yet, or cannot be, may
    /// turn one on. A use or a type below may be in no file (references and implementations, PREC-22).
    ClassesMayBeChanged {
        /// How many files.
        files: u32,
    },
    /// Files that may write the target's name cannot be indexed (not UTF-8, too large, unreadable): a use in
    /// one is in neither list (references, LSP-09). Lasts, like the file.
    NamedInUnindexable {
        /// How many files.
        files: u32,
    },
    /// A symbol search found the very name asked for, and files not read yet may declare it again (LSP-21):
    /// said of an answer for a carrier that sends such a list. Passes: the view is still being indexed.
    NotSearchedYet {
        /// How many files.
        files: u32,
    },
}

/// Which uses of a field's generated accessors an answer lacks ([`IncompleteReason::AccessorUses`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AccessorUses {
    /// All: they were not looked for (hover's counts, and a list of `exact` hits alone).
    All,
    /// Those that could not be worked out, and those in so many files that were not looked at: the time or the allowance for
    /// proofs ended first.
    Unclear {
        /// How many files.
        unread: u32,
    },
}

/// What an answer does not cover even when it is `complete`, so it is said beside it (ADR 0043):
/// `complete` is about the view's files. Never a reason: an answer that gives the same thing as a
/// reason ([`IncompleteReason::GeneratedSourcesUnknown`]) does not repeat it here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NotCovered {
    /// Code that annotation processors write in a build, which may use the target.
    GeneratedCode {
        /// How many files of the view use a known processor.
        files: u32,
    },
}

/// For a reader about to conclude "unused, so delete it".
///
/// Pinned by: `envelope::tests::should_warn_against_calling_the_target_unused_when_generated_code_is_not_covered`.
impl fmt::Display for NotCovered {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::GeneratedCode { files } => write!(
                f,
                "generated code is not searched ({} {} annotation processors): none found does \
                 not mean unused",
                Counted(*files, "file"),
                if *files == 1 { "uses" } else { "use" }
            ),
        }
    }
}

/// What a view can still catch up with, which its reasons do not say
/// ([`IncompleteReason::passes`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progress {
    /// Files its open deferred are still to be read. `false`: a partly indexed view lacks only
    /// files no indexer could read, and stays so.
    pub indexing: bool,
    /// Its cookie can be written, though one may have failed for the moment (the root's `.git` away).
    /// `false` (a read-only worktree): nothing certifies that every
    /// change was seen, so each answer has changes pending.
    pub cookies: bool,
}

impl IncompleteReason {
    /// Whether the same question asked again soon may be answered without this reason: the index
    /// is catching up, or time ran out. Every other reason stays until something outside `jfl`
    /// changes (sources it does not read, code the syntax cannot prove), and asking again is wasted.
    ///
    /// `among` is every reason of the answer, this one included: on a view that is not watched
    /// ([`Self::NotWatched`]) nothing ever settles which changes were seen, so
    /// [`Self::PendingChanges`] and [`Self::WatcherLostEvents`] last. In doubt a reason lasts: a
    /// wrong "for now" would have an agent ask for ever.
    ///
    /// Pinned by: `envelope::tests::should_pass_only_while_the_index_catches_up_when_a_reason_is_judged`.
    #[must_use]
    pub fn passes(&self, among: &[Self], progress: Progress) -> bool {
        let watched = !among.contains(&Self::NotWatched);
        match self {
            Self::ModulePartlyIndexed { .. } => progress.indexing,
            Self::PendingChanges { .. } => watched && progress.cookies,
            Self::WatcherLostEvents => watched,
            Self::ModuleNotIndexed { .. }
            | Self::ModuleAtOtherGeneration { .. }
            | Self::ModuleStale { .. }
            | Self::GenerationMismatch { .. }
            | Self::IndexLoading
            | Self::Deadline
            | Self::NotSearchedYet { .. } => true,
            Self::NoVisibleModules
            | Self::GeneratedSourcesMissing { .. }
            | Self::NotWatched
            | Self::UnheardPathsOverLimit { .. }
            | Self::TargetUnresolved
            | Self::TargetUnconfirmed(_)
            | Self::TargetByModel(_)
            | Self::TargetNotIndexed
            | Self::ResultsCapped { .. }
            | Self::ImplicitUses
            | Self::AccessorUses { .. }
            | Self::GeneratedSourcesUnknown { .. }
            | Self::TargetDeclaredTwice
            | Self::PossibleLeftOut { .. }
            | Self::SyntaxErrors { .. }
            | Self::OtherLanguageSources { .. }
            | Self::SymbolsUnaddressed { .. }
            | Self::LocalClassesUnfollowed { .. }
            | Self::MembersUnplaced { .. }
            | Self::ClassesMayBeChanged { .. }
            | Self::NamedInUnindexable { .. } => false,
        }
    }
}

/// `1 file`, `2 files`.
struct Counted(u32, &'static str);

impl fmt::Display for Counted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} {}{}",
            self.0,
            self.1,
            if self.0 == 1 { "" } else { "s" }
        )
    }
}

/// The plan's wording: `module :payments not indexed`, `deadline`.
impl fmt::Display for IncompleteReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoVisibleModules => f.write_str("no module known to see the target"),
            Self::ModuleNotIndexed { module } => write!(f, "module {module} not indexed"),
            Self::ModulePartlyIndexed {
                module,
                indexed,
                files,
            } => write!(
                f,
                "module {module} partly indexed ({indexed} of {files} files)"
            ),
            Self::ModuleAtOtherGeneration { module, generation } => write!(
                f,
                "module {module} indexed at generation {}, not the pinned one",
                generation.0
            ),
            Self::ModuleStale { module, stale } => {
                write!(
                    f,
                    "module {module} stale ({} changed on disk)",
                    Counted(*stale, "file")
                )
            }
            Self::GeneratedSourcesMissing { module, roots } => {
                write!(
                    f,
                    "generated sources missing in {module} ({})",
                    Counted(*roots, "root")
                )
            }
            Self::GenerationMismatch { computed, view } => write!(
                f,
                "completeness computed at generation {}, answer at generation {}",
                computed.0, view.0
            ),
            Self::PendingChanges { events } => {
                write!(f, "{} seen and not yet indexed", Counted(*events, "change"))
            }
            Self::IndexLoading => f.write_str("index loading"),
            Self::Deadline => f.write_str("deadline"),
            Self::NotWatched => f.write_str("filesystem not watched"),
            Self::UnheardPathsOverLimit {
                paths,
                largest,
                of_largest,
                limit,
            } => write!(
                f,
                "{paths} paths can change with no event, over the limit of {limit} \
                 (most: {of_largest} {largest})"
            ),
            Self::WatcherLostEvents => f.write_str("watcher lost events"),
            Self::TargetUnresolved => f.write_str("target not resolved from syntax"),
            Self::TargetUnconfirmed(premise) => {
                write!(f, "target known only by the {}", premise.text())
            }
            Self::TargetByModel(premise) => write!(
                f,
                "target known by the current model of the build ({})",
                premise.text()
            ),
            Self::TargetNotIndexed => f.write_str("target declared outside the indexed sources"),
            Self::ResultsCapped { limit } => write!(f, "{RESULTS_CAPPED} {limit}"),
            Self::ImplicitUses => f.write_str("the target may be used without its name"),
            Self::AccessorUses { members, missing } => {
                f.write_str("uses of ")?;
                for (i, member) in members.iter().enumerate() {
                    write!(f, "{}{member}", if i == 0 { "" } else { " and " })?;
                }
                match missing {
                    AccessorUses::All => f.write_str(" are left out"),
                    AccessorUses::Unclear { unread } => {
                        f.write_str(" that could not be worked out are not listed")?;
                        if *unread > 0 {
                            write!(f, ", nor those in {} not checked", Counted(*unread, "file"))?;
                        }
                        Ok(())
                    }
                }
            }
            Self::GeneratedSourcesUnknown { files } => write!(
                f,
                "annotation processors may generate sources ({} {} one)",
                Counted(*files, "file"),
                if *files == 1 { "uses" } else { "use" }
            ),
            Self::TargetDeclaredTwice => {
                f.write_str("the target's type is declared more than once in the view")
            }
            Self::PossibleLeftOut { count } => {
                write!(
                    f,
                    "{} left out (exact only)",
                    Counted(*count, "possible reference")
                )
            }
            Self::SyntaxErrors { files } => write!(
                f,
                "{} {} syntax errors",
                Counted(*files, "file"),
                if *files == 1 { "has" } else { "have" }
            ),
            Self::OtherLanguageSources { files } => {
                write!(
                    f,
                    "{} in other languages not indexed",
                    Counted(*files, "file")
                )
            }
            Self::SymbolsUnaddressed { count } => {
                write!(f, "{count} {SYMBOLS_UNADDRESSED}")
            }
            Self::LocalClassesUnfollowed { files } => write!(
                f,
                "local classes of {} {LOCAL_CLASSES_UNFOLLOWED}",
                Counted(*files, "file")
            ),
            Self::MembersUnplaced { files } => {
                write!(f, "{} {MEMBERS_UNPLACED}", Counted(*files, "file"))
            }
            Self::ClassesMayBeChanged { files } => {
                write!(f, "{} {CLASSES_MAY_BE_CHANGED}", Counted(*files, "file"))
            }
            Self::NamedInUnindexable { files } => {
                write!(f, "{} {NAMED_IN_UNINDEXABLE}", Counted(*files, "file"))
            }
            Self::NotSearchedYet { files } => {
                write!(f, "{} {NOT_SEARCHED_YET}", Counted(*files, "file"))
            }
        }
    }
}

/// The words of [`IncompleteReason::LocalClassesUnfollowed`] after its count, known as [`NAMED_IN_UNINDEXABLE`]
/// is (LSP-22).
pub const LOCAL_CLASSES_UNFOLLOWED: &str = "could not be followed (a Unicode escape)";

/// The words of [`IncompleteReason::MembersUnplaced`] after its count, known the same way.
pub const MEMBERS_UNPLACED: &str =
    "with a member outside any type: which type has which member there is not known";

/// The words of [`IncompleteReason::ClassesMayBeChanged`] after its count, known the same way.
pub const CLASSES_MAY_BE_CHANGED: &str = "with classes that a tool of the build may change (a javac plugin, AspectJ, or a build file that is not read)";

/// The words of [`IncompleteReason::NamedInUnindexable`] after its count: how a carrier that gets only the
/// reason's text knows it (LSP-09).
pub const NAMED_IN_UNINDEXABLE: &str =
    "that may use the target cannot be indexed (not UTF-8, too large or unreadable)";

/// The words of [`IncompleteReason::NotSearchedYet`] after its count, known the same way (LSP-21).
pub const NOT_SEARCHED_YET: &str = "not searched yet: the worktree is still being indexed";

/// The words of [`IncompleteReason::ResultsCapped`] before its limit, known the same way (LSP-21).
pub const RESULTS_CAPPED: &str = "results capped at";

/// The words of [`IncompleteReason::SymbolsUnaddressed`] after its count, known the same way (LSP-21).
pub const SYMBOLS_UNADDRESSED: &str = "matching declarations have no symbol id and are not listed";

/// The detail of a possible hit whose proof the query's deadline cut short: `possible` for want of time,
/// not of evidence, and the answer's completeness unchanged. Known the same way.
pub const DEADLINE_CUT_PROOF: &str = "the deadline cut its proof short";

/// The detail of a possible hit that was not looked at for a proof, since the proofs of the files nearer to the
/// question took what one answer spends on them. As [`DEADLINE_CUT_PROOF`] otherwise.
pub const ALLOWANCE_CUT_PROOF: &str = "not checked: nearer files used up the allowance for proofs";

/// Whether `exact ∪ possible` is proved to hold every reference, and if not, why.
///
/// Pinned by: `envelope::tests::should_be_complete_only_when_every_visible_module_is_indexed_and_fresh`
/// and `envelope::tests::should_give_each_missing_condition_its_reason_when_completeness_is_checked`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Completeness {
    /// The generation [`completeness`] checked; `None` for a value built from a reason alone,
    /// which is never complete.
    generation: Option<Generation>,
    /// Empty when complete; sorted and deduplicated otherwise.
    reasons: Vec<IncompleteReason>,
}

impl Completeness {
    /// Incomplete because of `reason`.
    #[must_use]
    pub fn because(reason: IncompleteReason) -> Self {
        Self {
            generation: None,
            reasons: alloc::vec![reason],
        }
    }

    /// The generation the check ran at, when it came from [`completeness`].
    #[must_use]
    pub const fn generation(&self) -> Option<Generation> {
        self.generation
    }

    /// `self`, also incomplete because of `reason`: never more complete than `self`.
    #[must_use]
    pub fn and(mut self, reason: IncompleteReason) -> Self {
        if let Err(at) = self.reasons.binary_search(&reason) {
            self.reasons.insert(at, reason);
        }
        self
    }

    /// `self` with the deadline passed (plan §2.7).
    #[must_use]
    pub fn deadline(self) -> Self {
        self.and(IncompleteReason::Deadline)
    }

    /// Whether every reference is in `exact ∪ possible`.
    #[must_use]
    pub fn is_complete(&self) -> bool {
        self.reasons.is_empty()
    }

    /// `incomplete_because`: empty exactly when complete.
    #[must_use]
    pub fn reasons(&self) -> &[IncompleteReason] {
        &self.reasons
    }
}

/// Whether an answer about a target seen by the `visible` modules is complete in `index`: only
/// when there is at least one visible module and every one of them is in `index` at the pinned
/// generation, wholly indexed, with no stale file and no missing generated-source root. Every
/// condition that fails gives its own reason, ordered by module.
///
/// `visible` is the set of modules that can see the target's module (the target's own included;
/// before M3, `[ModuleName::worktree()]`); its order and repeats do not matter.
#[must_use]
pub fn completeness(visible: &[ModuleName], index: &IndexState) -> Completeness {
    let mut visible: Vec<&ModuleName> = visible.iter().collect();
    visible.sort_unstable();
    visible.dedup();
    if visible.is_empty() {
        return Completeness {
            generation: Some(index.pinned),
            reasons: alloc::vec![IncompleteReason::NoVisibleModules],
        };
    }
    let mut reasons = Vec::new();
    for module in visible {
        let Some(state) = index.get(module) else {
            reasons.push(IncompleteReason::ModuleNotIndexed {
                module: module.clone(),
            });
            continue;
        };
        if state.generation != index.pinned {
            reasons.push(IncompleteReason::ModuleAtOtherGeneration {
                module: module.clone(),
                generation: state.generation,
            });
        }
        if state.indexed == 0 && state.files > 0 {
            reasons.push(IncompleteReason::ModuleNotIndexed {
                module: module.clone(),
            });
        } else if state.indexed < state.files {
            reasons.push(IncompleteReason::ModulePartlyIndexed {
                module: module.clone(),
                indexed: state.indexed,
                files: state.files,
            });
        }
        if state.stale > 0 {
            reasons.push(IncompleteReason::ModuleStale {
                module: module.clone(),
                stale: state.stale,
            });
        }
        if state.missing_generated_roots > 0 {
            reasons.push(IncompleteReason::GeneratedSourcesMissing {
                module: module.clone(),
                roots: state.missing_generated_roots,
            });
        }
    }
    reasons.sort_unstable();
    reasons.dedup();
    Completeness {
        generation: Some(index.pinned),
        reasons,
    }
}

/// A place in a file.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Location {
    /// The file.
    pub uri: FileUri,
    /// The range, in the envelope's encoding.
    pub range: Range,
}

/// What a binding rests on besides the view's sources. The least first: one of several steps rests on the greatest
/// of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Evidence {
    /// The language's rules alone: a proof.
    Language,
    /// The language's rules and something about the build that its current model bears out for the files at hand: a proof, as good
    /// as the model (ADR 0048).
    Model(Premise),
    /// The language's rules and a premise about the build. It proves nothing until the build's model confirms the
    /// premise: the hit is likely (ADR 0049).
    Build(Premise),
}

/// Something about the build that a binding takes for granted and that only the build's model can confirm (ADR 0049).
/// A new one is a variant here, and a resolver that says where it takes it: whatever rests on it is then likely.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Premise {
    /// The standard source layout: `X/src/test/java` is compiled against `X/src/main/java`.
    StandardLayout,
    /// A class has the members and the supertypes that its file writes: no tool changes it while it is compiled.
    WrittenClasses,
    /// Two builds of one worktree are compiled together, so that a name in one means the other's file and not a published
    /// version of it.
    OneBuild,
    /// A class of an `enum` or a `record` inherits what `java.lang.Enum` and `java.lang.Record` are known to have, and a
    /// later JDK added nothing to them.
    JdkMembers,
    /// A file below a `resources` directory is compiled, and is no data for a test.
    Resources,
    /// Gradle's own API, which build logic compiles with, brings no class of a package that it is known to have.
    GradleApi,
    /// The JARs in the caches of this machine that are not read have no class of the name.
    UnreadJars,
    /// The same before the first look at the caches has ended: asked again after it, the answer rests on what they have.
    AwaitedJars,
    /// The build compiles against the repository's own file, though a JAR in a cache of this machine has a class of its full
    /// name: an older published version, or a copy.
    NoCopy,
    /// A file with a syntax error declares what the layout of its lines says. No build confirms it: the file is mended first.
    BrokenFile,
}

impl Premise {
    /// The premise in words.
    #[must_use]
    pub const fn text(self) -> &'static str {
        match self {
            Self::StandardLayout => "standard source layout",
            Self::WrittenClasses => "classes as written, which a tool of the build may change",
            Self::OneBuild => "sources of another build of this worktree",
            Self::JdkMembers => "members of `Enum` and `Record` in the JDKs so far",
            Self::Resources => "file below a `resources` directory, which may be data",
            Self::GradleApi => "file of this repository, where Gradle's own API may have the class",
            Self::UnreadJars => {
                "file of this repository, where a JAR that was not read may have the class"
            }
            Self::AwaitedJars => {
                "file of this repository, while the JARs in the caches are not read yet: ask again shortly"
            }
            Self::NoCopy => {
                "file of this repository, though a published copy of this class is on this machine"
            }
            Self::BrokenFile => "layout of a file with a syntax error",
        }
    }

    /// Why a hit that rests on it is not proved.
    ///
    /// Pinned by: `jfl-composition`'s
    /// `tests/definitions/layout.rs::should_know_a_type_as_likely_only_when_a_test_and_its_main_sources_are_laid_out_so`.
    #[must_use]
    pub fn why(self) -> Why {
        let reason = match self {
            Self::BrokenFile => Reason::SyntaxError,
            _ => Reason::BuildUnconfirmed,
        };
        Why::with_detail(reason, self.text())
    }
}

/// Why a `possible` hit could not be proved (plan §2.1, §2.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Reason {
    /// The receiver's type is unknown (`var` in a lambda, a chain, a raw type).
    ReceiverTypeUnknown,
    /// The owner type is proved but not the overload: every overload is listed (bounded
    /// ambiguity).
    OverloadNotProved,
    /// Matched by simple name only, and a call by its number of arguments too: in words "matched by name",
    /// since a field or a type has no arity.
    NameAndArity,
    /// A method reference (a method named as a value, not called: Java's `Foo::bar`), matched by
    /// name whatever the arity.
    MethodReference,
    /// An import that does not resolve.
    ImportUnresolved,
    /// A member that generated code (an annotation processor, Lombok) may declare.
    GeneratedMember,
    /// No classpath is known for the file: Java's reason, in Java's words. A language whose missing
    /// dependencies are called something else adds a reason of its own (IDX-27).
    NoClasspath,
    /// A file that the answer rests on has a syntax error, the use's own or the declaration's ([`Premise::BrokenFile`]).
    SyntaxError,
    /// A supertype outside the index may declare a member of this name that would win.
    SupertypeNotIndexed,
    /// A file of another language, which is read as text and not indexed, holds the target's name or
    /// one its language calls it by, in code, a string or a comment (IDX-34). The detail is the language.
    OtherLanguage,
    /// The language's rules bind it, given something about the build that no build was asked. The detail says what
    /// ([`Premise`]).
    BuildUnconfirmed,
    /// One of the members that the name in a static import means: it means each (JLS 7.5.3), so no overload is left to
    /// prove. The detail says how many there are.
    ImportedByName,
}

impl Reason {
    /// The reason in words.
    #[must_use]
    pub const fn text(self) -> &'static str {
        match self {
            Self::ReceiverTypeUnknown => "receiver type unknown",
            Self::OverloadNotProved => "overload not proved",
            Self::NameAndArity => "matched by name",
            Self::MethodReference => "method reference, matched by name",
            Self::ImportUnresolved => "import unresolved",
            Self::GeneratedMember => "member may be generated",
            Self::NoClasspath => "no classpath known",
            Self::SyntaxError => "syntax error nearby",
            Self::SupertypeNotIndexed => "a supertype outside the index may declare it",
            Self::OtherLanguage => "named in a file of another language",
            Self::BuildUnconfirmed => "the build has not confirmed it",
            Self::ImportedByName => "imported by name",
        }
    }
}

/// Why a definition's candidate is not proved although the language's scope rules bind it: with one of
/// these reasons it is a likely definition (ADR 0045). With any other it may only share the name, as a
/// member of a receiver whose type is unknown does.
///
/// Pinned by: `envelope::tests::should_offer_a_likely_definition_only_when_scope_rules_bind_every_candidate`.
pub const LIKELY_REASONS: [Reason; 8] = [
    Reason::NameAndArity,
    Reason::OverloadNotProved,
    Reason::ImportUnresolved,
    Reason::SupertypeNotIndexed,
    // What generated code's member is made from, where the member itself is written nowhere (PROJ-06).
    Reason::GeneratedMember,
    Reason::BuildUnconfirmed,
    // What the layout of a file with a syntax error binds (PROJ-12).
    Reason::SyntaxError,
    Reason::ImportedByName,
];

/// The most candidates that still make a likely definition, of which one is meant: a longer list says too little. Where each
/// is meant ([`Reason::ImportedByName`]) none is a wrong place, and the first of them make one, as many as this.
pub const MAX_LIKELY: usize = 5;

/// The longest [`Why`] detail kept, in bytes; a longer one is cut at a character boundary.
pub const MAX_WHY_DETAIL_LEN: usize = 256;

/// A [`Reason`] and an optional detail: `receiver type unknown (var in lambda)`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Why {
    reason: Reason,
    detail: Option<Box<str>>,
}

impl Why {
    /// The bare reason.
    #[must_use]
    pub const fn new(reason: Reason) -> Self {
        Self {
            reason,
            detail: None,
        }
    }

    /// The reason with a detail, cut to [`MAX_WHY_DETAIL_LEN`] bytes.
    #[must_use]
    pub fn with_detail(reason: Reason, detail: &str) -> Self {
        let mut end = detail.len().min(MAX_WHY_DETAIL_LEN);
        while !detail.is_char_boundary(end) {
            end = end.saturating_sub(1);
        }
        Self {
            reason,
            detail: Some(detail.get(..end).unwrap_or("").into()),
        }
    }

    /// The reason.
    #[must_use]
    pub const fn reason(&self) -> Reason {
        self.reason
    }

    /// The detail.
    #[must_use]
    pub fn detail(&self) -> Option<&str> {
        self.detail.as_deref()
    }
}

impl fmt::Display for Why {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.reason.text())?;
        if let Some(detail) = &self.detail {
            write!(f, " ({detail})")?;
        }
        Ok(())
    }
}

/// A `possible` hit.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PossibleHit {
    /// Where.
    pub location: Location,
    /// Why it could not be proved.
    pub why: Why,
    /// How near its file is to the asked position, when the query was asked to say
    /// ([`Proximity`]); `None` otherwise.
    pub proximity: Option<Proximity>,
}

/// How near a `possible` hit's file is to the position a references query was asked at (LSP-07):
/// an order for a carrier that sends only a prefix of a long list, so that the prefix keeps the
/// likeliest candidates. Never a claim about the hit: every candidate stays in the list, and
/// `complete` does not depend on it. The variants are in order, nearest first.
///
/// Pinned by: `jfl-composition`'s `tests/definitions/references.rs::should_rank_possible_references_by_proximity_when_asked`
/// and `envelope::tests::should_keep_each_hit_s_proximity_when_an_envelope_is_built_and_respelled`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Proximity {
    /// The asked file itself.
    SameFile,
    /// Another file of the asked file's package.
    SamePackage,
    /// A file that imports the target's declaring type (or an enclosing type of it, a member of
    /// it statically, or its package on demand).
    ImportsDeclaringType,
    /// Any other file.
    Elsewhere,
    /// A file of another language, wherever it is: its hits are found by name alone, so none of them
    /// takes a Java candidate's place in a prefix (IDX-34).
    OtherLanguage,
}

/// How well the query's target is known (plan §2.2's hover status line).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TargetStatus {
    /// Bound with evidence.
    Exact,
    /// The owner type is proved, not the overload: `ambiguous (3 overloads)`.
    Ambiguous {
        /// How many overloads.
        overloads: u32,
    },
}

/// The symbol the query resolved to.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Target {
    /// The symbol.
    pub symbol: SymbolId,
    /// How well it is known.
    pub status: TargetStatus,
}

/// The view an answer was computed in (plan §2.1, §4.5).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct View {
    /// The worktree root.
    pub worktree: FileUri,
    /// Its `HEAD` commit; `None` on an unborn branch.
    pub head: Option<ObjectId>,
    /// The generation the request pinned.
    pub generation: Generation,
}

/// Milliseconds since the Unix epoch, read by the caller (the domain has no clock).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UnixMillis(pub u64);

/// How current the view was when the answer was computed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Freshness {
    /// When the pinned generation's last reconcile finished; `None` before the first.
    pub synced_at: Option<UnixMillis>,
    /// Changes seen (stat, watcher) and not yet in a published generation.
    pub pending_events: u32,
}

/// Everything an [`Envelope`] is built from.
#[derive(Debug, Clone)]
pub struct EnvelopeParts {
    /// The view and pinned generation.
    pub view: View,
    /// The target, if resolved; `None` when unresolved (`possible` then carries the candidates).
    pub target: Option<Target>,
    /// Hits bound to the target with evidence, in any order.
    pub exact: Vec<Location>,
    /// The other candidates, in any order.
    pub possible: Vec<PossibleHit>,
    /// From [`completeness`], possibly made less complete.
    pub completeness: Completeness,
    /// How current the view was.
    pub freshness: Freshness,
    /// The encoding of every range.
    pub position_encoding: PositionEncoding,
}

/// One navigation answer (plan §2.1, ADR 0014). Its JSON form is `jfl-protocol`'s (IDX-03).
///
/// Pinned by: `envelope::tests::should_order_exact_before_possible_by_uri_and_range_when_an_envelope_is_built` and
/// `tests/properties.rs::should_build_the_same_envelope_when_inputs_are_shuffled`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Envelope {
    view: View,
    target: Option<Target>,
    exact: Vec<Location>,
    possible: Vec<PossibleHit>,
    completeness: Completeness,
    not_covered: Vec<NotCovered>,
    freshness: Freshness,
    position_encoding: PositionEncoding,
}

impl Envelope {
    /// The likely definition of **a definition's envelope** (ADR 0045): its candidates, when nothing is
    /// resolved, the scope rules bind every one of them ([`LIKELY_REASONS`]) and they are at most
    /// [`MAX_LIKELY`]; else empty. Of the members that a static import names ([`Reason::ImportedByName`]) it is the first,
    /// [`MAX_LIKELY`] at most, however many there are. They stay `possible`. The `possible` hits of another query are not
    /// definitions, and this says nothing about them.
    ///
    /// Pinned by: `envelope::tests::should_offer_a_likely_definition_only_when_scope_rules_bind_every_candidate`.
    #[must_use]
    pub fn likely_definition(&self) -> &[PossibleHit] {
        let few = self.possible.get(..MAX_LIKELY).unwrap_or(&self.possible);
        let each_meant = |hit: &PossibleHit| hit.why.reason() == Reason::ImportedByName;
        let likely = self.target.is_none()
            && self.exact.is_empty()
            && (few.len() == self.possible.len() || self.possible.iter().all(each_meant))
            && few
                .iter()
                .all(|hit| LIKELY_REASONS.contains(&hit.why.reason()));
        if likely { few } else { &[] }
    }

    /// The envelope of `parts`: `exact` and `possible` sorted by URI and range and
    /// deduplicated, a location in `exact` dropped from `possible`, and of two `possible` hits at
    /// one location the one whose [`Why`] sorts first kept.
    ///
    /// The completeness is bound to the answer: when it was computed at another generation than
    /// `view.generation`, the answer is incomplete with [`IncompleteReason::GenerationMismatch`],
    /// and while `freshness.pending_events` is not 0 with [`IncompleteReason::PendingChanges`].
    /// Pinned by: `envelope::tests::should_demote_completeness_when_it_does_not_match_the_answer`.
    #[must_use]
    pub fn new(parts: EnvelopeParts) -> Self {
        let EnvelopeParts {
            view,
            target,
            mut exact,
            mut possible,
            mut completeness,
            freshness,
            position_encoding,
        } = parts;
        if let Some(computed) = completeness.generation
            && computed != view.generation
        {
            completeness = completeness.and(IncompleteReason::GenerationMismatch {
                computed,
                view: view.generation,
            });
        }
        if freshness.pending_events > 0 {
            completeness = completeness.and(IncompleteReason::PendingChanges {
                events: freshness.pending_events,
            });
        }
        order(&mut exact, &mut possible);
        Self {
            view,
            target,
            exact,
            possible,
            completeness,
            not_covered: Vec::new(),
            freshness,
            position_encoding,
        }
    }

    /// The envelope, saying that it does not cover `what`; its completeness is unchanged.
    ///
    /// Pinned by: `envelope::tests::should_stay_complete_when_what_it_does_not_cover_is_said`.
    #[must_use]
    pub fn not_covering(mut self, what: impl IntoIterator<Item = NotCovered>) -> Self {
        self.not_covered.extend(what);
        self.not_covered.sort_unstable();
        self.not_covered.dedup();
        self
    }

    /// The envelope with every URI at or below `from` (the view's worktree, every hit) spelled
    /// below `to` instead, ordered again by the rule of [`Envelope::new`]; the completeness, the
    /// target and every range are kept. The daemon binds a request by its file's canonical path
    /// and answers in the request's spelling of the worktree (plan §4.1). `None` when one of them
    /// cannot be spelled so (longer than [`crate::path::MAX_PATH_LEN`]): never a mix of the two
    /// spellings, so the caller answers in `from`'s whole.
    ///
    /// Pinned by: `envelope::tests::should_respell_the_view_and_every_hit_under_the_root_when_respelled`
    /// and `envelope::tests::should_refuse_to_respell_when_a_hit_would_be_too_long`.
    #[must_use]
    pub fn respelled(&self, from: &FileUri, to: &FileUri) -> Option<Self> {
        let spell = |uri: &FileUri| {
            if uri == from || uri.relative_to(from).is_some() {
                uri.respelled(from, to)
            } else {
                Some(uri.clone())
            }
        };
        let view = View {
            worktree: spell(&self.view.worktree)?,
            ..self.view.clone()
        };
        let respell = |hits: &[Location]| {
            hits.iter()
                .map(|l| {
                    Some(Location {
                        uri: spell(&l.uri)?,
                        range: l.range,
                    })
                })
                .collect::<Option<Vec<Location>>>()
        };
        let mut exact = respell(&self.exact)?;
        let mut possible = self
            .possible
            .iter()
            .map(|p| {
                Some(PossibleHit {
                    location: Location {
                        uri: spell(&p.location.uri)?,
                        range: p.location.range,
                    },
                    why: p.why.clone(),
                    proximity: p.proximity,
                })
            })
            .collect::<Option<Vec<PossibleHit>>>()?;
        order(&mut exact, &mut possible);
        Some(Self {
            view,
            target: self.target.clone(),
            exact,
            possible,
            completeness: self.completeness.clone(),
            not_covered: self.not_covered.clone(),
            freshness: self.freshness,
            position_encoding: self.position_encoding,
        })
    }

    /// The view and pinned generation.
    #[must_use]
    pub const fn view(&self) -> &View {
        &self.view
    }

    /// The target, if resolved.
    #[must_use]
    pub const fn target(&self) -> Option<&Target> {
        self.target.as_ref()
    }

    /// Hits bound with evidence, by URI and range.
    #[must_use]
    pub fn exact(&self) -> &[Location] {
        &self.exact
    }

    /// The other candidates, by URI and range, none of them in `exact`.
    #[must_use]
    pub fn possible(&self) -> &[PossibleHit] {
        &self.possible
    }

    /// `complete`.
    #[must_use]
    pub fn complete(&self) -> bool {
        self.completeness.is_complete()
    }

    /// `incomplete_because`: non-empty exactly when `complete` is false.
    #[must_use]
    pub fn incomplete_because(&self) -> &[IncompleteReason] {
        self.completeness.reasons()
    }

    /// What the answer does not cover, whether `complete` or not ([`NotCovered`]); usually empty.
    #[must_use]
    pub fn not_covered(&self) -> &[NotCovered] {
        &self.not_covered
    }

    /// How current the view was.
    #[must_use]
    pub const fn freshness(&self) -> Freshness {
        self.freshness
    }

    /// The encoding of every range.
    #[must_use]
    pub const fn position_encoding(&self) -> PositionEncoding {
        self.position_encoding
    }
}

/// The order of [`Envelope::new`]: `exact` and `possible` sorted by URI and range and
/// deduplicated, a location in `exact` dropped from `possible`, and of two `possible` hits at one
/// location the one whose [`Why`] sorts first kept.
fn order(exact: &mut Vec<Location>, possible: &mut Vec<PossibleHit>) {
    exact.sort_unstable();
    exact.dedup();
    possible.sort_unstable();
    possible.dedup_by(|later, earlier| later.location == earlier.location);
    possible.retain(|hit| exact.binary_search(&hit.location).is_err());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::Position;
    use alloc::string::{String, ToString};
    use alloc::vec;

    fn module(name: &str) -> ModuleName {
        ModuleName::new(name).unwrap()
    }

    #[test]
    fn should_warn_against_calling_the_target_unused_when_generated_code_is_not_covered() {
        // given
        let what = [1, 12].map(|files| NotCovered::GeneratedCode { files });
        // when
        let said = what.map(|w| w.to_string());
        // then
        assert_eq!(
            said,
            [
                "generated code is not searched (1 file uses annotation processors): none found \
                 does not mean unused",
                "generated code is not searched (12 files use annotation processors): none found \
                 does not mean unused",
            ]
        );
    }

    #[test]
    fn should_stay_complete_when_what_it_does_not_cover_is_said() {
        // given
        let index = IndexState::new(Generation(1), vec![state(":", 1, 5, 5, 0, 0)]).unwrap();
        let root = FileUri::from_path("/w").unwrap();
        let built = Envelope::new(EnvelopeParts {
            view: View {
                worktree: root.clone(),
                head: None,
                generation: Generation(1),
            },
            target: None,
            exact: vec![],
            possible: vec![],
            completeness: completeness(&[ModuleName::worktree()], &index),
            freshness: Freshness {
                synced_at: None,
                pending_events: 0,
            },
            position_encoding: PositionEncoding::Utf16,
        });
        let what = NotCovered::GeneratedCode { files: 2 };
        // when: said twice, and the answer then respelled
        let said = built.clone().not_covering([what, what]);
        let respelled = said
            .respelled(&root, &FileUri::from_path("/x").unwrap())
            .unwrap();
        // then
        assert_eq!(built.not_covered(), []);
        for envelope in [said, respelled] {
            assert!(envelope.complete());
            assert_eq!(envelope.incomplete_because(), []);
            assert_eq!(envelope.not_covered(), [what]);
        }
    }

    fn state(
        name: &str,
        generation: u64,
        files: u32,
        indexed: u32,
        stale: u32,
        missing: u32,
    ) -> ModuleIndex {
        ModuleIndex::new(
            module(name),
            Generation(generation),
            files,
            indexed,
            stale,
            missing,
        )
        .unwrap()
    }

    fn location(path: &str, line: u32, column: u32) -> Location {
        let at = Position::new(line, column);
        Location {
            uri: FileUri::from_path(path).unwrap(),
            range: Range::new(at, at).unwrap(),
        }
    }

    fn envelope(exact: Vec<Location>, possible: Vec<PossibleHit>) -> Envelope {
        Envelope::new(EnvelopeParts {
            view: View {
                worktree: FileUri::from_path("/repo").unwrap(),
                head: None,
                generation: Generation(1),
            },
            target: None,
            exact,
            possible,
            completeness: Completeness::because(IncompleteReason::IndexLoading),
            freshness: Freshness {
                synced_at: None,
                pending_events: 0,
            },
            position_encoding: PositionEncoding::Utf16,
        })
    }

    fn answer(completeness: Completeness, generation: u64, pending_events: u32) -> Envelope {
        Envelope::new(EnvelopeParts {
            view: View {
                worktree: FileUri::from_path("/repo").unwrap(),
                head: None,
                generation: Generation(generation),
            },
            target: None,
            exact: vec![],
            possible: vec![],
            completeness,
            freshness: Freshness {
                synced_at: None,
                pending_events,
            },
            position_encoding: PositionEncoding::Utf16,
        })
    }

    #[test]
    fn should_pass_only_while_the_index_catches_up_when_a_reason_is_judged() {
        // given
        let module = ModuleName::worktree;
        let partly = IncompleteReason::ModulePartlyIndexed {
            module: module(),
            indexed: 1,
            files: 2,
        };
        let pending = IncompleteReason::PendingChanges { events: 1 };
        let lost = IncompleteReason::WatcherLostEvents;
        let all = [
            partly,
            pending,
            IncompleteReason::Deadline,
            lost,
            IncompleteReason::TargetUnresolved,
            IncompleteReason::OtherLanguageSources { files: 154 },
            IncompleteReason::NamedInUnindexable { files: 1 },
            IncompleteReason::NotSearchedYet { files: 1 },
        ];
        let unwatched = [&all[..], &[IncompleteReason::NotWatched]].concat();
        let passing = |reasons: &[IncompleteReason], indexing, cookies| -> Vec<bool> {
            let progress = Progress { indexing, cookies };
            reasons
                .iter()
                .map(|r| r.passes(reasons, progress))
                .collect()
        };
        // when
        let indexing = passing(&all, true, true);
        let settled = passing(&all, false, true);
        let read_only = passing(&all, false, false);
        let unwatched = passing(&unwatched, false, true);
        // then
        assert_eq!(
            indexing,
            [true, true, true, true, false, false, false, true]
        );
        assert_eq!(
            settled,
            [false, true, true, true, false, false, false, true]
        );
        assert_eq!(
            read_only,
            [false, false, true, true, false, false, false, true]
        );
        assert_eq!(
            unwatched,
            [false, false, true, false, false, false, false, true, false]
        );
    }

    #[test]
    fn should_demote_completeness_when_it_does_not_match_the_answer() {
        // given
        let index = IndexState::new(Generation(7), vec![state(":", 7, 2, 2, 0, 0)]).unwrap();
        let complete = completeness(&[ModuleName::worktree()], &index);
        // when
        let matching = answer(complete.clone(), 7, 0);
        let newer_view = answer(complete.clone(), 8, 0);
        let pending = answer(complete.clone(), 7, 3);
        // then
        assert_eq!(complete.generation(), Some(Generation(7)));
        assert!(matching.complete());
        assert!(!newer_view.complete());
        assert_eq!(
            newer_view.incomplete_because(),
            [IncompleteReason::GenerationMismatch {
                computed: Generation(7),
                view: Generation(8)
            }]
        );
        assert!(!pending.complete());
        assert_eq!(
            pending.incomplete_because(),
            [IncompleteReason::PendingChanges { events: 3 }]
        );
    }

    #[test]
    fn should_stay_incomplete_when_an_empty_module_misses_generated_roots() {
        // given
        let index = IndexState::new(
            Generation(7),
            vec![ModuleIndex::empty(module(":gen-only"), Generation(7), 2)],
        )
        .unwrap();
        // when
        let found = completeness(&[module(":gen-only")], &index);
        // then
        assert_eq!(
            found.reasons(),
            [IncompleteReason::GeneratedSourcesMissing {
                module: module(":gen-only"),
                roots: 2
            }]
        );
    }

    #[test]
    fn should_be_complete_only_when_every_visible_module_is_indexed_and_fresh() {
        // given
        let index = IndexState::new(
            Generation(7),
            vec![
                state(":api", 7, 10, 10, 0, 0),
                state(":core", 7, 3, 3, 0, 0),
                ModuleIndex::empty(module(":empty"), Generation(7), 0),
            ],
        )
        .unwrap();
        // when
        let all = completeness(
            &[
                module(":core"),
                module(":api"),
                module(":empty"),
                module(":api"),
            ],
            &index,
        );
        let one = completeness(&[module(":core")], &index);
        let worktree = completeness(
            &[ModuleName::worktree()],
            &IndexState::new(Generation(1), vec![state(":", 1, 5, 5, 0, 0)]).unwrap(),
        );
        // then
        assert!(all.is_complete() && all.reasons().is_empty());
        assert!(one.is_complete());
        assert!(worktree.is_complete());
    }

    #[test]
    fn should_give_each_missing_condition_its_reason_when_completeness_is_checked() {
        // given
        let index = IndexState::new(
            Generation(7),
            vec![
                state(":fresh", 7, 4, 4, 0, 0),
                state(":none", 7, 4, 0, 0, 0),
                state(":part", 7, 4, 3, 0, 0),
                state(":old", 6, 4, 4, 0, 0),
                state(":stale", 7, 4, 4, 2, 0),
                state(":gen", 7, 4, 4, 0, 1),
                state(":worst", 5, 4, 2, 1, 3),
            ],
        )
        .unwrap();
        let cases: Vec<(Vec<ModuleName>, Vec<IncompleteReason>)> = vec![
            (vec![], vec![IncompleteReason::NoVisibleModules]),
            (
                vec![module(":fresh"), module(":absent")],
                vec![IncompleteReason::ModuleNotIndexed {
                    module: module(":absent"),
                }],
            ),
            (
                vec![module(":none")],
                vec![IncompleteReason::ModuleNotIndexed {
                    module: module(":none"),
                }],
            ),
            (
                vec![module(":part")],
                vec![IncompleteReason::ModulePartlyIndexed {
                    module: module(":part"),
                    indexed: 3,
                    files: 4,
                }],
            ),
            (
                vec![module(":old")],
                vec![IncompleteReason::ModuleAtOtherGeneration {
                    module: module(":old"),
                    generation: Generation(6),
                }],
            ),
            (
                vec![module(":stale")],
                vec![IncompleteReason::ModuleStale {
                    module: module(":stale"),
                    stale: 2,
                }],
            ),
            (
                vec![module(":gen")],
                vec![IncompleteReason::GeneratedSourcesMissing {
                    module: module(":gen"),
                    roots: 1,
                }],
            ),
            (
                vec![module(":worst")],
                vec![
                    IncompleteReason::ModulePartlyIndexed {
                        module: module(":worst"),
                        indexed: 2,
                        files: 4,
                    },
                    IncompleteReason::ModuleAtOtherGeneration {
                        module: module(":worst"),
                        generation: Generation(5),
                    },
                    IncompleteReason::ModuleStale {
                        module: module(":worst"),
                        stale: 1,
                    },
                    IncompleteReason::GeneratedSourcesMissing {
                        module: module(":worst"),
                        roots: 3,
                    },
                ],
            ),
        ];
        // when
        let results: Vec<_> = cases
            .iter()
            .map(|(visible, _)| completeness(visible, &index))
            .collect();
        // then
        for ((visible, expected), result) in cases.iter().zip(&results) {
            assert!(!result.is_complete(), "{visible:?}");
            let mut expected = expected.clone();
            expected.sort();
            assert_eq!(result.reasons(), expected.as_slice(), "{visible:?}");
        }
    }

    #[test]
    fn should_never_become_more_complete_when_a_reason_is_added() {
        // given
        let index = IndexState::new(Generation(1), vec![state(":", 1, 1, 1, 0, 0)]).unwrap();
        let complete = completeness(&[ModuleName::worktree()], &index);
        // when
        let late = complete.clone().deadline();
        let twice = late.clone().deadline().and(IncompleteReason::IndexLoading);
        // then
        assert!(complete.is_complete());
        assert_eq!(late.reasons(), [IncompleteReason::Deadline]);
        assert_eq!(
            twice.reasons(),
            [IncompleteReason::IndexLoading, IncompleteReason::Deadline]
        );
        assert_eq!(IncompleteReason::Deadline.to_string(), "deadline");
        assert_eq!(
            IncompleteReason::NotWatched.to_string(),
            "filesystem not watched"
        );
        assert_eq!(
            IncompleteReason::WatcherLostEvents.to_string(),
            "watcher lost events"
        );
        assert_eq!(
            IncompleteReason::ModuleNotIndexed {
                module: module(":payments")
            }
            .to_string(),
            "module :payments not indexed"
        );
        assert_eq!(
            IncompleteReason::GeneratedSourcesMissing {
                module: module(":api"),
                roots: 1
            }
            .to_string(),
            "generated sources missing in :api (1 root)"
        );
    }

    #[test]
    fn should_refuse_index_state_when_it_cannot_be_true() {
        // given
        // when
        let results = [
            ModuleIndex::new(module(":a"), Generation(1), 1, 2, 0, 0).map(|_| ()),
            ModuleIndex::new(module(":a"), Generation(1), 2, 1, 2, 0).map(|_| ()),
            ModuleIndex::new(module(":a"), Generation(1), 0, 0, 0, 0).map(|_| ()),
            IndexState::new(
                Generation(1),
                vec![state(":a", 1, 1, 1, 0, 0), state(":a", 1, 2, 2, 0, 0)],
            )
            .map(|_| ()),
        ];
        // then
        assert_eq!(
            results,
            [
                Err(IndexStateError::InconsistentCounts),
                Err(IndexStateError::InconsistentCounts),
                Err(IndexStateError::NoFiles),
                Err(IndexStateError::DuplicateModule),
            ]
        );
        assert_eq!(ModuleName::new(""), Err(ModuleNameError::Invalid));
        assert_eq!(ModuleName::new(":a\nb"), Err(ModuleNameError::Invalid));
    }

    #[test]
    fn should_keep_each_hit_s_proximity_when_an_envelope_is_built_and_respelled() {
        // given: hits out of order, each ranked
        let hit = |path: &str, proximity: Proximity| PossibleHit {
            location: location(path, 1, 0),
            why: Why::new(Reason::NameAndArity),
            proximity: Some(proximity),
        };
        let built = Envelope::new(EnvelopeParts {
            view: View {
                worktree: FileUri::from_path("/private/var/wt").unwrap(),
                head: None,
                generation: Generation(3),
            },
            target: None,
            exact: vec![],
            possible: vec![
                hit("/private/var/wt/b/Far.java", Proximity::Elsewhere),
                hit("/private/var/wt/a/Here.java", Proximity::SameFile),
            ],
            completeness: Completeness::because(IncompleteReason::IndexLoading),
            freshness: Freshness {
                synced_at: None,
                pending_events: 0,
            },
            position_encoding: PositionEncoding::Utf16,
        });

        // when
        let respelled = built
            .respelled(
                &FileUri::from_path("/private/var/wt").unwrap(),
                &FileUri::from_path("/var/wt").unwrap(),
            )
            .unwrap();

        // then: the envelope's order stays by URI; each hit keeps its rank
        let ranks = |e: &Envelope| -> Vec<Option<Proximity>> {
            e.possible().iter().map(|h| h.proximity).collect()
        };
        assert_eq!(
            ranks(&built),
            [Some(Proximity::SameFile), Some(Proximity::Elsewhere)]
        );
        assert_eq!(ranks(&respelled), ranks(&built));
    }

    #[test]
    fn should_respell_the_view_and_every_hit_under_the_root_when_respelled() {
        // given: hits under the view's canonical root and one outside it, which sorts after them
        let why = Why::new(Reason::NameAndArity);
        let built = Envelope::new(EnvelopeParts {
            view: View {
                worktree: FileUri::from_path("/private/var/wt").unwrap(),
                head: None,
                generation: Generation(3),
            },
            target: None,
            exact: vec![location("/private/var/wt/B.java", 1, 0)],
            possible: vec![
                PossibleHit {
                    location: location("/private/var/wt/A.java", 2, 4),
                    why: why.clone(),
                    proximity: None,
                },
                PossibleHit {
                    location: location("/somewhere/C.java", 0, 0),
                    why: why.clone(),
                    proximity: None,
                },
            ],
            completeness: Completeness::because(IncompleteReason::IndexLoading),
            freshness: Freshness {
                synced_at: None,
                pending_events: 2,
            },
            position_encoding: PositionEncoding::Utf16,
        });
        let reasons = built.incomplete_because().to_vec();

        // when
        let respelled = built
            .respelled(
                &FileUri::from_path("/private/var/wt").unwrap(),
                &FileUri::from_path("/var/wt").unwrap(),
            )
            .unwrap();

        // then: the root and the hits below it in the new spelling, ordered again (`/somewhere`
        // now first); the rest kept
        assert_eq!(respelled.view().worktree.path(), "/var/wt");
        assert_eq!(respelled.view().generation, Generation(3));
        assert_eq!(respelled.exact(), [location("/var/wt/B.java", 1, 0)]);
        assert_eq!(
            respelled.possible(),
            [
                PossibleHit {
                    location: location("/somewhere/C.java", 0, 0),
                    why: why.clone(),
                    proximity: None,
                },
                PossibleHit {
                    location: location("/var/wt/A.java", 2, 4),
                    why,
                    proximity: None,
                },
            ]
        );
        assert_eq!(respelled.incomplete_because(), reasons.as_slice());
        assert_eq!(respelled.freshness().pending_events, 2);
    }

    #[test]
    fn should_refuse_to_respell_when_a_hit_would_be_too_long() {
        // given: a hit whose path below the root fits under the root's short spelling only
        let from = FileUri::from_path("/a").unwrap();
        let to = FileUri::from_path(&alloc::format!("/{}", "b".repeat(3000))).unwrap();
        let long = location(&alloc::format!("/a/{}", "c".repeat(2000)), 0, 0);
        let built = envelope(vec![long.clone()], vec![]);
        let short = envelope(vec![location("/a/C.java", 0, 0)], vec![]);

        // when
        let refused = built.respelled(&from, &to);
        let kept = short.respelled(&from, &to);

        // then: no answer mixes the two spellings
        assert_eq!(refused, None);
        assert_eq!(built.exact(), [long]);
        assert!(kept.is_some());
    }

    #[test]
    fn should_offer_a_likely_definition_only_when_scope_rules_bind_every_candidate() {
        // given
        let hits = |reasons: &[Reason]| -> Vec<PossibleHit> {
            (0..)
                .zip(reasons)
                .map(|(line, reason)| PossibleHit {
                    location: location("/r/A.java", line, 0),
                    why: Why::new(*reason),
                    proximity: None,
                })
                .collect()
        };
        let five = [Reason::OverloadNotProved; MAX_LIKELY];
        let six = [Reason::OverloadNotProved; MAX_LIKELY + 1];
        // No list holds more than the most candidates.
        let bound = LIKELY_REASONS.chunks(MAX_LIKELY).chain([&five[..]]);
        let mut imported = [Reason::ImportedByName; MAX_LIKELY + 2];
        let named = envelope(Vec::new(), hits(&imported));
        imported[MAX_LIKELY + 1] = Reason::OverloadNotProved;
        let not_likely = [
            &six[..],
            &imported[..],
            &[Reason::ReceiverTypeUnknown],
            &[Reason::MethodReference],
            &[Reason::NameAndArity, Reason::ReceiverTypeUnknown],
        ];
        // when
        let likely = |reasons: &[Reason]| {
            envelope(Vec::new(), hits(reasons))
                .likely_definition()
                .len()
        };
        let beside_a_proof = envelope(vec![location("/r/B.java", 1, 0)], hits(&five));
        // then
        for reasons in bound {
            assert_eq!(likely(reasons), reasons.len(), "{reasons:?}");
        }
        for reasons in not_likely {
            assert_eq!(likely(reasons), 0, "{reasons:?}");
        }
        assert!(beside_a_proof.likely_definition().is_empty());
        // and of those that are all meant, the first
        assert_eq!(named.likely_definition(), &named.possible()[..MAX_LIKELY]);
    }

    #[test]
    fn should_order_exact_before_possible_by_uri_and_range_when_an_envelope_is_built() {
        // given
        let why = |reason| Why::new(reason);
        let exact = vec![
            location("/r/B.java", 3, 1),
            location("/r/A.java", 9, 0),
            location("/r/B.java", 3, 1),
        ];
        let possible = vec![
            PossibleHit {
                location: location("/r/B.java", 1, 0),
                why: why(Reason::NameAndArity),
                proximity: None,
            },
            PossibleHit {
                location: location("/r/A.java", 9, 0),
                why: why(Reason::NameAndArity),
                proximity: None,
            },
            PossibleHit {
                location: location("/r/A.java", 2, 4),
                why: why(Reason::MethodReference),
                proximity: None,
            },
            PossibleHit {
                location: location("/r/A.java", 2, 4),
                why: why(Reason::ReceiverTypeUnknown),
                proximity: None,
            },
        ];
        // when
        let envelope = envelope(exact, possible);
        // then
        assert_eq!(
            envelope.exact(),
            [location("/r/A.java", 9, 0), location("/r/B.java", 3, 1)]
        );
        assert_eq!(
            envelope.possible(),
            [
                PossibleHit {
                    location: location("/r/A.java", 2, 4),
                    why: why(Reason::ReceiverTypeUnknown),
                    proximity: None,
                },
                PossibleHit {
                    location: location("/r/B.java", 1, 0),
                    why: why(Reason::NameAndArity),
                    proximity: None,
                },
            ]
        );
        assert!(!envelope.complete());
        assert_eq!(
            envelope.incomplete_because(),
            [IncompleteReason::IndexLoading]
        );
    }

    #[test]
    fn should_print_why_with_its_detail_when_one_is_given() {
        // given
        let long = "é".repeat(MAX_WHY_DETAIL_LEN);
        // when
        let why = Why::with_detail(Reason::ReceiverTypeUnknown, "var in lambda");
        let cut = Why::with_detail(Reason::NameAndArity, &long);
        // then
        assert_eq!(why.to_string(), "receiver type unknown (var in lambda)");
        assert_eq!(cut.detail().map(str::len), Some(MAX_WHY_DETAIL_LEN));
    }

    #[test]
    fn should_word_each_query_reason_when_a_query_cannot_prove_its_answer() {
        // given
        let accessors = |missing| IncompleteReason::AccessorUses {
            members: ["getTotal", "setTotal"].map(String::from).to_vec(),
            missing,
        };
        let reasons = [
            IncompleteReason::TargetUnresolved,
            IncompleteReason::TargetUnconfirmed(Premise::StandardLayout),
            IncompleteReason::TargetUnconfirmed(Premise::OneBuild),
            IncompleteReason::TargetByModel(Premise::StandardLayout),
            IncompleteReason::TargetNotIndexed,
            IncompleteReason::ResultsCapped { limit: 100 },
            IncompleteReason::ImplicitUses,
            accessors(AccessorUses::All),
            accessors(AccessorUses::Unclear { unread: 0 }),
            accessors(AccessorUses::Unclear { unread: 2 }),
            IncompleteReason::GeneratedSourcesUnknown { files: 2 },
            IncompleteReason::TargetDeclaredTwice,
            IncompleteReason::PossibleLeftOut { count: 3 },
            IncompleteReason::SyntaxErrors { files: 4 },
            IncompleteReason::OtherLanguageSources { files: 5 },
            IncompleteReason::MembersUnplaced { files: 1 },
            IncompleteReason::ClassesMayBeChanged { files: 1 },
        ];
        // when
        let words: Vec<String> = reasons.iter().map(ToString::to_string).collect();
        // then
        assert_eq!(
            words,
            [
                "target not resolved from syntax",
                "target known only by the standard source layout",
                "target known only by the sources of another build of this worktree",
                "target known by the current model of the build (standard source layout)",
                "target declared outside the indexed sources",
                "results capped at 100",
                "the target may be used without its name",
                "uses of getTotal and setTotal are left out",
                "uses of getTotal and setTotal that could not be worked out are not listed",
                "uses of getTotal and setTotal that could not be worked out are not listed, nor those in 2 files not checked",
                "annotation processors may generate sources (2 files use one)",
                "the target's type is declared more than once in the view",
                "3 possible references left out (exact only)",
                "4 files have syntax errors",
                "5 files in other languages not indexed",
                "1 file with a member outside any type: which type has which member there is not known",
                "1 file with classes that a tool of the build may change (a javac plugin, AspectJ, or a build file that is not read)",
            ]
        );
        assert_eq!(
            Why::new(Reason::SupertypeNotIndexed).to_string(),
            "a supertype outside the index may declare it"
        );
    }

    #[test]
    fn should_parse_an_object_id_when_it_is_40_or_64_hex_digits() {
        // given
        let sha1 = "3f2c".repeat(10);
        let sha256 = "ab".repeat(32);
        // when
        let parsed = [ObjectId::parse(&sha1), ObjectId::parse(&sha256)];
        // then
        assert_eq!(parsed[0].unwrap().to_string(), sha1);
        assert_eq!(parsed[1].unwrap().to_string(), sha256);
        assert_eq!(ObjectId::parse("3f2c"), Err(ObjectIdError::Malformed));
        assert_eq!(
            ObjectId::parse(&"g".repeat(40)),
            Err(ObjectIdError::Malformed)
        );
        assert_eq!(
            ObjectId::parse(&"+1".repeat(20)),
            Err(ObjectIdError::Malformed)
        );
    }
}
