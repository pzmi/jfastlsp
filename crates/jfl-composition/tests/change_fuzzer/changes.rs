//! The changes the fuzzer makes, each through ordinary file system calls or `git`.
//!
//! **None that ADR 0041 leaves uncovered:** no `mmap`; no hard link made to a file the view may
//! already have read (each links a file written a moment before under a name the view never saw, so
//! its first stat shows two names); no clock set back. Mounts are `just mount-tests`' alone.

use std::fs;
use std::io::Write as _;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use jfl_testkit::fixtures::git::Repo;

use crate::client::HUB;
use crate::fuzzer::CHURNED;
use crate::oracle::{join, names, other_roots};

/// Whether a linked worktree made at the path of one that is gone is asked too, or only made: the old
/// one's view is closed and never answers for it (IDX-30). A plan is the same either way.
pub(crate) const ASK_PATHS_USED_AGAIN: bool = true;

/// A directory of the main worktree, or of the live linked one `tree` picks.
#[derive(Debug, Clone)]
pub(crate) struct Spot {
    pub(crate) tree: Option<usize>,
    pub(crate) dir: String,
}

/// What a directory is made another worktree with.
#[derive(Debug, Clone, Copy)]
pub(crate) enum GitEntry {
    Dir,
    File,
    DanglingLink,
}

/// How an ignore file is changed. `Shared` is one file outside the worktree.
#[derive(Debug, Clone, Copy)]
pub(crate) enum IgnoreHow {
    /// The repository's `info/exclude`.
    Exclude,
    /// Written at its own path, through whatever link is there.
    Plain,
    /// Made a symbolic link to `Shared`.
    Linked,
    /// Made a second name of `Shared`.
    HardLinked,
    /// `Shared` written in place, wherever it is read from.
    Shared,
    Removed,
}

/// What is done to a Kotlin file. `nth` picks among those on the disk.
#[derive(Debug, Clone)]
pub(crate) enum OtherHow {
    /// Replaced by a directory of its name with a Kotlin file in it.
    ToDir {
        nth: usize,
        file: String,
        text: &'static [u8],
    },
    Write {
        at: Spot,
        file: String,
        text: &'static [u8],
    },
    Rewrite {
        nth: usize,
        text: &'static [u8],
        by_rename: bool,
    },
    /// `tick` for `tock` or back, at the same size, and the old modification time put back.
    SameStat {
        nth: usize,
    },
    Rename {
        nth: usize,
        to: Spot,
        file: String,
    },
    Remove {
        nth: usize,
    },
    /// A link to one that names the method asked about, which lies outside.
    Link {
        dir: String,
        file: String,
    },
}

/// How a linked worktree goes.
#[derive(Debug, Clone, Copy)]
pub(crate) enum TreeEnd {
    /// `git worktree remove --force`.
    Git,
    /// `rm -rf`, which leaves Git's record of it.
    Deleted,
    /// Its `.git` and its `Hub.java` alone, so that a plain directory is left.
    Unlinked,
    /// `git worktree move` to a path of its own.
    Moved,
}

/// One change. `nth` picks among what is on the disk then, by its rank in path order.
#[derive(Debug, Clone)]
pub(crate) enum Change {
    Write {
        at: Spot,
        file: String,
        text: String,
    },
    /// Any source on the disk written again: ignored, tracked or another worktree's included.
    Rewrite {
        nth: usize,
        text: String,
        by_rename: bool,
    },
    /// Other text of the same size, and the old modification time put back.
    SameStat {
        nth: usize,
    },
    RemoveFile {
        nth: usize,
    },
    MoveFile {
        nth: usize,
        to: Spot,
        file: String,
    },
    RemoveDir {
        dir: String,
    },
    MoveDir {
        from: String,
        to: String,
    },
    MoveOut {
        dir: String,
    },
    MoveIn {
        dir: String,
    },
    MakeRoot {
        dir: String,
        entry: GitEntry,
    },
    UnmakeRoot {
        nth: usize,
    },
    /// A `pom.xml` made, or removed when there is one.
    BuildFile {
        dir: String,
    },
    Ignore {
        at: Spot,
        how: IgnoreHow,
        lines: &'static str,
    },
    LinkDir {
        dir: String,
    },
    LinkFile {
        dir: String,
        file: String,
    },
    /// A directory put outside and a link left in its place, or, where there is a link, the last one
    /// put outside back in its place.
    SwapDir {
        dir: String,
    },
    /// The same of a source.
    SwapFile {
        nth: usize,
    },
    /// A directory of a source's name in its place, with a source in it (IDX-49).
    FileToDir {
        nth: usize,
        file: String,
        text: String,
    },
    /// What the links lead to, written.
    WriteBehind {
        file: String,
        text: String,
    },
    /// A new file that has a second name outside from the start.
    HardLink {
        dir: String,
        file: String,
        text: String,
    },
    /// The last such file written through its outside name.
    WriteOutside {
        text: String,
    },
    /// A Kotlin file changed ([`OtherHow`]); the changes above pick Java files alone, so a seed means
    /// the same of them whatever is done here.
    Other(OtherHow),
    Index {
        tree: Option<usize>,
        args: &'static [&'static str],
    },
    AddTree {
        for_agents: bool,
    },
    /// A linked worktree at the path of one that is gone.
    AddTreeAgain {
        nth: usize,
    },
    EndTree {
        nth: usize,
        how: TreeEnd,
    },
}

impl Change {
    /// The variant's name.
    pub(crate) fn name(&self) -> String {
        let text = format!("{self:?}");
        text.split([' ', '{', '(']).next().unwrap().to_owned()
    }

    /// Whether it deletes a tree file by file, so that a `.git` may go before what it owned.
    pub(crate) fn deletes_piecemeal(&self) -> bool {
        matches!(self, Self::RemoveDir { .. } | Self::EndTree { .. })
    }
}

/// A linked worktree, by its path below the main one.
#[derive(Debug, Clone)]
pub(crate) struct Tree {
    pub(crate) path: String,
    /// No other worktree was at its path before.
    pub(crate) first_there: bool,
}

/// The main worktree, what lies outside it, and the linked worktrees alive.
pub(crate) struct Disk {
    pub(crate) repo: Repo,
    outside: PathBuf,
    pub(crate) trees: Vec<Tree>,
    gone: Vec<String>,
    made: usize,
}

/// How many linked worktrees live at once at most.
const MAX_TREES: usize = 3;

impl Disk {
    pub(crate) fn new(root: &Path, outside: &Path, files: &[(&str, &[u8])]) -> Self {
        fs::create_dir_all(outside.join("dir")).unwrap();
        // What a link leads to spells every word asked about, under the names the plans use.
        for file in ["F0.java", "F1.java", "F2.java"] {
            let text = "class L { void knob() {} void u(Hub h) { h.tick(); } }\n";
            fs::write(outside.join("dir").join(file), text).unwrap();
        }
        fs::write(outside.join("dir/G0.kt"), "fun f(h: Hub) = h.tick()\n").unwrap();
        let repo = Repo::init(root, files).unwrap();
        fs::create_dir_all(root.join(".git/info")).unwrap();
        Self {
            repo,
            outside: outside.to_owned(),
            trees: Vec::new(),
            gone: Vec::new(),
            made: 0,
        }
    }

    pub(crate) fn root(&self) -> &Path {
        self.repo.root()
    }

    /// The live linked worktree `nth` picks.
    pub(crate) fn tree(&self, nth: usize) -> Option<&Tree> {
        pick(&self.trees, nth)
    }

    /// `tree`'s root, the main one for none; nothing when no linked one is alive.
    fn base(&self, tree: Option<usize>) -> Option<PathBuf> {
        match tree {
            None => Some(self.root().to_owned()),
            Some(nth) => Some(self.root().join(&self.tree(nth)?.path)),
        }
    }

    /// A spot's directory, unless a link leads to it: what is behind one is not the worktree's.
    fn at(&self, spot: &Spot) -> Option<PathBuf> {
        self.real(&self.base(spot.tree)?, &spot.dir)
    }

    fn main(&self, dir: &str) -> Option<PathBuf> {
        self.real(self.root(), dir)
    }

    fn real(&self, base: &Path, dir: &str) -> Option<PathBuf> {
        let mut path = base.to_owned();
        for name in dir.split('/').filter(|n| !n.is_empty()) {
            path.push(name);
            if path.is_symlink() {
                return None;
            }
        }
        Some(path)
    }

    /// `dir` of the main worktree, which is not the root and whose parent is real; it may be a link.
    fn entry(&self, dir: &str) -> Option<PathBuf> {
        let name = Path::new(dir).file_name()?;
        let parent = dir.rsplit_once('/').map_or("", |(parent, _)| parent);
        Some(self.main(parent)?.join(name))
    }

    /// The sources on the disk but each worktree's `Hub.java` and the churn's, by their path below the main root.
    fn sources(&self) -> Vec<String> {
        self.java(|meta| meta.is_file())
    }

    /// The Kotlin file `nth` picks.
    fn other(&self, nth: usize) -> Option<PathBuf> {
        let files = self.files(".kt", |meta| meta.is_file());
        pick(&files, nth).map(|path| self.root().join(path))
    }

    /// The entries named as [`Disk::sources`] are, of the kind `kind` accepts.
    fn java(&self, kind: impl Fn(&fs::Metadata) -> bool) -> Vec<String> {
        self.files(".java", kind)
    }

    fn files(&self, ends: &str, kind: impl Fn(&fs::Metadata) -> bool) -> Vec<String> {
        let mut found = Vec::new();
        let mut todo = vec![String::new()];
        while let Some(dir) = todo.pop() {
            for name in names(&self.root().join(&dir)) {
                let below = join(&dir, &name);
                let Ok(meta) = self.root().join(&below).symlink_metadata() else {
                    continue;
                };
                if meta.is_dir() && name != ".git" {
                    todo.push(below);
                } else if kind(&meta)
                    && name.ends_with(ends)
                    && ![HUB, CHURNED].contains(&name.as_str())
                {
                    found.push(below);
                }
            }
        }
        found.sort();
        found
    }

    fn source(&self, nth: usize) -> Option<PathBuf> {
        pick(&self.sources(), nth).map(|path| self.root().join(path))
    }

    /// Makes `change`: whether there was something to do and it could be done.
    pub(crate) fn make(&mut self, change: &Change) -> bool {
        self.try_make(change).is_some()
    }

    fn try_make(&mut self, change: &Change) -> Option<()> {
        match change {
            Change::Write { at, file, text } => {
                let path = self.at(at)?.join(file);
                make_parent(&path)?;
                if path.is_symlink() {
                    fs::remove_file(&path).ok()?;
                }
                fs::write(path, text).ok()
            }
            Change::Rewrite {
                nth,
                text,
                by_rename,
            } => {
                let path = self.source(*nth)?;
                if *by_rename {
                    let new = path.with_extension("java~");
                    fs::write(&new, text).ok()?;
                    fs::rename(new, path).ok()
                } else {
                    fs::write(path, text).ok()
                }
            }
            Change::SameStat { nth } => {
                let path = self.source(*nth)?;
                let modified = fs::metadata(&path).ok()?.modified().ok()?;
                let old = fs::read_to_string(&path).ok()?;
                let new = if old.contains("knob") {
                    old.replace("knob", "konb").replace("tick", "tikc")
                } else {
                    old.replace("konb", "knob").replace("tikc", "tick")
                };
                if new == old {
                    return None;
                }
                fs::write(&path, new).ok()?;
                let file = fs::File::options().write(true).open(&path).ok()?;
                file.set_modified(modified).ok()
            }
            Change::RemoveFile { nth } => fs::remove_file(self.source(*nth)?).ok(),
            Change::MoveFile { nth, to, file } => {
                let (from, to) = (self.source(*nth)?, self.at(to)?.join(file));
                make_parent(&to)?;
                fs::rename(from, to).ok()
            }
            Change::RemoveDir { dir } => {
                let path = self.entry(dir)?;
                if path.is_symlink() {
                    fs::remove_file(path).ok()
                } else {
                    fs::remove_dir_all(path).ok()
                }
            }
            Change::MoveDir { from, to } => {
                let (from, to) = (self.entry(from)?, self.main(to)?);
                from.symlink_metadata().ok()?;
                make_parent(&to)?;
                fs::rename(from, to).ok()
            }
            Change::MoveOut { dir } => {
                let (from, to) = (self.entry(dir)?, self.outside.join("moved"));
                if !from.symlink_metadata().ok()?.is_dir() {
                    return None;
                }
                let _absent = fs::remove_dir_all(&to);
                fs::rename(from, to).ok()
            }
            Change::MoveIn { dir } => {
                let (from, to) = (self.outside.join("moved"), self.entry(dir)?);
                from.symlink_metadata().ok()?;
                make_parent(&to)?;
                fs::rename(from, to).ok()
            }
            Change::MakeRoot { dir, entry } => {
                let git = self.main(dir)?;
                if dir.is_empty() || !git.is_dir() {
                    return None;
                }
                let git = git.join(".git");
                if git.symlink_metadata().is_ok() {
                    return None;
                }
                match entry {
                    GitEntry::Dir => fs::create_dir(git).ok(),
                    GitEntry::File => fs::write(git, "gitdir: /nowhere\n").ok(),
                    GitEntry::DanglingLink => symlink("/nowhere", git).ok(),
                }
            }
            Change::UnmakeRoot { nth } => {
                let mut roots = other_roots(self.root());
                roots.retain(|root| self.trees.iter().all(|tree| tree.path != *root));
                let roots: Vec<String> = roots.into_iter().collect();
                let git = self.root().join(pick(&roots, *nth)?).join(".git");
                if git.symlink_metadata().ok()?.is_dir() {
                    fs::remove_dir_all(git).ok()
                } else {
                    fs::remove_file(git).ok()
                }
            }
            Change::BuildFile { dir } => {
                let dir = self.main(dir)?;
                let pom = dir.join("pom.xml");
                if pom.exists() {
                    fs::remove_file(pom).ok()
                } else if dir.is_dir() {
                    fs::write(pom, "<project/>\n").ok()
                } else {
                    None
                }
            }
            Change::Ignore { at, how, lines } => self.ignore(at, *how, lines),
            Change::LinkDir { dir } => {
                let path = self.entry(dir)?;
                make_parent(&path)?;
                symlink(self.outside.join("dir"), path).ok()
            }
            Change::LinkFile { dir, file } => {
                let path = self.main(dir)?.join(file);
                make_parent(&path)?;
                symlink(self.outside.join("dir").join(file), path).ok()
            }
            Change::SwapDir { dir } => {
                let (path, held) = (self.entry(dir)?, self.outside.join("held"));
                if path.is_symlink() {
                    held.symlink_metadata().ok()?;
                    fs::remove_file(&path).ok()?;
                    return fs::rename(held, path).ok();
                }
                if !path.is_dir() {
                    return None;
                }
                let _absent = fs::remove_dir_all(&held);
                fs::rename(&path, held).ok()?;
                symlink(self.outside.join("dir"), path).ok()
            }
            Change::SwapFile { nth } => {
                let either = self.java(|meta| meta.is_file() || meta.is_symlink());
                let path = self.root().join(pick(&either, *nth)?);
                let held = self.outside.join("Held.java");
                if path.is_symlink() {
                    held.symlink_metadata().ok()?;
                    return fs::rename(held, path).ok();
                }
                fs::rename(&path, held).ok()?;
                symlink(self.outside.join("dir/F0.java"), path).ok()
            }
            Change::FileToDir { nth, file, text } => {
                let files = self.java(|meta| meta.is_file());
                let path = self.root().join(pick(&files, *nth)?);
                fs::remove_file(&path).ok()?;
                fs::create_dir(&path).ok()?;
                fs::write(path.join(file), text).ok()
            }
            Change::WriteBehind { file, text } => {
                fs::write(self.outside.join("dir").join(file), text).ok()
            }
            Change::HardLink { dir, file, text } => {
                let (path, other) = (self.main(dir)?.join(file), self.outside.join("hard"));
                make_parent(&path)?;
                let _absent = fs::remove_file(&other);
                let _absent = fs::remove_file(&path);
                fs::write(&other, text).ok()?;
                fs::hard_link(other, path).ok()
            }
            Change::WriteOutside { text } => {
                let hard = fs::OpenOptions::new()
                    .append(true)
                    .open(self.outside.join("hard"));
                hard.ok()?.write_all(text.as_bytes()).ok()
            }
            Change::Index { tree, args } => Repo::open(&self.base(*tree)?).git(args).ok().map(drop),
            Change::AddTree { for_agents } => {
                self.made = self.made.saturating_add(1);
                let parent = if *for_agents {
                    ".claude/worktrees"
                } else {
                    "nest"
                };
                self.add_tree(format!("{parent}/w{}", self.made), true)
            }
            Change::AddTreeAgain { nth } => {
                let path = pick(&self.gone, *nth)?.clone();
                if self.root().join(&path).exists() {
                    return None;
                }
                self.add_tree(path, false)
            }
            Change::EndTree { nth, how } => self.end_tree(*nth, *how),
            Change::Other(how) => self.change_other(how),
        }
    }

    fn change_other(&self, how: &OtherHow) -> Option<()> {
        match how {
            OtherHow::Write { at, file, text } => {
                let path = self.at(at)?.join(file);
                make_parent(&path)?;
                if path.is_symlink() {
                    fs::remove_file(&path).ok()?;
                }
                fs::write(path, text).ok()
            }
            OtherHow::Rewrite {
                nth,
                text,
                by_rename,
            } => {
                let path = self.other(*nth)?;
                if *by_rename {
                    let new = path.with_extension("kt~");
                    fs::write(&new, text).ok()?;
                    fs::rename(new, path).ok()
                } else {
                    fs::write(path, text).ok()
                }
            }
            OtherHow::SameStat { nth } => {
                let path = self.other(*nth)?;
                let modified = fs::metadata(&path).ok()?.modified().ok()?;
                let old = fs::read_to_string(&path).ok()?;
                let new = if old.contains("tick") {
                    old.replace("tick", "tock")
                } else {
                    old.replace("tock", "tick")
                };
                if new == old {
                    return None;
                }
                fs::write(&path, new).ok()?;
                let file = fs::File::options().write(true).open(&path).ok()?;
                file.set_modified(modified).ok()
            }
            OtherHow::Rename { nth, to, file } => {
                let (from, to) = (self.other(*nth)?, self.at(to)?.join(file));
                make_parent(&to)?;
                fs::rename(from, to).ok()
            }
            OtherHow::Remove { nth } => fs::remove_file(self.other(*nth)?).ok(),
            OtherHow::ToDir { nth, file, text } => {
                let path = self.other(*nth)?;
                fs::remove_file(&path).ok()?;
                fs::create_dir(&path).ok()?;
                fs::write(path.join(file), text).ok()
            }
            OtherHow::Link { dir, file } => {
                let path = self.main(dir)?.join(file);
                make_parent(&path)?;
                symlink(self.outside.join("dir/G0.kt"), path).ok()
            }
        }
    }

    fn ignore(&self, at: &Spot, how: IgnoreHow, lines: &str) -> Option<()> {
        let shared = self.outside.join("rules");
        let own = self.at(at)?;
        if !own.is_dir() {
            return None;
        }
        let own = own.join(".gitignore");
        match how {
            IgnoreHow::Exclude => {
                return fs::write(self.root().join(".git/info/exclude"), lines).ok();
            }
            IgnoreHow::Plain => return fs::write(own, lines).ok(),
            IgnoreHow::Shared => return fs::write(shared, lines).ok(),
            IgnoreHow::Removed => return fs::remove_file(own).ok(),
            IgnoreHow::Linked | IgnoreHow::HardLinked => {}
        }
        // `Shared` is written before the new name is made, never after.
        fs::write(&shared, lines).ok()?;
        let _absent = fs::remove_file(&own);
        if matches!(how, IgnoreHow::Linked) {
            symlink(shared, own).ok()
        } else {
            fs::hard_link(shared, own).ok()
        }
    }

    fn add_tree(&mut self, path: String, first_there: bool) -> Option<()> {
        if self.trees.len() >= MAX_TREES {
            return None;
        }
        let add = ["worktree", "add", "--quiet", "--force", "--detach", &path];
        self.repo.git(&add).unwrap();
        self.trees.push(Tree { path, first_there });
        Some(())
    }

    fn end_tree(&mut self, nth: usize, how: TreeEnd) -> Option<()> {
        let at = nth.checked_rem(self.trees.len())?;
        let path = self.trees.remove(at).path;
        let root = self.root().join(&path);
        match how {
            TreeEnd::Git => {
                let remove = ["worktree", "remove", "--force", &path];
                self.repo.git(&remove).unwrap();
            }
            TreeEnd::Deleted => fs::remove_dir_all(root).unwrap(),
            TreeEnd::Unlinked => {
                fs::remove_file(root.join(HUB)).unwrap();
                fs::remove_file(root.join(".git")).unwrap();
            }
            TreeEnd::Moved => {
                self.made = self.made.saturating_add(1);
                let to = format!("nest/w{}", self.made);
                fs::create_dir_all(self.root().join("nest")).unwrap();
                self.repo.git(&["worktree", "move", &path, &to]).unwrap();
                self.trees.push(Tree {
                    path: to,
                    first_there: true,
                });
            }
        }
        self.gone.push(path);
        Some(())
    }

    /// The paths of the index of the worktree at `root`.
    pub(crate) fn tracked(&self, root: &Path) -> Vec<String> {
        let listed = Repo::open(root).git(&["ls-files", "-z"]).unwrap();
        let paths = listed.split('\0').filter(|path| !path.is_empty());
        paths.map(str::to_owned).collect()
    }

    /// The text of the repository's `info/exclude`, which its linked worktrees share.
    pub(crate) fn exclude(&self) -> String {
        fs::read_to_string(self.root().join(".git/info/exclude")).unwrap_or_default()
    }

    /// Everything on the disk below the main root, one line each, for a failure's report.
    pub(crate) fn describe(&self) -> String {
        use std::os::unix::fs::MetadataExt as _;
        let mut lines = vec![format!(".git/info/exclude {:?}", self.exclude())];
        let mut todo = vec![String::new()];
        while let Some(dir) = todo.pop() {
            for name in names(&self.root().join(&dir)) {
                let below = join(&dir, &name);
                let path = self.root().join(&below);
                let Ok(meta) = path.symlink_metadata() else {
                    continue;
                };
                if meta.is_symlink() {
                    lines.push(format!("{below} -> {:?}", fs::read_link(&path)));
                } else if meta.is_dir() {
                    lines.push(format!("{below}/"));
                    if name != ".git" {
                        todo.push(below);
                    }
                } else {
                    let text = fs::read_to_string(&path).unwrap_or_default();
                    let text = text.trim().replace('\n', " ");
                    lines.push(format!("{below} ({} names) {text:?}", meta.nlink()));
                }
            }
        }
        lines.sort();
        lines.push(format!("index: {:?}", self.tracked(self.root())));
        lines.push(format!("linked worktrees: {:?}", self.trees));
        lines.join("\n")
    }
}

fn pick<T>(all: &[T], nth: usize) -> Option<&T> {
    all.get(nth.checked_rem(all.len())?)
}

fn make_parent(path: &Path) -> Option<()> {
    fs::create_dir_all(path.parent()?).ok()
}
