//! Component tests of the queries (IDX-10) with Java's resolver (moved here from
//! `jfl-application` by IDX-17's second slice, since they pin its rules): definition, hover,
//! document and workspace symbols over the fixture project `fixtures/java/projects/shop`, served
//! by the view service over the
//! testkit's fakes (a fake tree, a scripted repository, the canned indexer answering with the
//! project's golden summaries, an in-memory store, a fake wall clock). Answers chosen for M1's
//! golden cases are compared with `tests/fixtures/queries/`.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use jfl_application::queries::{
    definition, document_symbols, hover, implementations, references, workspace_symbols,
};
use jfl_application::syntax_indexer::GrammarId;
use jfl_application::{
    Answer, ClockDeadline, CountingClock, Pinned, QueryCache, QueryConfig, QueryError,
    ReferencesQuery, ServiceConfig, SymbolFilter, SymbolQuery, ViewService,
};
use jfl_domain::{
    DeclKind, Envelope, FileUri, Freshness, IncompleteReason, LineIndex, Position,
    PositionEncoding, Reason, TargetStatus, UnixMillis,
};
use jfl_testkit::exec::block_on;
use jfl_testkit::fakes::clock::FakeWallClock;
use jfl_testkit::fakes::hasher::FnvHasher;
use jfl_testkit::fakes::repo_probe::FakeRepoProbe;
use jfl_testkit::fakes::source_tree::FakeSourceTree;
use jfl_testkit::fakes::summary_store::{Backing, MemorySummaryStore};
use jfl_testkit::fakes::syntax_indexer::CannedSyntaxIndexer;
use jfl_testkit::{golden, query_golden};

use jfl_application::NameResolvers;
use jfl_lang_java::JavaResolver;

/// Java's resolver, the set composition wires for Java.
fn resolvers() -> Arc<dyn NameResolvers> {
    Arc::new(JavaResolver::new())
}

#[cfg(test)]
mod given {
    use super::*;

    pub(crate) const PROJECT: &str = "projects/shop";
    pub(crate) const MAIN: &str = "/w/m";
    pub(crate) const SRC: &str = "src/main/java/com/acme";
    pub(crate) const UTF16: PositionEncoding = PositionEncoding::Utf16;

    pub(crate) type Service = ViewService<
        FakeSourceTree,
        FakeRepoProbe,
        CannedSyntaxIndexer,
        MemorySummaryStore,
        FakeWallClock,
        FnvHasher,
    >;

    /// The fixture project at `/w/m`, its files written to the tree and committed.
    pub(crate) struct World {
        pub(crate) tree: FakeSourceTree,
        pub(crate) probe: FakeRepoProbe,
        pub(crate) indexer: CannedSyntaxIndexer,
        pub(crate) files: Vec<(String, Vec<u8>)>,
    }

    pub(crate) fn uri(path: &str) -> FileUri {
        FileUri::from_path(path).unwrap()
    }

    /// `/w/m/src/main/java/com/acme/<file>`.
    pub(crate) fn source(file: &str) -> String {
        format!("{MAIN}/{SRC}/{file}")
    }

    impl World {
        pub(crate) fn new() -> Self {
            let tree = FakeSourceTree::new(uri("/w"), 1024);
            let probe = FakeRepoProbe::new();
            let mut files = Vec::new();
            for file in golden::corpus(PROJECT).unwrap() {
                let path = file
                    .path
                    .strip_prefix(&format!("{PROJECT}/"))
                    .unwrap()
                    .to_owned();
                tree.write(&format!("m/{path}"), &file.bytes).unwrap();
                files.push((path, file.bytes));
            }
            let committed: Vec<(&str, &[u8])> = files
                .iter()
                .map(|(p, b)| (p.as_str(), b.as_slice()))
                .collect();
            tree.write("m/.git/HEAD", b"ref: refs/heads/main").unwrap();
            probe.init(&uri(MAIN), &committed).unwrap();
            let grammar = GrammarId {
                name: "tree-sitter-java-orchard",
                version: "0.5.25",
            };
            let indexer = CannedSyntaxIndexer::from_goldens(grammar, "orchard", PROJECT).unwrap();
            Self {
                tree,
                probe,
                indexer,
                files,
            }
        }

        pub(crate) fn service(&self) -> Service {
            self.service_with(ServiceConfig::new("t1"))
        }

        pub(crate) fn service_with(&self, config: ServiceConfig) -> Service {
            let store = MemorySummaryStore::open(
                Backing::new(),
                1 << 30,
                Arc::new(CountingClock::starting_at(1)),
            );
            ViewService::new(
                (
                    self.tree.clone(),
                    self.probe.clone(),
                    self.indexer.clone(),
                    store,
                ),
                FakeWallClock::at(1_800_000_000),
                FnvHasher::default(),
                config,
            )
        }

        /// The text of `src/main/java/com/acme/<file>`.
        pub(crate) fn text(&self, file: &str) -> String {
            let path = format!("{SRC}/{file}");
            let (_, bytes) = self.files.iter().find(|(p, _)| *p == path).unwrap();
            String::from_utf8(bytes.clone()).unwrap()
        }

        /// The UTF-16 position of the `nth` (0-based) occurrence of `needle` in `file`, moved
        /// `skip` bytes into it.
        pub(crate) fn at(&self, file: &str, needle: &str, nth: usize, skip: usize) -> Position {
            let text = self.text(file);
            let offset = text
                .match_indices(needle)
                .nth(nth)
                .unwrap()
                .0
                .checked_add(skip)
                .unwrap();
            let lines = LineIndex::new(&text).unwrap();
            lines
                .position(
                    jfl_domain::ByteOffset::new(u32::try_from(offset).unwrap()),
                    UTF16,
                )
                .unwrap()
        }
    }

    pub(crate) fn ask(service: &mut Service, file: &str) -> Answer {
        block_on(service.request(&uri(&source(file)))).unwrap()
    }

    pub(crate) fn pinned(answer: &Answer) -> Pinned<'_> {
        Pinned {
            answer,
            head: None,
            freshness: Freshness {
                synced_at: Some(UnixMillis(1_800_000_000_000)),
                pending_events: 0,
            },
        }
    }

    /// A clock that never moves: no deadline passes.
    pub(crate) fn still() -> FakeWallClock {
        FakeWallClock::at(1_800_000_000)
    }

    pub(crate) fn def(
        service: &Service,
        answer: &Answer,
        position: Position,
    ) -> Result<Envelope, QueryError> {
        let clock = still();
        let config = QueryConfig::default();
        let deadline = ClockDeadline::new(&clock, config.definition_budget);
        block_on(definition(
            &pinned(answer),
            &service.sources(),
            position,
            UTF16,
            &config,
            &deadline,
            &QueryCache::new(resolvers()),
        ))
    }

    /// The references at `position` of `answer`'s file, with `query`'s options.
    pub(crate) fn refs_with(
        service: &Service,
        answer: &Answer,
        position: Position,
        config: &QueryConfig,
        query: ReferencesQuery,
    ) -> Result<Envelope, QueryError> {
        let clock = still();
        let deadline = ClockDeadline::new(&clock, config.references_budget);
        block_on(references(
            &pinned(answer),
            &service.sources(),
            ReferencesQuery { position, ..query },
            UTF16,
            config,
            &deadline,
            &QueryCache::new(resolvers()),
        ))
    }

    /// The references at `position` of `answer`'s file.
    pub(crate) fn refs(
        service: &Service,
        answer: &Answer,
        position: Position,
    ) -> Result<Envelope, QueryError> {
        refs_with(
            service,
            answer,
            position,
            &QueryConfig::default(),
            ReferencesQuery::default(),
        )
    }

    /// The implementations at `position` of `answer`'s file.
    pub(crate) fn impls(
        service: &Service,
        answer: &Answer,
        position: Position,
    ) -> Result<Envelope, QueryError> {
        let clock = still();
        let config = QueryConfig::default();
        let deadline = ClockDeadline::new(&clock, config.references_budget);
        block_on(implementations(
            &pinned(answer),
            &service.sources(),
            position,
            UTF16,
            &config,
            &deadline,
            &QueryCache::new(resolvers()),
        ))
    }

    /// The `(file name, line)` of every location of `envelope`, exact and possible.
    pub(crate) fn all_places(envelope: &Envelope) -> Vec<(String, u32)> {
        let mut out = places(envelope.exact());
        out.extend(possible_places(envelope));
        out.sort();
        out
    }

    /// Checks the references `envelope`, asked at `position` of `file`, against the golden `name`.
    pub(crate) fn golden_refs(name: &str, file: &str, position: Position, envelope: &Envelope) {
        let text = query_golden::references(envelope, &uri(&source(file)), position).unwrap();
        query_golden::check(&goldens(), name, &text).unwrap();
    }

    /// The `(file name, line)` of each location, 0-based lines.
    pub(crate) fn places(locations: &[jfl_domain::Location]) -> Vec<(String, u32)> {
        locations
            .iter()
            .map(|l| {
                let name = l.uri.path().rsplit('/').next().unwrap().to_owned();
                (name, l.range.start().line())
            })
            .collect()
    }

    /// The one candidate the scope rules bound, as `admit` lets it through: no target, no exact
    /// hit, one `possible` hit with the scope rules' reason, and `TargetUnresolved`.
    pub(crate) fn candidate(envelope: &Envelope) -> Option<(String, u32)> {
        let gated = envelope.target().is_none()
            && envelope.exact().is_empty()
            && envelope
                .incomplete_because()
                .contains(&IncompleteReason::TargetUnresolved)
            && envelope.possible().iter().all(|p| {
                p.why.to_string()
                    == "matched by name (bound by scope rules read from syntax, not proved)"
            });
        match (gated, possible_places(envelope).as_slice()) {
            (true, [one]) => Some(one.clone()),
            _ => None,
        }
    }

    pub(crate) fn possible_places(envelope: &Envelope) -> Vec<(String, u32)> {
        let locations: Vec<jfl_domain::Location> = envelope
            .possible()
            .iter()
            .map(|p| p.location.clone())
            .collect();
        places(&locations)
    }

    pub(crate) fn target(envelope: &Envelope) -> Option<(String, TargetStatus)> {
        envelope.target().map(|t| (t.symbol.to_string(), t.status))
    }

    pub(crate) fn goldens() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/queries")
    }

    /// Checks `envelope`, asked at `position` of `file`, against the golden `name`.
    pub(crate) fn golden_def(name: &str, file: &str, position: Position, envelope: &Envelope) {
        let text = query_golden::definition(envelope, &uri(&source(file)), position).unwrap();
        query_golden::check(&goldens(), name, &text).unwrap();
    }
}

use given::*;

#[test]
fn should_offer_the_static_method_as_the_only_candidate_when_its_receiver_is_an_imported_type() {
    // given: `Billing.standard()`; the scope rules bind it, and `admit` keeps it `possible`
    let world = World::new();
    let mut service = world.service();
    let answer = ask(&mut service, "shop/Shop.java");
    let at = world.at("shop/Shop.java", "standard", 0, 2);
    // when
    let envelope = def(&service, &answer, at).unwrap();
    // then
    assert_eq!(candidate(&envelope), Some(("Billing.java".to_owned(), 32)));
    assert!(!envelope.complete());
    golden_def("def.static-call", "shop/Shop.java", at, &envelope);
}

#[test]
fn should_answer_the_declaration_itself_when_the_cursor_is_on_its_name() {
    // given
    let world = World::new();
    let mut service = world.service();
    let answer = ask(&mut service, "billing/Billing.java");
    let at = world.at("billing/Billing.java", "standard()", 0, 0);
    // when
    let envelope = def(&service, &answer, at).unwrap();
    // then
    assert_eq!(target(&envelope).map(|t| t.1), Some(TargetStatus::Exact));
    assert_eq!(places(envelope.exact()), [("Billing.java".to_owned(), 32)]);
    assert!(envelope.complete());
}

#[test]
fn should_list_every_overload_of_the_owner_and_no_other_type_s_when_the_overload_is_not_proved() {
    // given: Billing declares three `charge`; Cart declares one of the same name
    let world = World::new();
    let mut service = world.service();
    let answer = ask(&mut service, "billing/Billing.java");
    let at = world.at("billing/Billing.java", "charge(amount)", 0, 1);
    // when
    let envelope = def(&service, &answer, at).unwrap();
    // then
    assert_eq!(envelope.target(), None);
    assert!(envelope.exact().is_empty());
    assert_eq!(
        possible_places(&envelope),
        [
            ("Billing.java".to_owned(), 11),
            ("Billing.java".to_owned(), 18),
            ("Billing.java".to_owned(), 23),
        ]
    );
    assert!(
        envelope
            .possible()
            .iter()
            .all(|p| p.why.reason() == Reason::OverloadNotProved)
    );
    assert_eq!(
        envelope.incomplete_because(),
        [IncompleteReason::TargetUnresolved]
    );
    golden_def(
        "def.bounded-ambiguity",
        "billing/Billing.java",
        at,
        &envelope,
    );
}

#[test]
fn should_list_inherited_overloads_and_never_another_type_s_when_a_subclass_calls_one() {
    // given: PremiumBilling extends Billing (a same-package type, so not proved: H6); Cart's
    // `charge` is another type's member
    let world = World::new();
    let mut service = world.service();
    let answer = ask(&mut service, "billing/PremiumBilling.java");
    let at = world.at("billing/PremiumBilling.java", "charge(amount)", 0, 1);
    // when
    let envelope = def(&service, &answer, at).unwrap();
    // then
    let places = possible_places(&envelope);
    assert_eq!(
        places,
        [
            ("Billing.java".to_owned(), 11),
            ("Billing.java".to_owned(), 18),
            ("Billing.java".to_owned(), 23),
            ("PremiumBilling.java".to_owned(), 7),
        ]
    );
    assert!(!places.iter().any(|(file, _)| file == "Cart.java"));
    assert_eq!(envelope.target(), None);
    assert_eq!(
        envelope.incomplete_because(),
        [IncompleteReason::TargetUnresolved]
    );
}

#[test]
fn should_offer_one_candidate_when_one_overload_fits_or_the_member_is_inherited_through_an_import()
{
    // given: Discount (com.acme.shop) extends Billing through a single-type import
    let world = World::new();
    let mut service = world.service();
    let billing = ask(&mut service, "billing/Billing.java");
    let discount = ask(&mut service, "shop/Discount.java");
    let log = world.at("billing/Billing.java", "log(amount)", 0, 1);
    let inherited = world.at("shop/Discount.java", "standard()", 0, 1);
    let field = world.at("billing/Billing.java", "return RETRIES", 0, 8);
    // when
    let found = [
        def(&service, &billing, log).unwrap(),
        def(&service, &discount, inherited).unwrap(),
        def(&service, &billing, field).unwrap(),
    ];
    // then: the scope rules' one candidate each (javac binds the same), never `exact`
    let candidates: Vec<_> = found.iter().map(candidate).collect();
    assert_eq!(
        candidates,
        [
            Some(("Billing.java".to_owned(), 40)),
            Some(("Billing.java".to_owned(), 32)),
            Some(("Billing.java".to_owned(), 6)),
        ]
    );
    golden_def(
        "def.inherited-method",
        "shop/Discount.java",
        inherited,
        &found[1],
    );
}

#[test]
fn should_keep_a_same_package_supertype_s_member_possible_when_it_is_inherited() {
    // given: PremiumBilling extends Billing, found only by the same-package step (H6)
    let world = World::new();
    let mut service = world.service();
    let premium = ask(&mut service, "billing/PremiumBilling.java");
    let retries = world.at("billing/PremiumBilling.java", "retries()", 0, 1);
    // when
    let envelope = def(&service, &premium, retries).unwrap();
    // then: javac's `Billing#retries()` is the candidate, not proved
    assert!(envelope.exact().is_empty());
    assert_eq!(
        possible_places(&envelope),
        [("Billing.java".to_owned(), 36)]
    );
    assert_eq!(
        envelope.incomplete_because(),
        [IncompleteReason::TargetUnresolved]
    );
    golden_def(
        "def.same-package-supertype",
        "billing/PremiumBilling.java",
        retries,
        &envelope,
    );
}

#[test]
fn should_offer_the_bound_declaration_as_the_only_candidate_when_imports_and_receivers_name_it() {
    // given
    let world = World::new();
    let mut service = world.service();
    let shop = ask(&mut service, "shop/Shop.java");
    let checkout = ask(&mut service, "shop/Checkout.java");
    let cases = [
        (
            &shop,
            world.at("shop/Shop.java", "Billing billing", 0, 1),
            ("Billing.java", 5),
        ),
        (
            &shop,
            world.at("shop/Shop.java", "Receipt checkout", 0, 1),
            ("Receipt.java", 5),
        ),
        (
            &checkout,
            world.at("shop/Checkout.java", "standard()", 0, 1),
            ("Billing.java", 32),
        ),
        (
            &shop,
            world.at("shop/Shop.java", "this.audit", 0, 6),
            ("Shop.java", 22),
        ),
    ];
    for (answer, at, (file, line)) in cases {
        // when
        let envelope = def(&service, answer, at).unwrap();
        // then
        assert_eq!(
            candidate(&envelope),
            Some((file.to_owned(), line)),
            "{file}"
        );
    }
}

#[test]
fn should_keep_an_on_demand_type_possible_when_nothing_else_names_it() {
    // given: Money comes through `import com.acme.money.*`. It may be shadowed by a type of Shop's own
    // package that the view does not hold (a pending file, generated sources), until the project model (PROJ).
    let world = World::new();
    let mut service = world.service();
    let shop = ask(&mut service, "shop/Shop.java");
    let at = world.at("shop/Shop.java", "Money amount", 0, 1);
    // when
    let envelope = def(&service, &shop, at).unwrap();
    // then
    assert_eq!(envelope.target(), None);
    assert!(envelope.exact().is_empty());
    assert_eq!(possible_places(&envelope).len(), 1);
    assert_eq!(possible_places(&envelope)[0].0, "Money.java");
    assert!(envelope.possible()[0].why.to_string().contains("on-demand"));
    assert!(!envelope.complete());
}

#[test]
fn should_offer_a_type_of_the_package_when_it_is_declared_in_the_file_s_directory() {
    // given: Cart is beside Shop, and Receipt beside Billing, which creates it. The scope rules bind both, and
    // the canned syntax proves nothing.
    let world = World::new();
    let mut service = world.service();
    let shop = ask(&mut service, "shop/Shop.java");
    let billing = ask(&mut service, "billing/Billing.java");
    let cart = world.at("shop/Shop.java", "Cart cart", 0, 1);
    let receipt = world.at("billing/Billing.java", "new Receipt", 0, 5);
    // when
    let cart = def(&service, &shop, cart).unwrap();
    let receipt = def(&service, &billing, receipt).unwrap();
    // then
    assert_eq!(candidate(&cart).unwrap().0, "Cart.java");
    assert_eq!(candidate(&receipt).unwrap().0, "Receipt.java");
}

#[test]
fn should_offer_the_constructor_of_that_arity_when_a_type_is_created() {
    // given
    let world = World::new();
    let mut service = world.service();
    let cart = ask(&mut service, "shop/Cart.java");
    let money = ask(&mut service, "money/Money.java");
    let cases = [
        (&cart, world.at("shop/Cart.java", "new Money", 0, 5)),
        (&money, world.at("money/Money.java", "this(units", 0, 1)),
    ];
    for (answer, at) in cases {
        // when
        let envelope = def(&service, answer, at).unwrap();
        // then: `Money(long)`
        assert_eq!(candidate(&envelope), Some(("Money.java".to_owned(), 7)));
    }
}

#[test]
fn should_offer_only_the_constructors_the_arity_leaves_when_a_bound_type_is_created() {
    // given: `Tally` and `AnonBase`, each beside the file that creates it; one of `Tally`'s constructors takes
    // one argument, and all three of `AnonBase`'s do
    let world = World::new();
    let mut service = world.service();
    let clerk = ask(&mut service, "refs/Clerk.java");
    let nested = ask(&mut service, "probe2/AnonNested.java");
    let one = world.at("refs/Clerk.java", "new Tally(1)", 0, 5);
    let three = world.at("probe2/AnonNested.java", "new AnonBase(xs", 0, 5);
    // when
    let constructor = def(&service, &clerk, one).unwrap();
    let constructors = def(&service, &nested, three).unwrap();
    // then: both likely and neither proved
    assert_eq!(
        possible_places(&constructor),
        [("Tally.java".to_owned(), 10)]
    );
    assert_eq!(
        possible_places(&constructors),
        [4, 6, 8].map(|line| ("AnonBase.java".to_owned(), line))
    );
    for envelope in [&constructor, &constructors] {
        assert!(envelope.exact().is_empty() && !envelope.complete());
        assert_eq!(envelope.likely_definition(), envelope.possible());
    }
}

#[test]
fn should_list_the_subtypes_when_an_unproved_creation_is_asked_for_implementations() {
    // given: `new Tally(1)`, whose candidate is a constructor
    let world = World::new();
    let mut service = world.service();
    let clerk = ask(&mut service, "refs/Clerk.java");
    let at = world.at("refs/Clerk.java", "new Tally(1)", 0, 5);
    // when
    let envelope = impls(&service, &clerk, at).unwrap();
    // then: `Audit` and `Spot`, which extend `Tally`
    assert!(envelope.exact().is_empty() && !envelope.complete());
    assert_eq!(
        possible_places(&envelope),
        [("Audit.java".to_owned(), 3), ("Audit.java".to_owned(), 10)]
    );
}

#[test]
fn should_say_why_when_a_definition_finds_nothing() {
    // given: `List` is a library type; Ledger's `add` comes from ArrayList, outside the index
    let world = World::new();
    let mut service = world.service();
    let shop = ask(&mut service, "shop/Shop.java");
    let ledger = ask(&mut service, "shop/Ledger.java");
    let list = world.at("shop/Shop.java", "List<Receipt>", 0, 1);
    let add = world.at("shop/Ledger.java", "add(amount)", 0, 1);
    // when
    let outside = def(&service, &shop, list).unwrap();
    let unresolved = def(&service, &ledger, add).unwrap();
    // then
    for envelope in [&outside, &unresolved] {
        assert!(envelope.exact().is_empty() && envelope.possible().is_empty());
        assert!(!envelope.complete());
    }
    assert_eq!(
        outside.incomplete_because(),
        [IncompleteReason::TargetNotIndexed]
    );
    let import = def(&service, &shop, world.at("shop/Shop.java", "List;", 0, 1)).unwrap();
    assert_eq!(
        import.incomplete_because(),
        [IncompleteReason::TargetNotIndexed]
    );
    assert_eq!(
        unresolved.incomplete_because(),
        [IncompleteReason::TargetUnresolved]
    );
    golden_def("def.outside-index", "shop/Shop.java", list, &outside);
    golden_def(
        "def.inherited-from-library",
        "shop/Ledger.java",
        add,
        &unresolved,
    );
}

#[test]
fn should_never_claim_exact_when_a_supertype_outside_the_index_may_shadow_the_name() {
    // given: Ledger extends ArrayList, which may declare a member type `Money` or more `sum`s
    let world = World::new();
    let mut service = world.service();
    let ledger = ask(&mut service, "shop/Ledger.java");
    let money = world.at("shop/Ledger.java", "Money sum", 0, 1);
    let sum = world.at("shop/Ledger.java", "sum();", 0, 1);
    // when
    let shadowed = def(&service, &ledger, money).unwrap();
    let overloads = def(&service, &ledger, sum).unwrap();
    // then
    assert!(shadowed.exact().is_empty());
    assert_eq!(possible_places(&shadowed), [("Money.java".to_owned(), 3)]);
    assert_eq!(
        shadowed.possible()[0].why.reason(),
        Reason::SupertypeNotIndexed
    );
    assert_eq!(
        shadowed.incomplete_because(),
        [IncompleteReason::TargetUnresolved]
    );
    assert!(overloads.exact().is_empty());
    assert_eq!(possible_places(&overloads), [("Ledger.java".to_owned(), 7)]);
    assert_eq!(overloads.target(), None);
    assert!(!overloads.complete());
    golden_def(
        "def.supertype-not-indexed",
        "shop/Ledger.java",
        money,
        &shadowed,
    );
}

#[test]
fn should_never_claim_exact_when_the_site_is_inside_an_anonymous_class() {
    // given: `size()` inside `new Runnable() { … }`, whose supertype is outside the index
    let world = World::new();
    let mut service = world.service();
    let shop = ask(&mut service, "shop/Shop.java");
    let at = world.at("shop/Shop.java", "    size();", 0, 5);
    // when
    let envelope = def(&service, &shop, at).unwrap();
    // then
    assert!(envelope.exact().is_empty());
    assert_eq!(possible_places(&envelope), [("Shop.java".to_owned(), 26)]);
    assert_eq!(
        envelope.possible()[0].why.reason(),
        Reason::SupertypeNotIndexed
    );
    assert!(!envelope.complete());
    golden_def("def.anonymous-class", "shop/Shop.java", at, &envelope);
}

#[test]
fn should_list_candidates_by_name_and_arity_when_the_receiver_type_is_unknown() {
    // given: `billing.charge(…)`, a field receiver whose type syntax does not prove
    let world = World::new();
    let mut service = world.service();
    let shop = ask(&mut service, "shop/Shop.java");
    let at = world.at("shop/Shop.java", "charge(cart", 0, 1);
    // when
    let envelope = def(&service, &shop, at).unwrap();
    // then
    assert_eq!(envelope.target(), None);
    assert_eq!(
        possible_places(&envelope),
        [
            ("Billing.java".to_owned(), 11),
            ("Billing.java".to_owned(), 23),
            ("Cart.java".to_owned(), 14),
        ]
    );
    assert!(
        envelope
            .possible()
            .iter()
            .all(|p| p.why.reason() == Reason::ReceiverTypeUnknown)
    );
    assert_eq!(
        envelope.incomplete_because(),
        [IncompleteReason::TargetUnresolved]
    );
    golden_def("def.receiver-unknown", "shop/Shop.java", at, &envelope);
}

#[test]
fn should_read_a_receiver_as_the_field_when_a_field_obscures_a_type_of_its_name() {
    // given: `Billing Billing` in Obscure; `Billing.charge(…)` calls the field's method (JLS 6.4.2)
    let world = World::new();
    let mut service = world.service();
    let obscure = ask(&mut service, "shop/Obscure.java");
    let call = world.at("shop/Obscure.java", "charge(amount)", 0, 1);
    let created = world.at("shop/Obscure.java", "new Billing", 0, 5);
    // when
    let envelope = def(&service, &obscure, call).unwrap();
    let constructor = def(&service, &obscure, created).unwrap();
    // then
    assert_eq!(envelope.target(), None);
    assert!(
        envelope
            .possible()
            .iter()
            .all(|p| p.why.reason() == Reason::ReceiverTypeUnknown)
    );
    assert!(!envelope.complete());
    assert_eq!(
        candidate(&constructor),
        Some(("Billing.java".to_owned(), 5))
    );
}

#[test]
fn should_answer_unresolved_when_the_name_is_a_type_variable() {
    // given
    let world = World::new();
    let mut service = world.service();
    let cart = ask(&mut service, "shop/Cart.java");
    let at = world.at("shop/Cart.java", "T first", 0, 0);
    // when
    let envelope = def(&service, &cart, at).unwrap();
    // then
    assert!(envelope.exact().is_empty() && envelope.possible().is_empty());
    assert_eq!(
        envelope.incomplete_because(),
        [IncompleteReason::TargetUnresolved]
    );
}

#[test]
fn should_refuse_when_no_name_is_at_the_position_or_it_is_past_the_end() {
    // given
    let world = World::new();
    let mut service = world.service();
    let shop = ask(&mut service, "shop/Shop.java");
    let keyword = world.at("shop/Shop.java", "return receipt", 0, 1);
    // when
    let none = def(&service, &shop, keyword);
    let past = def(&service, &shop, Position::new(4000, 0));
    // then
    assert_eq!(none, Err(QueryError::NoSymbol));
    assert!(matches!(past, Err(QueryError::Position(_))));
}

#[test]
fn should_answer_incomplete_with_deadline_when_the_clock_passes_it() {
    // given: clocks that move past each deadline (300 ms for definition, 2 s for symbols) within
    // a few readings
    let world = World::new();
    let mut service = world.service();
    let shop = ask(&mut service, "shop/Shop.java");
    let at = world.at("shop/Shop.java", "standard", 0, 2);
    let clock = FakeWallClock::stepping(1_800_000_000, Duration::from_millis(400));
    let slow = FakeWallClock::stepping(1_800_000_000, Duration::from_secs(3));
    let config = QueryConfig::default();
    // when
    let envelope = block_on(definition(
        &pinned(&shop),
        &service.sources(),
        at,
        UTF16,
        &config,
        &ClockDeadline::new(&clock, config.definition_budget),
        &QueryCache::new(resolvers()),
    ))
    .unwrap();
    let symbols = block_on(workspace_symbols(
        &pinned(&shop),
        &service.sources(),
        SymbolQuery {
            text: "Billing",
            filter: None,
            limit: None,
        },
        UTF16,
        &config,
        &ClockDeadline::new(&slow, config.symbols_budget),
        &QueryCache::new(resolvers()),
    ));
    // then
    assert!(!envelope.complete());
    assert!(
        envelope
            .incomplete_because()
            .contains(&IncompleteReason::Deadline)
    );
    assert!(!symbols.completeness.is_complete());
    assert!(
        symbols
            .completeness
            .reasons()
            .contains(&IncompleteReason::Deadline)
    );
    golden_def("def.deadline", "shop/Shop.java", at, &envelope);
}

#[test]
fn should_answer_partly_indexed_when_the_view_defers_files_at_its_open() {
    // given: a view opened with only the request's directory read
    let world = World::new();
    let mut config = ServiceConfig::new("t1");
    config.open_whole = 1;
    let mut service = world.service_with(config);
    let shop = ask(&mut service, "shop/Shop.java");
    let at = world.at("shop/Shop.java", "standard", 0, 2);
    // when
    let envelope = def(&service, &shop, at).unwrap();
    // then
    assert!(!envelope.complete());
    assert!(
        envelope
            .incomplete_because()
            .iter()
            .any(|r| matches!(r, IncompleteReason::ModulePartlyIndexed { .. }))
    );
}

#[test]
fn should_answer_not_watched_when_the_filesystem_cannot_be_watched() {
    // given
    let world = World::new();
    world
        .tree
        .set_filesystem(jfl_application::source_tree::FsKind::Network);
    let mut service = world.service();
    let shop = ask(&mut service, "shop/Shop.java");
    let at = world.at("shop/Shop.java", "standard", 0, 2);
    // when
    let envelope = def(&service, &shop, at).unwrap();
    // then
    assert_eq!(candidate(&envelope), Some(("Billing.java".to_owned(), 32)));
    assert!(
        envelope
            .incomplete_because()
            .contains(&IncompleteReason::NotWatched)
    );
}

#[test]
fn should_leave_out_a_file_and_say_so_when_it_changed_after_the_pin() {
    // given: Billing.java is rewritten after the request pinned its generation
    let world = World::new();
    let mut service = world.service();
    let shop = ask(&mut service, "shop/Shop.java");
    let at = world.at("shop/Shop.java", "standard", 0, 2);
    let changed = format!("// moved\n{}", world.text("billing/Billing.java"));
    world
        .tree
        .write(&format!("m/{SRC}/billing/Billing.java"), changed.as_bytes())
        .unwrap();
    // when
    let envelope = def(&service, &shop, at).unwrap();
    // then
    assert!(envelope.exact().is_empty());
    assert!(
        envelope
            .incomplete_because()
            .contains(&IncompleteReason::ModuleStale {
                module: jfl_domain::ModuleName::worktree(),
                stale: 1,
            })
    );
}

#[test]
fn should_say_exact_likely_or_unresolved_when_a_name_is_hovered() {
    // given
    let world = World::new();
    let mut service = world.service();
    let shop = ask(&mut service, "shop/Shop.java");
    let billing = ask(&mut service, "billing/Billing.java");
    let clock = still();
    let config = QueryConfig::default();
    let deadline = ClockDeadline::new(&clock, config.definition_budget);
    let cache = QueryCache::new(resolvers());
    let run = |answer, at| {
        block_on(hover(
            &pinned(answer),
            &service.sources(),
            at,
            UTF16,
            &config,
            &deadline,
            &cache,
        ))
        .unwrap()
    };
    // when
    let declared = run(
        &billing,
        world.at("billing/Billing.java", "standard()", 0, 2),
    );
    let used = run(&shop, world.at("shop/Shop.java", "standard", 0, 2));
    let by_name = run(&shop, world.at("shop/Shop.java", "charge(cart", 0, 1));
    let outside = run(&shop, world.at("shop/Shop.java", "List<Receipt>", 0, 1));
    // then
    assert_eq!(declared.status_line(), "exact");
    assert_eq!(declared.declarations.len(), 1);
    assert_eq!(
        declared.declarations[0].signature,
        "public static Billing standard()"
    );
    assert_eq!(
        declared.declarations[0].documentation.as_deref(),
        Some("The billing every shop starts with.")
    );
    assert_eq!(declared.module.as_str(), ":");
    assert!(declared.range.is_some());
    assert_eq!(
        used.status_line(),
        "likely, not proved: matched by name (bound by scope rules read from syntax, not proved)"
    );
    assert!(used.declarations.is_empty());
    assert_eq!(
        used.unresolved().as_deref(),
        Some("target not resolved from syntax")
    );
    // what else is missing is said after it, but not again that nothing is proved
    let answered = &used.envelope;
    let pending = jfl_application::queries::Hover {
        envelope: Envelope::new(jfl_domain::EnvelopeParts {
            view: answered.view().clone(),
            target: None,
            exact: Vec::new(),
            possible: answered.possible().to_vec(),
            completeness: shop
                .completeness
                .clone()
                .and(IncompleteReason::TargetUnresolved),
            freshness: Freshness {
                pending_events: 1,
                ..answered.freshness()
            },
            position_encoding: UTF16,
        }),
        ..used.clone()
    };
    let line = pending.status_line();
    assert!(
        line.starts_with("likely, not proved: ")
            && line.ends_with(&format!(
                " (incomplete: {})",
                IncompleteReason::PendingChanges { events: 1 }
            )),
        "{line}"
    );
    // a call on a field: its candidates only share the name
    assert_eq!(
        by_name.status_line(),
        "unresolved: target not resolved from syntax"
    );
    assert_eq!(
        outside.status_line(),
        "unresolved: target declared outside the indexed sources"
    );
    assert!(outside.declarations.is_empty());
}

#[test]
fn should_list_a_document_s_declarations_when_asked_for_its_symbols() {
    // given
    let world = World::new();
    let mut service = world.service();
    let shop = ask(&mut service, "shop/Shop.java");
    // when
    let symbols = block_on(document_symbols(&pinned(&shop), &service.sources(), UTF16)).unwrap();
    // then
    let names: Vec<(&str, Option<usize>)> = symbols
        .symbols
        .iter()
        .map(|s| (s.name.as_str(), s.parent))
        .collect();
    assert_eq!(
        names,
        [
            ("Shop", None),
            ("billing", Some(0)),
            ("receipts", Some(0)),
            ("checkout", Some(0)),
            ("audit", Some(0)),
            ("size", Some(0)),
            ("task", Some(0)),
            ("Counter", Some(0)),
            ("count", Some(7)),
            ("bump", Some(7)),
        ]
    );
    assert_eq!(symbols.symbols[0].selection.start(), Position::new(9, 13));
    assert!(symbols.completeness.is_complete());
}

#[test]
fn should_rank_and_cap_workspace_symbols_when_a_query_matches_several() {
    // given
    let world = World::new();
    let mut service = world.service();
    let shop = ask(&mut service, "shop/Shop.java");
    let clock = still();
    let config = QueryConfig::default();
    let deadline = ClockDeadline::new(&clock, config.symbols_budget);
    let cache = QueryCache::new(resolvers());
    let run = |text, filter, limit| {
        block_on(workspace_symbols(
            &pinned(&shop),
            &service.sources(),
            SymbolQuery {
                text,
                filter,
                limit,
            },
            UTF16,
            &config,
            &deadline,
            &cache,
        ))
    };
    // when
    let all = run("Billing", None, None);
    let types = run("Billing", Some(SymbolFilter::Type), None);
    let capped = run("Billing", None, Some(1));
    let humps = run("PB", None, None);
    // then
    let names = |s: &jfl_application::Symbols| -> Vec<(String, DeclKind)> {
        s.symbols.iter().map(|w| (w.name.clone(), w.kind)).collect()
    };
    assert_eq!(
        names(&all),
        [
            ("Billing".to_owned(), DeclKind::Class),
            ("Billing".to_owned(), DeclKind::Field),
            ("billing".to_owned(), DeclKind::Field),
            ("PremiumBilling".to_owned(), DeclKind::Class),
        ]
    );
    assert!(all.completeness.is_complete());
    assert_eq!(
        names(&types),
        [
            ("Billing".to_owned(), DeclKind::Class),
            ("PremiumBilling".to_owned(), DeclKind::Class),
        ]
    );
    assert_eq!(names(&capped), [("Billing".to_owned(), DeclKind::Class)]);
    assert_eq!(
        capped.completeness.reasons(),
        [IncompleteReason::ResultsCapped { limit: 1 }]
    );
    assert_eq!(
        names(&humps),
        [("PremiumBilling".to_owned(), DeclKind::Class)]
    );
    query_golden::check(
        &goldens(),
        "sym.billing",
        &query_golden::symbols(&all).unwrap(),
    )
    .unwrap();
    query_golden::check(
        &goldens(),
        "sym.billing-capped",
        &query_golden::symbols(&capped).unwrap(),
    )
    .unwrap();
}

#[test]
fn should_build_the_name_tables_once_when_a_generation_is_queried_again() {
    // given
    let world = World::new();
    let mut service = world.service();
    let shop = ask(&mut service, "shop/Shop.java");
    let at = world.at("shop/Shop.java", "standard", 0, 2);
    let clock = still();
    let config = QueryConfig::default();
    let deadline = ClockDeadline::new(&clock, config.definition_budget);
    let cache = QueryCache::new(resolvers());
    let run = |service: &Service, answer: &Answer| {
        block_on(definition(
            &pinned(answer),
            &service.sources(),
            at,
            UTF16,
            &config,
            &deadline,
            &cache,
        ))
        .unwrap()
    };
    // when
    let first = run(&service, &shop);
    let again = run(&service, &shop);
    service.finish(shop.id).unwrap();
    world
        .tree
        .write(
            &format!("m/{SRC}/shop/Extra.java"),
            b"package com.acme.shop;\n",
        )
        .unwrap();
    let after = ask(&mut service, "shop/Shop.java");
    let _ = run(&service, &after);
    // then
    assert_eq!(first, again);
    assert_eq!(cache.builds(), 2);
    assert!(after.generation.generation > shop.generation.generation);
}

#[test]
fn should_answer_as_a_fresh_cache_when_the_tables_are_made_from_the_previous_generation() {
    // given: a cache kept across generations, and the edits a view sees: a file copied in (a
    // second `Billing`), one deleted, one rewritten with another's text, the deleted one back
    let world = World::new();
    let mut service = world.service();
    let bytes = |file: &str| {
        let path = format!("{SRC}/{file}");
        world
            .files
            .iter()
            .find(|(p, _)| *p == path)
            .unwrap()
            .1
            .clone()
    };
    let edits: [(&str, Option<Vec<u8>>); 4] = [
        ("shop/Billing.java", Some(bytes("billing/Billing.java"))),
        ("money/Money.java", None),
        ("refs/Note.java", Some(bytes("refs/Kind.java"))),
        ("money/Money.java", Some(bytes("money/Money.java"))),
    ];
    let sites = [
        world.at("shop/Shop.java", "Billing.standard", 0, 0),
        world.at("shop/Shop.java", "standard", 0, 2),
        world.at("shop/Shop.java", "charge", 0, 1),
        world.at("shop/Shop.java", "audit(receipt)", 0, 1),
        world.at("shop/Shop.java", "size();", 0, 1),
        world.at("shop/Shop.java", "Money amount", 0, 1),
        world.at("shop/Shop.java", "count++", 0, 1),
    ];
    let declarations = [
        world.at("shop/Shop.java", "int size", 0, 5),
        world.at("shop/Shop.java", "Receipt checkout", 0, 9),
    ];
    let clock = still();
    let config = QueryConfig::default();
    let kept = QueryCache::new(resolvers());
    let answers = |service: &Service, answer: &Answer, cache: &QueryCache| {
        let deadline = ClockDeadline::new(&clock, config.symbols_budget);
        let mut out = Vec::new();
        for at in sites.iter().chain(&declarations) {
            out.push(format!(
                "{:?}",
                block_on(definition(
                    &pinned(answer),
                    &service.sources(),
                    *at,
                    UTF16,
                    &config,
                    &deadline,
                    cache,
                ))
            ));
        }
        for at in declarations {
            out.push(format!(
                "{:?}",
                block_on(references(
                    &pinned(answer),
                    &service.sources(),
                    ReferencesQuery {
                        position: at,
                        ..ReferencesQuery::default()
                    },
                    UTF16,
                    &config,
                    &deadline,
                    cache,
                ))
            ));
        }
        for text in ["", "B", "Rec", "Shop", "Money", "NPE"] {
            out.push(format!(
                "{:?}",
                block_on(workspace_symbols(
                    &pinned(answer),
                    &service.sources(),
                    SymbolQuery {
                        text,
                        filter: None,
                        limit: None,
                    },
                    UTF16,
                    &config,
                    &deadline,
                    cache,
                ))
            ));
        }
        out
    };
    let first = ask(&mut service, "shop/Shop.java");
    let _ = answers(&service, &first, &kept);
    service.finish(first.id).unwrap();
    for (file, edit) in edits {
        // when
        let path = format!("m/{SRC}/{file}");
        match edit {
            Some(bytes) => world.tree.write(&path, &bytes).unwrap(),
            None => world.tree.remove(&path).unwrap(),
        }
        let after = ask(&mut service, "shop/Shop.java");
        let updated = answers(&service, &after, &kept);
        let fresh = answers(&service, &after, &QueryCache::new(resolvers()));
        service.finish(after.id).unwrap();
        // then
        assert_eq!(updated, fresh, "after {file}");
    }
    assert_eq!(kept.builds(), 5);
    assert_eq!(kept.updates(), 4);
}

#[test]
fn should_not_call_a_symbol_search_capped_when_only_a_deleted_file_had_more() {
    // given: `Painter` and `Painter2`, and tables made over those of a generation that had both
    let world = World::new();
    let mut service = world.service();
    let clock = still();
    let config = QueryConfig::default();
    let deadline = ClockDeadline::new(&clock, config.symbols_budget);
    let cache = QueryCache::new(resolvers());
    let search = |service: &Service, answer: &Answer| {
        let query = SymbolQuery {
            text: "Painter",
            filter: None,
            limit: Some(1),
        };
        let (pin, sources) = (pinned(answer), service.sources());
        block_on(workspace_symbols(
            &pin, &sources, query, UTF16, &config, &deadline, &cache,
        ))
    };
    let both = ask(&mut service, "shop/Shop.java");
    let capped = search(&service, &both);
    service.finish(both.id).unwrap();
    // when
    let more = format!("m/{SRC}/probe2/Painter2.java");
    world.tree.remove(&more).unwrap();
    let one = ask(&mut service, "shop/Shop.java");
    let whole = search(&service, &one);
    // then
    let limit = IncompleteReason::ResultsCapped { limit: 1 };
    assert_eq!(capped.completeness.reasons(), [limit]);
    assert_eq!(whole.symbols.len(), 1);
    assert!(whole.completeness.is_complete(), "{:?}", whole.completeness);
    assert_eq!(cache.updates(), 1);
}

/// One probe of the reviews (2026-11-19, two rounds): a site, and where javac 21 binds it (read
/// with `javap -c`, `-s` or `-v` from the compiled fixture). The oracle check: `definition` is
/// `exact` only on javac's declaration; until the syntax-tree resolver, a resolved name is never
/// `exact` at all (`queries::admit`).
struct Probe {
    name: &'static str,
    file: &'static str,
    needle: &'static str,
    nth: usize,
    skip: usize,
    javac: &'static str,
    /// javac's declaration when it is in the view (a symbol), else `None`.
    javac_in_view: Option<&'static str>,
}

/// The review's probes and two controls; javac's binding is the oracle: `exact` must name it,
/// and a binding syntax cannot prove is never `exact`.
const PROBES: [Probe; 26] = [
    Probe {
        name: "def.probe.annotation-key",
        file: "probe/Entity.java",
        needle: "name =",
        nth: 1,
        skip: 0,
        javac: "element Column.name() (RuntimeInvisibleAnnotations: Column(name=\"n\"))",
        javac_in_view: None,
    },
    Probe {
        name: "def.probe.pattern-variable",
        file: "probe/Patterns.java",
        needle: "return count;",
        nth: 0,
        skip: 7,
        javac: "the pattern variable (aload_2), not the field",
        javac_in_view: None,
    },
    Probe {
        name: "def.probe.field-beside-patterns",
        file: "probe/Patterns.java",
        needle: "return count;",
        nth: 1,
        skip: 7,
        javac: "getfield Patterns.count",
        javac_in_view: Some("com.acme.probe.Patterns#count"),
    },
    Probe {
        name: "def.probe.case-label",
        file: "probe/Painter.java",
        needle: "RED:",
        nth: 0,
        skip: 0,
        javac: "Color.RED (switch map Painter$1.$SwitchMap$com$acme$probe$Color)",
        javac_in_view: None,
    },
    Probe {
        name: "def.probe.qualified-this",
        file: "probe/Outer.java",
        needle: "close();",
        nth: 0,
        skip: 0,
        javac: "invokevirtual com/acme/probe/Outer.close",
        javac_in_view: Some("com.acme.probe.Outer#close()"),
    },
    Probe {
        name: "def.probe.private-not-inherited",
        file: "probe/Host.java",
        needle: "helper();",
        nth: 0,
        skip: 0,
        javac: "invokevirtual com/acme/probe/Host.helper",
        javac_in_view: None,
    },
    Probe {
        name: "def.probe.interface-static-not-inherited",
        file: "probe/Host2.java",
        needle: "tool();",
        nth: 0,
        skip: 0,
        javac: "invokestatic com/acme/probe/Host2.tool",
        javac_in_view: None,
    },
    Probe {
        name: "def.probe.textual-override",
        file: "probe/SubDates.java",
        needle: "at(u)",
        nth: 0,
        skip: 0,
        javac: "invokevirtual at:(Ljava/util/Date;)V (SuperDates.at)",
        javac_in_view: None,
    },
    Probe {
        name: "def.probe.enum-constant-body",
        file: "probe/Calc.java",
        needle: "return helper();",
        nth: 0,
        skip: 7,
        javac: "invokevirtual helper:()I of Calc$Op$1 (the constant's body)",
        javac_in_view: None,
    },
    Probe {
        name: "def.probe.default-package-qualified",
        file: "probe/UsesEntry.java",
        needle: "Entry<",
        nth: 0,
        skip: 0,
        javac: "java/util/Map$Entry (field descriptor)",
        javac_in_view: None,
    },
    Probe {
        name: "def.probe.inherited-across-packages",
        file: "shop/Discount.java",
        needle: "standard()",
        nth: 0,
        skip: 0,
        javac: "invokestatic standard (qualified by Discount, declared in Billing)",
        javac_in_view: Some("com.acme.billing.Billing#standard()"),
    },
    Probe {
        name: "def.probe.package-private-not-inherited",
        file: "shop/Retry.java",
        needle: "retries();",
        nth: 0,
        skip: 0,
        javac: "invokevirtual com/acme/shop/Retry.retries",
        javac_in_view: Some("com.acme.shop.Retry#retries()"),
    },
    Probe {
        name: "def.probe.outer-type",
        file: "probe/Outer.java",
        needle: "Outer.this",
        nth: 1,
        skip: 0,
        javac: "the enclosing class com.acme.probe.Outer",
        javac_in_view: Some("com.acme.probe.Outer"),
    },
    Probe {
        name: "def.probe2.anonymous-after-nested-new",
        file: "probe2/AnonNested.java",
        needle: "        helper();",
        nth: 0,
        skip: 8,
        javac: "AnonNested$1.run: invokevirtual helper:()I (the anonymous class's own)",
        javac_in_view: None,
    },
    Probe {
        name: "def.probe2.anonymous-after-array-element",
        file: "probe2/AnonNested.java",
        needle: "        helper();",
        nth: 1,
        skip: 8,
        javac: "AnonNested$2.run: invokevirtual helper:()I (the anonymous class's own)",
        javac_in_view: None,
    },
    Probe {
        name: "def.probe2.anonymous-after-lambda-block",
        file: "probe2/AnonNested.java",
        needle: "        helper();",
        nth: 2,
        skip: 8,
        javac: "AnonNested$3.run: invokevirtual helper:()I (the anonymous class's own)",
        javac_in_view: None,
    },
    Probe {
        name: "def.probe2.element-key-after-comment",
        file: "probe2/Entity2.java",
        needle: "name = ",
        nth: 0,
        skip: 0,
        javac: "element Col2.name() (RuntimeInvisibleAnnotations: Col2(size=1, name=\"a\"))",
        javac_in_view: Some("com.acme.probe2.Col2#name()"),
    },
    Probe {
        name: "def.probe2.case-label-after-comment",
        file: "probe2/Painter2.java",
        needle: "GREEN:",
        nth: 0,
        skip: 0,
        javac: "Hue.GREEN (Painter2$1.$SwitchMap$com$acme$probe2$Hue)",
        javac_in_view: Some("com.acme.probe2.Hue#GREEN"),
    },
    Probe {
        name: "def.probe2.header-extends",
        file: "probe2/HSub.java",
        needle: "HBase {",
        nth: 0,
        skip: 0,
        javac: "super_class com/acme/probe2/HBase (the top-level type)",
        javac_in_view: Some("com.acme.probe2.HBase"),
    },
    Probe {
        name: "def.probe2.super-call",
        file: "probe2/HSub.java",
        needle: "super(1)",
        nth: 0,
        skip: 0,
        javac: "invokespecial com/acme/probe2/HBase.\"<init>\":(I)V",
        javac_in_view: Some("com.acme.probe2.HBase#<init>(int)"),
    },
    Probe {
        name: "def.probe2.header-annotation",
        file: "probe2/Tagged.java",
        needle: "@Marker\n",
        nth: 0,
        skip: 1,
        javac: "RuntimeInvisibleAnnotations: Lcom/acme/probe2/Marker; (the top-level type)",
        javac_in_view: Some("com.acme.probe2.Marker"),
    },
    Probe {
        name: "def.probe2.inherited-member-type-over-own-name",
        file: "probe2/Self.java",
        needle: "Self other",
        nth: 0,
        skip: 0,
        javac: "descriptor Lcom/acme/probe2/SelfBase$Self;",
        javac_in_view: Some("com.acme.probe2.SelfBase$Self"),
    },
    Probe {
        name: "def.probe2.type-parameter-after-annotation",
        file: "probe2/Box3.java",
        needle: "Money first",
        nth: 0,
        skip: 0,
        javac: "descriptor Ljava/lang/Object; (the type variable)",
        javac_in_view: None,
    },
    Probe {
        name: "def.probe2.member-type-parameter-after-annotation",
        file: "probe2/Shelf.java",
        needle: "Row first",
        nth: 0,
        skip: 0,
        javac: "descriptor Ljava/lang/Object; (the type variable of Tray)",
        javac_in_view: None,
    },
    Probe {
        name: "def.probe2.member-type-parameter-control",
        file: "probe2/Shelf.java",
        needle: "Row first",
        nth: 1,
        skip: 0,
        javac: "descriptor Ljava/lang/Object; (the type variable of Rack)",
        javac_in_view: None,
    },
    Probe {
        name: "def.probe2.anonymous-base-constructor",
        file: "probe2/AnonNested.java",
        needle: "new AnonBase(xs",
        nth: 0,
        skip: 4,
        javac: "invokespecial AnonNested$2.\"<init>\" calling AnonBase(int)",
        javac_in_view: Some("com.acme.probe2.AnonBase#<init>(int)"),
    },
];

#[test]
fn should_match_javac_or_stay_possible_when_the_review_s_probes_are_asked() {
    // given
    let world = World::new();
    let mut service = world.service();
    for probe in &PROBES {
        let answer = ask(&mut service, probe.file);
        let at = world.at(probe.file, probe.needle, probe.nth, probe.skip);
        // when
        let envelope = def(&service, &answer, at).unwrap_or_else(|e| panic!("{}: {e}", probe.name));
        // then: `exact` only on javac's declaration, and none of these sites is on the allowlist
        let exact = target(&envelope)
            .filter(|(_, status)| *status == TargetStatus::Exact && !envelope.exact().is_empty())
            .map(|(symbol, _)| symbol);
        assert!(
            exact.is_none() || exact.as_deref() == probe.javac_in_view,
            "{}: exact {exact:?}, javac binds {}",
            probe.name,
            probe.javac
        );
        assert_eq!(exact, None, "{}: javac binds {}", probe.name, probe.javac);
        assert!(!envelope.complete(), "{}", probe.name);
        golden_def(probe.name, probe.file, at, &envelope);
        service.finish(answer.id).unwrap();
    }
}

#[test]
fn should_answer_exact_only_on_a_declaration_s_own_name_when_any_name_is_asked() {
    // given: every declaration name and every reference site of the fixture project
    let world = World::new();
    let mut service = world.service();
    let files: Vec<String> = world
        .files
        .iter()
        .filter_map(|(p, _)| p.strip_prefix(&format!("{SRC}/")).map(str::to_owned))
        .collect();
    let mut sites = 0_usize;
    for file in &files {
        let answer = ask(&mut service, file);
        let Some(Some(jfl_application::Summary::Indexed { summary, .. })) = answer
            .generation
            .index
            .get(&answer.path)
            .map(|e| e.summary.clone())
        else {
            panic!("{file} is not indexed");
        };
        let text = world.text(file);
        let lines = LineIndex::new(&text).unwrap();
        let at = |offset| lines.position(offset, UTF16).unwrap();
        // when
        for (_, d) in summary.declarations() {
            let envelope = def(&service, &answer, at(d.name_range.start())).unwrap();
            // then
            assert_eq!(
                target(&envelope).map(|t| t.1),
                Some(TargetStatus::Exact),
                "{file}: a declaration's own name"
            );
        }
        for r in summary.references() {
            sites += 1;
            if let Ok(envelope) = def(&service, &answer, at(r.range.start())) {
                // then: no resolved name is `exact` (queries::admit)
                assert!(
                    envelope.exact().is_empty() && !envelope.complete(),
                    "{file}: {:?} answered {:?}",
                    summary.str(r.name),
                    envelope
                );
            }
        }
        service.finish(answer.id).unwrap();
    }
    assert!(sites > 150, "the corpus shrank: {sites} sites");
}

#[test]
fn should_say_incomplete_when_a_symbol_query_is_over_the_limit() {
    // given: a Java name may be longer than the 256 bytes the matcher takes
    let world = World::new();
    let mut service = world.service();
    let shop = ask(&mut service, "shop/Shop.java");
    let long = "A".repeat(jfl_application::queries::MAX_QUERY_BYTES + 1);
    let clock = still();
    let config = QueryConfig::default();
    // when
    let symbols = block_on(workspace_symbols(
        &pinned(&shop),
        &service.sources(),
        SymbolQuery {
            text: &long,
            filter: None,
            limit: None,
        },
        UTF16,
        &config,
        &ClockDeadline::new(&clock, config.symbols_budget),
        &QueryCache::new(resolvers()),
    ));
    // then
    assert!(symbols.symbols.is_empty());
    assert_eq!(
        symbols.completeness.reasons(),
        [IncompleteReason::TargetUnresolved]
    );
    assert_eq!(
        symbols.missed,
        jfl_application::queries::Missed::QueryTooLong
    );
}

/// The 0-based line of the `nth` occurrence of `needle` in `file` of `world`.
fn line_of(world: &World, file: &str, needle: &str, nth: usize) -> u32 {
    world.at(file, needle, nth, 0).line()
}

fn place(file: &str, line: u32) -> (String, u32) {
    (file.rsplit('/').next().unwrap_or(file).to_owned(), line)
}

#[test]
fn should_list_every_call_and_no_mention_in_a_comment_or_string_when_a_method_s_references_are_asked()
 {
    // given: `Tally.post(int)`, named in Javadoc, comments, a string and a text block, called
    // with one argument four times and with two once
    let world = World::new();
    let mut service = world.service();
    let tally = ask(&mut service, "refs/Tally.java");
    let at = world.at("refs/Tally.java", "post(int amount)", 0, 1);
    // when
    let envelope = refs(&service, &tally, at).unwrap();
    // then: the calls of arity one and the method reference, nothing else
    assert_eq!(
        all_places(&envelope),
        [
            place(
                "Clerk.java",
                line_of(&world, "refs/Clerk.java", "tally.post(amount);", 0)
            ),
            place(
                "Clerk.java",
                line_of(&world, "refs/Clerk.java", "tally::post", 0)
            ),
            place(
                "Tally.java",
                line_of(&world, "refs/Tally.java", "post(first)", 0)
            ),
            place(
                "Tally.java",
                line_of(&world, "refs/Tally.java", "this.post(second)", 0)
            ),
            place(
                "Tally.java",
                line_of(&world, "refs/Tally.java", "post(amount);", 0)
            ),
        ]
    );
    assert!(envelope.complete(), "{:?}", envelope.incomplete_because());
    assert_eq!(
        target(&envelope),
        Some((
            "com.acme.refs.Tally#post(int)".to_owned(),
            TargetStatus::Exact
        ))
    );
    golden_refs(
        "refs.method.comments-and-strings",
        "refs/Tally.java",
        at,
        &envelope,
    );
}

#[test]
fn should_list_field_uses_and_no_text_block_or_comment_when_a_field_s_references_are_asked() {
    // given: `Tally.total`, also spelled in a text block and a comment of `Clerk`
    let world = World::new();
    let mut service = world.service();
    let tally = ask(&mut service, "refs/Tally.java");
    let at = world.at("refs/Tally.java", "total;", 0, 1);
    // when
    let envelope = refs(&service, &tally, at).unwrap();
    // then: not `Cart`'s field of that name, in another package (`total` is package-private)
    let assigned = line_of(&world, "refs/Clerk.java", "tally.total =", 0);
    assert_eq!(
        all_places(&envelope),
        [
            place("Clerk.java", assigned),
            place("Clerk.java", assigned),
            place(
                "Tally.java",
                line_of(&world, "refs/Tally.java", "total = start", 0)
            ),
            place(
                "Tally.java",
                line_of(&world, "refs/Tally.java", "total += amount", 0)
            ),
        ]
    );
    assert!(envelope.complete(), "{:?}", envelope.incomplete_because());
    golden_refs(
        "refs.field.text-block-and-comment",
        "refs/Tally.java",
        at,
        &envelope,
    );
}

#[test]
fn should_keep_a_private_field_s_references_to_its_file_when_another_file_uses_the_name() {
    // given: the private field `count` and a method `count()` called from `Clerk`
    let world = World::new();
    let mut service = world.service();
    let tally = ask(&mut service, "refs/Tally.java");
    let at = world.at("refs/Tally.java", "count;", 0, 1);
    // when
    let envelope = refs(&service, &tally, at).unwrap();
    // then
    assert_eq!(
        all_places(&envelope),
        [
            place(
                "Tally.java",
                line_of(&world, "refs/Tally.java", "count++", 0)
            ),
            place(
                "Tally.java",
                line_of(&world, "refs/Tally.java", "return count;", 0)
            ),
        ]
    );
    assert!(envelope.complete(), "{:?}", envelope.incomplete_because());
}

#[test]
fn should_list_this_super_and_method_references_when_a_constructor_s_references_are_asked() {
    // given: `Tally(int)` (called by `new` and `super(5)`) and `Tally()` (by `this()`,
    // `Tally::new`, and implicitly by `Spot`'s constructor)
    let world = World::new();
    let mut service = world.service();
    let tally = ask(&mut service, "refs/Tally.java");
    let with_start = world.at("refs/Tally.java", "Tally(int start)", 0, 1);
    let empty = world.at("refs/Tally.java", "Tally() {}", 0, 1);
    // when
    let one = refs(&service, &tally, with_start).unwrap();
    let none = refs(&service, &tally, empty).unwrap();
    // then: `Tally::new` may name either constructor (a method reference passes no count)
    assert_eq!(
        all_places(&one),
        [
            place(
                "Audit.java",
                line_of(&world, "refs/Audit.java", "super(5)", 0)
            ),
            place(
                "Clerk.java",
                line_of(&world, "refs/Clerk.java", "new Tally(1)", 0)
            ),
            place(
                "Clerk.java",
                line_of(&world, "refs/Clerk.java", "Tally::new", 0)
            ),
        ]
    );
    assert!(one.complete(), "{:?}", one.incomplete_because());
    assert_eq!(
        all_places(&none),
        [
            place(
                "Clerk.java",
                line_of(&world, "refs/Clerk.java", "Tally::new", 0)
            ),
            place(
                "Tally.java",
                line_of(&world, "refs/Tally.java", "this();", 0)
            ),
        ]
    );
    assert_eq!(none.incomplete_because(), [IncompleteReason::ImplicitUses]);
}

#[test]
fn should_say_implicit_uses_when_a_method_may_be_called_without_its_name() {
    // given: a method of a class whose superclass is outside the index, an enum's constructor,
    // an annotation's `value` and another of its elements
    let world = World::new();
    let mut service = world.service();
    let ledger = ask(&mut service, "shop/Ledger.java");
    let kind = ask(&mut service, "refs/Kind.java");
    let note = ask(&mut service, "refs/Note.java");
    // when
    let sum = refs(
        &service,
        &ledger,
        world.at("shop/Ledger.java", "sum()", 0, 1),
    )
    .unwrap();
    let constructor = refs(
        &service,
        &kind,
        world.at("refs/Kind.java", "Kind(int", 0, 1),
    )
    .unwrap();
    let value = refs(&service, &note, world.at("refs/Note.java", "value()", 0, 1)).unwrap();
    let weight = refs(
        &service,
        &note,
        world.at("refs/Note.java", "weight()", 0, 1),
    )
    .unwrap();
    // then
    for envelope in [&sum, &constructor, &value] {
        assert_eq!(
            envelope.incomplete_because(),
            [IncompleteReason::ImplicitUses]
        );
    }
    assert_eq!(
        all_places(&sum),
        [place(
            "Ledger.java",
            line_of(&world, "shop/Ledger.java", "return sum()", 0)
        )]
    );
    assert_eq!(
        all_places(&weight),
        [place(
            "Clerk.java",
            line_of(&world, "refs/Clerk.java", "weight = 2", 0)
        )]
    );
    assert!(weight.complete(), "{:?}", weight.incomplete_because());
}

#[test]
fn should_list_every_site_of_the_name_and_say_unresolved_when_the_target_is_not_proved() {
    // given: a use whose binding the canned indexer's summaries cannot prove
    let world = World::new();
    let mut service = world.service();
    let clerk = ask(&mut service, "refs/Clerk.java");
    let at = world.at("refs/Clerk.java", "post(amount, amount)", 0, 1);
    // when
    let envelope = refs(&service, &clerk, at).unwrap();
    // then: every `post` site of the view, whatever its arity, and no target
    assert!(envelope.target().is_none());
    assert!(envelope.exact().is_empty());
    assert_eq!(envelope.possible().len(), 6);
    assert_eq!(
        envelope.incomplete_because(),
        [IncompleteReason::TargetUnresolved]
    );
}

#[test]
fn should_answer_incomplete_with_its_reason_when_a_file_is_pending_stale_or_unwatched() {
    // given: a view that defers files at its open, a file rewritten after the pin, and a view on
    // a filesystem that cannot be watched
    let world = World::new();
    let mut config = ServiceConfig::new("t1");
    config.open_whole = 1;
    let mut deferred = world.service_with(config);
    let partly = ask(&mut deferred, "refs/Tally.java");
    let mut service = world.service();
    let tally = ask(&mut service, "refs/Tally.java");
    let at = world.at("refs/Tally.java", "post(int amount)", 0, 1);
    let changed = format!("// moved\n{}", world.text("refs/Clerk.java"));
    // when
    let pending = refs(&deferred, &partly, at).unwrap();
    world
        .tree
        .write(&format!("m/{SRC}/refs/Clerk.java"), changed.as_bytes())
        .unwrap();
    let stale = refs(&service, &tally, at).unwrap();
    world
        .tree
        .set_filesystem(jfl_application::source_tree::FsKind::Network);
    let mut unwatched_service = world.service();
    let unwatched_answer = ask(&mut unwatched_service, "refs/Tally.java");
    let unwatched = refs(&unwatched_service, &unwatched_answer, at).unwrap();
    // then
    assert!(
        pending
            .incomplete_because()
            .iter()
            .any(|r| matches!(r, IncompleteReason::ModulePartlyIndexed { .. })),
        "{:?}",
        pending.incomplete_because()
    );
    assert_eq!(
        stale.incomplete_because(),
        [IncompleteReason::ModuleStale {
            module: jfl_domain::ModuleName::worktree(),
            stale: 1,
        }]
    );
    assert_eq!(
        all_places(&stale),
        [
            place(
                "Tally.java",
                line_of(&world, "refs/Tally.java", "post(first)", 0)
            ),
            place(
                "Tally.java",
                line_of(&world, "refs/Tally.java", "this.post(second)", 0)
            ),
            place(
                "Tally.java",
                line_of(&world, "refs/Tally.java", "post(amount);", 0)
            ),
        ]
    );
    assert!(
        unwatched
            .incomplete_because()
            .contains(&IncompleteReason::NotWatched)
    );
}

#[test]
fn should_say_what_was_left_out_when_possible_is_dropped_or_capped() {
    // given
    let world = World::new();
    let mut service = world.service();
    let tally = ask(&mut service, "refs/Tally.java");
    let at = world.at("refs/Tally.java", "post(int amount)", 0, 1);
    let capped_config = QueryConfig {
        references_limit: 2,
        ..QueryConfig::default()
    };
    // when
    let exact_only = refs_with(
        &service,
        &tally,
        at,
        &QueryConfig::default(),
        ReferencesQuery {
            exact_only: true,
            ..ReferencesQuery::default()
        },
    )
    .unwrap();
    let with_declaration = refs_with(
        &service,
        &tally,
        at,
        &QueryConfig::default(),
        ReferencesQuery {
            include_declaration: true,
            ..ReferencesQuery::default()
        },
    )
    .unwrap();
    let capped = refs_with(
        &service,
        &tally,
        at,
        &capped_config,
        ReferencesQuery::default(),
    )
    .unwrap();
    // then
    assert!(exact_only.possible().is_empty());
    assert_eq!(
        exact_only.incomplete_because(),
        [IncompleteReason::PossibleLeftOut { count: 5 }]
    );
    assert_eq!(
        places(with_declaration.exact()),
        [place("Tally.java", at.line())]
    );
    assert!(with_declaration.complete());
    assert_eq!(capped.possible().len(), 2);
    assert_eq!(
        capped.incomplete_because(),
        [IncompleteReason::ResultsCapped { limit: 2 }]
    );
}

#[test]
fn should_answer_incomplete_with_deadline_when_references_pass_it() {
    // given: a clock that passes the 2 s deadline within a few readings
    let world = World::new();
    let mut service = world.service();
    let tally = ask(&mut service, "refs/Tally.java");
    let at = world.at("refs/Tally.java", "post(int amount)", 0, 1);
    let clock = FakeWallClock::stepping(1_800_000_000, Duration::from_secs(3));
    let config = QueryConfig::default();
    // when
    let envelope = block_on(references(
        &pinned(&tally),
        &service.sources(),
        ReferencesQuery {
            position: at,
            ..ReferencesQuery::default()
        },
        UTF16,
        &config,
        &ClockDeadline::new(&clock, config.references_budget),
        &QueryCache::new(resolvers()),
    ))
    .unwrap();
    // then
    assert!(
        envelope
            .incomplete_because()
            .contains(&IncompleteReason::Deadline)
    );
}

#[test]
fn should_count_a_declaration_s_references_when_hovering_its_name() {
    // given
    let world = World::new();
    let mut service = world.service();
    let tally = ask(&mut service, "refs/Tally.java");
    let clock = still();
    let config = QueryConfig::default();
    let deadline = ClockDeadline::new(&clock, config.definition_budget);
    let hover_at = |position| {
        block_on(hover(
            &pinned(&tally),
            &service.sources(),
            position,
            UTF16,
            &config,
            &deadline,
            &QueryCache::new(resolvers()),
        ))
        .unwrap()
    };
    // when
    let declaration = hover_at(world.at("refs/Tally.java", "post(int amount)", 0, 1));
    let use_site = hover_at(world.at("refs/Tally.java", "post(first)", 0, 1));
    // then
    let counts = declaration.references.unwrap();
    assert_eq!(counts.to_string(), "0 exact, 5 possible, complete");
    assert!(use_site.references.is_none());
}

#[test]
fn should_keep_a_package_private_member_s_references_to_its_package_when_another_package_uses_the_name()
 {
    // given: `Tally.count()` is package-private, and `Retry` (another package) declares and
    // calls a `count()` of its own
    let world = World::new();
    let mut service = world.service();
    let tally = ask(&mut service, "refs/Tally.java");
    let at = world.at("refs/Tally.java", "count() {", 0, 1);
    // when
    let envelope = refs(&service, &tally, at).unwrap();
    // then
    assert_eq!(
        all_places(&envelope),
        [place(
            "Clerk.java",
            line_of(&world, "refs/Clerk.java", "tally.count()", 0)
        )]
    );
    assert!(envelope.complete(), "{:?}", envelope.incomplete_because());
}

#[test]
fn should_say_implicit_uses_when_an_implicit_super_may_call_the_constructor() {
    // given: a variable-arity constructor and a private one, each called only by a subclass's
    // implicit `super()`, and a constructor called by `super(1)` on an annotated superclass
    let world = World::new();
    let mut service = world.service();
    let implicit = ask(&mut service, "refs/Implicit.java");
    let file = "refs/Implicit.java";
    // when
    let varargs = refs(
        &service,
        &implicit,
        world.at(file, "Spread(int... xs)", 0, 1),
    )
    .unwrap();
    let private = refs(&service, &implicit, world.at(file, "Secret() {}", 0, 1)).unwrap();
    let annotated = refs(
        &service,
        &implicit,
        world.at(file, "Marked(int start)", 0, 1),
    )
    .unwrap();
    // then
    for envelope in [&varargs, &private] {
        assert_eq!(
            envelope.incomplete_because(),
            [IncompleteReason::ImplicitUses]
        );
    }
    assert_eq!(
        all_places(&annotated),
        [place("Implicit.java", line_of(&world, file, "super(1)", 0))]
    );
    assert!(annotated.complete(), "{:?}", annotated.incomplete_because());
}

#[test]
fn should_say_implicit_uses_when_a_record_pattern_may_call_the_accessor() {
    // given: a record's component, and its explicit accessor; `instanceof Pt(int a, int b)`
    // calls both accessors without naming them
    let world = World::new();
    let mut service = world.service();
    let implicit = ask(&mut service, "refs/Implicit.java");
    let file = "refs/Implicit.java";
    // when
    let component = refs(&service, &implicit, world.at(file, "int x,", 0, 4)).unwrap();
    let accessor = refs(&service, &implicit, world.at(file, "int y()", 0, 4)).unwrap();
    // then
    for envelope in [&component, &accessor] {
        assert_eq!(
            envelope.incomplete_because(),
            [IncompleteReason::ImplicitUses]
        );
    }
}

/// A Kotlin file of the view that calls `Tally.post(int)`: the syntax index reads only `.java`
/// (plan §1.4), so its call is `possible` by the name it holds (IDX-34).
const KOTLIN_CALLER: (&str, &[u8]) = (
    "m/src/main/kotlin/com/acme/refs/Ledger.kt",
    b"package com.acme.refs\n\nfun record(t: Tally) {\n    t.post(7)\n}\n\nfun show(m: com.acme.money.Money) = m.cents()\n\nclass Daybook : Tally()\n",
);

/// The same file saved in another encoding: its names are not read, so it may use any target.
const KOTLIN_UNREAD: (&str, &[u8]) = (
    KOTLIN_CALLER.0,
    b"// caf\xE9\nfun record(t: Tally) {\n    t.post(7)\n}\n",
);

#[test]
fn should_list_the_call_of_a_kotlin_file_when_it_names_the_target() {
    // given: `Tally.post(int)`, whose references are complete without the Kotlin file
    let world = World::new();
    let mut service = world.service();
    let tally = ask(&mut service, "refs/Tally.java");
    let at = world.at("refs/Tally.java", "post(int amount)", 0, 1);
    let before = refs(&service, &tally, at).unwrap();
    world.tree.write(KOTLIN_CALLER.0, KOTLIN_CALLER.1).unwrap();
    // when
    let mut service = world.service();
    let tally = ask(&mut service, "refs/Tally.java");
    let after = refs(&service, &tally, at).unwrap();
    let money = ask(&mut service, "money/Money.java");
    let cents = world.at("money/Money.java", "cents() {", 0, 1);
    let of_final = refs(&service, &money, cents).unwrap();
    world.tree.write(KOTLIN_UNREAD.0, KOTLIN_UNREAD.1).unwrap();
    let mut service = world.service();
    let tally = ask(&mut service, "refs/Tally.java");
    let unread = refs(&service, &tally, at).unwrap();
    // then: the same sites and the Kotlin call; a class of the file extends the method's, and might lend it,
    // so the file is counted too (IDX-55)
    let mut want = all_places(&before);
    want.push(place("Ledger.kt", 3));
    want.sort();
    assert!(before.complete(), "{:?}", before.incomplete_because());
    assert_eq!(
        after.incomplete_because(),
        [IncompleteReason::OtherLanguageSources { files: 1 }]
    );
    assert_eq!(all_places(&after), want);
    golden_refs("refs.kotlin-caller", "refs/Tally.java", at, &after);
    // and of a `final` class, which none can extend, the list with the Kotlin call is complete, the uses
    // of the field of the name beside it
    let field = [8, 23].map(|line| place("Money.java", line));
    assert_eq!(all_places(&of_final)[..1], [place("Ledger.kt", 6)]);
    assert_eq!(all_places(&of_final)[1..], field);
    assert!(of_final.complete(), "{:?}", of_final.incomplete_because());
    golden_refs(
        "refs.kotlin-caller-of-final",
        "money/Money.java",
        cents,
        &of_final,
    );
    // and `complete` withdrawn for the file whose names are not read
    assert_eq!(all_places(&unread), all_places(&before));
    assert_eq!(
        unread.incomplete_because(),
        [IncompleteReason::OtherLanguageSources { files: 1 }]
    );
}

/// The definition, the hover and the hover's reference counts at `needle` of `Tally.java`, in a
/// view that also holds `extra` (a path under the view's root, and its bytes).
#[cfg(test)]
fn tally_answers(
    extra: (&str, &[u8]),
    needle: &str,
) -> (Envelope, Envelope, Option<jfl_application::ReferenceCounts>) {
    let world = World::new();
    world.tree.write(extra.0, extra.1).unwrap();
    let mut service = world.service();
    let tally = ask(&mut service, "refs/Tally.java");
    let clock = still();
    let config = QueryConfig::default();
    let deadline = ClockDeadline::new(&clock, config.definition_budget);
    let at = world.at("refs/Tally.java", needle, 0, 1);
    let definition = def(&service, &tally, at).unwrap();
    let hovered = block_on(hover(
        &pinned(&tally),
        &service.sources(),
        at,
        UTF16,
        &config,
        &deadline,
        &QueryCache::new(resolvers()),
    ))
    .unwrap();
    (definition, hovered.envelope, hovered.references)
}

#[test]
fn should_keep_a_proved_definition_complete_when_only_kotlin_can_see_it() {
    // given: the declaration's own name (proved exact), and a call among overloads (not proved)
    // when
    let (proved, hovered, counts) = tally_answers(KOTLIN_CALLER, "post(int amount)");
    let (overloaded, _, _) = tally_answers(KOTLIN_CALLER, "post(first)");
    // then: a proved binding holds whatever Kotlin declares; the Kotlin call is counted with the
    // possible references, and an unproved binding may be a Kotlin declaration
    assert_eq!(proved.exact().len(), 1);
    assert!(proved.complete(), "{:?}", proved.incomplete_because());
    assert!(hovered.complete(), "{:?}", hovered.incomplete_because());
    assert_eq!(
        counts.unwrap().to_string(),
        "0 exact, 6 possible, incomplete"
    );
    assert!(overloaded.exact().is_empty());
    assert!(
        overloaded
            .incomplete_because()
            .contains(&IncompleteReason::OtherLanguageSources { files: 1 })
    );
}

#[test]
fn should_say_which_reasons_pass_when_the_counts_are_incomplete() {
    // given: a Kotlin file whose names are not read beside `Tally.post(int)`, in a view that defers files at its open, and
    // in one whose only missing file no indexer can read
    let world = World::new();
    world.tree.write(KOTLIN_UNREAD.0, KOTLIN_UNREAD.1).unwrap();
    let mut config = ServiceConfig::new("t1");
    config.open_whole = 1;
    let mut deferring = world.service_with(config);
    let clock = still();
    let config = QueryConfig::default();
    let deadline = ClockDeadline::new(&clock, config.definition_budget);
    let at = world.at("refs/Tally.java", "post(int amount)", 0, 1);
    let reasons = |service: &Service, answer: &Answer| {
        let hovered = block_on(hover(
            &pinned(answer),
            &service.sources(),
            at,
            UTF16,
            &config,
            &deadline,
            &QueryCache::new(resolvers()),
        ))
        .unwrap();
        let sort = |passing| {
            hovered
                .references
                .iter()
                .flat_map(|c| &c.reasons)
                .filter(|r| r.passing == passing)
                .map(|r| r.reason.clone())
                .collect::<Vec<_>>()
        };
        (sort(false), sort(true))
    };
    // when
    let first = ask(&mut deferring, "refs/Tally.java");
    let indexing = reasons(&deferring, &first);
    deferring.finish(first.id).unwrap();
    let more = block_on(deferring.settle(usize::MAX)).unwrap();
    let settled = ask(&mut deferring, "refs/Tally.java");
    let settled = reasons(&deferring, &settled);
    world.tree.mount("m/mnt").unwrap();
    world.tree.write("m/mnt/R.java", b"class R {}").unwrap();
    let mut gap = world.service();
    let missing = ask(&mut gap, "refs/Tally.java");
    let missing = reasons(&gap, &missing);
    // then: the same words last when nothing more will be read
    let kotlin = IncompleteReason::OtherLanguageSources { files: 1 };
    assert_eq!(indexing.0, core::slice::from_ref(&kotlin));
    assert!(
        matches!(
            indexing.1.first(),
            Some(IncompleteReason::ModulePartlyIndexed { .. })
        ),
        "{indexing:?}"
    );
    assert!(!more);
    assert_eq!(settled, (vec![kotlin.clone()], vec![]));
    assert!(
        matches!(
            missing.0.as_slice(),
            [IncompleteReason::ModulePartlyIndexed { .. }, last] if *last == kotlin
        ),
        "{missing:?}"
    );
    assert!(missing.1.is_empty(), "{missing:?}");
}

#[test]
fn should_call_unseen_changes_lasting_when_the_view_cannot_be_certified() {
    // given: a view on a filesystem that cannot be watched, and a watched one that is read-only,
    // whose cookie cannot be written
    let clock = still();
    let config = QueryConfig::default();
    let deadline = ClockDeadline::new(&clock, config.definition_budget);
    let asked = |unwatched: bool| {
        let world = World::new();
        if unwatched {
            world
                .tree
                .set_filesystem(jfl_application::source_tree::FsKind::Network);
        } else {
            world.tree.refuse_cookies(true);
        }
        let mut service = world.service();
        let mut ask_again = || {
            let tally = ask(&mut service, "refs/Tally.java");
            let hovered = block_on(hover(
                &pinned(&tally),
                &service.sources(),
                world.at("refs/Tally.java", "post(int amount)", 0, 1),
                UTF16,
                &config,
                &deadline,
                &QueryCache::new(resolvers()),
            ))
            .unwrap();
            service.finish(tally.id).unwrap();
            hovered.references.unwrap().reasons
        };
        [ask_again(), ask_again()]
    };
    let named = |reasons: &[jfl_application::CountsReason], reason: &IncompleteReason| {
        reasons
            .iter()
            .any(|r| core::mem::discriminant(&r.reason) == core::mem::discriminant(reason))
    };
    // when
    let unwatched = asked(true);
    let read_only = asked(false);
    // then: asking again changes nothing, so nothing is said to pass
    for reasons in unwatched.iter().chain(&read_only) {
        assert!(
            named(reasons, &IncompleteReason::PendingChanges { events: 1 }),
            "{reasons:?}"
        );
        assert!(reasons.iter().all(|r| !r.passing), "{reasons:?}");
    }
    for reasons in &unwatched {
        assert!(named(reasons, &IncompleteReason::NotWatched), "{reasons:?}");
        assert!(
            named(reasons, &IncompleteReason::WatcherLostEvents),
            "{reasons:?}"
        );
    }
}

#[test]
fn should_withdraw_complete_from_a_proved_definition_when_an_aspect_can_see_it() {
    // given: an AspectJ aspect, whose inter-type declarations can add a `post` to `Tally`
    let aspect: (&str, &[u8]) = (
        "m/src/main/aspect/com/acme/refs/Audit.aj",
        b"package com.acme.refs;\n\naspect Audit {\n    public void Tally.post(long amount) {}\n}\n",
    );
    // when
    let (proved, hovered, _) = tally_answers(aspect, "post(int amount)");
    // then
    let reason = IncompleteReason::OtherLanguageSources { files: 1 };
    assert_eq!(proved.exact().len(), 1);
    assert_eq!(proved.incomplete_because(), core::slice::from_ref(&reason));
    assert_eq!(hovered.incomplete_because(), [reason]);
}

#[test]
fn should_answer_workspace_symbols_incomplete_when_a_kotlin_file_may_declare_one() {
    // given
    let world = World::new();
    let mut service = world.service();
    let before = ask(&mut service, "refs/Tally.java");
    world.tree.write(KOTLIN_CALLER.0, KOTLIN_CALLER.1).unwrap();
    let mut with_kotlin = world.service();
    let after = ask(&mut with_kotlin, "refs/Tally.java");
    let config = QueryConfig::default();
    let clock = still();
    let search = |service: &Service, answer: &Answer| {
        block_on(workspace_symbols(
            &pinned(answer),
            &service.sources(),
            SymbolQuery {
                text: "Tally",
                filter: None,
                limit: None,
            },
            UTF16,
            &config,
            &ClockDeadline::new(&clock, config.symbols_budget),
            &QueryCache::new(resolvers()),
        ))
    };
    // when
    let plain = search(&service, &before);
    let kotlin = search(&with_kotlin, &after);
    // then
    assert!(plain.completeness.is_complete(), "{plain:?}");
    assert_eq!(kotlin.symbols, plain.symbols);
    assert_eq!(
        kotlin.completeness.reasons(),
        [IncompleteReason::OtherLanguageSources { files: 1 }]
    );
}

#[test]
fn should_list_every_subtype_as_possible_when_no_tree_proves_a_supertype_clause() {
    // given: Billing, extended in its package (PremiumBilling), in another (Discount) and by a
    // member type there (Retry.Again); created with no class body twice
    let world = World::new();
    let mut service = world.service();
    let billing = ask(&mut service, "billing/Billing.java");
    let at = world.at("billing/Billing.java", "class Billing", 0, 6);

    // when
    let envelope = impls(&service, &billing, at).unwrap();

    // then: no tree here, so nothing is proved; every subtype is a candidate, no creation is
    assert!(envelope.exact().is_empty());
    assert_eq!(
        possible_places(&envelope),
        [
            ("PremiumBilling.java".to_owned(), 5),
            ("Discount.java".to_owned(), 5),
            ("Retry.java".to_owned(), 10),
        ]
    );
    assert_eq!(
        envelope.target().map(|t| t.symbol.to_string()),
        Some("com.acme.billing.Billing".to_owned())
    );
    assert!(
        !envelope
            .incomplete_because()
            .contains(&IncompleteReason::TargetUnresolved)
    );
}

#[test]
fn should_list_each_anonymous_class_when_an_abstract_method_s_implementations_are_asked() {
    // given: AnonBase.run(), implemented only by three anonymous classes
    let world = World::new();
    let mut service = world.service();
    let anon = ask(&mut service, "probe2/AnonBase.java");
    let at = world.at("probe2/AnonBase.java", "void run", 0, 5);

    // when
    let envelope = impls(&service, &anon, at).unwrap();

    // then
    assert!(envelope.exact().is_empty());
    assert_eq!(
        possible_places(&envelope),
        [
            ("AnonNested.java".to_owned(), 9),
            ("AnonNested.java".to_owned(), 22),
            ("AnonNested.java".to_owned(), 35),
        ]
    );
    assert!(
        envelope.possible().iter().all(
            |p| p.why.to_string() == "matched by name (an anonymous class may extend the type)"
        )
    );
}

#[test]
fn should_answer_no_implementation_when_the_target_is_a_field() {
    // given
    let world = World::new();
    let mut service = world.service();
    let billing = ask(&mut service, "billing/Billing.java");
    let at = world.at("billing/Billing.java", "charged;", 0, 1);

    // when
    let envelope = impls(&service, &billing, at).unwrap();

    // then
    assert!(envelope.exact().is_empty() && envelope.possible().is_empty());
    assert!(envelope.target().is_some());
}

#[test]
fn should_say_why_when_the_implementations_target_is_not_resolved() {
    // given: a call on a receiver of unknown type
    let world = World::new();
    let mut service = world.service();
    let batch = ask(&mut service, "refs/Audit.java");
    let at = world.at("refs/Audit.java", "postAll(1", 0, 1);

    // when
    let envelope = impls(&service, &batch, at).unwrap();

    // then
    assert!(envelope.target().is_none());
    assert!(envelope.exact().is_empty());
    assert!(
        envelope
            .incomplete_because()
            .contains(&IncompleteReason::TargetUnresolved)
    );
}

/// One of the gate's references and implementations goldens: the name, the file, the text whose
/// `nth` occurrence is asked at (`skip` bytes in), and whether implementations are asked.
struct Gate {
    name: &'static str,
    file: &'static str,
    needle: &'static str,
    skip: usize,
    implementations: bool,
}

const fn gate(
    name: &'static str,
    file: &'static str,
    needle: &'static str,
    skip: usize,
    implementations: bool,
) -> Gate {
    Gate {
        name,
        file,
        needle,
        skip,
        implementations,
    }
}

/// Completes M1's golden envelope cases (plan §10.1): references by the kind of their target, and
/// implementations. Each golden was reviewed against a `grep` of the project for the name.
const GATE: [Gate; 14] = [
    gate("refs.gate.class", "refs/Tally.java", "Tally {", 1, false),
    gate("refs.gate.enum", "refs/Kind.java", "Kind {", 1, false),
    gate(
        "refs.gate.enum-constant",
        "refs/Kind.java",
        "DEBIT(1)",
        1,
        false,
    ),
    gate(
        "refs.gate.constructor",
        "refs/Tally.java",
        "Tally(int start)",
        1,
        false,
    ),
    gate(
        "refs.gate.record-component",
        "refs/Entry.java",
        "amount) {",
        1,
        false,
    ),
    gate(
        "refs.gate.annotation-element",
        "refs/Note.java",
        "weight()",
        1,
        false,
    ),
    gate(
        "refs.gate.private-field",
        "refs/Tally.java",
        "count;",
        1,
        false,
    ),
    gate(
        "refs.gate.private-method",
        "billing/Billing.java",
        "log(Money",
        1,
        false,
    ),
    gate(
        "refs.gate.static-method",
        "billing/Billing.java",
        "standard()",
        1,
        false,
    ),
    gate(
        "refs.gate.overload-by-arity",
        "billing/Billing.java",
        "charge(Money amount, String",
        1,
        false,
    ),
    gate(
        "refs.gate.unproved-use",
        "refs/Clerk.java",
        "post(amount);",
        1,
        false,
    ),
    gate("impls.gate.class", "refs/Tally.java", "Tally {", 1, true),
    gate(
        "impls.gate.class-across-packages",
        "billing/Billing.java",
        "Billing {",
        1,
        true,
    ),
    gate(
        "impls.gate.method",
        "billing/Billing.java",
        "charge(Money amount) {",
        1,
        true,
    ),
];

#[test]
fn should_match_its_golden_when_each_of_the_gate_s_references_and_implementations_is_asked() {
    // given
    let world = World::new();
    let mut service = world.service();
    let mut failures = Vec::new();
    for case in &GATE {
        let answer = ask(&mut service, case.file);
        let at = world.at(case.file, case.needle, 0, case.skip);
        // when
        let file = uri(&source(case.file));
        let text = if case.implementations {
            let envelope = impls(&service, &answer, at).unwrap();
            query_golden::implementations(&envelope, &file, at)
        } else {
            let envelope = refs(&service, &answer, at).unwrap();
            query_golden::references(&envelope, &file, at)
        };
        // then
        failures.extend(query_golden::check(&goldens(), case.name, &text.unwrap()).err());
        service.finish(answer.id).unwrap();
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn should_free_a_view_s_summaries_when_it_is_forgotten() {
    // given: a view queried through a cache, then gone with its service
    let world = World::new();
    let mut service = world.service();
    let answer = ask(&mut service, "billing/Billing.java");
    let clock = still();
    let config = QueryConfig::default();
    let deadline = ClockDeadline::new(&clock, config.definition_budget);
    let cache = QueryCache::new(resolvers());
    block_on(definition(
        &pinned(&answer),
        &service.sources(),
        world.at("billing/Billing.java", "standard()", 0, 2),
        UTF16,
        &config,
        &deadline,
        &cache,
    ))
    .unwrap();
    let entry = answer.generation.index.get(&answer.path).unwrap();
    let Some(jfl_application::Summary::Indexed { summary, .. }) = &entry.summary else {
        panic!("{entry:?}")
    };
    let summary = Arc::downgrade(summary);
    let view = answer.view.clone();
    drop(answer);
    drop(service);

    // when
    let held = summary.strong_count();
    cache.forget(&uri("/w/other"));
    let another = summary.strong_count();
    cache.forget(&view);

    // then
    assert_eq!((held, another, summary.strong_count()), (1, 1, 0));
}

#[test]
fn should_name_what_other_files_write_when_references_are_asked_at_a_position() {
    // given: a file with a public type, a private field and a use of a type of another file
    use jfl_application::queries::{ListName, references_name};
    let world = World::new();
    let mut service = world.service();
    let config = QueryConfig::default();
    let clock = still();
    let mut named = |file: &str, needle: &str, skip: usize| {
        let answer = ask(&mut service, file);
        let deadline = ClockDeadline::new(&clock, config.definition_budget);
        let name = block_on(references_name(
            &pinned(&answer),
            &service.sources(),
            world.at(file, needle, 0, skip),
            UTF16,
            &config,
            &deadline,
            &QueryCache::new(resolvers()),
        ));
        service.finish(answer.id).unwrap();
        name
    };

    // when
    let names = [
        named("billing/Receipt.java", "record Receipt", 7),
        named("billing/Receipt.java", "(Money", 1),
        named("money/Money.java", "long cents", 5),
        named("billing/Receipt.java", "/** What", 0),
    ];

    // then: no other file can use the private one, so no name is waited for
    let name = |name: &str| Ok(ListName::Name(name.to_owned()));
    assert_eq!(
        names,
        [
            name("Receipt"),
            name("Money"),
            Ok(ListName::FileOnly),
            Err(QueryError::NoSymbol)
        ]
    );
}
