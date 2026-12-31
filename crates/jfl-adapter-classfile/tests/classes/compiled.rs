//! The class files that the pinned `javac` wrote for a run of `just class-files`.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use super::Cursor;

/// A file of the run, where the recipe puts it.
pub(crate) fn work(file: &str) -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("class-files")
        .join(file)
}

/// What the JDK's `jar` made of the class files, each stored as it is.
pub(crate) fn jar() -> Vec<u8> {
    fs::read(work("classes.jar")).unwrap()
}

/// A number of `len` bytes, the least first, as an archive has them.
fn little(read: &mut Cursor<'_>, len: usize) -> usize {
    let bytes = read.take(len).iter().rev();
    bytes.fold(0, |n, &byte| (n << 8) | usize::from(byte))
}

/// The class files of [`jar`] by their types' names, read by the entries' own headers, which is not how the product does.
pub(crate) fn all() -> BTreeMap<String, Vec<u8>> {
    let mut classes = BTreeMap::new();
    let bytes = jar();
    let mut jar = Cursor {
        bytes: &bytes,
        at: 0,
    };
    while jar.take(4) == b"PK\x03\x04" {
        jar.take(14);
        let len = little(&mut jar, 4);
        jar.take(4);
        let [name, extra] = [little(&mut jar, 2), little(&mut jar, 2)];
        let name = std::str::from_utf8(jar.take(name)).unwrap();
        jar.take(extra);
        let bytes = jar.take(len);
        if let Some(name) = name.strip_suffix(".class") {
            classes.insert(name.to_owned(), bytes.to_vec());
        }
    }
    classes
}
