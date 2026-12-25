//! Wiring for the daemon and the proxies: runtime and task supervision and the daemon launcher.
//! Role: root.
//!
//! - [`languages`] (IDX-17): the syntax indexer of each indexed language.

pub mod daemon;
pub mod languages;

/// On Linux, every allocation of a binary that links composition's code is mimalloc's, the C
/// code's too. That is `jfl`, composition's tests, and every bench target of this crate. A target
/// that names no item of this crate links none of its objects and runs on the system allocator.
/// So the rule is: every bench of this crate names `jfl_composition` in code. One that needs nothing
/// from the crate (`store`, `views`) holds `use jfl_composition as _;` for the allocator alone
/// (IDX-17's third slice, which re-measured them; `doc/tasks.md`).
/// Pinned by: `tests::should_import_this_crate_in_every_bench_when_the_benches_are_read`. The `override` feature
/// replaces `malloc` and `free` for the whole process, so tree-sitter's parse trees (about three
/// in four of a cold index's allocations) are served by it as well as Rust's. On a cold full index of medium it cut the parse and summary's
/// CPU by about a tenth and the whole view's time by 0.2 to 0.3 s, for about 25 MiB more resident
/// memory (`just bench-views medium cold`; `doc/bench/README.md`, IDX-19). `no_thp`: with
/// transparent huge pages it held 50 to 70 MiB more again, for no gain in speed. Linux only: every
/// measurement was made there, and on macOS `override` would replace the default malloc zone with
/// nothing testing it; macOS keeps the system allocator until a `macos.yml` run says otherwise.
#[cfg(target_os = "linux")]
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

#[cfg(test)]
mod tests {
    use jfl_testkit::checkout::manifest_dir;

    /// Whether a bench's source names this crate outside a comment (a `use` of it, or a path
    /// through it), which links its `#[global_allocator]`.
    fn imports_this_crate(source: &str) -> bool {
        source.lines().map(str::trim_start).any(|line| {
            !line.starts_with("//")
                && (line.starts_with("use jfl_composition") || line.contains("jfl_composition::"))
        })
    }

    #[test]
    fn should_import_this_crate_in_every_bench_when_the_benches_are_read() {
        // given
        let dir = manifest_dir(env!("CARGO_MANIFEST_DIR"), std::env::current_dir()).join("benches");
        let benches: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "rs"))
            .collect();
        // when
        let mut on_the_system_allocator: Vec<String> = benches
            .iter()
            .filter(|path| !imports_this_crate(&std::fs::read_to_string(path).unwrap()))
            .map(|path| path.display().to_string())
            .collect();
        on_the_system_allocator.sort();
        // then
        assert!(benches.len() >= 7, "{benches:?}");
        assert_eq!(on_the_system_allocator, Vec::<String>::new());
    }

    #[test]
    fn should_find_no_import_when_a_bench_names_only_other_crates() {
        // given: a bench as `store` was before IDX-17's third slice, and a comment naming us
        let source =
            "use jfl_adapter_java::JavaIndexer;\n// see jfl_composition::languages\nfn main() {}\n";
        // when
        let imports = imports_this_crate(source);
        // then
        assert!(!imports);
        assert!(imports_this_crate("use jfl_composition as _;\n"));
        assert!(imports_this_crate(
            "    let r = jfl_composition::languages::resolvers();\n"
        ));
    }
}
