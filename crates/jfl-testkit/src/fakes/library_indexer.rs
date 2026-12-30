//! [`LibraryIndexer`] over a text that stands for a JAR: [`HEAD`], then a line for each class file.

use std::collections::BTreeSet;

use jfl_application::library_files::ReadAt;
use jfl_application::library_indexer::{
    Allowance, JarCaps, LibraryError, LibraryIndexer, LibraryType, LibraryTypes, cost_of_name,
    cost_of_type,
};

use crate::contracts::library_indexer::{ClassFile, Member};

/// The first line of a text that stands for a JAR.
pub const HEAD: &str = "a JAR in words";

/// Reads what [`text`] writes.
#[derive(Debug, Clone, Copy, Default)]
pub struct TextIndexer;

/// The text for a JAR of these class files.
#[must_use]
pub fn text(classes: &[ClassFile]) -> String {
    let members = |members: &[Member]| {
        let written = |m: &Member| format!("{}{}", if m.private { "-" } else { "" }, m.name);
        members.iter().map(written).collect::<Vec<_>>().join(" ")
    };
    let mut out = HEAD.to_owned();
    for class in classes {
        let parts = [
            class.entry.to_owned(),
            class.name.to_owned(),
            class.supertypes.join(" "),
            members(class.fields),
            members(class.methods),
        ];
        out.push('\n');
        out.push_str(&parts.join("\t"));
    }
    out
}

/// The entry of a line and the rest of it.
type Line = (String, Vec<String>);

fn lines(jar: &dyn ReadAt, caps: JarCaps, left: &mut Allowance) -> Result<Vec<Line>, LibraryError> {
    left.take_bytes(jar.size())?;
    let mut bytes = vec![0; usize::try_from(jar.size()).map_err(|_| LibraryError::TooLarge)?];
    let read = jar
        .read_at(&mut bytes, 0)
        .map_err(LibraryError::Unreadable)?;
    bytes.truncate(read);
    let text = String::from_utf8(bytes).map_err(|_| LibraryError::Malformed)?;
    let rest = text.strip_prefix(HEAD).ok_or(LibraryError::Malformed)?;
    let lines: Vec<Line> = rest
        .lines()
        .filter_map(|line| {
            let mut parts = line.split('\t').map(str::to_owned);
            let entry = parts.next().filter(|entry| !entry.is_empty())?;
            Some((entry, parts.collect()))
        })
        .collect();
    let is_plain = |entry: &str| {
        let segments = entry.strip_suffix(".class").map(|name| name.split('/'));
        segments.is_none_or(|mut all| all.all(|segment| !["", ".", ".."].contains(&segment)))
    };
    if !lines.iter().all(|(entry, _)| is_plain(entry)) {
        return Err(LibraryError::Malformed);
    }
    if u64::try_from(lines.len()).is_ok_and(|n| n <= caps.entries) {
        Ok(lines)
    } else {
        Err(LibraryError::TooLarge)
    }
}

/// The type of an entry's name, whichever release it is for.
fn type_of(entry: &str) -> Option<&str> {
    let name = entry.strip_suffix(".class")?;
    match name.strip_prefix("META-INF/versions/") {
        Some(versioned) => versioned.split_once('/').map(|(_, name)| name),
        None => Some(name),
    }
}

impl LibraryIndexer for TextIndexer {
    fn packages(
        &self,
        jar: &dyn ReadAt,
        caps: JarCaps,
        left: &mut Allowance,
    ) -> Result<BTreeSet<Box<str>>, LibraryError> {
        let lines = lines(jar, caps, left)?;
        let package = |(entry, _): &Line| Some(type_of(entry)?.rsplit_once('/')?.0.into());
        let packages: BTreeSet<Box<str>> = lines.iter().filter_map(package).collect();
        for package in &packages {
            left.take_names(cost_of_name(package))?;
        }
        Ok(packages)
    }

    fn type_names(
        &self,
        jar: &dyn ReadAt,
        wanted: &BTreeSet<Box<str>>,
        caps: JarCaps,
        left: &mut Allowance,
    ) -> Result<BTreeSet<Box<str>>, LibraryError> {
        let lines = lines(jar, caps, left)?;
        let name = |(entry, _): &Line| {
            let name = type_of(entry)?;
            let package = name.rsplit_once('/').map_or("", |(package, _)| package);
            wanted.contains(package).then(|| name.into())
        };
        let names: BTreeSet<Box<str>> = lines.iter().filter_map(name).collect();
        for name in &names {
            if name.len() > caps.name {
                return Err(LibraryError::TooLarge);
            }
            left.take_names(cost_of_name(name))?;
        }
        Ok(names)
    }

    fn types(
        &self,
        jar: &dyn ReadAt,
        wanted: &BTreeSet<Box<str>>,
        caps: JarCaps,
        left: &mut Allowance,
    ) -> Result<LibraryTypes, LibraryError> {
        let lines = lines(jar, caps, left)?;
        let mut out = LibraryTypes::default();
        for name in wanted {
            let versions: Vec<&Line> = lines
                .iter()
                .filter(|(entry, _)| type_of(entry) == Some(name))
                .collect();
            if versions.is_empty() {
                continue;
            }
            let mut all = LibraryType::default();
            let mut whole = versions.len() <= caps.versions;
            for (_, parts) in versions {
                let [of, supertypes, fields, methods] = parts.as_slice() else {
                    whole = false;
                    continue;
                };
                let size: usize = parts.iter().map(String::len).sum();
                whole &= **of == **name && u64::try_from(size).is_ok_and(|n| n <= caps.class);
                let names = |of: &str| {
                    let open = |name: &&str| !name.starts_with(['-', '<']);
                    let names: Vec<Box<str>> =
                        of.split_whitespace().filter(open).map(Into::into).collect();
                    names
                };
                all.supertypes.extend(names(supertypes));
                all.fields.extend(names(fields));
                all.methods.extend(names(methods));
            }
            let mut names = all.supertypes.iter().chain(&all.fields).chain(&all.methods);
            whole &= names.all(|name| name.len() <= caps.name);
            if whole {
                left.take_names(cost_of_type(name, &all))?;
                out.types.insert(name.clone(), all);
            } else {
                out.unread.insert(name.clone());
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::{TextIndexer, text};
    use crate::contracts::library_indexer::{ClassFile, Fixture, check};

    impl Fixture for TextIndexer {
        type Indexer = Self;

        fn indexer(&self) -> &Self {
            self
        }

        fn jar(&self, classes: &[ClassFile]) -> Vec<u8> {
            text(classes).into_bytes()
        }
    }

    #[test]
    fn should_keep_the_library_indexer_contract_when_the_fake_answers() {
        // given
        let fake = TextIndexer;
        // when
        let violations = check(&fake);
        // then
        assert!(violations.is_empty(), "{violations:#?}");
    }
}
