//! How useful the answers are, held against javac (PREC-02, ADR 0044): `just precision SIZE`, a mode of
//! the queries' bench (`queries.rs`).
//!
//! `tools/javac-bindings/CorpusBindings.java` has written where javac binds every name of the corpus. This
//! asks the queries at places drawn from **that** list by a fixed seed, so a change of the product never
//! moves the sample, and takes the answers through `jfl-adapter-lsp`'s translation, as `jfl lsp` sends them
//! to a client that sets no option:
//!
//! - **Definition** at [`USES`] uses. Of those of a declaration of the view: proved, answered with the right
//!   place (proved, or likely: ADR 0045), and nothing. The proved share of the names in imports by itself: every other
//!   proof rests on them, and one file that no reader understood once took them all (PREC-10). Of the likely answers, those of names from the JDK included: how many name
//!   another place than javac.
//! - **References** at [`DECLARED`] used declarations, and at [`COMMON`] methods whose name is used
//!   at [`COMMON_USES`] places or more: how many of the uses javac knows are proved; how many are in the list sent; and of
//!   the first [`FIRST`] places, how many are a use of another class's member (not of an overload, nor of a
//!   method that overrides or is overridden).
//! - **`complete`**: its share among both.
//! - **By the standard source layout** (ADR 0049): the share of the uses that are right and likely by it, which are the
//!   ones that the project model may prove, and how many that is of those that javac judges. **Javac cannot show the
//!   layout to be wrong:** here it is given every file of the view at once and no library, so it takes the same for granted.
//! - **What must never be**, each listed: an `exact` that javac binds elsewhere, a `complete` list
//!   without a use that javac knows, and a `complete` definition without the declaration that javac binds.
//!
//! What javac cannot judge without the corpus's libraries is left out of every share, and counted. A proof there is never
//! called wrong, so the number of proofs there is pinned: a rule that proves more than before may prove it there first.
//! **A likely answer there counts neither right nor wrong**, and a wrong one is most likely to be there, where the library is missing that has the
//! right one. So [`UNBOUND`] of these uses are asked for their definition, and `likely_not_judged` says how large a part of all likely answers they give:
//! the part of `likely_wrong` that nobody has seen. The names in static imports are counted apart: javac leaves them without a
//! binding whatever is on its class path, and the oracle binds those whose class it knows whole (PREC-19). `just precision` first holds the share to be none on `tools/javac-bindings/library` with its library, and some without.
//!
//! **A static import's name may name several members**, as overloads: one of them is a right place, a proof has to name none but them, a
//! `complete` definition has all of them, and a `complete` list of the uses of one of them has the import. They are asked by themselves, and are in no share of the
//! uses proved: nothing there says which one is meant.
//!
//! **Members that Lombok adds** (`just precision lombok`, where javac ran its processor) are in no file, so an
//! `exact` at a use of one is a wrong proof, for a definition and in a references list alike. A constructor it adds is
//! its class, as a default one is; how many of those uses are proved is counted by itself, and each is listed: such a proof is
//! right only as long as the class is what it names. **A proof has to agree with javac without the processor too**:
//! a member that is bound only because Lombok ran, or that another would take the place of if it had not, is not
//! proved by what the files say, so an `exact` there is wrong whichever of the two it names. **Where javac without the
//! processor cannot judge**, for want of a type that a generated member has, a proof is held against the reading with
//! Lombok alone: that says nothing against it, but half of the check is missing, so those proofs are counted. **A name that
//! Lombok took away** (`moved`) calls nothing, so an `exact` at one is wrong. These figures are given only
//! when Lombok added something.
//!
//! **A call of an accessor that Lombok wrote** may lead to its field, as likely (PROJ-06). The field is found here by the accessor's
//! name alone, among those of the class that has the accessor. How many calls lead there is counted, and one that leads elsewhere
//! counts among the likely answers of another place. The references of each such field are asked too: how many of its calls
//! are listed, and which call is listed at a field that is not its own, which must never be. A listed call that javac binds to nothing,
//! for want of a library, is neither: these are counted, pinned and printed to be read.
//!
//! **A call on a builder that Lombok wrote** may lead somewhere too (PROJ-10): one that sets a field to that, and `builder()`, `toBuilder()`
//! and `build()` to the class. Such a class is known here by its name, which ends in `Builder`, and the field by the method's. How many
//! lead there is counted, and so is every one that generated code leads elsewhere, which must be none; and the calls that are listed at their field.
//!
//! **A field may be all that the files have of an implementation:** javac says which method that Lombok added a class has for a written
//! one above it, and the implementations of that one have to list its field, by the same rule of names. Every written method of such a
//! name is asked, so that a field listed for one that it does not implement is seen.
//!
//! **Which of the proofs that javac does not judge in full are new** is told by `--known FILE`, with a hash of each that
//! was there when the pins were set (no path of the corpus is committed): the new ones that only the reading with Lombok
//! judges are all printed for a person to read, and [`TO_READ`] of the new ones that it does not judge at all. The hashes
//! of this run are written beside `--out`, for the commit that moves the pins.
//!
//! **The facts of a part of a file** (PREC-14): every name of every file, those that javac did not read included, has the scope
//! facts from the part parsed for it that the whole file gives (`jfl_testkit::parts`); those that differ, and those that are missing, are listed. Not with Lombok.
//!
//! **No deadline can pass** ([`UNHURRIED`]), so the figures are the same on a busy machine and on an idle
//! one. An answer that a real deadline cuts short is therefore not seen here: the times are the other
//! suites' to hold.
//!
//! **Files with a syntax error** are asked about in a run of their own (`--broken`, `precision/broken.rs`), over a clone of small
//! in which some are broken; its figures join these.
//!
//! `--plant` spoils one answer of each kind that must never be, so the run has to list them. At the names in static imports of several members: a
//! proof with a wrong place beside the right ones, a `complete` without one member and a likely answer of another place; and in the references a proof at an
//! import of others and a `complete` list without its import. The run with the plant fails either way, and says whether it listed them all ([`PLANTED`]).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::Path;
use std::time::Duration;

use jfl_adapter_java::{Grammar, GrammarSpec, JavaIndexer};
use jfl_adapter_lsp::translate::{self, Echo, ReferencesMode};
use jfl_application::syntax_indexer::strip_bom;
use jfl_application::{QueryCache, QueryConfig};
use jfl_domain::{
    ByteOffset, ByteRange, FileUri, LineIndex, Position, PositionEncoding, Premise, Reason, RelPath,
};
use jfl_protocol::WireEnvelope;
use jfl_protocol::envelope::{WirePossible, reason_code};
use jfl_testkit::parts::{Compared, kept};

pub(super) mod broken;

use super::completeness::{Ask, percent};
use super::{Picker, Service, block_on};

/// Uses asked for their definition: more than small has, so every proof there is held against javac.
const USES: usize = 200_000;
/// Uses of variables, type variables and packages asked for their definition.
const LOCALS: usize = 200_000;
/// Uses that javac cannot bind asked for their definition: more than small has.
const UNBOUND: usize = 200_000;
/// Used declarations asked for their references: more than small has, so all of them there. Their shares are of
/// their uses, most of which a few declarations have, so a sample's share is its few largest: 22 to 44 % on small
/// by the seed, with 1,000 drawn, where all of them give 27 %.
const DECLARED: usize = 12_000;
/// Methods with a common name asked for their references: more than small has too.
const COMMON: usize = 1_000;
/// From how many uses of its name on a method's name is common.
const COMMON_USES: usize = 200;
/// The places of a references list judged one by one: what an agent reads first.
const FIRST: usize = 50;
/// Of the new proofs at uses that javac cannot bind, how many are printed to be read.
const TO_READ: usize = 30;
/// The bytes of all parts together are more than a share is counted from.
const MEGABYTE: usize = 1_000_000;
/// What is said of a name that Lombok took away.
const TAKEN: &str = "a name that Lombok took away";
/// What a wrong likely answer's line says when it rests on the layout.
const BY_LAYOUT: &str = " by the standard source layout";
/// A budget no question meets.
pub(super) const UNHURRIED: Duration = Duration::from_secs(24 * 60 * 60);

/// A place: the file's number, and the line and UTF-16 column.
type Spot = (usize, u32, u32);

/// A declaration of the corpus, as javac has it.
struct Declared {
    kind: String,
    /// Its type's binary name; its own for a type.
    owner: String,
    name: String,
    spot: Spot,
}

/// A declaration that Lombok added: it has no place.
struct Generated {
    kind: String,
    /// Its type's binary name; its own for a type.
    owner: String,
    name: String,
}

impl Generated {
    fn says(&self) -> String {
        format!("a generated {} {}#{}", self.kind, self.owner, self.name)
    }
}

/// What javac binds a use to.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Bound {
    /// A declaration of the corpus.
    To(usize),
    /// One of the JDK, or of Lombok's JAR.
    Outside,
}

/// javac's bindings of the corpus.
struct Oracle {
    files: Vec<RelPath>,
    numbers: HashMap<String, usize>,
    /// The lines that begin an import, by file.
    imports: HashSet<(usize, u32)>,
    /// Of these, the static ones.
    static_imports: HashSet<(usize, u32)>,
    declared: Vec<Declared>,
    /// Which declaration has its name at a place.
    named: HashMap<Spot, usize>,
    bound: BTreeMap<Spot, Bound>,
    /// The uses of variables, type variables and packages, with which it is.
    locals: BTreeMap<Spot, String>,
    /// Those of the parameters a compact constructor takes unwritten, with the component: the one place they have.
    components: HashMap<Spot, usize>,
    /// The names in static imports of several members, with these.
    imported: BTreeMap<Spot, Vec<usize>>,
    /// The types by their binary names.
    types: HashMap<String, Spot>,
    /// The uses javac cannot bind.
    unbound: BTreeSet<Spot>,
    /// The fields, by the binary name of their type and their own.
    fields: HashMap<(String, String), Spot>,
    /// The uses of what Lombok added, which no file has.
    generated: BTreeMap<Spot, Generated>,
    /// Those of a constructor that it added, each in `bound` too, to the class.
    generated_constructors: BTreeSet<Spot>,
    /// Of the uses bound to a declaration, those that javac binds otherwise without Lombok's processor.
    without: BTreeMap<Spot, Bound>,
    /// Of the same uses, those that it cannot judge without the processor, with why.
    alone: BTreeMap<Spot, String>,
    /// The names that Lombok took away, with what they are without it.
    moved: BTreeMap<Spot, Bound>,
    /// Pairs of a method and one that it overrides.
    overrides: HashSet<(usize, usize)>,
    /// The written methods that a method which Lombok added implements, each with the fields that this one is made from.
    implemented: BTreeMap<usize, BTreeSet<Spot>>,
    /// The added methods among those that are of no field found.
    of_no_field: Vec<String>,
}

fn field<'t>(row: &[&'t str], at: usize) -> Result<&'t str, String> {
    row.get(at)
        .copied()
        .ok_or_else(|| format!("a row of the bindings is short: {row:?}"))
}

fn number<T: std::str::FromStr>(row: &[&str], at: usize) -> Result<T, String> {
    field(row, at)?
        .parse()
        .map_err(|_| format!("no number in the bindings: {row:?}"))
}

impl Oracle {
    fn read(path: &Path, checkout: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        let mut out = Self {
            files: Vec::new(),
            numbers: HashMap::new(),
            imports: HashSet::new(),
            static_imports: HashSet::new(),
            declared: Vec::new(),
            named: HashMap::new(),
            bound: BTreeMap::new(),
            locals: BTreeMap::new(),
            components: HashMap::new(),
            imported: BTreeMap::new(),
            unbound: BTreeSet::new(),
            fields: HashMap::new(),
            types: HashMap::new(),
            generated: BTreeMap::new(),
            generated_constructors: BTreeSet::new(),
            without: BTreeMap::new(),
            alone: BTreeMap::new(),
            moved: BTreeMap::new(),
            overrides: HashSet::new(),
            implemented: BTreeMap::new(),
            of_no_field: Vec::new(),
        };
        let mut lines: Vec<(LineIndex, u32)> = Vec::new();
        let mut spot = |out: &mut Self, path: &str, offset: u32| -> Result<Spot, String> {
            let file = match out.numbers.get(path) {
                Some(file) => *file,
                None => {
                    let bytes = std::fs::read(checkout.join(path)).map_err(|e| e.to_string())?;
                    let kept = jfl_application::syntax_indexer::strip_bom(&bytes);
                    let mark = u32::try_from(bytes.len().saturating_sub(kept.len()))
                        .map_err(|e| e.to_string())?;
                    let text = String::from_utf8_lossy(kept);
                    let index = LineIndex::new(&text).map_err(|e| e.to_string())?;
                    let imports = (0_u32..)
                        .zip(text.lines())
                        .filter(|(_, line)| line.trim_start().starts_with("import "))
                        .map(|(line, _)| (out.files.len(), line));
                    out.imports.extend(imports);
                    let imports = (0_u32..)
                        .zip(text.lines())
                        .filter(|(_, line)| line.trim_start().starts_with("import static "))
                        .map(|(line, _)| (out.files.len(), line));
                    out.static_imports.extend(imports);
                    lines.push((index, mark));
                    out.files
                        .push(RelPath::new(path).map_err(|e| e.to_string())?);
                    let file = out.files.len().saturating_sub(1);
                    out.numbers.insert(path.to_owned(), file);
                    file
                }
            };
            let (index, mark) = lines.get(file).ok_or("a file without lines")?;
            let offset = offset.saturating_sub(*mark);
            let at = index
                .position(ByteOffset::new(offset), PositionEncoding::Utf16)
                .map_err(|e| format!("{path}, byte {offset}: {e}"))?;
            Ok((file, at.line(), at.column()))
        };
        for line in text.lines() {
            let row: Vec<&str> = line.split('\t').collect();
            match field(&row, 0)? {
                "decl" => {
                    let at = spot(&mut out, field(&row, 5)?, number(&row, 6)?)?;
                    if number::<usize>(&row, 1)? != out.declared.len() {
                        return Err(format!("a declaration out of order: {line}"));
                    }
                    out.named.entry(at).or_insert(out.declared.len());
                    if field(&row, 2)? == "field" {
                        let key = (field(&row, 3)?.to_owned(), field(&row, 4)?.to_owned());
                        out.fields.insert(key, at);
                    }
                    if field(&row, 2)? == "type" {
                        out.types.insert(field(&row, 3)?.to_owned(), at);
                    }
                    out.declared.push(Declared {
                        kind: field(&row, 2)?.to_owned(),
                        owner: field(&row, 3)?.to_owned(),
                        name: field(&row, 4)?.to_owned(),
                        spot: at,
                    });
                }
                "use" => {
                    let at = spot(&mut out, field(&row, 2)?, number(&row, 3)?)?;
                    out.bound.insert(at, Bound::To(number(&row, 1)?));
                    match row.get(4) {
                        None => {}
                        Some(&"generated") => {
                            out.generated_constructors.insert(at);
                        }
                        Some(_) => return Err(format!("an unknown mark of a use: {line}")),
                    }
                }
                "generated" => {
                    let at = spot(&mut out, field(&row, 4)?, number(&row, 5)?)?;
                    let added = Generated {
                        kind: field(&row, 1)?.to_owned(),
                        owner: field(&row, 2)?.to_owned(),
                        name: field(&row, 3)?.to_owned(),
                    };
                    out.generated.insert(at, added);
                }
                kind @ ("without" | "moved") => {
                    let at = spot(&mut out, field(&row, 2)?, number(&row, 3)?)?;
                    let bound = match field(&row, 1)? {
                        "-" => Bound::Outside,
                        _ => Bound::To(number(&row, 1)?),
                    };
                    let to = if kind == "moved" {
                        &mut out.moved
                    } else {
                        &mut out.without
                    };
                    to.insert(at, bound);
                }
                "alone" => {
                    let at = spot(&mut out, field(&row, 2)?, number(&row, 3)?)?;
                    out.alone.insert(at, field(&row, 1)?.to_owned());
                }
                "outside" => {
                    let at = spot(&mut out, field(&row, 1)?, number(&row, 2)?)?;
                    out.bound.insert(at, Bound::Outside);
                }
                "local" => {
                    let at = spot(&mut out, field(&row, 1)?, number(&row, 2)?)?;
                    out.locals.insert(at, field(&row, 3)?.to_owned());
                }
                "component" => {
                    let at = spot(&mut out, field(&row, 2)?, number(&row, 3)?)?;
                    out.components.insert(at, number(&row, 1)?);
                    out.locals.insert(at, "component's parameter".to_owned());
                }
                "imports" => {
                    let at = spot(&mut out, field(&row, 2)?, number(&row, 3)?)?;
                    let members: Result<Vec<usize>, _> =
                        field(&row, 1)?.split(',').map(str::parse).collect();
                    out.imported
                        .insert(at, members.map_err(|e| format!("{line}: {e}"))?);
                }
                "unbound" => {
                    let at = spot(&mut out, field(&row, 1)?, number(&row, 2)?)?;
                    out.unbound.insert(at);
                }
                "file" => {
                    spot(&mut out, field(&row, 1)?, 0)?;
                }
                "overrides" => {
                    out.overrides.insert((number(&row, 1)?, number(&row, 2)?));
                }
                // After every declaration.
                "implements" => {
                    let (owner, name) = (field(&row, 1)?, field(&row, 2)?);
                    match out.field_of(owner, name) {
                        Some(at) => {
                            let of = out.implemented.entry(number(&row, 3)?).or_default();
                            of.insert(at);
                        }
                        None => out.of_no_field.push(format!("{owner}.{name}")),
                    }
                }
                other => return Err(format!("an unknown row of the bindings: {other}")),
            }
        }
        Ok(out)
    }

    fn declared(&self, id: usize) -> Result<&Declared, String> {
        self.declared
            .get(id)
            .ok_or_else(|| format!("no declaration {id}"))
    }

    /// The field of the generated accessor at `spot`, if it is one.
    fn accessed(&self, spot: Spot) -> Option<Spot> {
        let added = self.generated.get(&spot).filter(|g| g.kind == "method")?;
        self.field_of(&added.owner, &added.name)
    }

    /// The field that the accessor `method`, which Lombok added to `owner`, is made from.
    fn field_of(&self, owner: &str, method: &str) -> Option<Spot> {
        let of = |name: String| self.fields.get(&(owner.to_owned(), name)).copied();
        ["get", "is", "set"]
            .iter()
            .filter_map(|verb| method.strip_prefix(verb).filter(|rest| !rest.is_empty()))
            .find_map(|rest| {
                let (first, tail) = rest.split_at_checked(1)?;
                of(first.to_lowercase() + tail)
                    .or_else(|| of(rest.to_owned()))
                    .or_else(|| of(format!("is{rest}")))
            })
            .or_else(|| of(method.to_owned()))
    }

    /// What the generated method of a builder at `spot` leads to, if it is one: the field that it sets, or the class, and which.
    fn built(&self, spot: Spot) -> Option<(Spot, Built)> {
        let added = self.generated.get(&spot).filter(|g| g.kind == "method")?;
        if ["builder", "toBuilder"].contains(&added.name.as_str()) {
            return Some((*self.types.get(&added.owner)?, Built::Class));
        }
        let (class, nested) = added.owner.rsplit_once('$')?;
        if !nested.ends_with("Builder") {
            return None;
        }
        if added.name == "build" {
            return Some((*self.types.get(class)?, Built::Class));
        }
        let field = self.fields.get(&(class.to_owned(), added.name.clone()))?;
        Some((*field, Built::Field))
    }

    fn path(&self, spot: Spot) -> &str {
        self.files.get(spot.0).map_or("?", RelPath::as_str)
    }

    /// `path:line:column` as an editor counts, and what is declared or used there.
    fn place(&self, spot: Spot) -> String {
        let at = format!(
            "{}:{}:{}",
            self.path(spot),
            spot.1.saturating_add(1),
            spot.2.saturating_add(1)
        );
        match self.named.get(&spot).and_then(|id| self.declared.get(*id)) {
            Some(d) => format!("{} {}#{} ({at})", d.kind, d.owner, d.name),
            None => at,
        }
    }

    fn says(&self, bound: Bound) -> String {
        match bound {
            Bound::To(id) => self
                .declared
                .get(id)
                .map_or_else(String::new, |d| self.place(d.spot)),
            Bound::Outside => "the JDK or Lombok".to_owned(),
        }
    }

    /// What a wrong proof's line says of javac at `spot`, bound to `bound`.
    fn says_at(&self, spot: Spot, bound: Bound) -> String {
        let says = self.says(bound);
        match self.without.get(&spot) {
            None => says,
            Some(Bound::Outside) => {
                format!("{says}, and without Lombok nothing that the files declare")
            }
            Some(other) => format!("{says}, and without Lombok {}", self.says(*other)),
        }
    }

    /// Whether a use bound to `bound` may be shown at `at`: its declaration, or the class, where its arguments leave
    /// more than one constructor.
    fn leads_to(&self, bound: Bound, at: Spot) -> Result<bool, String> {
        let Bound::To(id) = bound else {
            return Ok(false);
        };
        if self.declared(id)?.spot == at {
            return Ok(true);
        }
        self.named
            .get(&at)
            .map_or(Ok(false), |named| self.is_use_of(id, *named))
    }

    /// Whether a use bound to `bound` may be proved one of `target`: of itself, or of a method it is related to.
    fn is_proved_of(&self, bound: Bound, target: usize) -> Result<bool, String> {
        match bound {
            Bound::Outside => Ok(false),
            Bound::To(id) => Ok(self.is_use_of(id, target)? || self.related(id, target)),
        }
    }

    /// Whether a use bound to `id` is one of `target`: of itself, or of a constructor of the type it is.
    fn is_use_of(&self, id: usize, target: usize) -> Result<bool, String> {
        let (used, asked) = (self.declared(id)?, self.declared(target)?);
        Ok(id == target
            || asked.kind == "type" && used.kind == "constructor" && used.owner == asked.owner)
    }

    /// Whether an import of `members` names `target`, or a method it is related to.
    fn is_named_by(&self, members: &[usize], target: usize) -> Result<bool, String> {
        for id in members {
            if self.is_proved_of(Bound::To(*id), target)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Whether the one overrides the other: a call of either may run the asked one.
    fn related(&self, id: usize, target: usize) -> bool {
        self.overrides.contains(&(id, target)) || self.overrides.contains(&(target, id))
    }
}

/// `n` of `pool`, without repetition, in `pool`'s order: the places of one file together.
fn drawn<T: Clone + Ord>(picker: &mut Picker, pool: &[T], n: usize) -> Vec<T> {
    let mut pool = pool.to_vec();
    let n = n.min(pool.len());
    for at in 0..n {
        let rest = pool.len().saturating_sub(at);
        pool.swap(at, at.saturating_add(picker.below(rest)));
    }
    pool.truncate(n);
    pool.sort_unstable();
    pool
}

fn add(count: &mut usize, n: impl Into<usize>) {
    *count = count.saturating_add(n.into());
}

/// What the definitions answered.
#[derive(Default)]
struct Definitions {
    asked: usize,
    own: usize,
    proved: usize,
    answered: usize,
    /// Of the same uses those in an import, and of these the proved ones.
    imports: [usize; 2],
    likely: usize,
    likely_wrong: Vec<String>,
    complete: usize,
    /// Per kind of declaration: its uses, those proved and those answered.
    kinds: BTreeMap<String, [usize; 3]>,
    /// The uses that are likely by a premise about the build: those that javac judges, and of these the right ones.
    unconfirmed: [usize; 2],
    /// The proofs, right ones, at uses of a constructor that Lombok added.
    generated_constructors: Vec<String>,
}

/// What the definitions answered at uses of what Lombok added, or at names it took away.
#[derive(Default)]
struct AtNone {
    asked: usize,
    /// The uses with a likely answer.
    likely: usize,
    complete: usize,
    /// The uses of an accessor of a field of the view.
    accessors: usize,
    /// Those that lead to that field, and nowhere else.
    to_their_field: usize,
    /// The calls on a builder that set a field and those that start or end a chain; and of each those that lead where they have to.
    sets: [usize; 2],
    ends: [usize; 2],
    /// Those that generated code leads elsewhere.
    built_wrong: Vec<String>,
    /// The likely answers of another place.
    wrong: Vec<String>,
}

/// What the definitions answered at names in static imports of several members.
#[derive(Default)]
struct Imported {
    asked: usize,
    /// Those that lead to one of the members.
    answered: usize,
    likely: usize,
    complete: usize,
    /// The likely answers of other places only.
    wrong: Vec<String>,
}

/// What the definitions answered at uses that javac cannot bind.
#[derive(Default)]
struct AtUnbound {
    asked: usize,
    /// The likely answers: those at names in static imports, and the others.
    likely: [usize; 2],
}

/// The likely answers at uses that javac cannot bind, in per cent of all likely ones: those at names in static imports, and the others.
/// Each number is of a draw of `asked` from `all` uses, and stands for as many more.
fn not_judged(
    (judged, asked, all): (usize, usize, usize),
    unbound: &AtUnbound,
    all_unbound: usize,
) -> [f64; 2] {
    let of_all = |likely: usize, asked: usize, all: usize| {
        likely
            .saturating_mul(all)
            .checked_div(asked)
            .unwrap_or_default()
    };
    let there = unbound
        .likely
        .map(|likely| of_all(likely, unbound.asked, all_unbound));
    let whole = there
        .into_iter()
        .fold(of_all(judged, asked, all), usize::saturating_add);
    there.map(|likely| percent(likely, whole))
}

/// What a call on a builder leads to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Built {
    /// The field that it sets.
    Field,
    /// The class that is built.
    Class,
}

/// What the references of the fields that Lombok wrote accessors for list of the calls of these.
#[derive(Default)]
struct AccessorCalls {
    fields: usize,
    calls: usize,
    /// The calls listed at their field, and those of them that LSP sends.
    listed: usize,
    sent: usize,
    /// The calls on a builder that set the fields, and those listed at theirs.
    sets: [usize; 2],
    /// The calls listed at another field.
    elsewhere: Vec<String>,
    /// Those that javac binds to nothing, for want of a library: which field they are of is for a person to read.
    unbound: Vec<String>,
    /// The calls listed in files that javac did not read.
    unread: usize,
    /// The other `possible` hits of these fields in the files that javac read, and the right ones of them.
    own: [usize; 2],
}

/// What the implementations of written methods list of the fields whose accessors implement them.
#[derive(Default)]
struct Implemented {
    asked: usize,
    /// The pairs of a method and a field that javac has, and those listed.
    pairs: usize,
    listed: usize,
    /// The pairs that are not.
    missed: Vec<String>,
    /// The fields listed for a method that they do not implement.
    wrong: Vec<String>,
    /// Those in files that javac did not read.
    unread: usize,
}

/// What the definitions answered at uses of what is no declaration of the view.
#[derive(Default)]
struct Locals {
    asked: usize,
    /// Proofs of the variable's own declaration: in its file, at what is no member or type, or its component.
    own: usize,
    likely: Vec<String>,
}

/// Where the places are that a references answer proves and javac's bindings cannot judge.
#[derive(Default)]
struct Uncovered {
    /// Proofs held against javac.
    judged: usize,
    unbound: usize,
    /// In a file javac did not read.
    unread: usize,
    /// In a file it read, at a name it has no row for.
    no_row: BTreeSet<Spot>,
}

/// What the references of one group answered.
#[derive(Default)]
struct References {
    asked: usize,
    uses: usize,
    proved: usize,
    /// The uses that are likely by a premise about the build: those that javac judges, and of these the right ones.
    unconfirmed: [usize; 2],
    sent: usize,
    complete: usize,
    first: usize,
    first_another: usize,
    unjudged: usize,
}

/// The run: what is asked, and what must never be.
struct Run<'a> {
    oracle: &'a Oracle,
    root: &'a FileUri,
    config: QueryConfig,
    cache: QueryCache,
    plant: bool,
    wrong_proofs: Vec<String>,
    false_complete: Vec<String>,
    /// The uses that a definition or a list of references proves, and only the reading with Lombok judges, as right.
    alone: BTreeSet<Spot>,
    /// The uses that one proves and javac cannot bind, with what they are proved to be.
    unjudged: BTreeMap<Spot, BTreeSet<Spot>>,
    /// The uses of a constructor that Lombok added that a list of references of its class proves.
    generated_constructors: BTreeSet<Spot>,
    uncovered: Uncovered,
}

/// The request of the file asked last: the places are asked file by file.
#[derive(Default)]
struct Open(Option<(usize, Ask)>);

impl Open {
    fn at(&mut self, service: &mut Service, run: &Run<'_>, spot: Spot) -> Result<&Ask, String> {
        let position = Position::new(spot.1, spot.2);
        if self.0.as_ref().is_none_or(|(file, _)| *file != spot.0) {
            self.close(service)?;
            let path = run.oracle.files.get(spot.0).ok_or("no such file")?;
            self.0 = Some((spot.0, Ask::open(service, run.root, path, position)?));
        }
        let (_, ask) = self.0.as_mut().ok_or("no request")?;
        ask.at(position);
        Ok(ask)
    }

    fn close(&mut self, service: &mut Service) -> Result<(), String> {
        let Some((_, ask)) = self.0.take() else {
            return Ok(());
        };
        service.finish(ask.id()).map_err(|e| e.to_string())
    }
}

impl<'a> Run<'a> {
    fn new(oracle: &'a Oracle, root: &'a FileUri, plant: bool) -> Self {
        Self {
            oracle,
            root,
            config: QueryConfig {
                definition_budget: UNHURRIED,
                references_budget: UNHURRIED,
                ..QueryConfig::default()
            },
            cache: QueryCache::new(jfl_composition::languages::resolvers()),
            plant,
            wrong_proofs: Vec::new(),
            false_complete: Vec::new(),
            alone: BTreeSet::new(),
            unjudged: BTreeMap::new(),
            generated_constructors: BTreeSet::new(),
            uncovered: Uncovered::default(),
        }
    }
}

impl Run<'_> {
    /// The place at `line` and `column` of the file at `uri`.
    fn spot(&self, uri: &str, line: u32, column: u32) -> Result<Spot, String> {
        let uri = FileUri::parse(uri).map_err(|e| e.to_string())?;
        let path = uri
            .relative_to(self.root)
            .ok_or("an answer outside the checkout")?;
        // A file javac did not read has no number: a place that is no other's.
        let file = self.oracle.numbers.get(path.as_str()).copied();
        Ok((file.unwrap_or(usize::MAX), line, column))
    }

    /// Every place that `wire` lists, proved or not.
    fn listed(&self, wire: &WireEnvelope) -> Result<Vec<Spot>, String> {
        let exact = wire
            .exact
            .iter()
            .map(|hit| (&hit.location.uri, &hit.location.range));
        exact
            .chain(wire.possible.iter().map(|hit| (&hit.uri, &hit.range)))
            .map(|(uri, range)| {
                let start = range.0.start();
                self.spot(&uri.to_string(), start.line(), start.column())
            })
            .collect()
    }

    /// Keeps a `complete` definition at `spot` that lacks what javac says there, whatever it says beside it.
    fn lacks(&mut self, spot: Spot, says: &str) {
        self.false_complete.push(format!(
            "definition at {}: complete without {says}",
            self.oracle.place(spot)
        ));
    }

    fn definitions(&mut self, service: &mut Service, uses: &[Spot]) -> Result<Definitions, String> {
        let (mut out, mut open) = (Definitions::default(), Open::default());
        let (mut planted, mut planted_without) = (!self.plant, !self.plant);
        let mut planted_lack = !self.plant;
        for spot in uses {
            let oracle = self.oracle;
            let bound = oracle.bound.get(spot).ok_or("a use without a binding")?;
            let without = oracle.without.get(spot);
            let ask = open.at(service, self, *spot)?;
            let envelope = ask.definition(service, &self.config, &self.cache);
            add(&mut out.asked, true);
            let (mut places, mut proved, mut unconfirmed) = (Vec::new(), false, false);
            if let Some(envelope) = &envelope {
                let wire = WireEnvelope::from_domain(envelope, None);
                proved = !wire.exact.is_empty();
                unconfirmed = wire.possible.iter().any(waits_for_the_build);
                add(&mut out.complete, envelope.complete());
                for at in translate::definition(&wire, &Echo::default()) {
                    let start = at.range.start;
                    places.push(self.spot(&at.uri.0, start.line, start.character)?);
                }
                if envelope.complete() {
                    let mut has = false;
                    for at in self.listed(&wire)? {
                        has |= oracle.leads_to(*bound, at)?;
                    }
                    if !(has && planted_lack) {
                        self.lacks(*spot, &oracle.says(*bound));
                        planted_lack = true;
                    }
                }
            }
            if !planted && proved {
                // Beside the places it has: one wrong place is a wrong proof.
                places.push(oracle.declared(usize::from(*bound == Bound::To(0)))?.spot);
                planted = true;
            }
            if !planted_without
                && without.is_some()
                && let Bound::To(id) = bound
            {
                // What javac says with Lombok, and only then.
                places = vec![oracle.declared(*id)?.spot];
                proved = true;
                planted_without = true;
            }
            let right = match bound {
                Bound::Outside => false,
                Bound::To(id) => {
                    let to = oracle.declared(*id)?;
                    // A proof has to hold without Lombok too; a likely answer is held against the build's binding.
                    let is_right = |at: &Spot| {
                        oracle.leads_to(*bound, *at).unwrap_or_default()
                            && (!proved
                                || without.is_none_or(|other| {
                                    oracle.leads_to(*other, *at).unwrap_or_default()
                                }))
                    };
                    // Each place of a proof is one; a likely answer is right when one of its places is.
                    let right = if proved {
                        !places.is_empty() && places.iter().all(is_right)
                    } else {
                        places.iter().any(is_right)
                    };
                    let kind = out.kinds.entry(to.kind.clone()).or_default();
                    let counted = [true, proved && right, right];
                    for (n, counts) in kind.iter_mut().zip(counted) {
                        add(n, counts);
                    }
                    if oracle.imports.contains(&(spot.0, spot.1)) {
                        let [uses, by_proof] = &mut out.imports;
                        add(uses, true);
                        add(by_proof, proved && right);
                    }
                    add(&mut out.own, true);
                    add(&mut out.proved, proved && right);
                    let [judged, held] = &mut out.unconfirmed;
                    add(judged, unconfirmed);
                    add(held, unconfirmed && right);
                    add(&mut out.answered, right);
                    right
                }
            };
            if proved && right && oracle.alone.contains_key(spot) {
                self.alone.insert(*spot);
            }
            if proved && right && oracle.generated_constructors.contains(spot) {
                out.generated_constructors.push(format!(
                    "definition at {}: {}",
                    oracle.place(*spot),
                    oracle.says(*bound)
                ));
            }
            if places.is_empty() {
                continue;
            }
            add(&mut out.likely, !proved);
            if !right {
                let said: Vec<String> = places.iter().map(|at| oracle.place(*at)).collect();
                let line = format!(
                    "definition at {}: jfl says {}{}, javac {}",
                    oracle.place(*spot),
                    said.join(" or "),
                    if unconfirmed { BY_LAYOUT } else { "" },
                    oracle.says_at(*spot, *bound)
                );
                if proved {
                    self.wrong_proofs.push(line);
                } else {
                    out.likely_wrong.push(line);
                }
            }
        }
        open.close(service)?;
        Ok(out)
    }

    /// Asks the definition at uses of variables, type variables and packages: whatever names a member or a
    /// type of the view there, or any place of another file, is wrong.
    fn locals(&mut self, service: &mut Service, uses: &[Spot]) -> Result<Locals, String> {
        let (mut out, mut open) = (Locals::default(), Open::default());
        let mut planted = !self.plant;
        for spot in uses {
            let oracle = self.oracle;
            let ask = open.at(service, self, *spot)?;
            let envelope = ask.definition(service, &self.config, &self.cache);
            add(&mut out.asked, true);
            let Some(envelope) = &envelope else { continue };
            let wire = WireEnvelope::from_domain(envelope, None);
            let mut proved = !wire.exact.is_empty();
            let mut places = Vec::new();
            for at in translate::definition(&wire, &Echo::default()) {
                let start = at.range.start;
                places.push(self.spot(&at.uri.0, start.line, start.character)?);
            }
            if !planted && !oracle.components.contains_key(spot) {
                places = vec![oracle.declared(0)?.spot];
                proved = true;
                planted = true;
            }
            let component = oracle.components.get(spot);
            let is_own = |at: &Spot| match oracle.named.get(at) {
                Some(named) => component == Some(named),
                None => at.0 == spot.0,
            };
            if envelope.complete() && !self.listed(&wire)?.iter().any(is_own) {
                let kind = oracle.locals.get(spot).map_or("?", String::as_str);
                self.lacks(*spot, &format!("the {kind}"));
            }
            for at in &places {
                if is_own(at) {
                    add(&mut out.own, proved);
                    continue;
                }
                let lines = if proved {
                    &mut self.wrong_proofs
                } else {
                    &mut out.likely
                };
                lines.push(format!(
                    "definition at {}: jfl says {}, javac a {}",
                    oracle.place(*spot),
                    oracle.place(*at),
                    oracle.locals.get(spot).map_or("?", String::as_str)
                ));
            }
        }
        open.close(service)?;
        Ok(out)
    }

    /// Asks the definition at `uses`, where no declaration of the files is right, as `says` tells of each: every proof there
    /// is wrong.
    fn at_none(
        &mut self,
        service: &mut Service,
        uses: &[Spot],
        says: impl Fn(&Spot) -> String,
    ) -> Result<AtNone, String> {
        let (mut out, mut open) = (AtNone::default(), Open::default());
        let mut planted = !self.plant;
        for spot in uses {
            let oracle = self.oracle;
            let ask = open.at(service, self, *spot)?;
            let envelope = ask.definition(service, &self.config, &self.cache);
            add(&mut out.asked, true);
            let Some(envelope) = &envelope else { continue };
            let wire = WireEnvelope::from_domain(envelope, None);
            let mut proved = !wire.exact.is_empty();
            if envelope.complete() {
                add(&mut out.complete, true);
                self.lacks(*spot, &says(spot));
            }
            let mut places = Vec::new();
            for at in translate::definition(&wire, &Echo::default()) {
                let start = at.range.start;
                places.push(self.spot(&at.uri.0, start.line, start.character)?);
            }
            if !planted {
                places = vec![oracle.declared(0)?.spot];
                proved = true;
                planted = true;
            }
            let accessed = oracle.accessed(*spot);
            add(&mut out.accessors, accessed.is_some());
            let built = oracle.built(*spot).filter(|_| accessed.is_none());
            if let Some((target, kind)) = built.filter(|_| !proved) {
                let [all, right] = match kind {
                    Built::Field => &mut out.sets,
                    Built::Class => &mut out.ends,
                };
                let mut possible = envelope.possible().iter();
                let led = possible.any(|hit| hit.why.reason() == Reason::GeneratedMember);
                add(all, true);
                add(right, led && places == [target]);
                if led && places != [target] {
                    let line = self.elsewhere(*spot, &places, &says(spot));
                    out.built_wrong.push(line);
                }
            }
            if !proved && !places.is_empty() {
                add(&mut out.likely, true);
                if accessed.is_some_and(|field| places == [field]) {
                    add(&mut out.to_their_field, true);
                } else if built.is_none_or(|(target, _)| places != [target]) {
                    out.wrong.push(self.elsewhere(*spot, &places, &says(spot)));
                }
            }
            if proved {
                let line = self.elsewhere(*spot, &places, &says(spot));
                self.wrong_proofs.push(line);
            }
        }
        open.close(service)?;
        Ok(out)
    }

    /// The references of each field that a use of one of its accessors is known of.
    fn accessor_calls(
        &mut self,
        service: &mut Service,
        known: &HashMap<usize, BTreeSet<Spot>>,
    ) -> Result<AccessorCalls, String> {
        let oracle = self.oracle;
        let (mut out, mut open) = (AccessorCalls::default(), Open::default());
        let mut fields: BTreeMap<Spot, BTreeSet<Spot>> = BTreeMap::new();
        let mut sets: BTreeMap<Spot, BTreeSet<Spot>> = BTreeMap::new();
        for spot in oracle.generated.keys() {
            if let Some(field) = oracle.accessed(*spot) {
                fields.entry(field).or_default().insert(*spot);
            } else if let Some((field, Built::Field)) = oracle.built(*spot) {
                sets.entry(field).or_default().insert(*spot);
                fields.entry(field).or_default();
            }
        }
        let declared = oracle.declared.iter().enumerate();
        let ids: HashMap<Spot, usize> = declared.map(|(id, d)| (d.spot, id)).collect();
        let mut planted = !self.plant;
        for (field, calls) in &fields {
            let ask = open.at(service, self, *field)?;
            let envelope = ask.references(service, &self.config, &self.cache, true);
            add(&mut out.fields, true);
            add(&mut out.calls, calls.len());
            let set = sets.get(field);
            add(&mut out.sets[0], set.map_or(0, BTreeSet::len));
            let Some(envelope) = envelope else { continue };
            let wire = WireEnvelope::from_domain(&envelope, None);
            let limit = translate::DEFAULT_REFERENCES_LIMIT;
            let sent =
                translate::references(&wire, ReferencesMode::Superset, limit, &Echo::default());
            let mut near = BTreeSet::new();
            for at in &sent.locations {
                let start = at.range.start;
                near.insert(self.spot(&at.uri.0, start.line, start.character)?);
            }
            let empty = BTreeSet::new();
            let own = ids
                .get(field)
                .and_then(|id| known.get(id))
                .unwrap_or(&empty);
            for hit in envelope.possible() {
                let start = hit.location.range.start();
                let uri = hit.location.uri.to_string();
                let mut at = self.spot(&uri, start.line(), start.column())?;
                if hit.why.reason() != Reason::GeneratedMember {
                    let [all, right] = &mut out.own;
                    add(all, at.0 != usize::MAX);
                    add(right, own.contains(&at));
                    continue;
                }
                if !planted {
                    at = *field;
                    planted = true;
                }
                if calls.contains(&at) {
                    add(&mut out.listed, true);
                    add(&mut out.sent, near.contains(&at));
                } else if set.is_some_and(|set| set.contains(&at)) {
                    add(&mut out.sets[1], true);
                } else if at.0 == usize::MAX {
                    add(&mut out.unread, true);
                } else {
                    let line = format!(
                        "references of {}: jfl lists {}",
                        oracle.place(*field),
                        oracle.place(at)
                    );
                    if oracle.unbound.contains(&at) {
                        out.unbound.push(line);
                    } else {
                        out.elsewhere.push(line);
                    }
                }
            }
        }
        open.close(service)?;
        Ok(out)
    }

    /// The implementations of each written method whose name an accessor has that implements a written one.
    fn implemented(&mut self, service: &mut Service) -> Result<Implemented, String> {
        let oracle = self.oracle;
        let (mut out, mut open) = (Implemented::default(), Open::default());
        let of = |id: &usize| oracle.declared.get(*id).map(|d| d.name.as_str());
        let names: BTreeSet<&str> = oracle.implemented.keys().filter_map(of).collect();
        let methods = oracle.declared.iter().enumerate();
        let methods =
            methods.filter(|(_, d)| d.kind == "method" && names.contains(d.name.as_str()));
        let (none, mut planted) = (BTreeSet::new(), !self.plant);
        for (id, method) in methods {
            let fields = oracle.implemented.get(&id).unwrap_or(&none);
            let ask = open.at(service, self, method.spot)?;
            let listed = ask.implementations(service, &self.config, &self.cache);
            add(&mut out.asked, true);
            add(&mut out.pairs, fields.len());
            let mut found = BTreeSet::new();
            for hit in listed.iter().flat_map(|listed| listed.envelope.possible()) {
                if hit.why.reason() == Reason::GeneratedMember {
                    let start = hit.location.range.start();
                    let uri = hit.location.uri.to_string();
                    found.insert(self.spot(&uri, start.line(), start.column())?);
                }
            }
            if !planted && !fields.is_empty() {
                found = BTreeSet::from([method.spot]);
                planted = true;
            }
            for at in &found {
                if fields.contains(at) {
                    add(&mut out.listed, true);
                } else if at.0 == usize::MAX {
                    add(&mut out.unread, true);
                } else {
                    let says = [oracle.place(method.spot), oracle.place(*at)];
                    out.wrong.push(says.join(": jfl lists "));
                }
            }
            for at in fields.difference(&found) {
                let says = [oracle.place(method.spot), oracle.place(*at)];
                out.missed.push(says.join(": jfl does not list "));
            }
        }
        open.close(service)?;
        Ok(out)
    }

    fn elsewhere(&self, spot: Spot, places: &[Spot], javac: &str) -> String {
        let said: Vec<String> = places.iter().map(|at| self.oracle.place(*at)).collect();
        format!(
            "definition at {}: jfl says {}, javac {javac}",
            self.oracle.place(spot),
            said.join(" or ")
        )
    }

    /// Asks the definition at each name in a static import of several members.
    fn imported(&mut self, service: &mut Service) -> Result<Imported, String> {
        let (mut out, mut open) = (Imported::default(), Open::default());
        let oracle = self.oracle;
        for (spot, members) in &oracle.imported {
            let ask = open.at(service, self, *spot)?;
            let envelope = ask.definition(service, &self.config, &self.cache);
            add(&mut out.asked, true);
            // Each at a name of its own: a proof of too much, a `complete` with too little, a likely answer of another place.
            let spoilt = |nth| self.plant && out.asked == nth;
            let (proof, lack, likely) = (spoilt(1), spoilt(2), spoilt(3));
            let Some(envelope) = &envelope else { continue };
            let wire = WireEnvelope::from_domain(envelope, None);
            let named = members
                .iter()
                .map(|id| oracle.declared(*id).map(|d| d.spot))
                .collect::<Result<BTreeSet<Spot>, String>>()?;
            if envelope.complete() || lack {
                add(&mut out.complete, true);
                let mut listed: BTreeSet<Spot> = self.listed(&wire)?.into_iter().collect();
                if lack {
                    listed = named.iter().skip(1).copied().collect();
                }
                for lacking in named.difference(&listed) {
                    self.lacks(*spot, &oracle.place(*lacking));
                }
            }
            let mut places = Vec::new();
            for at in translate::definition(&wire, &Echo::default()) {
                let start = at.range.start;
                places.push(self.spot(&at.uri.0, start.line, start.character)?);
            }
            if proof || likely {
                let others = oracle.declared.iter().map(|d| d.spot);
                places = others.filter(|at| !named.contains(at)).take(1).collect();
                places.extend(named.iter().filter(|_| proof));
            }
            if places.is_empty() {
                continue;
            }
            let proved = !wire.exact.is_empty() || proof;
            let right = if proved {
                places.iter().all(|at| named.contains(at))
            } else {
                places.iter().any(|at| named.contains(at))
            };
            add(&mut out.answered, right);
            add(&mut out.likely, !proved);
            if !right {
                let says: Vec<String> = named.iter().map(|at| oracle.place(*at)).collect();
                let line = self.elsewhere(*spot, &places, &says.join(" and "));
                if proved {
                    self.wrong_proofs.push(line);
                } else {
                    out.wrong.push(line);
                }
            }
        }
        open.close(service)?;
        Ok(out)
    }

    /// Asks the definition at `uses` that javac cannot bind, keeps each proof and counts the likely answers: nothing here says
    /// that one is right.
    fn unbound(&mut self, service: &mut Service, uses: &[Spot]) -> Result<AtUnbound, String> {
        let (mut out, mut open) = (AtUnbound::default(), Open::default());
        for spot in uses {
            let ask = open.at(service, self, *spot)?;
            let envelope = ask.definition(service, &self.config, &self.cache);
            add(&mut out.asked, true);
            let Some(envelope) = &envelope else { continue };
            if envelope.exact().is_empty() {
                let wire = WireEnvelope::from_domain(envelope, None);
                let is_likely = !translate::definition(&wire, &Echo::default()).is_empty();
                let [in_imports, elsewhere] = &mut out.likely;
                let count = if self.oracle.static_imports.contains(&(spot.0, spot.1)) {
                    in_imports
                } else {
                    elsewhere
                };
                add(count, is_likely);
            }
            for hit in envelope.exact() {
                let start = hit.range.start();
                let to = self.spot(&hit.uri.to_string(), start.line(), start.column())?;
                self.unjudged.entry(*spot).or_default().insert(to);
            }
        }
        open.close(service)?;
        Ok(out)
    }

    fn references(
        &mut self,
        service: &mut Service,
        targets: &[usize],
        known: &HashMap<usize, BTreeSet<Spot>>,
    ) -> Result<References, String> {
        let (mut out, mut open) = (References::default(), Open::default());
        let (mut planted, mut planted_import) = (!self.plant, !self.plant);
        let mut importing: HashMap<usize, BTreeSet<Spot>> = HashMap::new();
        for (at, members) in &self.oracle.imported {
            for id in members {
                importing.entry(*id).or_default().insert(*at);
            }
        }
        for target in targets {
            let oracle = self.oracle;
            let asked = oracle.declared(*target)?;
            let empty = BTreeSet::new();
            let uses = known.get(target).unwrap_or(&empty);
            let ask = open.at(service, self, asked.spot)?;
            let envelope = ask.references(service, &self.config, &self.cache, true);
            add(&mut out.asked, true);
            add(&mut out.uses, uses.len());
            let Some(envelope) = envelope else { continue };
            let wire = WireEnvelope::from_domain(&envelope, None);
            let list = |mode, limit| -> Result<Vec<Spot>, String> {
                translate::references(&wire, mode, limit, &Echo::default())
                    .locations
                    .iter()
                    .map(|at| {
                        let start = at.range.start;
                        self.spot(&at.uri.0, start.line, start.character)
                    })
                    .collect()
            };
            let mut exact = list(ReferencesMode::Exact, None)?;
            let whole = list(ReferencesMode::Superset, None)?;
            let sent = list(
                ReferencesMode::Superset,
                translate::DEFAULT_REFERENCES_LIMIT,
            )?;
            let mut listed: BTreeSet<Spot> = whole.into_iter().collect();
            let mut complete = envelope.complete();
            add(&mut out.complete, complete);
            let imports = importing.get(target).unwrap_or(&empty);
            if !planted_import && let Some(first) = imports.first() {
                complete = true;
                listed = uses.union(imports).copied().collect();
                listed.remove(first);
                let of_others = |members| matches!(oracle.is_named_by(members, *target), Ok(false));
                let mut others = oracle.imported.iter();
                exact.extend(
                    others
                        .find(|(_, members)| of_others(members))
                        .map(|(at, _)| *at),
                );
                planted_import = true;
            }
            if !planted && let Some(first) = uses.first() {
                complete = true;
                listed.remove(first);
                exact.extend(oracle.locals.keys().next());
                exact.extend(oracle.generated.keys().next());
                exact.extend(oracle.moved.keys().next());
                exact.extend(
                    oracle
                        .bound
                        .iter()
                        .find(|(_, bound)| **bound == Bound::Outside)
                        .map(|(at, _)| *at),
                );
                planted = true;
            }
            let count = |list: &[Spot]| {
                let list: BTreeSet<&Spot> = list.iter().collect();
                uses.iter().filter(|at| list.contains(at)).count()
            };
            add(&mut out.proved, count(&exact));
            add(&mut out.sent, count(&sent));
            let mut unconfirmed: Vec<Spot> = Vec::new();
            for hit in wire.possible.iter().filter(|hit| waits_for_the_build(hit)) {
                let start = hit.range.0.start();
                let at = self.spot(&hit.uri.to_string(), start.line(), start.column())?;
                if oracle.bound.contains_key(&at) {
                    unconfirmed.push(at);
                }
            }
            let [judged, held] = &mut out.unconfirmed;
            *judged = judged.saturating_add(unconfirmed.len());
            *held = held.saturating_add(count(&unconfirmed));
            for at in &exact {
                let Some(bound) = oracle.bound.get(at) else {
                    let uncovered = &mut self.uncovered;
                    if let Some(kind) = oracle.locals.get(at) {
                        add(&mut uncovered.judged, true);
                        if oracle.components.get(at) == Some(target) {
                            continue;
                        }
                        self.wrong_proofs.push(format!(
                            "references of {}: jfl proves {}, javac says a {kind}",
                            oracle.place(asked.spot),
                            oracle.place(*at)
                        ));
                    } else if let Some(added) = oracle.generated.get(at) {
                        add(&mut uncovered.judged, true);
                        self.wrong_proofs.push(format!(
                            "references of {}: jfl proves {}, javac says {}",
                            oracle.place(asked.spot),
                            oracle.place(*at),
                            added.says()
                        ));
                    } else if oracle.moved.contains_key(at) {
                        add(&mut uncovered.judged, true);
                        self.wrong_proofs.push(format!(
                            "references of {}: jfl proves {}, {TAKEN}",
                            oracle.place(asked.spot),
                            oracle.place(*at)
                        ));
                    } else if let Some(members) = oracle.imported.get(at) {
                        add(&mut uncovered.judged, true);
                        if !oracle.is_named_by(members, *target)? {
                            self.wrong_proofs.push(format!(
                                "references of {}: jfl proves {}, javac imports others",
                                oracle.place(asked.spot),
                                oracle.place(*at)
                            ));
                        }
                    } else if oracle.unbound.contains(at) {
                        add(&mut uncovered.unbound, true);
                        self.unjudged.entry(*at).or_default().insert(asked.spot);
                    } else if at.0 == usize::MAX {
                        add(&mut uncovered.unread, true);
                    } else {
                        uncovered.no_row.insert(*at);
                    }
                    continue;
                };
                add(&mut self.uncovered.judged, true);
                let holds_without = match oracle.without.get(at) {
                    None => true,
                    Some(other) => oracle.is_proved_of(*other, *target)?,
                };
                if !(oracle.is_proved_of(*bound, *target)? && holds_without) {
                    self.wrong_proofs.push(format!(
                        "references of {}: jfl proves {}, javac says {}",
                        oracle.place(asked.spot),
                        oracle.place(*at),
                        oracle.says_at(*at, *bound)
                    ));
                } else {
                    if oracle.alone.contains_key(at) {
                        self.alone.insert(*at);
                    }
                    if oracle.generated_constructors.contains(at) {
                        self.generated_constructors.insert(*at);
                    }
                }
            }
            if complete {
                for at in uses.union(imports).filter(|at| !listed.contains(at)) {
                    self.false_complete.push(format!(
                        "references of {}: complete without {}",
                        oracle.place(asked.spot),
                        oracle.place(*at)
                    ));
                }
            }
            for at in sent.iter().take(FIRST) {
                if let Some(added) = oracle.generated.get(at) {
                    add(&mut out.first, true);
                    add(&mut out.first_another, added.owner != asked.owner);
                    continue;
                }
                if let Some(members) = oracle.imported.get(at) {
                    let mut another = !oracle.is_named_by(members, *target)?;
                    for id in members {
                        another &= oracle.declared(*id)?.owner != asked.owner;
                    }
                    add(&mut out.first, true);
                    add(&mut out.first_another, another);
                    continue;
                }
                let Some(bound) = oracle.bound.get(at) else {
                    add(&mut out.unjudged, true);
                    continue;
                };
                add(&mut out.first, true);
                let another = match bound {
                    Bound::Outside => true,
                    Bound::To(id) => {
                        oracle.declared(*id)?.owner != asked.owner && !oracle.related(*id, *target)
                    }
                };
                add(&mut out.first_another, another);
            }
        }
        open.close(service)?;
        Ok(out)
    }
}

/// Whether `hit` is likely by the standard source layout.
fn waits_for_the_build(hit: &WirePossible) -> bool {
    hit.reason == reason_code(Reason::BuildUnconfirmed)
        && hit.why.contains(Premise::StandardLayout.text())
}

/// The oracle's uses of each declaration; a type's are its constructors' too.
fn known(oracle: &Oracle) -> HashMap<usize, BTreeSet<Spot>> {
    let types: HashMap<&str, usize> = oracle
        .declared
        .iter()
        .enumerate()
        .filter(|(_, d)| d.kind == "type")
        .map(|(id, d)| (d.owner.as_str(), id))
        .collect();
    let mut known: HashMap<usize, BTreeSet<Spot>> = HashMap::new();
    for (at, bound) in &oracle.bound {
        let Bound::To(id) = bound else { continue };
        known.entry(*id).or_default().insert(*at);
        if let Some(d) = oracle.declared.get(*id)
            && d.kind == "constructor"
            && let Some(class) = types.get(d.owner.as_str())
        {
            known.entry(*class).or_default().insert(*at);
        }
    }
    known
}

/// A hash of `line`, FNV-1a: it names a place of the corpus in a committed file without saying it.
fn hash(line: &str) -> String {
    let hash = line.bytes().fold(0xCBF2_9CE4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01B3)
    });
    format!("{hash:016x}")
}

/// Of `proofs`, those whose hash `known` has not; each hash goes to `hashes`.
fn new_ones(
    proofs: Vec<String>,
    known: &BTreeSet<String>,
    hashes: &mut BTreeSet<String>,
) -> Vec<String> {
    proofs
        .into_iter()
        .filter(|line| {
            let hash = hash(line);
            let is_new = !known.contains(&hash);
            hashes.insert(hash);
            is_new
        })
        .collect()
}

/// Compares the facts of the parts of each of `files` with the whole's; `plant`: as if the first had none.
fn parts(
    checkout: &Path,
    files: &[(RelPath, Vec<ByteRange>)],
    plant: bool,
) -> Result<Compared, String> {
    let grammar = Grammar::new(&GrammarSpec::orchard()).map_err(|e| e.to_string())?;
    let indexer = JavaIndexer::new(grammar, ());
    let mut compared = Compared::default();
    let started = std::time::Instant::now();
    for (path, _) in files {
        let bytes = std::fs::read(checkout.join(path.as_str())).map_err(|e| e.to_string())?;
        // What was indexed is a text.
        let text = std::str::from_utf8(strip_bom(&bytes)).map_err(|e| e.to_string())?;
        let indexed = indexer
            .index_blocking(&bytes)
            .map_err(|e| format!("{path}: {e}"))?;
        let summary = kept(indexed);
        let spoilt = plant && compared.places == 0;
        compared.file(path.as_str(), text, &summary, |names, part| {
            if spoilt && !part.cuts().is_empty() {
                return vec![None; names.len()];
            }
            indexer.sites_syntax_blocking(text, names, part)
        });
    }
    let [of_parts, whole] = compared.kept;
    println!(
        "  facts of the part parsed for a name, at {} names of {} files: {} have a smaller part than the whole, {:.1} % of its bytes in the mean; {} differ, {} are missing ({:.1} s)",
        compared.places,
        files.len(),
        compared.cut,
        percent(of_parts / MEGABYTE, whole / MEGABYTE),
        compared.differ.len(),
        compared.refused.len(),
        started.elapsed().as_secs_f64()
    );
    for (label, lines) in [
        ("OTHER FACTS", &compared.differ),
        ("no facts", &compared.refused),
    ] {
        for line in lines.iter().take(TO_READ) {
            println!("    {label}: {line}");
        }
    }
    Ok(compared)
}

/// What `--plant` spoils where Lombok is not on: wrong proofs, false `complete`, and likely answers of another place than an import's
/// members. One more of the last is within its pin's allowance, so without this a judge that no longer saw it would go unnoticed.
const PLANTED: [usize; 3] = [11, 6, 1];

/// Asks and reports, over the settled view of `checkout`, against `bindings`; the figures go to `out` as JSON. `known` has the
/// hashes of the proofs that were there before, of those that javac does not judge in full.
pub(super) fn report(
    service: &mut Service,
    first: &FileUri,
    root: &FileUri,
    checkout: &Path,
    (bindings, out, known_proofs): (&Path, &Path, Option<&Path>),
    files: &[(RelPath, Vec<ByteRange>)],
    plant: bool,
) -> Result<(), String> {
    let mut oracle = Oracle::read(bindings, checkout)?;
    if plant {
        // The corpus may have no use that is bound otherwise without Lombok.
        let use_of_one =
            |(at, bound): (&Spot, &Bound)| matches!(bound, Bound::To(_)).then_some(*at);
        let at = oracle.bound.iter().rev().find_map(use_of_one);
        oracle.without.extend(at.map(|at| (at, Bound::Outside)));
    }
    let oracle = oracle;
    // A generation javac's places are true of: the checkout is pinned and clean.
    let answer = block_on(service.request(first)).map_err(|e| e.to_string())?;
    service.finish(answer.id).map_err(|e| e.to_string())?;
    let mut picker = Picker(0x9E37_79B9_7F4A_7C15);
    let judged: Vec<Spot> = oracle.bound.keys().copied().collect();
    let known = known(&oracle);
    let mut names: HashMap<&str, usize> = HashMap::new();
    for bound in oracle.bound.values() {
        if let Bound::To(id) = bound {
            add(names.entry(&oracle.declared(*id)?.name).or_default(), true);
        }
    }
    let used: Vec<usize> = (0..oracle.declared.len())
        .filter(|id| known.contains_key(id))
        .collect();
    let common: Vec<usize> = used
        .iter()
        .copied()
        .filter(|id| {
            oracle.declared.get(*id).is_some_and(|d| {
                d.kind == "method" && names.get(d.name.as_str()) >= Some(&COMMON_USES)
            })
        })
        .collect();
    println!(
        "  javac: {} files, {} declarations, {} uses it binds, {} it cannot without the corpus's libraries; {} uses of variables, type variables and packages",
        oracle.files.len(),
        oracle.declared.len(),
        judged.len(),
        oracle.unbound.len(),
        oracle.locals.len()
    );
    let mut run = Run::new(&oracle, root, plant);
    let by_lombok = !oracle.generated.is_empty() || !oracle.generated_constructors.is_empty();
    // With Lombok each is asked, as on small: a wrong proof is rare, and a sample may miss it.
    let at_most = |n| if by_lombok { usize::MAX } else { n };
    let definitions = run.definitions(service, &drawn(&mut picker, &judged, at_most(USES)))?;
    let random = run.references(
        service,
        &drawn(&mut picker, &used, at_most(DECLARED)),
        &known,
    )?;
    let often = run.references(service, &drawn(&mut picker, &common, COMMON), &known)?;
    let locals: Vec<Spot> = oracle.locals.keys().copied().collect();
    let locals = run.locals(service, &drawn(&mut picker, &locals, LOCALS))?;
    let generated: Vec<Spot> = oracle.generated.keys().copied().collect();
    let generated = run.at_none(service, &generated, |at| {
        oracle
            .generated
            .get(at)
            .map_or_else(String::new, Generated::says)
    })?;
    let calls = run.accessor_calls(service, &known)?;
    let implemented = run.implemented(service)?;
    let moved: Vec<Spot> = oracle.moved.keys().copied().collect();
    let moved = run.at_none(service, &moved, |_| TAKEN.to_owned())?;
    let unbound: Vec<Spot> = oracle.unbound.iter().copied().collect();
    let unbound = run.unbound(service, &drawn(&mut picker, &unbound, at_most(UNBOUND)))?;
    let imported = run.imported(service)?;
    let sum = |counts: [usize; 3]| counts.into_iter().fold(0, usize::saturating_add);
    let likely = sum([definitions.likely, generated.likely, imported.likely]);
    let asked = sum([definitions.asked, generated.asked, imported.asked]);
    let uses = sum([judged.len(), oracle.generated.len(), imported.asked]);
    let not_judged = not_judged((likely, asked, uses), &unbound, oracle.unbound.len());
    let (mut new_alone, mut new_unjudged) = (Vec::new(), Vec::new());

    println!(
        "  definition at {} uses, {} of them of the view's declarations: {:.1} % proved, {:.1} % answered right, {:.1} % by the standard source layout ({} of {} judged); {} likely answers, {} of another place ({:.2} %); {:.1} % complete",
        definitions.asked,
        definitions.own,
        percent(definitions.proved, definitions.own),
        percent(definitions.answered, definitions.own),
        percent(definitions.unconfirmed[1], definitions.own),
        definitions.unconfirmed[1],
        definitions.unconfirmed[0],
        definitions.likely,
        definitions.likely_wrong.len(),
        percent(definitions.likely_wrong.len(), definitions.likely),
        percent(definitions.complete, definitions.asked)
    );
    for (kind, [uses, proved, answered]) in &definitions.kinds {
        println!(
            "    of a {kind}: {uses} uses, {:.1} % proved, {:.1} % answered right",
            percent(*proved, *uses),
            percent(*answered, *uses)
        );
    }
    let [in_imports, imports_proved] = definitions.imports;
    println!(
        "    of a name in an import: {in_imports} uses, {:.1} % proved",
        percent(imports_proved, in_imports)
    );
    for (label, r) in [("used declarations", &random), ("common methods", &often)] {
        println!(
            "  references of {} {label}, {} uses: {:.1} % proved, {:.1} % by the standard source layout ({} of {} judged), {:.1} % in the list sent; of the first {FIRST} places another class's {:.1} % ({} of {}; {} more not judged); {:.1} % complete",
            r.asked,
            r.uses,
            percent(r.proved, r.uses),
            percent(r.unconfirmed[1], r.uses),
            r.unconfirmed[1],
            r.unconfirmed[0],
            percent(r.sent, r.uses),
            percent(r.first_another, r.first),
            r.first_another,
            r.first,
            r.unjudged,
            percent(r.complete, r.asked)
        );
    }
    println!(
        "  definition at {} names in static imports of several members: {:.1} % lead to one of them; {} likely answers, {} of other places; {} complete",
        imported.asked,
        percent(imported.answered, imported.asked),
        imported.likely,
        imported.wrong.len(),
        imported.complete
    );
    let [in_static_imports, others] = unbound.likely;
    println!(
        "  definition at {} of {} uses that javac cannot bind: {} likely answers, neither right nor wrong above, {in_static_imports} of them at names in static imports: {:.2} % of all likely answers, and {:.2} % for those names",
        unbound.asked,
        oracle.unbound.len(),
        in_static_imports.saturating_add(others),
        not_judged[1],
        not_judged[0],
    );
    println!(
        "  definition at {} uses of variables, type variables and packages: {} proofs of the variable itself, {} likely places",
        locals.asked,
        locals.own,
        locals.likely.len()
    );
    if by_lombok {
        println!(
            "  definition at {} uses of what Lombok added: {} likely answers, {} complete; {} of them of a field's accessor, {:.2} % lead to the field; {} uses bound otherwise without Lombok, where no proof of either is right; of {} uses of a constructor it added, {} proved, to its class",
            generated.asked,
            generated.likely,
            generated.complete,
            generated.accessors,
            percent(generated.to_their_field, generated.accessors),
            oracle.without.len(),
            oracle.generated_constructors.len(),
            definitions.generated_constructors.len()
        );
        let ([sets, sets_led], [ends, ends_led]) = (generated.sets, generated.ends);
        println!(
            "  definition at {sets} of these that set a field of a builder: {:.2} % lead to the field, and {:.2} % of them are listed there; at {ends} that start or end a builder's chain: {:.2} % lead to the class; {} of both lead elsewhere",
            percent(sets_led, sets),
            percent(calls.sets[1], calls.sets[0]),
            percent(ends_led, ends),
            generated.built_wrong.len()
        );
        println!(
            "  references of the {} fields of these accessors, {} uses of them: {:.2} % listed at their field, {:.2} % in the list sent; {} listed at another; {} more that javac binds to nothing, and {} in files that it did not read; of the {} other possible places {} right",
            calls.fields,
            calls.calls,
            percent(calls.listed, calls.calls),
            percent(calls.sent, calls.calls),
            calls.elsewhere.len(),
            calls.unbound.len(),
            calls.unread,
            calls.own[0],
            calls.own[1]
        );
        println!(
            "  implementations of {} written methods, {} fields whose accessors implement one: {:.2} % listed; {} listed that implement none; {} more in files that javac did not read; {} accessors of no field found",
            implemented.asked,
            implemented.pairs,
            percent(implemented.listed, implemented.pairs),
            implemented.wrong.len(),
            implemented.unread,
            oracle.of_no_field.len()
        );
        let lines = [&implemented.wrong, &implemented.missed, &oracle.of_no_field];
        for line in lines.into_iter().flat_map(|all| all.iter().take(TO_READ)) {
            println!("    {line}");
        }
        for line in calls.elsewhere.iter().take(TO_READ) {
            println!("    ANOTHER FIELD'S: {line}");
        }
        for line in calls.unbound.iter().take(TO_READ) {
            println!("    to be read: {line}");
        }
        for line in &definitions.generated_constructors {
            println!("    {line}");
        }
        for at in &run.generated_constructors {
            println!("    {}: proved in a list of references", oracle.place(*at));
        }
        let mut why: BTreeMap<&str, [usize; 2]> = BTreeMap::new();
        for (at, reason) in &oracle.alone {
            let [uses, proved] = why.entry(reason).or_default();
            add(uses, true);
            add(proved, run.alone.contains(at));
        }
        println!(
            "  definition at {} names that Lombok took away: {} likely answers, {} complete; its class proved by references at {} uses of a constructor it added",
            moved.asked,
            moved.likely,
            moved.complete,
            run.generated_constructors.len()
        );
        println!(
            "  proofs that only the reading with Lombok judges: {}, at {} such uses",
            run.alone.len(),
            oracle.alone.len()
        );
        for (reason, [uses, proved]) in &why {
            println!("    for want of {reason}: {uses} uses, {proved} proved");
        }
        println!(
            "  proofs at uses that javac cannot bind: {}, at {} such uses",
            run.unjudged.len(),
            unbound.asked
        );
        let known: BTreeSet<String> = match known_proofs {
            Some(path) => std::fs::read_to_string(path)
                .map_err(|e| e.to_string())?
                .lines()
                .map(str::to_owned)
                .collect(),
            None => BTreeSet::new(),
        };
        let mut hashes = BTreeSet::new();
        let alone = run.alone.iter().map(|at| {
            let says = oracle.bound.get(at).map(|bound| oracle.says(*bound));
            format!("{}, {}", oracle.place(*at), says.unwrap_or_default())
        });
        new_alone = new_ones(alone.collect(), &known, &mut hashes);
        let unjudged = run.unjudged.iter().map(|(at, to)| {
            let to: Vec<String> = to.iter().map(|to| oracle.place(*to)).collect();
            format!("{}, {}", oracle.place(*at), to.join(" or "))
        });
        new_unjudged = new_ones(unjudged.collect(), &known, &mut hashes);
        println!(
            "  of the two, new since the pins: {} and {}; {} of the ones known are gone",
            new_alone.len(),
            new_unjudged.len(),
            known.difference(&hashes).count()
        );
        for line in &new_alone {
            println!("    to read: {line}");
        }
        for line in drawn(&mut picker, &new_unjudged, TO_READ) {
            println!("    to read, javac cannot bind it: {line}");
        }
        let hashes: Vec<String> = hashes.into_iter().map(|hash| hash + "\n").collect();
        std::fs::write(out.with_extension("known"), hashes.concat()).map_err(|e| e.to_string())?;
    }
    println!(
        "  places the references prove: {} held against javac; not judged: {} javac cannot bind, {} in files it did not read, {} it has no row for",
        run.uncovered.judged,
        run.uncovered.unbound,
        run.uncovered.unread,
        run.uncovered.no_row.len()
    );
    for at in &run.uncovered.no_row {
        println!("    no row: {}", oracle.place(*at));
    }
    for (label, lines) in [
        ("likely, another place", &definitions.likely_wrong),
        (
            "likely, another place than an accessor's field",
            &generated.wrong,
        ),
        (
            "likely, another place than an import's members",
            &imported.wrong,
        ),
        ("a call on a builder, led elsewhere", &generated.built_wrong),
        ("likely, where javac has no declaration", &locals.likely),
        ("WRONG PROOF", &run.wrong_proofs),
        ("FALSE COMPLETE", &run.false_complete),
    ] {
        println!("  {label}: {}", lines.len());
        for line in lines {
            println!("    {line}");
        }
    }
    if plant && !by_lombok {
        let listed = [&run.wrong_proofs, &run.false_complete, &imported.wrong].map(Vec::len);
        if listed != PLANTED {
            return Err(format!(
                "--plant: listed {listed:?} wrong proofs, false `complete` and likely places of an import, not {PLANTED:?}"
            ));
        }
        println!("  --plant: every planted fault is listed");
    }
    // Lombok's files are the largest, and it would take four minutes there.
    let parts = if by_lombok {
        None
    } else {
        Some(parts(checkout, files, plant)?)
    };
    let asked = [
        definitions.asked,
        random.asked,
        often.asked,
        locals.asked,
        generated.asked,
        moved.asked,
        imported.asked,
        // Without Lombok they are a draw of their own, whose size is `uses_unbound` or `UNBOUND`.
        if by_lombok { unbound.asked } else { 0 },
    ]
    .into_iter()
    .fold(0_usize, usize::saturating_add);
    // Two decimals: what the pins say.
    let rounded = |share: f64| (share * 100.0).round() / 100.0;
    let percent = |part, whole| rounded(percent(part, whole));
    let mut figures = serde_json::json!({
        "asked": asked,
        "uses_judged": judged.len(),
        "definitions_proved": percent(definitions.proved, definitions.own),
        "imports_proved": percent(imports_proved, in_imports),
        "definitions_by_layout": percent(definitions.unconfirmed[1], definitions.own),
        "definitions_answered": percent(definitions.answered, definitions.own),
        "likely_wrong": percent(
            sum([definitions.likely_wrong.len(), generated.wrong.len(), imported.wrong.len()]),
            likely
        ),
        "uses_importing_several": imported.asked,
        "importing_several_answered": percent(imported.answered, imported.asked),
        "uses_unbound": oracle.unbound.len(),
        "exact_at_unbound_uses": run.unjudged.len(),
        "likely_not_judged": rounded(not_judged[1]),
        "likely_not_judged_in_static_imports": rounded(not_judged[0]),
        "definitions_complete": percent(definitions.complete, definitions.asked),
        "references_proved": percent(random.proved, random.uses),
        "references_by_layout": percent(random.unconfirmed[1], random.uses),
        "references_complete": percent(random.complete, random.asked),
        "common_methods_proved": percent(often.proved, often.uses),
        "common_methods_another_class": percent(often.first_another, often.first),
        "wrong_proofs": run.wrong_proofs.len(),
        "false_complete": run.false_complete.len(),
    });
    if let (Some(parts), Some(figures)) = (&parts, figures.as_object_mut()) {
        for (name, lines) in [
            ("part_facts_differ", &parts.differ),
            ("part_facts_missing", &parts.refused),
        ] {
            figures.insert(name.to_owned(), lines.len().into());
        }
    }
    if by_lombok && let Some(figures) = figures.as_object_mut() {
        // Each is pinned beside the others, so an oracle whose processor did not run fails on their absence.
        for (name, count) in [
            ("uses_generated", oracle.generated.len()),
            ("uses_otherwise_without_lombok", oracle.without.len()),
            ("uses_judged_with_lombok_only", oracle.alone.len()),
            ("exact_judged_with_lombok_only", run.alone.len()),
            (
                "uses_of_generated_constructors",
                oracle.generated_constructors.len(),
            ),
            (
                "generated_constructors_proved",
                definitions.generated_constructors.len(),
            ),
            (
                "generated_constructors_in_references",
                run.generated_constructors.len(),
            ),
            ("names_taken_away", oracle.moved.len()),
            (
                "definitions_complete_at_generated",
                generated.complete.saturating_add(moved.complete),
            ),
            (
                "exact_not_known",
                new_alone.len().saturating_add(new_unjudged.len()),
            ),
        ] {
            figures.insert(name.to_owned(), count.into());
        }
        let led = percent(generated.to_their_field, generated.accessors);
        figures.insert("accessors_led_to_their_field".to_owned(), led.into());
        figures.insert("uses_of_accessors".to_owned(), generated.accessors.into());
        let listed = percent(calls.listed, calls.calls);
        figures.insert(
            "accessor_uses_listed_at_their_field".to_owned(),
            listed.into(),
        );
        let elsewhere = calls.elsewhere.len();
        figures.insert(
            "accessor_uses_listed_elsewhere".to_owned(),
            elsewhere.into(),
        );
        for (name, [all, right]) in [
            ("builder_calls_led_to_their_field", generated.sets),
            ("builder_calls_led_to_their_class", generated.ends),
            ("builder_calls_listed_at_their_field", calls.sets),
        ] {
            figures.insert(name.to_owned(), percent(right, all).into());
        }
        for (name, count) in [
            ("uses_of_builders_that_set", generated.sets[0]),
            ("uses_of_builders_that_start_or_end", generated.ends[0]),
            ("builder_calls_led_elsewhere", generated.built_wrong.len()),
            ("accessor_uses_listed_unbound", calls.unbound.len()),
            ("accessor_implementations", implemented.pairs),
            ("accessor_implementations_wrong", implemented.wrong.len()),
        ] {
            figures.insert(name.to_owned(), count.into());
        }
        let listed = percent(implemented.listed, implemented.pairs);
        let name = "accessor_implementations_listed";
        figures.insert(name.to_owned(), listed.into());
    }
    std::fs::write(out, format!("{figures:#}\n")).map_err(|e| e.to_string())
}
