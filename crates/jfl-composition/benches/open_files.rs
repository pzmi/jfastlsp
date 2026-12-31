//! What a watch and a stat say of a file that a program still holds open, and what it costs to stat every file of a
//! view. FSEvents may tell of new content only when the writer closes the file, and then an answer
//! could say `complete` without what that file says. `just bench-open-files DIR` prints it. Never fails, never gates.
//!
//! Input: on stdin the checkout's path, a newline, and `git ls-files -z -co --exclude-standard` of it. **It writes in its
//! own scratch directory alone**, reads the metadata of the listed files, and prints counts and times, never a path or a
//! name, so that its output may be sent on from a private repository.
//!
//! Not measured: a write through a memory map. A safe crate for that is not in the tree, and `unsafe` is forbidden.

use std::collections::BTreeSet;
use std::fs::{self, File, OpenOptions};
use std::io::{Read as _, Seek as _, SeekFrom, Write as _};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::thread;
use std::time::{Duration, Instant};

use jfl_adapter_fs::{FsConfig, FsSourceTree, FsWatch};
use jfl_application::source_tree::{Hint, Hints as _, SourceTree as _, cookie_name};
// Links the mimalloc global allocator, as every bench of this crate does.
use jfl_composition as _;
use jfl_domain::FileUri;
use jfl_testkit::exec::{InlinePool, block_on};
use jfl_testkit::poll::wait_until;

type Failure = Box<dyn std::error::Error>;

/// How often each way of writing is tried.
const TRIES: usize = 3;
/// How long a file stays open while its hint is waited for, and how long its hint is waited for after the close.
const HELD: Duration = Duration::from_secs(5);
/// How long after a cookie the next one is written.
const COOKIE_EVERY: Duration = Duration::from_millis(200);
/// A deadline no healthy watcher comes near.
const GENEROUS: Duration = Duration::from_secs(20);
/// How many closed writes are followed by a cookie.
const CLOSED: usize = 50;
/// How many writes to an open file are followed by a stat.
const STATS: usize = 20;
/// How often each sweep of stats is timed.
const SWEEPS: usize = 5;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            // Its kind alone: the text of an error may name a path.
            let io = error
                .downcast_ref::<std::io::Error>()
                .map(std::io::Error::kind);
            println!(
                "stopped: {}",
                io.map_or_else(|| "not an I/O error".to_owned(), |kind| kind.to_string())
            );
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Failure> {
    let (checkout, listed) = input()?;
    println!(
        "system: {} {}",
        std::env::consts::OS,
        std::env::consts::ARCH
    );
    let scratch = std::env::temp_dir().join(format!("jfl-open-files-{}", std::process::id()));
    fs::create_dir(&scratch)?;
    let watched = watch(&scratch);
    let removed = fs::remove_dir_all(&scratch);
    watched?;
    removed?;
    sweeps(&checkout, &listed)
}

/// The checkout, and what Git lists in it.
fn input() -> Result<(PathBuf, Vec<PathBuf>), Failure> {
    let mut bytes = Vec::new();
    std::io::stdin().lock().read_to_end(&mut bytes)?;
    let text = String::from_utf8_lossy(&bytes);
    let (root, names) = text.split_once('\n').ok_or("no checkout on stdin")?;
    let root = PathBuf::from(root);
    let names = names.split('\0').filter(|name| !name.is_empty());
    let listed = names.map(|name| root.join(name)).collect();
    Ok((root, listed))
}

fn ms(time: Duration) -> String {
    format!("{:.1}", time.as_secs_f64() * 1000.0)
}

/// The watch of a scratch directory, and its cookies.
struct Watched {
    root: PathBuf,
    uri: FileUri,
    tree: FsSourceTree<InlinePool>,
    watch: FsWatch<InlinePool>,
    cookies: u64,
    rescans: usize,
}

impl Watched {
    fn new(scratch: &Path) -> Result<Self, Failure> {
        let root = fs::canonicalize(scratch)?.join("root");
        fs::create_dir_all(root.join(".git"))?;
        let uri = FileUri::from_path(root.to_str().ok_or("not UTF-8")?)?;
        let tree = FsSourceTree::new(InlinePool, FsConfig::default());
        let watch = block_on(tree.watch(&uri))?;
        Ok(Self {
            root,
            uri,
            tree,
            watch,
            cookies: 0,
            rescans: 0,
        })
    }

    /// Writes a cookie and takes hints until its own comes, at most `within`: whether it came, and whether one of `name`
    /// was among those before it.
    fn cookie(&mut self, name: &str, within: Duration) -> Result<(bool, bool), Failure> {
        self.cookies = self.cookies.saturating_add(1);
        let cookie = cookie_name("t", self.cookies, 0).ok_or("no cookie's name")?;
        block_on(self.tree.write_cookie(&self.uri, &cookie))?;
        let mut told = false;
        let came = wait_until(within, "the cookie's hint", || {
            while let Some(hint) = self.watch.try_next() {
                match hint {
                    Hint::Changed(path) if path == cookie => return true,
                    Hint::Changed(path) => told |= path.as_str() == name,
                    Hint::Rescan(_) => self.rescans = self.rescans.saturating_add(1),
                    Hint::Beside(_) => {}
                }
            }
            false
        });
        Ok((came.is_ok(), told))
    }

    /// Takes everything that it had to say of before.
    fn settle(&mut self) -> Result<(), Failure> {
        let (came, _) = self.cookie("", GENEROUS)?;
        if came {
            Ok(())
        } else {
            Err("a cookie's hint did not come".into())
        }
    }

    /// Writes cookies until the hint of `name` comes before one, at most [`HELD`]: how long that took, and how many cookies
    /// came back without it.
    fn until_told(&mut self, name: &str) -> Result<(Option<Duration>, usize), Failure> {
        let start = Instant::now();
        let mut without = 0_usize;
        while start.elapsed() < HELD {
            let turn = Instant::now();
            let (came, told) = self.cookie(name, GENEROUS)?;
            if told {
                return Ok((Some(start.elapsed()), without));
            }
            without = without.saturating_add(usize::from(came));
            // The pause between two cookies; a hint that comes meanwhile is taken with the next one.
            let _ = wait_until(COOKIE_EVERY, "the next cookie", || {
                turn.elapsed() >= COOKIE_EVERY
            });
        }
        Ok((None, without))
    }
}

/// A way to change a file that then stays open.
type Change = fn(&Path) -> std::io::Result<File>;

fn opened(path: &Path, options: &mut OpenOptions, sync: bool) -> std::io::Result<File> {
    let mut file = options.open(path)?;
    file.write_all(b"// changed\n")?;
    if sync {
        file.sync_all()?;
    }
    Ok(file)
}

const CHANGES: [(&str, bool, Change); 6] = [
    ("append", true, |path| {
        opened(path, OpenOptions::new().append(true), false)
    }),
    ("overwrite in place", true, |path| {
        opened(path, OpenOptions::new().write(true), false)
    }),
    ("truncate and write", true, |path| {
        opened(path, OpenOptions::new().write(true).truncate(true), false)
    }),
    ("append and fsync", true, |path| {
        opened(path, OpenOptions::new().append(true), true)
    }),
    ("a new file, empty", false, |path| File::create_new(path)),
    ("a new file, written", false, |path| {
        opened(path, OpenOptions::new().write(true).create_new(true), false)
    }),
];

fn watch(scratch: &Path) -> Result<(), Failure> {
    let mut watched = Watched::new(scratch)?;
    println!(
        "\nA file held open for up to {} s, {TRIES} times each: when its hint came",
        HELD.as_secs()
    );
    for (way, there, change) in CHANGES {
        for attempt in 0..TRIES {
            let name = format!("{}{attempt}.java", way.replace([' ', ','], "_"));
            let path = watched.root.join(&name);
            if there {
                fs::write(&path, b"class A { int a; int b; }\n")?;
            }
            watched.settle()?;
            let file = change(&path)?;
            let (open, without) = watched.until_told(&name)?;
            drop(file);
            let said = match open {
                Some(time) => format!(
                    "while open, after {} ms, {without} cookies before it",
                    ms(time)
                ),
                None => {
                    let (closed, _) = watched.until_told(&name)?;
                    let closed = closed.map_or_else(
                        || "never".to_owned(),
                        |t| format!("{} ms after the close", ms(t)),
                    );
                    format!("NOT while open, {without} cookies before it; {closed}")
                }
            };
            println!("  {way:<20} {said}");
        }
    }
    let mut second = 0_usize;
    for _ in 0..TRIES {
        let name = "second_write.java";
        fs::write(watched.root.join(name), b"class A {}\n")?;
        watched.settle()?;
        let mut file = OpenOptions::new()
            .append(true)
            .open(watched.root.join(name))?;
        for _ in 0..2 {
            file.write_all(b"// more\n")?;
            second = second.saturating_add(usize::from(watched.cookie(name, GENEROUS)?.1));
        }
    }
    println!(
        "  two appends, each with one cookie after it, file open: {second} of {} told",
        TRIES * 2
    );

    println!("\nA closed write, then one cookie: did the write's hint come first");
    let names: Vec<String> = (0..CLOSED).map(|i| format!("Closed{i}.java")).collect();
    for name in &names {
        fs::write(watched.root.join(name), b"class A {}\n")?;
    }
    watched.settle()?;
    let (mut before, mut times) = (0_usize, Vec::new());
    for name in &names {
        opened(
            &watched.root.join(name),
            OpenOptions::new().append(true),
            false,
        )?;
        let start = Instant::now();
        let (came, told) = watched.cookie(name, GENEROUS)?;
        before = before.saturating_add(usize::from(came && told));
        times.push(start.elapsed());
    }
    println!(
        "  {before} of {CLOSED}; a cookie came back after {} ms",
        spread(times)
    );
    println!("  rescans among all hints: {}", watched.rescans);

    println!("\nA stat right after a write to a file held open");
    let path = watched.root.join("Stat.java");
    let mut file = File::create_new(&path)?;
    let (mut size, mut time) = (0_usize, 0_usize);
    let mut last = fs::metadata(&path)?;
    for i in 0..STATS {
        // Past the coarsest clock that a filesystem's times are taken from.
        let turn = Instant::now();
        let _ = wait_until(COOKIE_EVERY, "a later time", || {
            turn.elapsed() >= Duration::from_millis(20)
        });
        if i.is_multiple_of(2) {
            file.write_all(b"class A {}\n")?;
        } else {
            // The same size: only the time tells.
            file.seek(SeekFrom::Start(0))?;
            file.write_all(b"class B {}\n")?;
            file.seek(SeekFrom::End(0))?;
        }
        let now = fs::metadata(&path)?;
        size = size.saturating_add(usize::from(i.is_multiple_of(2) && now.len() != last.len()));
        time = time.saturating_add(usize::from(now.modified()? != last.modified()?));
        last = now;
    }
    println!(
        "  new size at once: {size} of {} that change it; new time at once: {time} of {STATS}",
        STATS / 2
    );
    Ok(())
}

/// The least, the middle and the most of `times`, in ms.
fn spread(mut times: Vec<Duration>) -> String {
    times.sort_unstable();
    let at = |i: usize| times.get(i).map_or_else(|| "-".to_owned(), |t| ms(*t));
    let last = times.len().saturating_sub(1);
    format!(
        "{} / {} / {} (least / middle / most)",
        at(0),
        at(last / 2),
        at(last)
    )
}

fn sweeps(checkout: &Path, listed: &[PathBuf]) -> Result<(), Failure> {
    let java = |path: &&PathBuf| path.extension().is_some_and(|e| e == "java");
    let java: Vec<PathBuf> = listed.iter().filter(java).cloned().collect();
    println!("\nA stat of each, nothing dropped from the caches, {SWEEPS} times, ms");
    for (what, files) in [
        ("all that Git lists", listed),
        ("its Java files", java.as_slice()),
    ] {
        let mut directories = BTreeSet::new();
        for file in files {
            for above in file
                .ancestors()
                .skip(1)
                .take_while(|above| above.starts_with(checkout))
            {
                if !directories.insert(above) {
                    break;
                }
            }
        }
        let every: Vec<&Path> = directories
            .iter()
            .copied()
            .chain(files.iter().map(PathBuf::as_path))
            .collect();
        println!(
            "  {what}: {} files, {} directories",
            files.len(),
            directories.len()
        );
        sweep(&every, 1)?;
        for threads in [1, 4, 8] {
            let mut times = Vec::new();
            let mut missing = 0;
            for _ in 0..SWEEPS {
                let start = Instant::now();
                missing = sweep(&every, threads)?;
                times.push(start.elapsed());
            }
            println!(
                "    {threads} threads: {}; {missing} not there",
                spread(times)
            );
        }
    }
    Ok(())
}

/// Stats each of `paths` on `threads` threads; how many are not there.
fn sweep(paths: &[&Path], threads: usize) -> Result<usize, Failure> {
    let share = paths.len().div_ceil(threads).max(1);
    let missing = thread::scope(|scope| {
        let parts: Vec<_> = paths
            .chunks(share)
            .map(|part| {
                scope.spawn(move || {
                    part.iter()
                        .filter(|path| fs::symlink_metadata(path).is_err())
                        .count()
                })
            })
            .collect();
        parts
            .into_iter()
            .map(|part| part.join().ok())
            .sum::<Option<usize>>()
    });
    missing.ok_or_else(|| "a thread stopped".into())
}
