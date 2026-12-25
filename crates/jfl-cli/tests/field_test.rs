//! The field-test kit against the built `jfl` (EVAL-13, IDX-34): `tools/field-test/jfl_probe.py`
//! reads what `jfl` says of its counts, so a change of that text, or of what makes an answer
//! incomplete, breaks the kit someone runs next. It was in no stage, and IDX-34 did break it.
//!
//! It needs `python3` (3.9 or later) on the `PATH`, as the kit does, and fails without it.

#[cfg(test)]
mod daemon_or_jvm {
    use jfl_testkit::checkout::manifest_dir;
    use jfl_testkit::fixtures::run;

    #[test]
    fn should_pass_the_kit_s_own_tests_when_run_against_this_jfl() {
        // given
        let root = manifest_dir(env!("CARGO_MANIFEST_DIR"), std::env::current_dir()).join("../..");

        // when
        let outcome = run(
            &root,
            &[
                "python3",
                "tools/field-test/test_jfl_probe.py",
                env!("CARGO_BIN_EXE_jfl"),
            ],
        );

        // then
        outcome.unwrap();
    }
}
