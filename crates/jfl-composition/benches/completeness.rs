//! How many answers are `complete`, and whether ripgrep contradicts one that is (IDX-34):
//! `just bench-complete SIZE`, a mode of the queries' bench (`queries.rs`).
//!
//! **The share.** At [`SAMPLE`] declarations of each kind, drawn with replacement by a fixed seed
//! over the whole view, it asks references, hover (its reference counts) and implementations; at
//! as many use sites, the definition. Per kind of question: how many answers were `complete`, how
//! many had other languages' files as their only reason not to be (what a rule about those files
//! can free at most), and how many answers gave each reason. A question refused (no symbol there)
//! is counted apart. With 400 draws a share is good to about 5 points.
//!
//! **The differential.** The recipe lists every token `[0-9A-Za-z_]+` of every tracked file of
//! another JVM language and of every Gradle build script, found by ripgrep: neither our listing
//! nor our reading of such a file has a part in it. For each references answer, each of those
//! files that holds the target's name must be among the answer's files, or the answer must say it
//! is incomplete. What breaks that is a **miss**. Two kinds are left out on purpose (plan §2.1)
//! and counted apart, each told by a rule written here again: a build script, unless it is below a
//! `src` directory; a private target in a language that refuses private members. A name written in
//! another form (`x` for `getX`) is not looked for; the fixtures' tests hold those.
//!
//! **The places in other languages** (IDX-34): how many `possible` hits such files give the references
//! answers, that hover counts as many as references lists, and what they cost: the answers with the
//! most of them, asked again and timed.
//!
//! **The empty lists of implementations** (LSP-22): how many there are, and how many `jfl lsp` refuses because a file of
//! another language is seen to extend the type, each named so that the refusal can be checked by reading. A
//! refusal that is usually wrong would teach an agent to ignore it.
//!
//! `--plant` takes every answer for `complete` and its places in other languages' files for not found, so the
//! differential has to report misses: the check that it can. Reports, never gates. What it cannot see is a use that
//! writes no name of the target, as a coercion's (`x as Runnable`): `rg` finds none either.
//!
//! **`--out FILE`** (IDX-62) writes the figures that `just bench-complete medium-without-aspectj` holds to pins, and then no
//! deadline can pass, so they do not depend on the machine.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

use jfl_application::queries::{
    Listed, Missed, definition, hover, implementations_listed, references,
};
use jfl_application::{
    Answer, ClockDeadline, Pinned, QueryCache, QueryConfig, ReferencesQuery, RequestId, Summary,
};
use jfl_domain::{
    ByteOffset, DeclKind, Envelope, FileUri, IncompleteReason, LineIndex, Modifiers,
    PositionEncoding, RelPath,
};

use super::precision::UNHURRIED;
use super::{Picker, Service, SystemClock, block_on, freshness};

/// Questions of each kind.
const SAMPLE: usize = 400;
/// Misses named in the report; the rest are counted.
const NAMED_MISSES: usize = 10;

/// Answers timed: those with the most places in other languages.
const TIMED: usize = 5;
/// Times each is asked; the fastest counts.
const ROUNDS: usize = 7;

/// The languages whose compilers refuse another class's private member (run, 2026-12-23).
const REFUSE_PRIVATE: [&str; 14] = [
    ".kt", ".kts", ".kte", ".scala", ".sc", ".clj", ".cljc", ".xtend", ".jsp", ".jspf", ".jspx",
    ".tag", ".tagx", ".jte",
];

/// The files, by whether they are build scripts, that hold each token, as ripgrep found them.
struct Tokens {
    holders: HashMap<String, BTreeSet<(bool, RelPath)>>,
    sources: usize,
    scripts: usize,
}

impl Tokens {
    /// From ripgrep's output: `path NUL token` a line.
    fn read(path: &Path) -> Result<Self, String> {
        let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
        let mut holders: HashMap<String, BTreeSet<(bool, RelPath)>> = HashMap::new();
        let mut files = BTreeSet::new();
        for line in String::from_utf8_lossy(&bytes).lines() {
            let (path, token) = line
                .split_once('\0')
                .ok_or("a line of the token list has no NUL")?;
            let script = (path.ends_with(".gradle") || path.ends_with(".gradle.kts"))
                && !format!("/{path}").contains("/src/");
            let path = RelPath::new(path).map_err(|e| e.to_string())?;
            files.insert((script, path.clone()));
            holders
                .entry(token.to_owned())
                .or_default()
                .insert((script, path));
        }
        let scripts = files.iter().filter(|(script, _)| *script).count();
        Ok(Self {
            holders,
            sources: files.len().saturating_sub(scripts),
            scripts,
        })
    }
}

/// What one kind of question got.
#[derive(Default)]
struct Share {
    asked: usize,
    refused: usize,
    complete: usize,
    only_others: usize,
    /// Complete, with generated code said not to be covered (ADR 0043); not counted for hover.
    beside: Option<usize>,
    reasons: BTreeMap<String, usize>,
}

impl Share {
    fn add(&mut self, complete: bool, reasons: &[&IncompleteReason]) {
        self.asked = self.asked.saturating_add(1);
        self.complete = self.complete.saturating_add(usize::from(complete));
        let others =
            |r: &&IncompleteReason| matches!(r, IncompleteReason::OtherLanguageSources { .. });
        if !reasons.is_empty() && reasons.iter().all(others) {
            self.only_others = self.only_others.saturating_add(1);
        }
        let kinds: BTreeSet<String> = reasons
            .iter()
            .map(|r| {
                // The variant's name: one key per kind of reason, whatever it counts.
                let text = format!("{r:?}");
                text.split([' ', '{', '('])
                    .next()
                    .unwrap_or_default()
                    .to_owned()
            })
            .collect();
        for kind in kinds {
            let n = self.reasons.entry(kind).or_default();
            *n = n.saturating_add(1);
        }
    }

    fn envelope(&mut self, envelope: &Envelope) {
        let reasons: Vec<&IncompleteReason> = envelope.incomplete_because().iter().collect();
        self.add(envelope.complete(), &reasons);
        let beside = envelope.complete() && !envelope.not_covered().is_empty();
        let before = self.beside.unwrap_or_default();
        self.beside = Some(before.saturating_add(usize::from(beside)));
    }

    fn line(&self, label: &str) -> String {
        let beside = self.beside.map_or_else(String::new, |n| {
            format!(", {n} of them with generated code beside")
        });
        format!(
            "complete, {label}: {} of {} ({:.1} %){beside}; only other languages' files withhold {} ({:.1} %); {} refused; reasons {:?}",
            self.complete,
            self.asked,
            percent(self.complete, self.asked),
            self.only_others,
            percent(self.only_others, self.asked),
            self.refused,
            self.reasons
        )
    }
}

pub(super) fn percent(part: usize, whole: usize) -> f64 {
    let as_f64 = |n: usize| f64::from(u32::try_from(n).unwrap_or(u32::MAX));
    if whole == 0 {
        0.0
    } else {
        as_f64(part) * 100.0 / as_f64(whole)
    }
}

/// What the differential found over the references answers.
#[derive(Default)]
struct Differential {
    answers: usize,
    held: usize,
    listed: usize,
    withheld: usize,
    missed: Vec<String>,
    scripts_missed: usize,
    private: usize,
}

impl Differential {
    /// Checks one answer for `target`.
    fn check(
        &mut self,
        root: &FileUri,
        tokens: &Tokens,
        target: &Place,
        envelope: &Envelope,
        plant: bool,
    ) -> Result<(), String> {
        self.answers = self.answers.saturating_add(1);
        let name = &target.name;
        let Some(holders) = tokens.holders.get(name) else {
            return Ok(());
        };
        self.held = self.held.saturating_add(1);
        let files: BTreeSet<&FileUri> = envelope
            .exact()
            .iter()
            .chain(envelope.possible().iter().map(|hit| &hit.location))
            .map(|location| &location.uri)
            .collect();
        for (script, path) in holders {
            let uri = root.join(path).map_err(|e| e.to_string())?;
            let slot = if files.contains(&uri) && !plant {
                &mut self.listed
            } else if !envelope.complete() && !plant {
                &mut self.withheld
            } else if *script {
                &mut self.scripts_missed
            } else if target.private && REFUSE_PRIVATE.iter().any(|e| path.as_str().ends_with(e)) {
                &mut self.private
            } else {
                self.missed.push(format!("{name} in {path}"));
                continue;
            };
            *slot = slot.saturating_add(1);
        }
        Ok(())
    }

    fn print(&self, tokens: &Tokens) {
        println!(
            "  against rg: {} files of other languages, {} build scripts; {} references answers, {} whose target's name one of them holds; of those files {} listed, {} covered by an incomplete answer, {} MISSED; left out on purpose: {} build scripts, {} for a private target",
            tokens.sources,
            tokens.scripts,
            self.answers,
            self.held,
            self.listed,
            self.withheld,
            self.missed.len(),
            self.scripts_missed,
            self.private
        );
        for miss in self.missed.iter().take(NAMED_MISSES) {
            println!("    missed: {miss}");
        }
    }
}

/// What other languages' files add to the references answers.
#[derive(Default)]
struct Named {
    /// Per answer with any: how many, in how many files, of how many `possible`, and where it was asked.
    answers: Vec<(usize, usize, usize, Place)>,
    /// Answers for a member whose hover counts another number of hits.
    unequal: usize,
}

impl Named {
    fn add(&mut self, place: &Place, envelope: &Envelope, hover: Option<usize>) {
        let hits = envelope.possible();
        let others: Vec<&FileUri> = hits
            .iter()
            .map(|hit| &hit.location.uri)
            .filter(|uri| !uri.path().ends_with(".java"))
            .collect();
        let all = envelope.exact().len().saturating_add(hits.len());
        self.unequal = self
            .unequal
            .saturating_add(usize::from(hover.is_some_and(|n| n != all)));
        if !others.is_empty() {
            let files: BTreeSet<&FileUri> = others.iter().copied().collect();
            self.answers
                .push((others.len(), files.len(), hits.len(), place.clone()));
        }
    }

    fn print(
        &mut self,
        service: &mut Service,
        root: &FileUri,
        checkout: &Path,
    ) -> Result<(), String> {
        self.answers
            .sort_by(|a, b| (b.0, &b.3.path, b.3.offset).cmp(&(a.0, &a.3.path, a.3.offset)));
        self.answers
            .dedup_by(|a, b| (&a.3.path, a.3.offset) == (&b.3.path, b.3.offset));
        let at = |part: usize| {
            let last = self.answers.len().saturating_sub(1);
            let at = last.saturating_mul(part).checked_div(100).unwrap_or(0);
            self.answers.get(last.saturating_sub(at)).map_or(0, |a| a.0)
        };
        println!(
            "  places in other languages: {} references answers have some, p50 {}, p95 {}, most {}; hover counts a member's hits otherwise in {}",
            self.answers.len(),
            at(50),
            at(95),
            at(100),
            self.unequal
        );
        let config = QueryConfig::default();
        let cache = QueryCache::new(jfl_composition::languages::resolvers());
        for (others, files, possible, place) in self.answers.iter().take(TIMED) {
            let Some(ask) = Ask::new(service, root, checkout, &place.path, place.offset)? else {
                continue;
            };
            let mut refs = Vec::new();
            let mut hover = Vec::new();
            for _ in 0..ROUNDS {
                let start = std::time::Instant::now();
                let _ = std::hint::black_box(ask.references(service, &config, &cache, false));
                refs.push(start.elapsed());
                let start = std::time::Instant::now();
                let _ = std::hint::black_box(ask.hover(service, &config, &cache));
                hover.push(start.elapsed());
            }
            service.finish(ask.answer.id).map_err(|e| e.to_string())?;
            println!(
                "    {}: {others} places in {files} files, of {possible} possible; references {:?}, hover {:?}",
                place.name,
                refs.iter().min().copied().unwrap_or_default(),
                hover.iter().min().copied().unwrap_or_default()
            );
        }
        Ok(())
    }
}

/// The empty lists among the implementations answers.
#[derive(Default)]
struct Empty {
    lists: usize,
    /// Where each that is refused was asked, and how many files are seen to extend the type.
    refused: Vec<String>,
}

impl Empty {
    fn add(&mut self, place: &Place, listed: &Listed) {
        let envelope = &listed.envelope;
        if !envelope.exact().is_empty() || !envelope.possible().is_empty() {
            return;
        }
        self.lists = self.lists.saturating_add(1);
        if let Missed::OtherLanguages(files) = listed.missed {
            let Place { name, path, .. } = place;
            self.refused.push(format!("{name} in {path}: {files}"));
        }
    }

    fn print(&self, label: &str) {
        println!(
            "  empty, implementations of {label}: {}, of which {} ({:.1} %) refused: a file of another language is seen to extend the type",
            self.lists,
            self.refused.len(),
            percent(self.refused.len(), self.lists)
        );
        for refused in &self.refused {
            println!("    refused: {refused}");
        }
    }
}

/// A place to ask at, and what is named there.
#[derive(Clone)]
struct Place {
    path: RelPath,
    offset: u32,
    name: String,
    private: bool,
}

/// The declarations by group, and the use sites, of the pinned generation.
fn places(answer: &Answer) -> ([(&'static str, Vec<Place>); 4], Vec<Place>) {
    let mut types = Vec::new();
    let mut methods = Vec::new();
    let mut constructors = Vec::new();
    let mut fields = Vec::new();
    let mut uses = Vec::new();
    for (path, entry) in &answer.generation.index {
        let Some(Summary::Indexed { summary, .. }) = &entry.summary else {
            continue;
        };
        for (_, d) in summary.declarations() {
            let place = Place {
                path: path.clone(),
                offset: d.name_range.start().get(),
                name: summary.str(d.name).to_owned(),
                private: d.modifiers.contains(Modifiers::PRIVATE),
            };
            match d.kind {
                kind if kind.is_type() => types.push(place),
                DeclKind::Method => methods.push(place),
                DeclKind::Constructor => constructors.push(place),
                _ => fields.push(place),
            }
        }
        uses.extend(summary.references().iter().map(|r| Place {
            path: path.clone(),
            offset: r.range.start().get(),
            name: summary.str(r.name).to_owned(),
            private: false,
        }));
    }
    (
        [
            ("types", types),
            ("methods", methods),
            ("constructors", constructors),
            ("fields and other members", fields),
        ],
        uses,
    )
}

/// Asks and reports, over the settled view of `checkout`.
pub(super) fn report(
    service: &mut Service,
    first: &FileUri,
    root: &FileUri,
    checkout: &Path,
    (tokens, out): (&Path, Option<&Path>),
    plant: bool,
) -> Result<(), String> {
    let tokens = Tokens::read(tokens)?;
    let mut config = QueryConfig::default();
    if out.is_some() {
        config.definition_budget = UNHURRIED;
        config.references_budget = UNHURRIED;
    }
    let cache = QueryCache::new(jfl_composition::languages::resolvers());
    let answer = block_on(service.request(first)).map_err(|e| e.to_string())?;
    let (declared, uses) = places(&answer);
    let others = answer.generation.index.values().filter_map(|entry| {
        let Some(Summary::Other { names, .. }) = &entry.summary else {
            return None;
        };
        Some(names.is_hidden())
    });
    let (hidden, others) = others.fold((0_usize, 0_usize), |(hidden, all), is| {
        (
            hidden.saturating_add(usize::from(is)),
            all.saturating_add(1),
        )
    });
    println!(
        "  {hidden} of {others} files of other languages count for every target, unread or not safe to read by name"
    );
    service.finish(answer.id).map_err(|e| e.to_string())?;
    let mut picker = Picker(0x9E37_79B9_7F4A_7C15);
    let mut differential = Differential::default();
    let mut named = Named::default();
    let mut figures = serde_json::Map::new();
    for (label, pool) in &declared {
        let implemented = matches!(*label, "types" | "methods");
        let (mut refs, mut hovers, mut impls) =
            (Share::default(), Share::default(), Share::default());
        let mut empty = Empty::default();
        for _ in 0..SAMPLE {
            let Some(place) = pool.get(picker.below(pool.len())) else {
                break;
            };
            let ask = Ask::new(service, root, checkout, &place.path, place.offset)?;
            let Some(ask) = ask else { continue };
            let envelope = ask.references(service, &config, &cache, false);
            match &envelope {
                Some(envelope) => {
                    refs.envelope(envelope);
                    differential.check(root, &tokens, place, envelope, plant)?;
                }
                None => refs.refused = refs.refused.saturating_add(1),
            }
            let hovered = ask.hover(service, &config, &cache);
            if let Some(envelope) = &envelope {
                // Not for a type: hover counts one named twice in an import twice, as it did before.
                let hits = hovered.as_ref().map(|(hits, ..)| *hits);
                named.add(place, envelope, hits.filter(|_| *label != "types"));
            }
            match hovered {
                Some((_, complete, reasons)) => {
                    hovers.add(complete, &reasons.iter().collect::<Vec<_>>());
                }
                None => hovers.refused = hovers.refused.saturating_add(1),
            }
            if implemented {
                match ask.implementations(service, &config, &cache) {
                    Some(listed) => {
                        impls.envelope(&listed.envelope);
                        empty.add(place, &listed);
                    }
                    None => impls.refused = impls.refused.saturating_add(1),
                }
            }
            service.finish(ask.answer.id).map_err(|e| e.to_string())?;
        }
        println!("  {}", refs.line(&format!("references of {label}")));
        if let Some(key) = held(label) {
            figures.insert("asked_of_".to_owned() + key, refs.asked.into());
            figures.insert("complete_of_".to_owned() + key, refs.complete.into());
        }
        println!("  {}", hovers.line(&format!("hover's counts of {label}")));
        if implemented {
            println!("  {}", impls.line(&format!("implementations of {label}")));
            empty.print(label);
        }
    }
    let mut definitions = Share::default();
    for _ in 0..SAMPLE {
        let Some(place) = uses.get(picker.below(uses.len())) else {
            break;
        };
        let Some(ask) = Ask::new(service, root, checkout, &place.path, place.offset)? else {
            continue;
        };
        match ask.definition(service, &config, &cache) {
            Some(envelope) => definitions.envelope(&envelope),
            None => definitions.refused = definitions.refused.saturating_add(1),
        }
        service.finish(ask.answer.id).map_err(|e| e.to_string())?;
    }
    println!("  {}", definitions.line("definitions at uses"));
    differential.print(&tokens);
    if let Some(out) = out {
        figures.insert("missed".to_owned(), differential.missed.len().into());
        let figures = serde_json::Value::Object(figures);
        std::fs::write(out, format!("{figures:#}\n")).map_err(|e| e.to_string())?;
    }
    named.print(service, root, checkout)
}

/// The name in the figures of a group whose references are held to a pin.
fn held(label: &str) -> Option<&'static str> {
    match label {
        "methods" => Some("methods"),
        "fields and other members" => Some("fields"),
        _ => None,
    }
}

/// One place, pinned.
pub(super) struct Ask {
    answer: Answer,
    position: jfl_domain::Position,
}

impl Ask {
    /// Pins a request at byte `offset` of `path`; `None` when the text no longer has it.
    fn new(
        service: &mut Service,
        root: &FileUri,
        checkout: &Path,
        path: &RelPath,
        offset: u32,
    ) -> Result<Option<Self>, String> {
        let bytes = std::fs::read(checkout.join(path.as_str())).map_err(|e| e.to_string())?;
        let text = String::from_utf8_lossy(jfl_application::syntax_indexer::strip_bom(&bytes))
            .into_owned();
        let lines = LineIndex::new(&text).map_err(|e| e.to_string())?;
        let Ok(position) = lines.position(ByteOffset::new(offset), PositionEncoding::Utf16) else {
            return Ok(None);
        };
        Self::open(service, root, path, position).map(Some)
    }

    /// Pins a request at `position` of `path`.
    pub(super) fn open(
        service: &mut Service,
        root: &FileUri,
        path: &RelPath,
        position: jfl_domain::Position,
    ) -> Result<Self, String> {
        let uri = root.join(path).map_err(|e| e.to_string())?;
        let answer = block_on(service.request(&uri)).map_err(|e| e.to_string())?;
        Ok(Self { answer, position })
    }

    /// The same request, asked at another place of its file.
    pub(super) const fn at(&mut self, position: jfl_domain::Position) {
        self.position = position;
    }

    /// The request's id, to finish it by.
    pub(super) const fn id(&self) -> RequestId {
        self.answer.id
    }

    fn pinned(&self) -> Pinned<'_> {
        Pinned {
            answer: &self.answer,
            head: None,
            freshness: freshness(),
        }
    }

    /// With `proximity`, the `possible` hits ranked as `jfl lsp` asks for them.
    pub(super) fn references(
        &self,
        service: &Service,
        config: &QueryConfig,
        cache: &QueryCache,
        proximity: bool,
    ) -> Option<Envelope> {
        block_on(references(
            &self.pinned(),
            &service.sources(),
            ReferencesQuery {
                position: self.position,
                proximity,
                ..ReferencesQuery::default()
            },
            PositionEncoding::Utf16,
            config,
            &ClockDeadline::new(&SystemClock, config.references_budget),
            cache,
        ))
        .ok()
    }

    /// How many hits are counted, whether the counts are complete, and why not.
    fn hover(
        &self,
        service: &Service,
        config: &QueryConfig,
        cache: &QueryCache,
    ) -> Option<(usize, bool, Vec<IncompleteReason>)> {
        let counts = block_on(hover(
            &self.pinned(),
            &service.sources(),
            self.position,
            PositionEncoding::Utf16,
            config,
            &ClockDeadline::new(&SystemClock, config.definition_budget),
            cache,
        ))
        .ok()?
        .references?;
        let hits = counts.exact.saturating_add(counts.possible);
        Some((
            usize::try_from(hits).unwrap_or(usize::MAX),
            counts.complete,
            counts.reasons.into_iter().map(|r| r.reason).collect(),
        ))
    }

    pub(super) fn implementations(
        &self,
        service: &Service,
        config: &QueryConfig,
        cache: &QueryCache,
    ) -> Option<Listed> {
        block_on(implementations_listed(
            &self.pinned(),
            &service.sources(),
            self.position,
            PositionEncoding::Utf16,
            config,
            &ClockDeadline::new(&SystemClock, config.references_budget),
            cache,
        ))
        .ok()
    }

    pub(super) fn definition(
        &self,
        service: &Service,
        config: &QueryConfig,
        cache: &QueryCache,
    ) -> Option<Envelope> {
        block_on(definition(
            &self.pinned(),
            &service.sources(),
            self.position,
            PositionEncoding::Utf16,
            config,
            &ClockDeadline::new(&SystemClock, config.definition_budget),
            cache,
        ))
        .ok()
    }
}
