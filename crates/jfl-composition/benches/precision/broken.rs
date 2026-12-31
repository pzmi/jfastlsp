//! What a syntax error leaves of the definitions (PROJ-12), in a clone of the corpus in which files are broken.
//!
//! [`FILES`] files, drawn by a fixed seed, each lose one sign of one of their methods, a blank in its place: every name stays where
//! javac has it, so javac's bindings of the whole text are what the answers are held against. The files are broken all at once: a
//! name is asked for in its own file, outside the method that is broken, and in the whole files that name what the broken one declares.
//!
//! No such answer can be proved by what the broken file declares, so the figures are how many lead to the right place, how many have
//! another place first, and what must never be: a wrong `exact`, and a `complete`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use jfl_adapter_java::{Grammar, GrammarSpec, JavaIndexer};
use jfl_adapter_lsp::translate::{self, Echo};
use jfl_domain::{DeclKind, FileUri, LineIndex, PositionEncoding};
use jfl_protocol::WireEnvelope;

use super::super::{Picker, Service, block_on};
use super::{Bound, Open, Oracle, Run, Spot, add, drawn, percent};

/// How many files are broken: about one in ten of small's.
const FILES: usize = 200;
/// Of one broken file, how many uses in others are asked about: a few files have most of them.
const ELSEWHERE: usize = 100;
/// The signs that a method loses, each in as many files as the others.
const SIGNS: [&str; 4] = [
    "the brace that ends it",
    "its last semicolon",
    "its last closing parenthesis",
    "the brace that begins it",
];

/// How a file is broken: what its method lost, and the lines of that.
struct Break {
    sign: usize,
    from: u32,
    to: u32,
}

/// The broken files of a clone, and what javac says of them whole.
pub(crate) struct Broken {
    oracle: Oracle,
    files: BTreeMap<usize, Break>,
}

/// Where `method` has the sign that it loses.
fn place(method: &str, name: usize, sign: usize) -> Option<usize> {
    let last = method.len().checked_sub(1)?;
    if !method.ends_with('}') {
        return None;
    }
    match sign {
        0 => Some(last),
        1 => method.rfind(';'),
        2 => method.rfind(')'),
        _ => method
            .get(name..)?
            .find('{')
            .and_then(|at| at.checked_add(name)),
    }
}

/// The file by which `just precision` says that a checkout is a clone of its own: the corpus itself is never written to.
const MAY_BREAK: &str = ".git/jfl-may-break";

/// Breaks files of `checkout`, before a view of it is opened.
pub(crate) fn break_files(bindings: &Path, checkout: &Path) -> Result<Broken, String> {
    if !checkout.join(MAY_BREAK).is_file() {
        return Err(format!(
            "--broken writes to the checkout, which has no {MAY_BREAK}"
        ));
    }
    let oracle = Oracle::read(bindings, checkout)?;
    let grammar = Grammar::new(&GrammarSpec::orchard()).map_err(|e| e.to_string())?;
    let indexer = JavaIndexer::new(grammar, ());
    let mut picker = Picker(0x2545_F491_4F6C_DD1D);
    let mut left: Vec<usize> = (0..oracle.files.len()).collect();
    let mut files = BTreeMap::new();
    while files.len() < FILES && !left.is_empty() {
        let file = left.swap_remove(picker.below(left.len()));
        let path = oracle.files.get(file).ok_or("no such file")?;
        let path = checkout.join(path.as_str());
        let Ok(mut text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let index = |text: &str| {
            let indexed = indexer.index_blocking(text.as_bytes());
            indexed.map(super::kept).map_err(|e| e.to_string())
        };
        let whole = index(&text)?;
        let methods: Vec<_> = whole
            .declarations()
            .filter(|(_, d)| d.kind == DeclKind::Method)
            .collect();
        if whole.syntax_errors() || methods.is_empty() {
            continue;
        }
        let Some((_, method)) = methods.get(picker.below(methods.len())) else {
            continue;
        };
        let at = |of: jfl_domain::ByteOffset| usize::try_from(of.get()).unwrap_or(usize::MAX);
        let (start, end) = (at(method.range.start()), at(method.range.end()));
        let name = at(method.name_range.start()).saturating_sub(start);
        let sign = files.len().checked_rem(SIGNS.len()).unwrap_or(0);
        let lost = text
            .get(start..end)
            .and_then(|method| place(method, name, sign))
            .map(|at| start.saturating_add(at));
        let Some(lost) = lost else {
            continue;
        };
        let lines = LineIndex::new(&text).map_err(|e| e.to_string())?;
        let line = |of| {
            let at = lines.position(of, PositionEncoding::Utf16);
            at.map(|at| at.line()).map_err(|e| e.to_string())
        };
        let (from, to) = (line(method.range.start())?, line(method.range.end())?);
        text.replace_range(lost..lost.saturating_add(1), " ");
        // One in a comment or a literal breaks nothing.
        if !index(&text)?.syntax_errors() {
            continue;
        }
        std::fs::write(&path, text).map_err(|e| e.to_string())?;
        files.insert(file, Break { sign, from, to });
    }
    if files.len() < FILES {
        return Err(format!(
            "--broken: {} files broken, not {FILES}",
            files.len()
        ));
    }
    Ok(Broken { oracle, files })
}

/// What the answers at some uses are.
#[derive(Default)]
struct Told {
    asked: usize,
    right: usize,
    proved: usize,
    /// Another place comes first.
    another: Vec<String>,
}

impl Broken {
    /// Asks, over the settled view of the clone, and adds the figures to those in `out`.
    pub(crate) fn report(
        &self,
        service: &mut Service,
        root: &FileUri,
        first: &FileUri,
        out: &Path,
        plant: bool,
    ) -> Result<(), String> {
        let answer = block_on(service.request(first)).map_err(|e| e.to_string())?;
        service.finish(answer.id).map_err(|e| e.to_string())?;
        let mut run = Run::new(&self.oracle, root, plant);
        let mut picker = Picker(0x9E37_79B9_7F4A_7C15);
        // By the sign that is lost: the uses in the broken files, and those in whole ones.
        let mut inside: BTreeMap<usize, BTreeSet<Spot>> = BTreeMap::new();
        let mut of_file: BTreeMap<usize, Vec<Spot>> = BTreeMap::new();
        for (spot, bound) in &self.oracle.bound {
            let Bound::To(id) = bound else { continue };
            if let Some(broken) = self.files.get(&spot.0) {
                if !(broken.from..=broken.to).contains(&spot.1) {
                    inside.entry(broken.sign).or_default().insert(*spot);
                }
            } else {
                let to = self.oracle.declared(*id)?.spot.0;
                if self.files.contains_key(&to) {
                    of_file.entry(to).or_default().push(*spot);
                }
            }
        }
        let mut outside: BTreeMap<usize, BTreeSet<Spot>> = BTreeMap::new();
        for (file, uses) in &of_file {
            let sign = self.files.get(file).map_or(0, |broken| broken.sign);
            let drawn = drawn(&mut picker, uses, ELSEWHERE);
            outside.entry(sign).or_default().extend(drawn);
        }
        println!("  {} files with a syntax error", self.files.len());
        let mut sums = [Told::default(), Told::default()];
        for (where_, (uses, sum)) in [
            "in the broken file, outside the method",
            "in whole files, of what a broken one declares",
        ]
        .into_iter()
        .zip([&inside, &outside].into_iter().zip(&mut sums))
        {
            for (sign, uses) in uses {
                let told = run.with_an_error(service, uses)?;
                println!(
                    "    a method without {}, {} uses {where_}: {:.2} % right ({:.2} % proved), {} have another place first",
                    SIGNS.get(*sign).copied().unwrap_or_default(),
                    told.asked,
                    percent(told.right, told.asked),
                    percent(told.proved, told.asked),
                    told.another.len()
                );
                add(&mut sum.asked, told.asked);
                add(&mut sum.right, told.right);
                add(&mut sum.proved, told.proved);
                sum.another.extend(told.another);
            }
        }
        for (label, lines) in [
            ("WRONG PROOF", &run.wrong_proofs),
            ("FALSE COMPLETE", &run.false_complete),
        ] {
            for line in lines {
                println!("    {label}: {line}");
            }
        }
        let another = sums.iter().flat_map(|told| &told.another);
        for line in another.clone().take(super::TO_READ) {
            println!("    another place first: {line}");
        }
        if plant && (run.wrong_proofs.len(), run.false_complete.len()) != (1, 1) {
            return Err("--plant: the wrong proof and the false `complete` are not listed".into());
        }
        let [inside, outside] = &sums;
        let asked = inside.asked.saturating_add(outside.asked);
        let share = |part, whole| (percent(part, whole) * 100.0).round() / 100.0;
        let text = std::fs::read_to_string(out).map_err(|e| e.to_string())?;
        let mut figures: serde_json::Value =
            serde_json::from_str(&text).map_err(|e| e.to_string())?;
        let into = figures.as_object_mut().ok_or("no figures to add to")?;
        for (name, figure) in [
            ("broken_files", self.files.len().into()),
            ("broken_uses", asked.into()),
            (
                "broken_answered_inside",
                share(inside.right, inside.asked).into(),
            ),
            (
                "broken_answered_outside",
                share(outside.right, outside.asked).into(),
            ),
            ("broken_another_first", share(another.count(), asked).into()),
            ("broken_wrong_proofs", run.wrong_proofs.len().into()),
            ("broken_complete", run.false_complete.len().into()),
        ] {
            into.insert(name.to_owned(), figure);
        }
        std::fs::write(out, format!("{figures:#}\n")).map_err(|e| e.to_string())
    }
}

impl Run<'_> {
    /// Asks the definition at `uses` in a view that has syntax errors.
    fn with_an_error(
        &mut self,
        service: &mut Service,
        uses: &BTreeSet<Spot>,
    ) -> Result<Told, String> {
        let (mut out, mut open) = (Told::default(), Open::default());
        for spot in uses {
            let oracle = self.oracle;
            let bound = *oracle.bound.get(spot).ok_or("a use without a binding")?;
            let ask = open.at(service, self, *spot)?;
            let Some(envelope) = ask.definition(service, &self.config, &self.cache) else {
                add(&mut out.asked, true);
                continue;
            };
            let wire = WireEnvelope::from_domain(&envelope, None);
            let mut right = Vec::new();
            for at in translate::definition(&wire, &Echo::default()) {
                let start = at.range.start;
                let at = self.spot(&at.uri.0, start.line, start.character)?;
                right.push(oracle.leads_to(bound, at)?);
            }
            let (mut proved, mut complete) = (!wire.exact.is_empty(), envelope.complete());
            if core::mem::take(&mut self.plant) {
                (right, proved, complete) = (vec![false], true, true);
            }
            let line = || {
                format!(
                    "definition at {}: {}",
                    oracle.place(*spot),
                    oracle.says(bound)
                )
            };
            add(&mut out.asked, true);
            add(&mut out.right, right.contains(&true));
            add(&mut out.proved, proved && right.contains(&true));
            if right.first() == Some(&false) {
                out.another.push(line());
            }
            if proved && right.contains(&false) {
                self.wrong_proofs.push(line());
            }
            if complete {
                self.false_complete.push(line());
            }
        }
        open.close(service)?;
        Ok(out)
    }
}
