//! Use cases and queries, the view registry and generations, the diagnostics coordinator and the
//! port traits. Role: application.
//!
//! - [`languages`] (IDX-17): the language registry: which language a file is, by name, and the
//!   other JVM languages counted beside the indexed ones (IDX-16).
//! - [`names`] (IDX-43, IDX-46): how Git compares the names of files, and Unicode's two spellings of one.
//! - [`source_tree`] (IDX-06): the `SourceTree` port, its value types and the exclusion rules of
//!   plan §4.2 that every implementation applies.
//! - [`hints`] (IDX-06): the bounded, coalescing queue a watch delivers its hints through.
//! - [`blocking`] (IDX-06): the `BlockingPool` port, where adapters run blocking jobs (fnd §4.4).
//! - [`repo_probe`] (IDX-05): the `RepoProbe` port: worktree roots, repository identity, the Git
//!   stat set of plan §4.3 and the files changed since a tree.
//! - [`syntax_indexer`] (IDX-07): the `SyntaxIndexer` port and the source checks every
//!   implementation applies first.
//! - [`summary_store`] (IDX-08): the `SummaryStore` port, the storage tier of DEC-03 and the large
//!   tier's [`Declarations`] and name postings.
//! - [`views`] (IDX-09): the view registry: views per worktree root, generations, freshness,
//!   completeness and `sync`, the transitions of `formal/views.qnt`.
//! - [`view_service`] (IDX-09): the async shell that drives the registry over the ports.
//! - [`shared_summaries`] (IDX-29): the summaries the views hold, one per content.
//! - [`clock`] (IDX-09): the `WallClock` port, the time before each stat and the cookie deadline.
//! - [`diagnostics`] (LSP-04): the diagnostics coordinator: which compile results are published,
//!   keyed by document, open session and input epoch, the transitions of `formal/diagnostics.qnt`.
//! - [`queries`] (IDX-10): definition, hover, document and workspace symbols over a pinned
//!   generation, each answer with its completeness (plan §2.1, §2.2, §2.7); its `snapshot`
//!   module holds the name tables and the neutral vocabulary of resolution (IDX-17).
//! - [`lombok_config`] (IDX-68, IDX-64, PROJ-06): what the `lombok.config` files of a view, and those above it, may say.
//! - [`other_names`] (IDX-34): the names a file of another JVM language holds, and whether it could
//!   name a Java declaration.
//! - [`resolver`] (IDX-17): the `NameResolver` port, a language's rules for what a name binds
//!   to, and the per-language set the queries reach them through.
//! - [`scope_facts`] (IDX-24): the syntax tree's facts about a reference site, in its language's
//!   shape, carried from a language's indexer to its resolver.
//! - [`part`] (PREC-14): which part of a file is parsed for them.
//! - [`project_model`] (PROJ-01): the `ProjectModelSource` port: what each Java compile task of a
//!   Gradle build is given, as our init script wrote it.

pub mod accessors;
pub mod blocking;
pub mod class_path;
pub mod class_tools;
pub mod clock;
pub mod diagnostics;
mod gradle_api;
mod groovy_comments;
pub mod hints;
mod kotlin_comments;
pub mod languages;
pub mod library_files;
pub mod library_indexer;
pub mod library_names;
pub mod library_report;
pub mod lombok_config;
pub mod names;
pub mod other_names;
pub mod part;
pub mod project_model;
pub mod queries;
pub mod repo_probe;
pub mod resolver;
pub mod root;
pub mod scope_facts;
pub mod shared_index;
pub mod shared_summaries;
pub mod source_tree;
pub mod summary_store;
mod supertypes;
pub mod syntax_indexer;
pub mod view_service;
pub mod views;

pub use blocking::{BlockingPool, Interrupted};
pub use clock::WallClock;
pub use hints::{DEFAULT_HINT_CAPACITY, HintQueue, HintSink, hint_queue};
pub use languages::{INDEXED_LANGUAGES, IndexedLanguage, Reading, indexed_language};
pub use names::{NameForm, NameRules};
pub use other_names::{Mention, NamedTarget, OtherNames, TypeNames};
pub use part::Part;
pub use project_model::{
    Bound, CompileTask, Content, EntryId, Found, Input, JarStat, JavaBelow, Jdk, ModelRefused,
    ModelRun, NearDir, NoClaim, Origin, OutsideChanges, PathEntry, Place, ProjectModel,
    ProjectModelSource, Reason, RunInputs, Runs, Sha256,
};
pub use queries::{
    ClockDeadline, CountsReason, Deadline, DocumentSymbol, DocumentSymbols, FileText, Hover,
    HoverDeclaration, Pinned, QueryCache, QueryConfig, QueryError, ReferenceCounts,
    ReferencesQuery, Sources, SymbolFilter, SymbolQuery, Symbols, WorkspaceSymbol,
};
pub use repo_probe::{
    AllFiles, ChangedFiles, GitFile, GitSnapshot, GitStat, GitStep, HeadState, ObjectId, RepoId,
    RepoProbe, RepoProbeError, StatRecord, TrackedFiles, Worktree, WorktreeKind,
};
pub use resolver::{FileFacts, Generator, NameResolver, NameResolvers, Reach, Unwritten};
pub use root::{DirId, RootFate, RootSeen};
pub use scope_facts::SiteSyntax;
pub use shared_index::SharedIndex;
pub use shared_summaries::SharedSummaries;
pub use source_tree::{
    Exclusion, FileStat, FsKind, GitEntry, GitMarker, Hint, HintSubject, Hints, ListMode,
    ListedFile, Listing, MTime, NameCase, OtherLanguage, OtherSources, ReadBytes, Rescan,
    RescanReason, RescanReasons, Skipped, SourceKind, SourceTree, SourceTreeError, Unlisted,
    UnlistedReason, WatchErrorKind,
};
pub use summary_store::{
    CountingClock, Declarations, DeclarationsError, LruClock, NamePostings, StorageTier,
    StoreStats, SummaryStore, SummaryStoreError,
};
pub use syntax_indexer::{
    GrammarId, Indexed, KeyInputs, SyntaxDiagnostic, SyntaxIndexError, SyntaxIndexer,
    SyntaxIndexers, SyntaxProblem,
};
pub use view_service::{
    Answer, Broken, GitObserved, ServiceConfig, ServiceError, ServiceSources, Standing, Summary,
    Unwatched, ViewService,
};
pub use views::{
    Build, Cookie, Entry, Event, FileObserved, FileSeen, GitSeen, Look, Mark, Observed, Pin,
    Published, Request, RequestId, RequestPhase, Stamp, Started, Stored, SyncPhase, SyncState,
    ViewError, ViewRegistry, ViewState,
};
