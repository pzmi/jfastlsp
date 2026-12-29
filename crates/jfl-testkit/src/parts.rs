//! The scope facts of a part of a file against those of the whole (PREC-14, `jfl_application::part`): over the
//! fixtures in the gate, and over the corpus in `just precision`.

use std::collections::BTreeMap;

use jfl_application::{Indexed, Part, SiteSyntax};
use jfl_domain::{ByteRange, FileSummary, RefShape};

/// What a comparison found.
#[derive(Debug, Default)]
pub struct Compared {
    /// Names with facts from the whole file.
    pub places: usize,
    /// Of those, the ones whose part leaves something out.
    pub cut: usize,
    /// Of those, the ones that have no facts from their part, each `path: name at byte`.
    pub refused: Vec<String>,
    /// Names with other facts from a part than from the whole, or with none where several are asked at once: there must be no such name.
    pub differ: Vec<String>,
    /// Bytes of the parts and of the whole files, over the names.
    pub kept: [usize; 2],
}

fn add(count: &mut usize, n: usize) {
    *count = count.saturating_add(n);
}

impl Compared {
    /// Compares, of the file `path` with `text` and `summary`, each reference by itself (a definition), all of
    /// one name together (references) and those of the types in declarations (implementations). `facts` parses a part of the
    /// text and gives the facts of some names. The part is the least one, also where the product parses the whole for a small gain.
    pub fn file(
        &mut self,
        path: &str,
        text: &str,
        summary: &FileSummary,
        mut facts: impl FnMut(&[ByteRange], &Part) -> Vec<Option<SiteSyntax>>,
    ) {
        let sites = summary.references();
        let names: Vec<ByteRange> = sites.iter().map(|site| site.range).collect();
        let whole = facts(&names, &Part::default());
        let whole: BTreeMap<ByteRange, Option<SiteSyntax>> =
            names.iter().copied().zip(whole).collect();
        // One parse for all the names that share a part.
        let mut alone: BTreeMap<Vec<ByteRange>, Vec<ByteRange>> = BTreeMap::new();
        let mut groups: BTreeMap<&str, Vec<ByteRange>> = BTreeMap::new();
        for site in sites {
            groups
                .entry(summary.str(site.name))
                .or_default()
                .push(site.range);
            if site.shape == RefShape::TypeUse {
                // No name is empty.
                groups.entry("").or_default().push(site.range);
            }
            if let Some(part) = Part::least(summary, text, &[site.range]) {
                let of_it = alone.entry(part.cuts().to_vec()).or_default();
                of_it.push(site.range);
            } else if whole.get(&site.range).is_some_and(Option::is_some) {
                add(&mut self.places, 1);
                self.refused.push(says(path, text, site.range));
            }
        }
        let first = |names: &Vec<ByteRange>| {
            let name = *names.first()?;
            Part::least(summary, text, &[name])
        };
        for names in alone.values() {
            let Some(part) = first(names) else { continue };
            let kept = part.kept(text.len());
            let of_part = if part.cuts().is_empty() {
                // The whole again.
                names
                    .iter()
                    .map(|n| whole.get(n).cloned().flatten())
                    .collect()
            } else {
                facts(names, &part)
            };
            for (name, found) in names.iter().zip(of_part) {
                let expected = whole.get(name).and_then(Option::as_ref);
                if expected.is_some() {
                    add(&mut self.places, 1);
                    add(&mut self.cut, usize::from(!part.cuts().is_empty()));
                    let [part_bytes, bytes] = &mut self.kept;
                    add(part_bytes, kept);
                    add(bytes, text.len());
                    if found.is_none() {
                        self.refused.push(says(path, text, *name));
                    }
                }
                if found.is_some() && found.as_ref() != expected {
                    self.differ.push(says(path, text, *name));
                }
            }
        }
        for (_, names) in groups.into_iter().filter(|(_, names)| names.len() > 1) {
            let Some(part) = Part::least(summary, text, &names) else {
                continue;
            };
            if part.cuts().is_empty() {
                continue;
            }
            for (name, found) in names.iter().zip(facts(&names, &part)) {
                let expected = whole.get(name).and_then(Option::as_ref);
                if found.as_ref() != expected {
                    let line = format!(
                        "{}, one of {} asked at once",
                        says(path, text, *name),
                        names.len()
                    );
                    self.differ.push(line);
                }
            }
        }
    }
}

/// The summary of a file as a view keeps it: marked when the file has a syntax error.
#[must_use]
pub fn kept(indexed: Indexed) -> FileSummary {
    let broken = indexed.summary.syntax_errors() || !indexed.diagnostics.is_empty();
    indexed.summary.with_syntax_errors(broken)
}

fn says(path: &str, text: &str, name: ByteRange) -> String {
    let at = name.start().get();
    let start = usize::try_from(at).unwrap_or(usize::MAX);
    let end = usize::try_from(name.end().get()).unwrap_or(usize::MAX);
    format!(
        "{path}: `{}` at byte {at}",
        text.get(start..end).unwrap_or("?")
    )
}
