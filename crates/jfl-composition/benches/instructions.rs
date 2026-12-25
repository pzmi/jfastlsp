//! What the instruction-counting suite runs (BENCH-04, ver §10): `jfl-bench run jfl-instructions`
//! starts this binary under callgrind, which counts only what runs inside [`measured`] and writes
//! one count per call of it. Run by hand it does the same work and counts nothing.
//!
//! Reads the checkout's path (stdin: the path, a newline, then `git ls-files -z '*.java'`), then,
//! each operation in one [`measured`] call and its name on standard output:
//!
//! - `index`: every file parsed and summarised, the bytes already in memory (`just bench-syntax`'s
//!   work);
//! - `walk`: the listing of the checkout with each file's stat, alone;
//! - `open`: the view service over the real adapters, a view opened with an empty store and
//!   settled: the walks, the reads, the summaries, the generations published;
//! - `name_tables`: a generation's first query, which builds its name tables;
//! - `definition`, `hover`, `symbols`: the query alone, at [`PICKS`] sites or names picked by a
//!   fixed seed;
//! - `references`: the same at [`REFS_PICKS`] method declarations whose name is used at
//!   [`COMMON_SITES`] sites or more.
//!
//! **One count for one build**: every port's blocking work runs on the calling thread
//! (`InlinePool`), so no scheduler decides who counts it, and no deadline ever passes, since a
//! program under callgrind is some fifty times slower and a deadline would cut its answers. The one
//! thread that is counted besides is the walk's: `ignore` walks on threads of its own even when it
//! is given one, so it is given one ([`fs_config`]) and `jfl-bench` has callgrind count in its worker too.
//!
//! **Not counted:** the `git` child processes, the watcher's thread (`notify`'s, where each watch
//! is added and each event read), and the kernel: a system call is one instruction here, whatever
//! it does. Nor, being time and not work, what waits cost: locks, idle threads, the cookie, the disk.
//!
//! `--plant` asks `definition` for one round more than its [`ROUNDS`], 20 % more instructions: the
//! planted regression `bench-gate` must catch. Only `jfl-bench run --plant` passes it, and marks the
//! report, which is never stored.

use std::collections::HashMap;
use std::future::Future;
use std::hint::black_box;
use std::io::Read as _;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use jfl_adapter_fs::{FsConfig, FsSourceTree};
use jfl_adapter_git::{GitConfig, GitRepoProbe};
use jfl_adapter_store::{Blake3, DiskSummaryStore};
use jfl_application::queries::{Deadline, definition, hover, references, workspace_symbols};
use jfl_application::source_tree::{ListMode, MTime};
use jfl_application::{
    CountingClock, Pinned, QueryCache, QueryConfig, ReferencesQuery, ServiceConfig, Summary,
    SymbolQuery, ViewService, WallClock,
};
use jfl_composition::languages;
use jfl_domain::{
    ByteOffset, DeclKind, FileUri, Freshness, LineIndex, Position, PositionEncoding, RelPath,
};
use jfl_testkit::exec::{InlinePool, block_on};

/// The fs adapter's defaults, its walk on one thread, so no two of them share the work differently
/// from run to run.
fn fs_config() -> FsConfig {
    FsConfig {
        walk_threads: 1,
        ..FsConfig::default()
    }
}

/// Sites and names each query is asked at.
const PICKS: usize = 50;
/// Declarations `references` is asked at.
const REFS_PICKS: usize = 20;
/// A method name used at this many sites or more is a common one (`just bench-queries`' bound).
const COMMON_SITES: usize = 200;
/// Rounds over the sites of `definition`, `hover`, `references` and `symbols`.
const ROUNDS: usize = 5;

/// The one function callgrind counts in (`tools/jfl-bench/src/instructions.rs` names it): `work`
/// is called through a pointer, so nothing of it is compiled into a function of another name.
#[inline(never)]
fn measured(work: &mut dyn FnMut()) {
    work();
}

/// Prints `name`, then runs `work` inside [`measured`].
fn count(name: &str, mut work: impl FnMut()) {
    println!("{name}");
    measured(&mut work);
}

/// The system's time, and no deadline.
#[derive(Debug, Clone, Copy)]
struct Unhurried;

impl WallClock for Unhurried {
    fn now(&self) -> MTime {
        let since = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        MTime {
            secs: i64::try_from(since.as_secs()).unwrap_or(i64::MAX),
            nanos: since.subsec_nanos(),
        }
    }

    fn deadline(&self, _after: Duration) -> impl Future<Output = ()> + Send {
        std::future::pending()
    }
}

impl Deadline for Unhurried {
    fn passed(&self) -> bool {
        false
    }
}

/// A fixed-seed generator (xorshift64): the same picks on every machine for one pinned commit.
struct Picker(u64);

impl Picker {
    fn pick<'a, T>(&mut self, from: &'a [T]) -> Option<&'a T> {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        let n = u64::try_from(from.len()).ok()?;
        from.get(usize::try_from(self.0.checked_rem(n)?).ok()?)
    }
}

type Service = ViewService<
    FsSourceTree<InlinePool>,
    GitRepoProbe<InlinePool>,
    languages::Indexers<InlinePool>,
    DiskSummaryStore<InlinePool>,
    Unhurried,
    Blake3,
>;

fn service(store: &Path) -> Result<Service, String> {
    let (store, _) = DiskSummaryStore::open(
        store,
        u64::MAX,
        Arc::new(CountingClock::default()),
        InlinePool,
    )
    .map_err(|e| e.to_string())?;
    Ok(ViewService::new(
        (
            FsSourceTree::new(InlinePool, fs_config()),
            GitRepoProbe::new(InlinePool, GitConfig::default()),
            languages::indexers(InlinePool)?,
            store,
        ),
        Unhurried,
        Blake3::default(),
        ServiceConfig::new("instructions"),
    ))
}

/// Opens and settles the view of `first` with an empty store at `store`.
fn open(store: &Path, first: &FileUri) -> Result<Service, String> {
    let _ = std::fs::remove_dir_all(store);
    let mut service = service(store)?;
    let answer = block_on(service.request(first)).map_err(|e| e.to_string())?;
    service.finish(answer.id).map_err(|e| e.to_string())?;
    while block_on(service.settle(usize::MAX)).map_err(|e| e.to_string())? {}
    Ok(service)
}

/// A place to ask at.
type At = (FileUri, Position);

/// `offset` of `path` in the checkout, as a position.
fn at(root: &FileUri, checkout: &Path, path: &RelPath, offset: u32) -> Option<At> {
    let bytes = std::fs::read(checkout.join(path.as_str())).ok()?;
    let text = String::from_utf8_lossy(jfl_application::syntax_indexer::strip_bom(&bytes));
    let lines = LineIndex::new(&text).ok()?;
    let position = lines
        .position(ByteOffset::new(offset), PositionEncoding::Utf16)
        .ok()?;
    Some((root.join(path).ok()?, position))
}

fn main() -> Result<(), String> {
    jfl_testkit::checkout::built_here(env!("CARGO_MANIFEST_DIR"), std::env::current_dir())?;
    let planted = std::env::args().any(|a| a == "--plant");
    let mut input = String::new();
    std::io::stdin()
        .read_to_string(&mut input)
        .map_err(|e| e.to_string())?;
    let (checkout, listing) = input.split_once('\n').ok_or("no checkout path on stdin")?;
    let paths: Vec<RelPath> = listing
        .split('\0')
        .filter(|p| !p.is_empty())
        .filter_map(|p| RelPath::new(p).ok())
        .collect();
    let root = FileUri::from_path(checkout).map_err(|e| e.to_string())?;
    let checkout = Path::new(checkout);
    let first = root
        .join(paths.first().ok_or("no .java file")?)
        .map_err(|e| e.to_string())?;

    let sources = paths
        .iter()
        .map(|p| std::fs::read(checkout.join(p.as_str())))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    let indexer = languages::indexers(())?;
    count("index", || {
        for bytes in &sources {
            let _ = black_box(indexer.index_blocking(bytes));
        }
    });
    drop(sources);

    let tree = FsSourceTree::new(InlinePool, fs_config());
    let mut listed = 0;
    count("walk", || {
        listed = tree
            .list_blocking(&root, ListMode::PathsAndStat)
            .map_or(0, |l| l.files.len());
    });
    if listed == 0 {
        return Err("the walk listed nothing".to_owned());
    }

    let store = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("bench-instructions-{}", std::process::id()));
    let mut opened = Err("not opened".to_owned());
    count("open", || opened = open(&store, &first));
    let mut service = opened?;

    let answer = block_on(service.request(&first)).map_err(|e| e.to_string())?;
    let mut uses: HashMap<&str, usize> = HashMap::new();
    let mut sites: Vec<(&RelPath, u32)> = Vec::new();
    let mut methods: Vec<(&RelPath, u32, &str)> = Vec::new();
    let mut types: Vec<&str> = Vec::new();
    for (path, entry) in &answer.generation.index {
        let Some(Summary::Indexed { summary, .. }) = &entry.summary else {
            continue;
        };
        for r in summary.references() {
            let n = uses.entry(summary.str(r.name)).or_default();
            *n = n.saturating_add(1);
            sites.push((path, r.range.start().get()));
        }
        for (_, d) in summary.declarations() {
            if d.kind == DeclKind::Method {
                methods.push((path, d.name_range.start().get(), summary.str(d.name)));
            } else if d.kind.is_type() {
                types.push(summary.str(d.name));
            }
        }
    }
    methods.retain(|m| uses.get(m.2).is_some_and(|n| *n >= COMMON_SITES));
    let mut picker = Picker(0x9E37_79B9_7F4A_7C15);
    let asked: Vec<At> = (0..PICKS)
        .filter_map(|_| picker.pick(&sites))
        .filter_map(|(path, offset)| at(&root, checkout, path, *offset))
        .collect();
    let declared: Vec<At> = (0..REFS_PICKS)
        .filter_map(|_| picker.pick(&methods))
        .filter_map(|(path, offset, _)| at(&root, checkout, path, *offset))
        .collect();
    let names: Vec<String> = (0..PICKS)
        .filter_map(|_| picker.pick(&types))
        .map(|n| n.chars().take(3).collect())
        .collect();
    if [asked.len(), declared.len(), names.len()].contains(&0) {
        return Err("the corpus has nothing to ask about".to_owned());
    }
    service.finish(answer.id).map_err(|e| e.to_string())?;

    let config = QueryConfig::default();
    let cache = QueryCache::new(languages::resolvers());
    let encoding = PositionEncoding::Utf16;
    // Each file's request is pinned before the count and finished after it.
    let mut pins = Vec::new();
    for (uri, position) in asked.iter().chain(&declared) {
        let answer = block_on(service.request(uri)).map_err(|e| e.to_string())?;
        pins.push((answer, *position));
    }
    let pinned: Vec<(Pinned<'_>, Position)> = pins
        .iter()
        .map(|(answer, position)| {
            let pinned = Pinned {
                answer,
                head: None,
                freshness: Freshness {
                    synced_at: None,
                    pending_events: 0,
                },
            };
            (pinned, *position)
        })
        .collect();
    let (at_uses, at_declarations) = pinned.split_at(asked.len());
    let reads = service.sources();
    let (any, _) = at_uses.first().ok_or("nothing asked")?;
    let symbols = |text: &str, limit| {
        let query = SymbolQuery {
            text,
            filter: None,
            limit,
        };
        black_box(block_on(workspace_symbols(
            any, &reads, query, encoding, &config, &Unhurried, &cache,
        )));
    };
    count("name_tables", || symbols("", Some(1)));
    count("definition", || {
        for _ in 0..ROUNDS.saturating_add(usize::from(planted)) {
            for (pinned, position) in at_uses {
                let _ = black_box(block_on(definition(
                    pinned, &reads, *position, encoding, &config, &Unhurried, &cache,
                )));
            }
        }
    });
    count("hover", || {
        for _ in 0..ROUNDS {
            for (pinned, position) in at_uses {
                let _ = black_box(block_on(hover(
                    pinned, &reads, *position, encoding, &config, &Unhurried, &cache,
                )));
            }
        }
    });
    count("references", || {
        for (pinned, position) in at_declarations {
            let query = ReferencesQuery {
                position: *position,
                proximity: true,
                ..ReferencesQuery::default()
            };
            let _ = black_box(block_on(references(
                pinned, &reads, query, encoding, &config, &Unhurried, &cache,
            )));
        }
    });
    count("symbols", || {
        for text in &names {
            symbols(text, None);
        }
    });
    drop(pinned);
    for (answer, _) in pins {
        service.finish(answer.id).map_err(|e| e.to_string())?;
    }
    drop(service);
    let _ = std::fs::remove_dir_all(&store);
    Ok(())
}
