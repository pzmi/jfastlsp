//! The `name_resolver` contract suite (`jfl_testkit::contracts::name_resolver`, ver §5) against
//! Java's resolver.

use jfl_lang_java::JavaResolver;
use jfl_testkit::contracts::name_resolver::{check, proved};

#[test]
fn should_keep_the_name_resolver_contract_when_java_resolves() {
    // given
    let resolver = JavaResolver::new();
    // when
    let violations = check(&resolver);
    // then
    assert!(violations.is_empty(), "{violations:#?}");
}

#[test]
fn should_prove_some_sites_when_the_contract_asks_over_canned_syntax() {
    // given
    let resolver = JavaResolver::new();
    // when
    let proofs = proved(&resolver);
    // then
    assert!(proofs.as_ref().is_ok_and(|n| *n > 0), "{proofs:?}");
}
