window.BENCHMARK_DATA = {
  "lastUpdate": 1798542618249,
  "repoUrl": "https://github.com/pzmi/jfastlsp",
  "entries": {
    "github-hosted ubuntu-24.04 x64": [
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "96025e74a63dadba9783b5400dd90f5f03525cc8",
          "message": "BENCH-04: Store bench history and gate its steady metrics\n\nplan §1.7 wants a >10 % regression to fail on one fixed runner class,\nbut nothing ran the benchmarks in CI, and over single shots the 10 %\nrule failed unchanged code in 82 % of comparisons (LSP-06).\n\n- Make what gates steady first. The new jfl-instructions suite counts\n  eight in-process operations of the product under callgrind, the walk's\n  own thread included: over six runs of unchanged code the counts\n  spread by at most 0.07 %. The daemon's memory on medium, three\n  metrics, each a median of three sessions, spreads by 2 to 4 %. What\n  gates raised no alert in 120 comparisons of six runs. Wall times, now medians of\n  sessions too, would still fail 66 of 120, so they are reported.\n- bench.yml runs on pushes to main and by hand, on GitHub's free\n  ubuntu-24.04 runner. bench-gate compares with the last five stored\n  runs, measures again on an alert, and only warns: LSP-06 makes it\n  block after green runs over unchanged code there. A metric the run\n  lost is reported beside the regressions, and steps that add up to\n  more than 10 % over fifty stored runs warn as creep.\n- The job that builds and runs code reads only. A second job, the one\n  with contents: write, checks nothing out and hands one JSON file to\n  the action, in one step: the action leaves its clone behind, so a\n  second step in the job would fail. No pull request starts the\n  workflow.\n- A dispatch input plants a 20 % slowdown (one more round of five) and\n  stores nothing. In the sandbox, blocking, it fails when both runs\n  have it and passes when only the first does.\n- A test over the justfile dump, the stage catalog and the scripts\n  keeps bench-gate out of check and land.sh.\n- plan §1.7 says how its promise is met today: which eleven metrics\n  gate, and that latencies and index times are reported only.\n- bench-views cold drops the page cache through passwordless sudo when\n  it is not root, for the cold rows on the runner.\n\nPinned and new, no crate added:\n- github-action-benchmark v1.22.2, the history tool of ADR 0031;\n  upload-artifact v7.0.2 and download-artifact v8.0.2 carry the result\n  between the two jobs. All by SHA.\n- valgrind 3.22.0, by apt's exact version on the runner: mise has none.\n  gungraun drives the same callgrind but would add its crates and a\n  runner binary for a baseline store and comparison jfl-bench has.\n\nThe runs on the runner are open: doc/bench/README.md, \"Dispatches\".\n\nGate: just check.\n\nImpact: CI topology (a reporting workflow outside Required; a gh-pages\nbranch it creates).\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-22T06:45:17Z",
          "tree_id": "e3ca88b6aceda9fa33a9a79321ad0b853f92b308",
          "url": "https://github.com/pzmi/jfastlsp/commit/96025e74a63dadba9783b5400dd90f5f03525cc8"
        },
        "date": 1797923059456,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 8188141919,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 96025e74a63d; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 43314845,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 96025e74a63d; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 8358643027,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 96025e74a63d; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 33729677,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 96025e74a63d; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 3646841850,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 96025e74a63d; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 3561015757,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 96025e74a63d; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 4068823443,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 96025e74a63d; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1238793318,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 96025e74a63d; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 116.0859375,
            "range": "± 0.5%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 96025e74a63d; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 116.0859375,
            "range": "± 0.5%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 96025e74a63d; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 29.6640625,
            "range": "± 11.3%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 96025e74a63d"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 25.7890625,
            "range": "± 3.2%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 96025e74a63d"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 21.3984375,
            "range": "± 0.3%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 96025e74a63d; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 175.4961815,
            "range": "± 1.9%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 96025e74a63d"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 645.907451,
            "range": "± 1.6%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 96025e74a63d"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 2.170993,
            "range": "± 23.1%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 10 edits); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 96025e74a63d"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 2.464607,
            "range": "± 27.2%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 10 edits); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 96025e74a63d"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 2.145495,
            "range": "± 21.6%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 10 edits); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 96025e74a63d"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 2.198174,
            "range": "± 23.2%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 10 edits); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 96025e74a63d"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 383.166414,
            "range": "± 5.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 96025e74a63d"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 128.680798,
            "range": "± 5.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 96025e74a63d"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 4.36704,
            "range": "± 22.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 96025e74a63d"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 68.119272,
            "range": "± 4.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 96025e74a63d"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 4.110054,
            "range": "± 15.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 96025e74a63d"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 5.878431,
            "range": "± 21.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 96025e74a63d"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.5400980000000001,
            "range": "± 4.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 96025e74a63d"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 0.776113,
            "range": "± 12.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 96025e74a63d"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 4.611232,
            "range": "± 2.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 96025e74a63d"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 10.266115,
            "range": "± 2.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 96025e74a63d"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.8488840000000001,
            "range": "± 3.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 96025e74a63d"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 3.681326,
            "range": "± 4.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 96025e74a63d"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 24.316522,
            "range": "± 2.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 96025e74a63d"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 26.242164,
            "range": "± 2.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 96025e74a63d"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.365723,
            "range": "± 11.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 96025e74a63d"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 1.701723,
            "range": "± 8.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 96025e74a63d"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 10.271031,
            "range": "± 8.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 96025e74a63d"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "name": "Patryk Żmigrodzki",
            "username": "pzmi",
            "email": "pzmi@users.noreply.github.com"
          },
          "committer": {
            "name": "Claude",
            "username": "claude",
            "email": "noreply@anthropic.com"
          },
          "id": "96025e74a63dadba9783b5400dd90f5f03525cc8",
          "message": "BENCH-04: Store bench history and gate its steady metrics\n\nplan §1.7 wants a >10 % regression to fail on one fixed runner class,\nbut nothing ran the benchmarks in CI, and over single shots the 10 %\nrule failed unchanged code in 82 % of comparisons (LSP-06).\n\n- Make what gates steady first. The new jfl-instructions suite counts\n  eight in-process operations of the product under callgrind, the walk's\n  own thread included: over six runs of unchanged code the counts\n  spread by at most 0.07 %. The daemon's memory on medium, three\n  metrics, each a median of three sessions, spreads by 2 to 4 %. What\n  gates raised no alert in 120 comparisons of six runs. Wall times, now medians of\n  sessions too, would still fail 66 of 120, so they are reported.\n- bench.yml runs on pushes to main and by hand, on GitHub's free\n  ubuntu-24.04 runner. bench-gate compares with the last five stored\n  runs, measures again on an alert, and only warns: LSP-06 makes it\n  block after green runs over unchanged code there. A metric the run\n  lost is reported beside the regressions, and steps that add up to\n  more than 10 % over fifty stored runs warn as creep.\n- The job that builds and runs code reads only. A second job, the one\n  with contents: write, checks nothing out and hands one JSON file to\n  the action, in one step: the action leaves its clone behind, so a\n  second step in the job would fail. No pull request starts the\n  workflow.\n- A dispatch input plants a 20 % slowdown (one more round of five) and\n  stores nothing. In the sandbox, blocking, it fails when both runs\n  have it and passes when only the first does.\n- A test over the justfile dump, the stage catalog and the scripts\n  keeps bench-gate out of check and land.sh.\n- plan §1.7 says how its promise is met today: which eleven metrics\n  gate, and that latencies and index times are reported only.\n- bench-views cold drops the page cache through passwordless sudo when\n  it is not root, for the cold rows on the runner.\n\nPinned and new, no crate added:\n- github-action-benchmark v1.22.2, the history tool of ADR 0031;\n  upload-artifact v7.0.2 and download-artifact v8.0.2 carry the result\n  between the two jobs. All by SHA.\n- valgrind 3.22.0, by apt's exact version on the runner: mise has none.\n  gungraun drives the same callgrind but would add its crates and a\n  runner binary for a baseline store and comparison jfl-bench has.\n\nThe runs on the runner are open: doc/bench/README.md, \"Dispatches\".\n\nGate: just check.\n\nImpact: CI topology (a reporting workflow outside Required; a gh-pages\nbranch it creates).\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-22T05:17:40Z",
          "url": "https://github.com/pzmi/jfastlsp/commit/96025e74a63dadba9783b5400dd90f5f03525cc8"
        },
        "date": 1797923497293,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 8188138317,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 96025e74a63d; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 43275944,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 96025e74a63d; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 8358589026,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 96025e74a63d; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 33682839,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 96025e74a63d; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 3646856655,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 96025e74a63d; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 3561019323,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 96025e74a63d; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 4068771282,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 96025e74a63d; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1238714062,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 96025e74a63d; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 113.9765625,
            "range": "± 2.3%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 96025e74a63d; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 113.9765625,
            "range": "± 2.3%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 96025e74a63d; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 25.5234375,
            "range": "± 10.2%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 96025e74a63d"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 23.865885416666668,
            "range": "± 4.6%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 96025e74a63d"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 21.62734375,
            "range": "± 1.1%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 96025e74a63d; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 158.830464,
            "range": "± 6.2%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 96025e74a63d"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 426.8946775,
            "range": "± 2.0%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 96025e74a63d"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 1.564479,
            "range": "± 1.8%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 10 edits); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 96025e74a63d"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 1.949777,
            "range": "± 3.3%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 10 edits); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 96025e74a63d"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 1.556209,
            "range": "± 3.6%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 10 edits); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 96025e74a63d"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 1.653983,
            "range": "± 2.0%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 10 edits); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 96025e74a63d"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 364.957207,
            "range": "± 1.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 96025e74a63d"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 126.343857,
            "range": "± 3.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 96025e74a63d"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 3.1188689999999997,
            "range": "± 24.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 96025e74a63d"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 41.017395,
            "range": "± 16.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 96025e74a63d"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 2.8864569999999996,
            "range": "± 33.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 96025e74a63d"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 4.429593,
            "range": "± 52.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 96025e74a63d"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.469068,
            "range": "± 11.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 96025e74a63d"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 0.683402,
            "range": "± 4.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 96025e74a63d"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 2.7557929999999997,
            "range": "± 0.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 96025e74a63d"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 7.43791,
            "range": "± 7.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 96025e74a63d"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.618671,
            "range": "± 0.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 96025e74a63d"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 2.239852,
            "range": "± 0.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 96025e74a63d"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 15.229508,
            "range": "± 0.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 96025e74a63d"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 16.245347,
            "range": "± 0.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 96025e74a63d"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.377361,
            "range": "± 5.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 96025e74a63d"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 1.73673,
            "range": "± 3.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 96025e74a63d"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 10.101794,
            "range": "± 3.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 96025e74a63d"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "7d6d363fb08e52168978673d7b64dcc9ca660ab2",
          "message": "DEP-08: Bump codeql-action to 4.39.7\n\nRe-make Dependabot's pzmi/jfastlsp#10 as a signed task commit (fnd 7.4,\nsdlc 5): github/codeql-action init, analyze and upload-sarif 4.39.6 ->\n4.39.7 (536ab0cf, the peeled annotated tag, checked with git ls-remote).\n\nIt is a security release: GHSA-r4rr-x8p7-qv2x let registry and external\nrepository tokens given to init leak through later steps, debug\nartifacts or the Actions cache. We pass neither token and do not turn on\ndebug mode, so the leak did not reach us; upstream advises the upgrade\nfor every custom workflow. The default CodeQL bundle moves from 2.27.6\nto 2.27.7, which we follow since we set no tools input. No input we use\nchanges. No gate-pinned file changes. New card DEP-08, after DEP-07.\n\nGate: just check (workflows: actionlint, zizmor, pinact).\nImpact: CI only (workflow action pins).\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-22T07:09:45Z",
          "tree_id": "696786bb4ee16ec5b2a817c58d28c583912e6526",
          "url": "https://github.com/pzmi/jfastlsp/commit/7d6d363fb08e52168978673d7b64dcc9ca660ab2"
        },
        "date": 1797924478128,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 8188203056,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7d6d363fb08e; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 43314842,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7d6d363fb08e; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 8358923210,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7d6d363fb08e; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 33707639,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7d6d363fb08e; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 3646886248,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7d6d363fb08e; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 3561007388,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7d6d363fb08e; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 4068825100,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7d6d363fb08e; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1238778387,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7d6d363fb08e; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 117.19140625,
            "range": "± 2.1%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 7d6d363fb08e; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 117.19140625,
            "range": "± 2.1%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 7d6d363fb08e; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 25.75,
            "range": "± 6.5%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 22.79296875,
            "range": "± 3.0%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 21.459765625,
            "range": "± 1.2%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 7d6d363fb08e; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 178.4967835,
            "range": "± 1.5%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 489.115862,
            "range": "± 0.8%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 1.860455,
            "range": "± 5.6%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 10 edits); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 2.139391,
            "range": "± 3.7%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 10 edits); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 1.848552,
            "range": "± 4.2%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 10 edits); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 1.982858,
            "range": "± 4.7%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 10 edits); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 457.583562,
            "range": "± 1.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 156.646252,
            "range": "± 4.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 3.494217,
            "range": "± 11.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 63.200404,
            "range": "± 8.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 3.23427,
            "range": "± 19.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 5.143902,
            "range": "± 7.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.514965,
            "range": "± 6.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 0.937936,
            "range": "± 11.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 3.308719,
            "range": "± 2.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 8.672648,
            "range": "± 6.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.733051,
            "range": "± 0.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 2.5739650000000003,
            "range": "± 1.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 17.31734,
            "range": "± 1.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 19.059224,
            "range": "± 1.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.472964,
            "range": "± 3.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 1.993369,
            "range": "± 3.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 11.226717,
            "range": "± 2.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "name": "Patryk Żmigrodzki",
            "username": "pzmi",
            "email": "pzmi@users.noreply.github.com"
          },
          "committer": {
            "name": "Claude",
            "username": "claude",
            "email": "noreply@anthropic.com"
          },
          "id": "7d6d363fb08e52168978673d7b64dcc9ca660ab2",
          "message": "DEP-08: Bump codeql-action to 4.39.7\n\nRe-make Dependabot's pzmi/jfastlsp#10 as a signed task commit (fnd 7.4,\nsdlc 5): github/codeql-action init, analyze and upload-sarif 4.39.6 ->\n4.39.7 (536ab0cf, the peeled annotated tag, checked with git ls-remote).\n\nIt is a security release: GHSA-r4rr-x8p7-qv2x let registry and external\nrepository tokens given to init leak through later steps, debug\nartifacts or the Actions cache. We pass neither token and do not turn on\ndebug mode, so the leak did not reach us; upstream advises the upgrade\nfor every custom workflow. The default CodeQL bundle moves from 2.27.6\nto 2.27.7, which we follow since we set no tools input. No input we use\nchanges. No gate-pinned file changes. New card DEP-08, after DEP-07.\n\nGate: just check (workflows: actionlint, zizmor, pinact).\nImpact: CI only (workflow action pins).\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-22T06:58:20Z",
          "url": "https://github.com/pzmi/jfastlsp/commit/7d6d363fb08e52168978673d7b64dcc9ca660ab2"
        },
        "date": 1797924549916,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 8188169582,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 96025e74a63d; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 43324489,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 96025e74a63d; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 8358975390,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 96025e74a63d; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 33692490,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 96025e74a63d; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 3646864446,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 96025e74a63d; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 3561020054,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 96025e74a63d; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 4068809011,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 96025e74a63d; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1238816373,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 96025e74a63d; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 115.40625,
            "range": "± 1.4%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 96025e74a63d; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 115.40625,
            "range": "± 1.4%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 96025e74a63d; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 29.90234375,
            "range": "± 4.7%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 96025e74a63d"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 23.9296875,
            "range": "± 3.3%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 96025e74a63d"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 21.984765625,
            "range": "± 0.9%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 96025e74a63d; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 216.68269349999997,
            "range": "± 0.4%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 96025e74a63d"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 725.282319,
            "range": "± 1.5%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 96025e74a63d"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 2.296523,
            "range": "± 3.0%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 10 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 96025e74a63d"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 2.8643829999999997,
            "range": "± 1.9%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 10 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 96025e74a63d"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 2.304736,
            "range": "± 5.6%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 10 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 96025e74a63d"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 2.480296,
            "range": "± 5.9%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 10 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 96025e74a63d"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 537.791333,
            "range": "± 1.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 96025e74a63d"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 183.802003,
            "range": "± 1.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 96025e74a63d"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 5.03492,
            "range": "± 9.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 96025e74a63d"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 80.07073100000001,
            "range": "± 3.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 96025e74a63d"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 4.112888,
            "range": "± 7.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 96025e74a63d"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 6.403247,
            "range": "± 9.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 96025e74a63d"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.777859,
            "range": "± 3.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 96025e74a63d"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 1.159604,
            "range": "± 7.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 96025e74a63d"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 5.040864,
            "range": "± 2.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 96025e74a63d"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 12.143935,
            "range": "± 4.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 96025e74a63d"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.94727,
            "range": "± 4.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 96025e74a63d"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 3.903304,
            "range": "± 4.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 96025e74a63d"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 27.757451999999997,
            "range": "± 3.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 96025e74a63d"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 29.269458,
            "range": "± 2.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 96025e74a63d"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.562281,
            "range": "± 3.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 96025e74a63d"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 2.581106,
            "range": "± 5.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 96025e74a63d"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 14.233146,
            "range": "± 1.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 96025e74a63d"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "name": "Patryk Żmigrodzki",
            "username": "pzmi",
            "email": "pzmi@users.noreply.github.com"
          },
          "committer": {
            "name": "Claude",
            "username": "claude",
            "email": "noreply@anthropic.com"
          },
          "id": "7d6d363fb08e52168978673d7b64dcc9ca660ab2",
          "message": "DEP-08: Bump codeql-action to 4.39.7\n\nRe-make Dependabot's pzmi/jfastlsp#10 as a signed task commit (fnd 7.4,\nsdlc 5): github/codeql-action init, analyze and upload-sarif 4.39.6 ->\n4.39.7 (536ab0cf, the peeled annotated tag, checked with git ls-remote).\n\nIt is a security release: GHSA-r4rr-x8p7-qv2x let registry and external\nrepository tokens given to init leak through later steps, debug\nartifacts or the Actions cache. We pass neither token and do not turn on\ndebug mode, so the leak did not reach us; upstream advises the upgrade\nfor every custom workflow. The default CodeQL bundle moves from 2.27.6\nto 2.27.7, which we follow since we set no tools input. No input we use\nchanges. No gate-pinned file changes. New card DEP-08, after DEP-07.\n\nGate: just check (workflows: actionlint, zizmor, pinact).\nImpact: CI only (workflow action pins).\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-22T06:58:20Z",
          "url": "https://github.com/pzmi/jfastlsp/commit/7d6d363fb08e52168978673d7b64dcc9ca660ab2"
        },
        "date": 1797924915385,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 8188090589,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 7d6d363fb08e; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 43276007,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 7d6d363fb08e; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 8358678916,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 7d6d363fb08e; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 33685237,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 7d6d363fb08e; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 3646863405,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 7d6d363fb08e; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 3561007534,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 7d6d363fb08e; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 4068782916,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 7d6d363fb08e; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1238674272,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 7d6d363fb08e; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 117.4296875,
            "range": "± 2.0%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 7d6d363fb08e; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 117.4296875,
            "range": "± 2.0%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 7d6d363fb08e; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 27.0078125,
            "range": "± 10.0%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 19.825520833333332,
            "range": "± 16.0%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 21.4921875,
            "range": "± 1.8%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 7d6d363fb08e; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 130.55438750000002,
            "range": "± 10.2%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 458.8918205,
            "range": "± 5.7%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 1.584294,
            "range": "± 3.9%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 10 edits); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 2.0402530000000003,
            "range": "± 1.6%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 10 edits); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 1.599825,
            "range": "± 3.6%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 10 edits); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 1.695848,
            "range": "± 2.3%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 10 edits); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 381.485649,
            "range": "± 1.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 132.422149,
            "range": "± 2.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 3.699889,
            "range": "± 24.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 42.910008,
            "range": "± 7.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 2.76403,
            "range": "± 57.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 5.004058,
            "range": "± 23.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.443346,
            "range": "± 9.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 0.702868,
            "range": "± 4.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 4.007388,
            "range": "± 1.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 9.044902,
            "range": "± 8.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.670681,
            "range": "± 1.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 3.255896,
            "range": "± 1.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 17.583113,
            "range": "± 0.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 18.933392,
            "range": "± 0.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.404384,
            "range": "± 3.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 1.820819,
            "range": "± 4.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 10.6528,
            "range": "± 6.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "name": "Patryk Żmigrodzki",
            "username": "pzmi",
            "email": "pzmi@users.noreply.github.com"
          },
          "committer": {
            "name": "Claude",
            "username": "claude",
            "email": "noreply@anthropic.com"
          },
          "id": "7d6d363fb08e52168978673d7b64dcc9ca660ab2",
          "message": "DEP-08: Bump codeql-action to 4.39.7\n\nRe-make Dependabot's pzmi/jfastlsp#10 as a signed task commit (fnd 7.4,\nsdlc 5): github/codeql-action init, analyze and upload-sarif 4.39.6 ->\n4.39.7 (536ab0cf, the peeled annotated tag, checked with git ls-remote).\n\nIt is a security release: GHSA-r4rr-x8p7-qv2x let registry and external\nrepository tokens given to init leak through later steps, debug\nartifacts or the Actions cache. We pass neither token and do not turn on\ndebug mode, so the leak did not reach us; upstream advises the upgrade\nfor every custom workflow. The default CodeQL bundle moves from 2.27.6\nto 2.27.7, which we follow since we set no tools input. No input we use\nchanges. No gate-pinned file changes. New card DEP-08, after DEP-07.\n\nGate: just check (workflows: actionlint, zizmor, pinact).\nImpact: CI only (workflow action pins).\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-22T06:58:20Z",
          "url": "https://github.com/pzmi/jfastlsp/commit/7d6d363fb08e52168978673d7b64dcc9ca660ab2"
        },
        "date": 1797925379551,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 8188162012,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7d6d363fb08e; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 43314663,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7d6d363fb08e; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 8358840708,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7d6d363fb08e; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 33691201,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7d6d363fb08e; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 3646875469,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7d6d363fb08e; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 3561027155,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7d6d363fb08e; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 4068759235,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7d6d363fb08e; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1238787683,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7d6d363fb08e; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 115.21484375,
            "range": "± 2.3%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 7d6d363fb08e; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 115.21484375,
            "range": "± 2.3%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 7d6d363fb08e; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 28.34375,
            "range": "± 3.4%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 22.91796875,
            "range": "± 5.2%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 21.631640625,
            "range": "± 2.2%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 7d6d363fb08e; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 186.6858435,
            "range": "± 1.8%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 581.296786,
            "range": "± 1.0%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 2.017426,
            "range": "± 17.0%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 10 edits); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 2.546966,
            "range": "± 10.0%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 10 edits); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 2.159991,
            "range": "± 13.5%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 10 edits); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 2.398005,
            "range": "± 23.9%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 10 edits); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 521.207167,
            "range": "± 0.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 180.956475,
            "range": "± 1.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 4.751879,
            "range": "± 17.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 69.98343799999999,
            "range": "± 6.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 4.107881,
            "range": "± 15.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 5.699720999999999,
            "range": "± 16.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.595039,
            "range": "± 4.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 0.950319,
            "range": "± 10.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 4.376561000000001,
            "range": "± 2.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 11.464449,
            "range": "± 6.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.827473,
            "range": "± 1.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 3.52719,
            "range": "± 2.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 21.184097,
            "range": "± 2.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 23.041171,
            "range": "± 2.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.527104,
            "range": "± 4.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 2.258575,
            "range": "± 2.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 13.058965,
            "range": "± 1.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "name": "Patryk Żmigrodzki",
            "username": "pzmi",
            "email": "pzmi@users.noreply.github.com"
          },
          "committer": {
            "name": "Claude",
            "username": "claude",
            "email": "noreply@anthropic.com"
          },
          "id": "7d6d363fb08e52168978673d7b64dcc9ca660ab2",
          "message": "DEP-08: Bump codeql-action to 4.39.7\n\nRe-make Dependabot's pzmi/jfastlsp#10 as a signed task commit (fnd 7.4,\nsdlc 5): github/codeql-action init, analyze and upload-sarif 4.39.6 ->\n4.39.7 (536ab0cf, the peeled annotated tag, checked with git ls-remote).\n\nIt is a security release: GHSA-r4rr-x8p7-qv2x let registry and external\nrepository tokens given to init leak through later steps, debug\nartifacts or the Actions cache. We pass neither token and do not turn on\ndebug mode, so the leak did not reach us; upstream advises the upgrade\nfor every custom workflow. The default CodeQL bundle moves from 2.27.6\nto 2.27.7, which we follow since we set no tools input. No input we use\nchanges. No gate-pinned file changes. New card DEP-08, after DEP-07.\n\nGate: just check (workflows: actionlint, zizmor, pinact).\nImpact: CI only (workflow action pins).\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-22T06:58:20Z",
          "url": "https://github.com/pzmi/jfastlsp/commit/7d6d363fb08e52168978673d7b64dcc9ca660ab2"
        },
        "date": 1797925739148,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 8188126123,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 7d6d363fb08e; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 43275855,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 7d6d363fb08e; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 8358590950,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 7d6d363fb08e; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 33692622,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 7d6d363fb08e; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 3646865407,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 7d6d363fb08e; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 3561022419,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 7d6d363fb08e; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 4068774043,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 7d6d363fb08e; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1238664891,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 7d6d363fb08e; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 117.27734375,
            "range": "± 3.0%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 7d6d363fb08e; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 117.27734375,
            "range": "± 3.0%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 7d6d363fb08e; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 24.8125,
            "range": "± 13.9%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 24.731770833333332,
            "range": "± 10.0%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 21.7671875,
            "range": "± 0.8%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 7d6d363fb08e; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 135.263483,
            "range": "± 4.2%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 402.289549,
            "range": "± 1.6%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 1.56639,
            "range": "± 1.7%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 10 edits); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 1.840571,
            "range": "± 4.0%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 10 edits); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 1.58773,
            "range": "± 0.5%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 10 edits); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 1.641628,
            "range": "± 1.3%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 10 edits); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 368.349123,
            "range": "± 1.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 127.758131,
            "range": "± 1.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 2.9431420000000004,
            "range": "± 18.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 38.104626,
            "range": "± 8.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 3.406004,
            "range": "± 21.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 4.462921,
            "range": "± 7.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.451799,
            "range": "± 10.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 0.692546,
            "range": "± 6.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 2.733806,
            "range": "± 1.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 7.097303999999999,
            "range": "± 6.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.6146469999999999,
            "range": "± 2.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 2.257922,
            "range": "± 0.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 15.142433,
            "range": "± 0.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 16.155994,
            "range": "± 0.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.39278,
            "range": "± 4.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 1.726925,
            "range": "± 3.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 10.206403,
            "range": "± 1.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 7d6d363fb08e"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "6ed187cf9d7ef3ebda3486bea27eb7a45d9262db",
          "message": "LSP-06: Make bench-gate block and record the runner's runs\n\nbench-gate only warned until the runner had shown that it passes\nunchanged code and fails a planted slowdown. It has, so a push that\nregresses now fails.\n\n- `block` is the default of `mode` for a dispatch and for a push, which\n  has no inputs; a test pins both. Another pins what keeps a failed or\n  planted run out of the history: the store job needs the gate, and its\n  condition has no status function.\n- A failed run is not stored, so a regression would keep main red for\n  ever. The way out is written down (doc/bench/README.md, \"When\n  bench-gate is red\"): fix or revert; or the owner accepts it and three\n  dispatches in `report` move the median of five, which a test pins; or\n  the orchestrator starts a baseline again when a corpus pin, the runner\n  class or a metric changed and not the product.\n- Creep stays a warning. Failing on it needs a fixed point, a second\n  budget per metric, so it is the owner's; the options are on the card.\n\nMeasured on GitHub's ubuntu-24.04 runner (4 CPUs, 16 GB), seven stored\nruns of unchanged code (small junit-framework, medium spring-framework)\nover four CPU models, two AMD and two Intel: the instruction counts\nspread by at most 0.14 % and the gating memory metrics by at most 3.0 %,\nand no comparison of 420 raises an alert; the wall times beside them\nwould fail 210. Planted: `always` failed (run 51004009201), `once`\npassed (run 51005562018).\n\nThe cold index there (run 51006859317, Intel Xeon 6975P-C): medium a\nmedian of 2,289 ms, within 2.5 s; large 13,446 ms, over 13 s, where the\nsandbox had 11,847 ms. The budget stands and is judged on the reference\nmachine, which has no recorded run; IDX-33 is the card.\n\nThat large row was not cold: the settles read 0 to 7 MiB from the disk,\nbecause the bench dropped the page cache seconds after the corpus was\nfetched, and the kernel drops only pages already written back. The bench\ncalls `sync` first now, and the row is to be run again.\n\nGate: just check.\n\nImpact: CI topology (a regression fails bench.yml on main, outside\nRequired).\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-22T08:33:11Z",
          "tree_id": "28204ebe4859d91989477d02575645f1573fc4a6",
          "url": "https://github.com/pzmi/jfastlsp/commit/6ed187cf9d7ef3ebda3486bea27eb7a45d9262db"
        },
        "date": 1797929521954,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 8188086299,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 6ed187cf9d7e; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 43314767,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 6ed187cf9d7e; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 8358698583,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 6ed187cf9d7e; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 33692926,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 6ed187cf9d7e; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 3646826009,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 6ed187cf9d7e; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 3561008313,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 6ed187cf9d7e; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 4068752315,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 6ed187cf9d7e; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1238775731,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 6ed187cf9d7e; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 115.36328125,
            "range": "± 1.0%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 6ed187cf9d7e; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 113.3828125,
            "range": "± 1.2%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 6ed187cf9d7e; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 28.20703125,
            "range": "± 8.0%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 6ed187cf9d7e"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 24.516927083333332,
            "range": "± 2.8%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 6ed187cf9d7e"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 21.832421875,
            "range": "± 1.9%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 6ed187cf9d7e; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 161.9049715,
            "range": "± 1.0%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 6ed187cf9d7e"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 573.027826,
            "range": "± 1.7%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 6ed187cf9d7e"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 1.601758,
            "range": "± 12.1%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 10 edits); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 6ed187cf9d7e"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 2.151211,
            "range": "± 14.4%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 10 edits); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 6ed187cf9d7e"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 1.4837209999999998,
            "range": "± 25.0%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 10 edits); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 6ed187cf9d7e"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 1.57272,
            "range": "± 50.2%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 10 edits); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 6ed187cf9d7e"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 339.401905,
            "range": "± 3.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 6ed187cf9d7e"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 111.172567,
            "range": "± 5.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 6ed187cf9d7e"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 3.504451,
            "range": "± 14.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 6ed187cf9d7e"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 57.965131,
            "range": "± 2.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 6ed187cf9d7e"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 2.9258219999999997,
            "range": "± 14.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 6ed187cf9d7e"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 4.62616,
            "range": "± 11.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 6ed187cf9d7e"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.462605,
            "range": "± 5.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 6ed187cf9d7e"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 0.615827,
            "range": "± 3.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 6ed187cf9d7e"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 3.868149,
            "range": "± 4.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 6ed187cf9d7e"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 8.336641,
            "range": "± 5.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 6ed187cf9d7e"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.635908,
            "range": "± 3.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 6ed187cf9d7e"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 2.379706,
            "range": "± 15.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 6ed187cf9d7e"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 19.446492,
            "range": "± 4.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 6ed187cf9d7e"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 21.75291,
            "range": "± 4.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 6ed187cf9d7e"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.30585999999999997,
            "range": "± 1.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 6ed187cf9d7e"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 1.415324,
            "range": "± 4.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 6ed187cf9d7e"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 8.369873,
            "range": "± 4.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 6ed187cf9d7e"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "fbb4d1191dec90e0a33e0d661c308fd25b893e21",
          "message": "BOOT-07: Say in CLAUDE.md what bench-gate judges\n\nCLAUDE.md said that any regression over 10 % fails bench-gate from M1.\nIt fails since LSP-06, and it judges the eleven metrics plan 1.7 names,\nsince no latency is steady enough on the runner. Red there is handled as\nred CI, and only the owner accepts a slower product. The list of\nsuperseded records gains 0009, in part, by 0040.\n\nImpact: agent instructions only.\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-22T09:17:37Z",
          "tree_id": "87e5eea0f028b81daa0677d8dfa7051eab3fa76b",
          "url": "https://github.com/pzmi/jfastlsp/commit/fbb4d1191dec90e0a33e0d661c308fd25b893e21"
        },
        "date": 1797932249287,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 8188111963,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit fbb4d1191dec; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40039450,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit fbb4d1191dec; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 8360745679,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit fbb4d1191dec; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 33680170,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit fbb4d1191dec; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 3647620459,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit fbb4d1191dec; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 3561729333,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit fbb4d1191dec; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 4072892362,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit fbb4d1191dec; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1238847526,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit fbb4d1191dec; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 112.7109375,
            "range": "± 1.6%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit fbb4d1191dec; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 112.7109375,
            "range": "± 1.6%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit fbb4d1191dec; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 33.84375,
            "range": "± 7.9%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit fbb4d1191dec"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 25.009114583333332,
            "range": "± 3.9%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit fbb4d1191dec"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 22.693359375,
            "range": "± 2.2%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit fbb4d1191dec; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 191.1251035,
            "range": "± 0.8%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit fbb4d1191dec"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 595.526337,
            "range": "± 0.8%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit fbb4d1191dec"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 2.094228,
            "range": "± 3.0%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 10 edits); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit fbb4d1191dec"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 2.448843,
            "range": "± 3.3%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 10 edits); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit fbb4d1191dec"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 2.123478,
            "range": "± 3.5%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 10 edits); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit fbb4d1191dec"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 2.3761569999999996,
            "range": "± 1.3%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 10 edits); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit fbb4d1191dec"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 536.3814030000001,
            "range": "± 1.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit fbb4d1191dec"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 183.39423,
            "range": "± 1.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit fbb4d1191dec"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 3.439505,
            "range": "± 14.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit fbb4d1191dec"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 76.947497,
            "range": "± 5.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit fbb4d1191dec"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 4.874428999999999,
            "range": "± 12.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit fbb4d1191dec"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 6.432455,
            "range": "± 28.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit fbb4d1191dec"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.627448,
            "range": "± 1.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit fbb4d1191dec"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 0.98866,
            "range": "± 25.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit fbb4d1191dec"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 3.605336,
            "range": "± 1.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit fbb4d1191dec"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 9.22946,
            "range": "± 9.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit fbb4d1191dec"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.802136,
            "range": "± 1.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit fbb4d1191dec"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 2.889903,
            "range": "± 1.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit fbb4d1191dec"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 1.258868,
            "range": "± 1.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit fbb4d1191dec"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.707466,
            "range": "± 4.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit fbb4d1191dec"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.527203,
            "range": "± 3.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit fbb4d1191dec"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 2.343262,
            "range": "± 4.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit fbb4d1191dec"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 13.270074,
            "range": "± 1.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit fbb4d1191dec"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "4de48dfc9195b489850d8deb44d2d60c22ef3ccf",
          "message": "EVAL-13: Add a one-command install and a field-test kit\n\nThe owner wants to try jfl on macOS, on a large repository with many\nworktrees, and there are no release binaries before REL-06.\n\n`cargo run --locked -p xtask -- install [--to DIR]` (or `just install`)\nbuilds the release jfl with --locked and renames it into cargo's bin,\nwhich rustup's installer puts on the PATH. It prints the version, which\nnow names the commit (JFL_COMMIT at build time, set only here), warns\nwhen another jfl comes first on the PATH, and prints the claude\n--plugin-dir line. It names a daemon that is already running and the kill\nthat stops it cleanly, and stops none: the handshake accepts any build of\nthe same protocol major, so the new jfl would go on using the old\ndaemon's code. There is no `cargo xtask` alias: it needs a cargo\nconfiguration file, which the gate refuses and land.sh would not land\n(ADR 0035's amendment, XT-08). install skips the gate's preflight: it\njudges nothing, and a person's own linker or compiler wrapper is fine.\n\ntools/field-test holds scenarios for an agent and a probe that checks\nanswers, isolation, freshness and latency over the existing worktrees. It\nwrites only in a worktree of its own with the project's hooks off, stops\nonly the daemon of its own state directory and waits for it before\nremoving that, also after a signal, and reports kinds of reason, never a\nmodule's name. Its self-test is a recipe outside `check`, since python3\nis not a pinned tool.\n\nThe README said there is no code yet; it now says what works, how to try\nit and what is known not to work. Two cards from the probe's first runs:\nLSP-11 (hover's unexplained `incomplete`, blocks LSP-06) and IDX-34 (one\nKotlin file makes every count incomplete).\n\nThe gate's pins move for tools/xtask/src/main.rs and the new install.rs;\nno stage, order or preflight rule changed. No bench: no index or query\npath changed. Type-checked for aarch64-apple-darwin with the C stubbed;\nnot run on macOS.\n\nImpact: jfl's version line names the commit of an installed build; new\ncommand xtask install; no protocol, index or gate-stage change.\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-22T10:35:17Z",
          "tree_id": "887b30d0868999d685ae24df61bb55d14cc59a54",
          "url": "https://github.com/pzmi/jfastlsp/commit/4de48dfc9195b489850d8deb44d2d60c22ef3ccf"
        },
        "date": 1797937471020,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 8188099656,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; junit-framework@e5198f9b098c; commit 4de48dfc9195; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40048741,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; junit-framework@e5198f9b098c; commit 4de48dfc9195; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 8360815523,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; junit-framework@e5198f9b098c; commit 4de48dfc9195; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 33680801,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; junit-framework@e5198f9b098c; commit 4de48dfc9195; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 3647609136,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; junit-framework@e5198f9b098c; commit 4de48dfc9195; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 3561723812,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; junit-framework@e5198f9b098c; commit 4de48dfc9195; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 4072871266,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; junit-framework@e5198f9b098c; commit 4de48dfc9195; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1238879775,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; junit-framework@e5198f9b098c; commit 4de48dfc9195; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 115.1328125,
            "range": "± 0.6%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; spring-framework@4cb62d893e09; commit 4de48dfc9195; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 115.1328125,
            "range": "± 0.6%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; spring-framework@4cb62d893e09; commit 4de48dfc9195; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 31.046875,
            "range": "± 2.6%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; spring-framework@4cb62d893e09; commit 4de48dfc9195"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 26.240885416666668,
            "range": "± 3.0%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; spring-framework@4cb62d893e09; commit 4de48dfc9195"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 22.79296875,
            "range": "± 1.9%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; spring-framework@4cb62d893e09; commit 4de48dfc9195; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 181.0447065,
            "range": "± 2.4%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; spring-framework@4cb62d893e09; commit 4de48dfc9195"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 582.0031125,
            "range": "± 2.1%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; spring-framework@4cb62d893e09; commit 4de48dfc9195"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 2.026826,
            "range": "± 4.9%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 10 edits); Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; spring-framework@4cb62d893e09; commit 4de48dfc9195"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 2.3096710000000003,
            "range": "± 1.2%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 10 edits); Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; spring-framework@4cb62d893e09; commit 4de48dfc9195"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 1.984477,
            "range": "± 5.2%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 10 edits); Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; spring-framework@4cb62d893e09; commit 4de48dfc9195"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 2.322344,
            "range": "± 8.9%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 10 edits); Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; spring-framework@4cb62d893e09; commit 4de48dfc9195"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 581.7240310000001,
            "range": "± 1.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; junit-framework@e5198f9b098c; commit 4de48dfc9195"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 203.995179,
            "range": "± 1.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; junit-framework@e5198f9b098c; commit 4de48dfc9195"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 4.472835,
            "range": "± 22.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; junit-framework@e5198f9b098c; commit 4de48dfc9195"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 71.822125,
            "range": "± 10.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; junit-framework@e5198f9b098c; commit 4de48dfc9195"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 3.067522,
            "range": "± 5.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; junit-framework@e5198f9b098c; commit 4de48dfc9195"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 6.003997,
            "range": "± 18.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; junit-framework@e5198f9b098c; commit 4de48dfc9195"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.625454,
            "range": "± 4.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; junit-framework@e5198f9b098c; commit 4de48dfc9195"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 1.167251,
            "range": "± 21.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; junit-framework@e5198f9b098c; commit 4de48dfc9195"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 3.895432,
            "range": "± 2.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; junit-framework@e5198f9b098c; commit 4de48dfc9195"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 9.66997,
            "range": "± 10.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; junit-framework@e5198f9b098c; commit 4de48dfc9195"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.766111,
            "range": "± 2.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; junit-framework@e5198f9b098c; commit 4de48dfc9195"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 3.25833,
            "range": "± 3.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; junit-framework@e5198f9b098c; commit 4de48dfc9195"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 1.247627,
            "range": "± 1.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; junit-framework@e5198f9b098c; commit 4de48dfc9195"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.722315,
            "range": "± 12.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; junit-framework@e5198f9b098c; commit 4de48dfc9195"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.531589,
            "range": "± 2.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; junit-framework@e5198f9b098c; commit 4de48dfc9195"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 2.309052,
            "range": "± 1.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; junit-framework@e5198f9b098c; commit 4de48dfc9195"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 13.665429,
            "range": "± 1.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; junit-framework@e5198f9b098c; commit 4de48dfc9195"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "e49c4e372c41c6ebd96de0fff43847ad7a305e80",
          "message": "DEC-06: Record the build order after M1 and the memory waiver\n\nThe owner decided both on 2026-12-22, asked for the memory exception for\nM1 and for the build order after M1: \"I approve but optimising memory is\nfast follow up\".\n\nThe waiver (BOOT-08). M1 may pass with plan 1.7's large syntax-tier\nmemory row open: 250 MB, about 499 MiB measured since IDX-29. The budget\nis unchanged and the row stays over. The work starts right after M1,\nbeside the CLI, in the order IDX-29 advised: IDX-23 with the new IDX-36\n(compact summaries, one block each) for one bump of the store's format,\nthen IDX-37 (flat name tables), then IDX-38 (measure, and reference\nsites on disk only if still over). By IDX-29's arithmetic the row may\nstill be missed after all of it, and the owner then decides. LSP-06 no\nlonger waits for the row; the cold large index (IDX-33) is not waived.\n\nThe order (ADR 0042). The CLI comes first, in two steps, because it is\nthe only carrier that can say what is proved and complete, and the one\nthat works in cloud sessions; refs and def also take a name, and the\ncompact output is what agents are taught. Incoming calls follow at once\n(IDX-35, split from REL-01), since the index can answer them today;\noutgoing calls need the resolver and are refused with a reason until\nthen. M3 and M4 keep their order, with a spike beside M3 (SEM-09). LSP\noperations the client's tool cannot call are not built; plan 1.4 lists\nthem. The DEC-06 card holds what reopens the order; E0 confirms it.\n\nADR 0042 supersedes nothing: ADR 0034 left this order to DEC-06, and ADR\n0009 names only referencesMode as decided from E0. ADR 0041 stays\nProposed, and creep in the bench gate stays the owner's to choose.\n\nIDX-14 no longer teaches `jfl sync` or `--json`. IDX-34 had a card and\nno row in the overview; it gets one.\n\nGate: just check.\n\nImpact: none (docs). The cards it changes will affect the CLI, LSP\ncapabilities and the store's format.\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-22T11:19:34Z",
          "tree_id": "b6b1ed42cc55405dc494de3768b888378a67129e",
          "url": "https://github.com/pzmi/jfastlsp/commit/e49c4e372c41c6ebd96de0fff43847ad7a305e80"
        },
        "date": 1797940090797,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 8188150217,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit e49c4e372c41; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40025081,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit e49c4e372c41; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 8360761375,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit e49c4e372c41; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 33716112,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit e49c4e372c41; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 3647593334,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit e49c4e372c41; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 3561709120,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit e49c4e372c41; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 4072726512,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit e49c4e372c41; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1238858194,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit e49c4e372c41; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 117.7578125,
            "range": "± 1.0%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit e49c4e372c41; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 117.7578125,
            "range": "± 1.0%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit e49c4e372c41; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 27.30078125,
            "range": "± 13.2%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit e49c4e372c41"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 23.772135416666668,
            "range": "± 11.9%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit e49c4e372c41"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 22.66484375,
            "range": "± 1.7%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit e49c4e372c41; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 141.89957600000002,
            "range": "± 13.8%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit e49c4e372c41"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 416.555354,
            "range": "± 6.2%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit e49c4e372c41"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 1.600386,
            "range": "± 2.3%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 10 edits); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit e49c4e372c41"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 1.989342,
            "range": "± 4.0%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 10 edits); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit e49c4e372c41"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 1.576862,
            "range": "± 2.6%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 10 edits); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit e49c4e372c41"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 1.673725,
            "range": "± 2.9%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 10 edits); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit e49c4e372c41"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 374.915476,
            "range": "± 1.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit e49c4e372c41"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 130.972268,
            "range": "± 1.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit e49c4e372c41"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 3.74333,
            "range": "± 11.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit e49c4e372c41"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 42.740515,
            "range": "± 9.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit e49c4e372c41"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 3.244198,
            "range": "± 18.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit e49c4e372c41"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 4.935275,
            "range": "± 18.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit e49c4e372c41"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.452542,
            "range": "± 7.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit e49c4e372c41"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 0.710545,
            "range": "± 2.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit e49c4e372c41"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 2.636912,
            "range": "± 1.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit e49c4e372c41"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 6.651122,
            "range": "± 7.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit e49c4e372c41"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.5927420000000001,
            "range": "± 2.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit e49c4e372c41"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 2.248635,
            "range": "± 0.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit e49c4e372c41"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 0.932737,
            "range": "± 1.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit e49c4e372c41"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.161848,
            "range": "± 10.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit e49c4e372c41"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.392876,
            "range": "± 3.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit e49c4e372c41"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 1.897622,
            "range": "± 4.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit e49c4e372c41"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 10.473699,
            "range": "± 5.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit e49c4e372c41"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "69c0ab9414b3bd77fceebf2ffd1b42bf73cb169d",
          "message": "IDX-33: Take 7 % off the index's own work\n\nThe cold index of the large tier takes 13.6 to 13.9 s on the bench runner\nagainst plan §1.7's 13 s, and the CPU is the limit. The profile, on large\nand on medium (doc/bench/README.md): one shape, tree-sitter's parse 70 % of\nthe instructions, its lexer alone 30 %, our extraction the rest.\n\nWhat the extraction no longer does:\n- walk into imports, plain strings and character literals, which hold\n  nothing it captures (one with an error, a comment or a template is walked);\n- walk an argument list to count it when its child counts say how many;\n- read a file byte by byte for deep nesting and Unicode escapes;\n- carry a string in every candidate site, search the excluded places once a\n  site, and sort the bare and type names, which the walk meets in order.\n\nInstructions: large -7.2 %, medium -6.6 %, small's `index` -7.3 % and\n`open` -7.1 %; each change's own share is in doc/bench/README.md. The\nsummaries and diagnostics of every file of the three corpora are the same\nbefore and after, and so are those of 14,024 randomly edited files.\n\nThat projects to about 13.0 s for large on the runner: the budget. The rest\nis the C code. Its compiler flags gave nothing; profile-guided optimisation\nand a fix of the grammar's generated lexer would, and an advisor recommends that\nneither changes the build before M1. The fix goes upstream, REL-06 times the\nother, and IDX-40 (new) starts the index during the first answer.\n\nThe runner's rows from a cold cache (run 51015828328) replace the warm\nones in doc/bench/README.md and doc/eval/m1.md.\n\nImpact: speed. Nothing on the protocol, `--json`, LSP or the store's keys.\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-22T12:25:35Z",
          "tree_id": "1978b4223ba7b1958c47abdbc6237dbcb1fda7f0",
          "url": "https://github.com/pzmi/jfastlsp/commit/69c0ab9414b3bd77fceebf2ffd1b42bf73cb169d"
        },
        "date": 1797943698244,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7593460608,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 69c0ab9414b3; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40048737,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 69c0ab9414b3; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 7767113481,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 69c0ab9414b3; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 33670496,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 69c0ab9414b3; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 3627004441,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 69c0ab9414b3; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 3541659608,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 69c0ab9414b3; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 4054562592,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 69c0ab9414b3; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1238764983,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 69c0ab9414b3; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 111.96484375,
            "range": "± 1.8%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 69c0ab9414b3; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 111.96484375,
            "range": "± 1.8%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 69c0ab9414b3; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 34.609375,
            "range": "± 2.1%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 69c0ab9414b3"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 26.494791666666668,
            "range": "± 2.0%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 69c0ab9414b3"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 23.46484375,
            "range": "± 1.0%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 69c0ab9414b3; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 185.727964,
            "range": "± 1.6%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 69c0ab9414b3"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 625.205099,
            "range": "± 0.9%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 69c0ab9414b3"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 1.658948,
            "range": "± 2.2%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 10 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 69c0ab9414b3"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 1.896292,
            "range": "± 6.3%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 10 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 69c0ab9414b3"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 1.71525,
            "range": "± 1.8%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 10 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 69c0ab9414b3"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 1.980987,
            "range": "± 14.8%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 10 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 69c0ab9414b3"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 406.773049,
            "range": "± 1.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 69c0ab9414b3"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 135.46007,
            "range": "± 3.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 69c0ab9414b3"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 4.37331,
            "range": "± 23.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 69c0ab9414b3"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 71.78631100000001,
            "range": "± 3.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 69c0ab9414b3"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 4.439577999999999,
            "range": "± 18.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 69c0ab9414b3"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 6.600415,
            "range": "± 20.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 69c0ab9414b3"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.622018,
            "range": "± 1.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 69c0ab9414b3"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 0.82053,
            "range": "± 2.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 69c0ab9414b3"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 3.130086,
            "range": "± 8.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 69c0ab9414b3"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 7.921612999999999,
            "range": "± 12.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 69c0ab9414b3"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.694785,
            "range": "± 1.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 69c0ab9414b3"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 2.276041,
            "range": "± 4.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 69c0ab9414b3"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 1.009449,
            "range": "± 0.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 69c0ab9414b3"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.33488,
            "range": "± 3.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 69c0ab9414b3"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.402554,
            "range": "± 1.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 69c0ab9414b3"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 1.726497,
            "range": "± 1.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 69c0ab9414b3"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 10.262005,
            "range": "± 2.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 69c0ab9414b3"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "e5f10d28be597a2e15f6fcdc16d77b5fce17da78",
          "message": "LSP-11: Say in hover why the reference counts are incomplete\n\nA declaration's hover said `exact`, then `references: 12 exact, 3 possible,\nincomplete`, with no reason anywhere: the status line's reasons are the\ndefinition's, and the counts have their own. An agent could not tell\n\"Kotlin files are not read\", which lasts, from \"still indexing\", which a\nsecond question settles.\n\nThe counts now carry their reasons, each with whether it passes by itself,\nand hover says them beside the counts: `incomplete: 154 files in other\nlanguages not indexed` lasts, `incomplete for now: deadline` is worth\nasking again. Hover is paid for in tokens on every call, so the\nstatus line's reasons, when all of one sort, are `as above`, and past\nthree of a sort they are counted.\n\n\"Partly indexed\" is said both of files not read yet and of files no\nindexer can read. The first passes and the second never does, so the\nanswer says whether the view is still being indexed. Changes not known to\nbe seen never clear on a view that is not watched, or whose cookie cannot\nbe written, so there they last, as \"filesystem not watched\" does: a wrong\n`for now` would have an agent ask for ever.\n\nA count of one now reads `1 file`, not `1 files`. Card LSP-12 is new:\ndeclarations inside a body get a null hover and null references.\n\n`schema_version` stays 1.0, since no carrier prints a result before the\nCLI. The handshake, status and version-mismatch goldens move only by the\nprotocol's minor, and jfl.references.response only by `1 root`. The new fixture's Kotlin file is in buildSrc, which only\nbuild logic sees, so no other transcript changes.\n\nImpact: protocol 1.2 (additive: `references.reasons` in `jfl/hover`);\nhover's text and the wording of reasons; the plugin's skill; the field-test probe's summary.\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-22T13:53:09Z",
          "tree_id": "751055cfe0ce7febea5facaf47b8b9386f347183",
          "url": "https://github.com/pzmi/jfastlsp/commit/e5f10d28be597a2e15f6fcdc16d77b5fce17da78"
        },
        "date": 1797949010651,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7593432653,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit e5f10d28be59; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40048467,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit e5f10d28be59; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 7767153803,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit e5f10d28be59; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 33673916,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit e5f10d28be59; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 3627048186,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit e5f10d28be59; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 3541636997,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit e5f10d28be59; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 4054489444,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit e5f10d28be59; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1238767296,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit e5f10d28be59; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 112.65234375,
            "range": "± 0.5%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit e5f10d28be59; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 112.65234375,
            "range": "± 0.5%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit e5f10d28be59; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 31.078125,
            "range": "± 11.3%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit e5f10d28be59"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 26.49609375,
            "range": "± 5.0%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit e5f10d28be59"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 22.765625,
            "range": "± 1.6%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit e5f10d28be59; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 228.4636405,
            "range": "± 1.2%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit e5f10d28be59"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 707.23206,
            "range": "± 0.2%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit e5f10d28be59"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 2.262042,
            "range": "± 21.3%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 10 edits); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit e5f10d28be59"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 2.617252,
            "range": "± 57.6%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 10 edits); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit e5f10d28be59"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 2.243806,
            "range": "± 16.2%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 10 edits); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit e5f10d28be59"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 2.300031,
            "range": "± 23.6%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 10 edits); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit e5f10d28be59"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 553.092482,
            "range": "± 0.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit e5f10d28be59"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 189.164342,
            "range": "± 1.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit e5f10d28be59"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 5.469642,
            "range": "± 10.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit e5f10d28be59"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 82.311346,
            "range": "± 15.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit e5f10d28be59"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 5.307272,
            "range": "± 24.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit e5f10d28be59"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 7.891791,
            "range": "± 24.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit e5f10d28be59"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.7676090000000001,
            "range": "± 1.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit e5f10d28be59"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 0.990474,
            "range": "± 2.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit e5f10d28be59"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 3.717962,
            "range": "± 4.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit e5f10d28be59"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 10.015691,
            "range": "± 5.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit e5f10d28be59"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.856074,
            "range": "± 0.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit e5f10d28be59"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 2.850216,
            "range": "± 5.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit e5f10d28be59"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 1.242433,
            "range": "± 0.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit e5f10d28be59"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.7837809999999998,
            "range": "± 15.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit e5f10d28be59"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.53699,
            "range": "± 2.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit e5f10d28be59"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 2.23648,
            "range": "± 2.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit e5f10d28be59"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 13.575271,
            "range": "± 2.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit e5f10d28be59"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "551b34ff281fa101de2658a206a7ed8040ca0c90",
          "message": "IDX-39: Keep what is behind a symbolic link out of a view\n\nThe change fuzzer (IDX-32) found a tracked directory in an ignored one,\nreplaced by a link out of the worktree: symbols and references named the\nfile behind it under complete=true. A tracked file that is itself a link\nthere left every answer incomplete for ever. A scan dropped the tracked\npaths behind the links the walk met, and the walk enters no ignored\ndirectory. A third way needed nothing ignored: a listed file replaced by\na link under an open view is a file event, and its read followed the link.\n\nThe rule is now one: a path is in a view only if no component of it below\nthe root is a link, however it was found. The SourceTree port holds it,\nnot the scan: read, stat and prefetch find nothing behind a link in the\ncall that opens the path (openat2 with RESOLVE_NO_SYMLINKS, a walk by\nhand where a sandbox refuses it, O_NOFOLLOW_ANY on macOS), so no change\nfits between a check and the read. Such a path is then a tracked file\nthat is not on the disk, which the view service already had right, and\nthe stat before each pin sees a real one come back. An lstat of each\ncomponent in the scan was weighed: it races with the read, costs a stat\nper directory and leaves the third way open.\n\nThe views model is untouched: which files a view holds is its input. The\nsource_tree contract gains the rule, with implementations that break it,\nand runs a second time with openat2 refused. README and the plugin's\nskill say that files reachable only through a link are in no answer.\nA .gitignore that is a link, found by the review, is card IDX-41.\nNo new dependency: rustix is the crate's already.\n\nImpact: complete=true no longer names text outside the worktree, and no\nsource file outside one is read for a view. No stat more per listed file;\njfl-instructions small: walk unchanged, open -0.06 %; definition p50\nwithin noise; a stat before a pin 1.0 to 1.6 us.\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-22T14:09:31Z",
          "tree_id": "f26d8cc6cdfc164270a43bedafa3f7704c32e77b",
          "url": "https://github.com/pzmi/jfastlsp/commit/551b34ff281fa101de2658a206a7ed8040ca0c90"
        },
        "date": 1797949716822,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7593421485,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 551b34ff281f; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40039525,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 551b34ff281f; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 7762705911,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 551b34ff281f; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 33669586,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 551b34ff281f; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 3626093140,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 551b34ff281f; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 3540700656,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 551b34ff281f; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 4054485021,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 551b34ff281f; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1236062456,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 551b34ff281f; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 114.37890625,
            "range": "± 2.3%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 551b34ff281f; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 109.23828125,
            "range": "± 1.3%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 551b34ff281f; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 34.37109375,
            "range": "± 9.0%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 551b34ff281f"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 28.509114583333332,
            "range": "± 5.4%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 551b34ff281f"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 23.58125,
            "range": "± 0.5%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 551b34ff281f; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 170.66058449999997,
            "range": "± 1.9%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 551b34ff281f"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 544.0587315,
            "range": "± 2.0%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 551b34ff281f"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 1.440137,
            "range": "± 18.8%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 10 edits); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 551b34ff281f"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 2.12262,
            "range": "± 4.7%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 10 edits); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 551b34ff281f"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 1.407979,
            "range": "± 1.8%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 10 edits); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 551b34ff281f"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 1.46859,
            "range": "± 5.6%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 10 edits); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 551b34ff281f"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 330.14034799999996,
            "range": "± 2.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 551b34ff281f"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 108.158761,
            "range": "± 6.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 551b34ff281f"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 3.87018,
            "range": "± 14.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 551b34ff281f"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 60.8595,
            "range": "± 7.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 551b34ff281f"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 3.348657,
            "range": "± 35.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 551b34ff281f"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 5.1934629999999995,
            "range": "± 14.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 551b34ff281f"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.484732,
            "range": "± 1.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 551b34ff281f"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 0.6318349999999999,
            "range": "± 19.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 551b34ff281f"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 2.1883250000000003,
            "range": "± 1.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 551b34ff281f"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 5.842063,
            "range": "± 9.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 551b34ff281f"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.567377,
            "range": "± 1.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 551b34ff281f"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 1.815782,
            "range": "± 2.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 551b34ff281f"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 0.8880309999999999,
            "range": "± 1.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 551b34ff281f"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.114534,
            "range": "± 28.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 551b34ff281f"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.303018,
            "range": "± 4.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 551b34ff281f"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 1.3067650000000002,
            "range": "± 3.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 551b34ff281f"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 7.861152,
            "range": "± 1.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 551b34ff281f"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "d5a1d302424980d4beb679d1122f02f823a19001",
          "message": "IDX-32: Fuzz the daemon's answers against the disk\n\nEach scripted freshness test needed someone to think of its case. LSP-10's\nreview wrote a fuzzer instead, and it found wrong answers no script had.\nThis is that fuzzer as a test: seeded bursts of changes to a small tree\nwith linked worktrees in it, a real daemon asked for symbols or references\nat once after each, every answer held to the rules read off the disk. It\nhas already found IDX-39.\n\nThe oracle shares no code with the product, says what it models and what it\nleaves out, and has tests of its own on hand-made trees. A wrong\ncomplete=true (or a file of another worktree) and an answer that never\nbecomes right are told apart, and both fail. A failure prints the seed, the\nlast changes, the disk and the command that makes the changes again; the\nrace with the daemon is not the seed's, so a replay may need several runs.\n\nSix fixed runs of 60 bursts are in check. just fuzz-changes runs 50 seeds\nof 150 and shrinks what fails. The long run is compiled only with a\nfeature, so no variable in the environment changes what the gate runs.\nSeeds 45, 2 and 1 each fail on one of LSP-10's three planted defects.\n\nSplitMix64 rather than proptest: a fixed seed must mean the same plan after\na dependency moves, and dropping runs of changes starts far fewer daemons\nthan shrinking each value. No new dependency.\n\nSwitched off by one constant each until their cards land: a .gitignore that\nis a link (IDX-41) and asking a worktree made again at an old path (IDX-30).\n\nGate: just check.\nImpact: none on the product; 11 to 19 s more in integration-tests.\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-22T15:19:54Z",
          "tree_id": "54dda710b0b40fcc5ab2bcb0c7c54eec5d443ed9",
          "url": "https://github.com/pzmi/jfastlsp/commit/d5a1d302424980d4beb679d1122f02f823a19001"
        },
        "date": 1797953963348,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7593444995,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d5a1d3024249; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40048672,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d5a1d3024249; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 7762514298,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d5a1d3024249; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 33659452,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d5a1d3024249; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 3626058089,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d5a1d3024249; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 3540699018,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d5a1d3024249; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 4054437672,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d5a1d3024249; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1236060111,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d5a1d3024249; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 115.76953125,
            "range": "± 1.5%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit d5a1d3024249; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 115.76953125,
            "range": "± 1.5%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit d5a1d3024249; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 35.125,
            "range": "± 13.4%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit d5a1d3024249"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 26.647135416666668,
            "range": "± 3.8%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit d5a1d3024249"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 23.571875,
            "range": "± 2.2%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit d5a1d3024249; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 183.282987,
            "range": "± 2.0%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit d5a1d3024249"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 591.64021,
            "range": "± 1.3%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit d5a1d3024249"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 1.632186,
            "range": "± 1.7%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 10 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit d5a1d3024249"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 2.185823,
            "range": "± 3.4%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 10 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit d5a1d3024249"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 1.658679,
            "range": "± 1.7%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 10 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit d5a1d3024249"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 1.799959,
            "range": "± 3.4%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 10 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit d5a1d3024249"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 412.990129,
            "range": "± 1.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d5a1d3024249"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 136.943254,
            "range": "± 1.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d5a1d3024249"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 3.490833,
            "range": "± 13.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d5a1d3024249"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 68.76263200000001,
            "range": "± 9.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d5a1d3024249"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 4.80647,
            "range": "± 32.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d5a1d3024249"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 5.9341539999999995,
            "range": "± 34.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d5a1d3024249"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.607066,
            "range": "± 2.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d5a1d3024249"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 0.859178,
            "range": "± 10.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d5a1d3024249"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 2.761486,
            "range": "± 1.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d5a1d3024249"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 7.550476000000001,
            "range": "± 5.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d5a1d3024249"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.6716810000000001,
            "range": "± 1.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d5a1d3024249"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 2.228078,
            "range": "± 0.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d5a1d3024249"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 1.022128,
            "range": "± 0.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d5a1d3024249"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.339788,
            "range": "± 17.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d5a1d3024249"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.411598,
            "range": "± 2.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d5a1d3024249"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 1.749553,
            "range": "± 1.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d5a1d3024249"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 10.138859,
            "range": "± 0.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d5a1d3024249"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "6921e98594076926d7c3a81f4665e082914e5611",
          "message": "IDX-30: Close a deleted worktree's view and free it\n\nNothing ever removed a view, so a daemon kept about 21 MiB on medium for\nevery worktree an agent made, asked about and deleted. A view is now of\nthe directory it was opened on, not of its path: once that directory is no\nlonger a worktree's root there (deleted, moved away, replaced, or its .git\ngone or naming another repository), the view is closed with everything it\nowns, and one made at the path again opens afresh from generation 1.\n\nThe trigger is a look at the root, one or two lstats: on the run loop's\nexisting tick for every open view, and beside each request's resolve for\nits own. The watch's events alone are not enough: nobody takes them while\nnobody asks, a deletion is raised only once no process stands in the\ndirectory, and a moved parent raises nothing. The tick sends one job for\nall the roots and a later tick takes what it saw; the loop never waits for\nit and no second one starts, so a mount that hangs keeps one of the pool's\nfour threads and stops neither other repositories nor SIGTERM.\n\nGone has to be proven. The mount the root was on must still be there and\nshow no directory, or another by device, inode and birth time (ext4 reuses\nthe inode at once). Unmounted, refused, failed or silent, the view stays.\nAnother filesystem mounted over the root is a lost watch: the view takes\nwhat is there now. Where no birth time is kept, a directory made again can\nlook the same, its files' stats included, so the rescan after a lost watch\nor an overflow there trusts no stat. A descriptor on the root would tell\nmore, but would keep its filesystem from being unmounted.\n\nA view a request or a sync uses is never closed, and no request starts on\none whose directory went. The model came first: turnRoot and turnView in\nformal/views.qnt, the invariant NoStaleView, two scenarios, three broken\ncontrols, and two more in the driver. GenerationsIncrease is narrower: it\nholds for pinned requests, no longer for done ones, since a view opened\nagain counts from 1. At length 4 the model costs 63 % more CPU than\nbefore; length 5 is estimated at 22 to 48 min on a runner and unmeasured.\n\nNo cookie is written into a root whose .git is gone: it made the last\nrmdir of `git worktree remove` fail under constant requests (27 of 500\nbefore, 0 of 500 now). There is no cap and no idle close: what stays open\nexists and was asked about (plan 5.9). Service::tick has no default, so a\nwrapper that forgets it does not compile. The change fuzzer now asks\nworktrees made again at a path another had.\n\nNo new dependency. Gate: just check, just mount-tests.\n\nImpact: a long-lived daemon's memory is flat over worktrees that come and\ngo (medium: 131 to 142 MiB over 30 cycles, 20.7 MiB kept per cycle before);\nbench-gate's instruction counts are within 0.03 % and its memory metrics\nwithin noise. A view's generation numbers restart when its worktree is made\nagain.\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-22T17:31:00Z",
          "tree_id": "977538a4ee0c7a7db9d54d376a3fda30462d4e96",
          "url": "https://github.com/pzmi/jfastlsp/commit/6921e98594076926d7c3a81f4665e082914e5611"
        },
        "date": 1797962324617,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7593500649,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 6921e9859407; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40048434,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 6921e9859407; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 7762600564,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 6921e9859407; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 33661806,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 6921e9859407; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 3625419422,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 6921e9859407; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 3540060506,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 6921e9859407; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 4050022066,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 6921e9859407; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1236031174,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 6921e9859407; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 116.25390625,
            "range": "± 1.5%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 6921e9859407; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 116.25390625,
            "range": "± 1.5%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 6921e9859407; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 31.38671875,
            "range": "± 6.4%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 6921e9859407"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 26.166666666666668,
            "range": "± 5.1%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 6921e9859407"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 23.49140625,
            "range": "± 2.3%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 6921e9859407; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 181.801272,
            "range": "± 3.1%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 6921e9859407"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 503.0997385,
            "range": "± 1.2%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 6921e9859407"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 1.884674,
            "range": "± 6.3%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 10 edits); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 6921e9859407"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 2.121027,
            "range": "± 2.9%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 10 edits); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 6921e9859407"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 1.906627,
            "range": "± 2.4%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 10 edits); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 6921e9859407"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 2.0786390000000003,
            "range": "± 2.0%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 10 edits); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 6921e9859407"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 458.020393,
            "range": "± 1.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 6921e9859407"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 157.10779,
            "range": "± 2.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 6921e9859407"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 3.523328,
            "range": "± 27.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 6921e9859407"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 67.773523,
            "range": "± 15.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 6921e9859407"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 3.47658,
            "range": "± 16.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 6921e9859407"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 5.804839,
            "range": "± 7.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 6921e9859407"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.589301,
            "range": "± 2.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 6921e9859407"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 0.897034,
            "range": "± 5.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 6921e9859407"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 3.109192,
            "range": "± 0.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 6921e9859407"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 8.339252,
            "range": "± 6.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 6921e9859407"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.755802,
            "range": "± 0.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 6921e9859407"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 2.802588,
            "range": "± 1.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 6921e9859407"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 1.195014,
            "range": "± 1.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 6921e9859407"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.6364610000000002,
            "range": "± 4.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 6921e9859407"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.468357,
            "range": "± 4.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 6921e9859407"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 1.929205,
            "range": "± 5.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 6921e9859407"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 10.381456,
            "range": "± 6.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 6921e9859407"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "2cda556fde38bf9d53eaa25364e9cd0b1f1adb3d",
          "message": "IDX-42: Read a .gitignore line as Git reads it\n\nThe ignore crate expands braces and Git does not, so {A,B}.java in a\n.gitignore hid A.java and B.java, which Git shows, and symbols and\nreferences left them out under complete=true. A run of three stars, a\nclass that does not close and a backslash at the end lost files too.\nAll of it was there before IDX-41; its review found it.\n\npattern.rs reads each line by the rules of Git's dir.c and wildmatch.c\nand writes it again as a glob the crate reads the same way: literals\nescaped, classes spelled as the bytes they match, *** as ** between\nslashes and * elsewhere, a pattern that can match nothing left out. The\nmatching stays the crate's, for every tree, so there is no second path\nthat only odd lines take. A line no glob is known for hides nothing, and\none that starts with ! lets everything below its directory show.\n\nWeighed: a gap for a tree with such a line, never complete again;\nescaping the braces alone, which leaves the rest wrong; gix-glob, a port\nof wildmatch: new dependencies, and each pattern tried in turn for each\npath.\n\nCompared with Git 2.43.0 on 6,400 random trees, 3,400 of odd pieces: no\nfile Git shows is hidden. Left for a card: core.ignoreCase, Git's default\non macOS, under which !keep.java shows Keep.java again.\n\nImpact: complete=true no longer leaves out a file because of how an\nignore pattern is written. The walk costs what it did (40.05 M\ninstructions on small for 39.96 M).\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-22T18:00:18Z",
          "tree_id": "5a24c06b772df53d9b67f5dd095761401f3b57d6",
          "url": "https://github.com/pzmi/jfastlsp/commit/2cda556fde38bf9d53eaa25364e9cd0b1f1adb3d"
        },
        "date": 1797963754916,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7593477786,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2cda556fde38; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40151851,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2cda556fde38; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 7762700506,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2cda556fde38; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 33667058,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2cda556fde38; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 3625592562,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2cda556fde38; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 3540214000,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2cda556fde38; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 4050253560,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2cda556fde38; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1236196245,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2cda556fde38; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 109.953125,
            "range": "± 3.7%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 2cda556fde38; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 109.953125,
            "range": "± 3.7%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 2cda556fde38; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 34.4609375,
            "range": "± 2.9%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 2cda556fde38"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 28.2421875,
            "range": "± 3.0%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 2cda556fde38"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 23.2984375,
            "range": "± 0.4%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 2cda556fde38; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 202.041373,
            "range": "± 0.3%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 2cda556fde38"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 627.2096385,
            "range": "± 0.6%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 2cda556fde38"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 2.074626,
            "range": "± 3.1%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 10 edits); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 2cda556fde38"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 2.57543,
            "range": "± 18.7%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 10 edits); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 2cda556fde38"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 2.129171,
            "range": "± 2.9%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 10 edits); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 2cda556fde38"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 2.315607,
            "range": "± 14.9%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 10 edits); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 2cda556fde38"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 524.4315760000001,
            "range": "± 2.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2cda556fde38"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 178.294865,
            "range": "± 3.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2cda556fde38"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 4.1500189999999995,
            "range": "± 15.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2cda556fde38"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 74.13109,
            "range": "± 6.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2cda556fde38"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 4.562621,
            "range": "± 19.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2cda556fde38"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 6.431044,
            "range": "± 29.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2cda556fde38"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.669753,
            "range": "± 3.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2cda556fde38"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 1.1495920000000002,
            "range": "± 19.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2cda556fde38"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 4.153721,
            "range": "± 3.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2cda556fde38"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 10.018354,
            "range": "± 5.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2cda556fde38"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.837438,
            "range": "± 1.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2cda556fde38"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 3.372121,
            "range": "± 4.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2cda556fde38"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 1.325054,
            "range": "± 0.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2cda556fde38"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.815371,
            "range": "± 13.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2cda556fde38"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.541563,
            "range": "± 3.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2cda556fde38"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 2.283535,
            "range": "± 6.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2cda556fde38"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 13.027964,
            "range": "± 18.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2cda556fde38"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "e61920dbab10981ba8440fcdcaa26445680079d3",
          "message": "IDX-42: Hide only what Git hides before and after 2.52\n\nGit 2.52 changed how it reads stars right after a plain name. lib**/x\nwas lib and then **/x, across directories; since then match_pathname\nkeeps the name's last character with the rest, so it is lib*/x. jfl read\nit the old way only, and with a newer Git hid files Git shows under\ncomplete=true. CI found it, with Git 2.56.1; it was developed on 2.43.0.\n\nThe old reading matches all that the new one does. So a line that hides\nis now read the new way and one that starts with ! the old way, and no\nGit shows a file that is hidden here. A file on which the two differ is\nlisted, one more than one of them shows. Git's version is not asked for.\nThe same goes for a slash written \\/ after the stars.\n\nThis is the only change to how a pattern is read from 2.43.0 to 2.56.1,\nby a diff of dir.c, wildmatch.c and ctype.c. The test against the\ninstalled Git still allows nothing hidden, and more only for named files\nof five named lines; another test holds both readings whatever Git is\ninstalled.\n\nImpact: complete=true no longer leaves out a file that Git 2.52 or later\nshows. With an older Git such a line hides less than before.\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-22T18:55:25Z",
          "tree_id": "70d4df6c577cdd317a3bccc00936a6004001e008",
          "url": "https://github.com/pzmi/jfastlsp/commit/e61920dbab10981ba8440fcdcaa26445680079d3"
        },
        "date": 1797967043736,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7593480081,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit e61920dbab10; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40115444,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit e61920dbab10; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 7762637595,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit e61920dbab10; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 33682224,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit e61920dbab10; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 3625577048,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit e61920dbab10; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 3540202234,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit e61920dbab10; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 4050208330,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit e61920dbab10; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1235984145,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit e61920dbab10; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 111.26953125,
            "range": "± 1.3%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit e61920dbab10; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 111.26953125,
            "range": "± 1.3%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit e61920dbab10; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 34.26171875,
            "range": "± 9.3%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit e61920dbab10"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 28.319010416666668,
            "range": "± 2.4%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit e61920dbab10"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 24.2390625,
            "range": "± 1.0%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit e61920dbab10; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 146.8128945,
            "range": "± 8.8%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit e61920dbab10"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 445.8212645,
            "range": "± 1.3%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit e61920dbab10"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 1.523363,
            "range": "± 3.4%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 10 edits); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit e61920dbab10"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 1.899113,
            "range": "± 2.5%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 10 edits); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit e61920dbab10"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 1.53214,
            "range": "± 2.4%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 10 edits); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit e61920dbab10"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 1.600731,
            "range": "± 1.7%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 10 edits); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit e61920dbab10"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 352.89217699999995,
            "range": "± 2.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit e61920dbab10"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 123.519388,
            "range": "± 1.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit e61920dbab10"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 3.846847,
            "range": "± 36.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit e61920dbab10"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 43.311605,
            "range": "± 9.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit e61920dbab10"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 2.9712509999999996,
            "range": "± 21.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit e61920dbab10"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 5.890548,
            "range": "± 30.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit e61920dbab10"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.449666,
            "range": "± 10.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit e61920dbab10"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 0.6758219999999999,
            "range": "± 10.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit e61920dbab10"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 2.605795,
            "range": "± 0.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit e61920dbab10"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 7.034235,
            "range": "± 4.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit e61920dbab10"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.601923,
            "range": "± 1.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit e61920dbab10"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 2.221444,
            "range": "± 1.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit e61920dbab10"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 0.937674,
            "range": "± 1.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit e61920dbab10"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.169593,
            "range": "± 7.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit e61920dbab10"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.380232,
            "range": "± 5.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit e61920dbab10"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 1.65805,
            "range": "± 1.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit e61920dbab10"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 9.920596,
            "range": "± 3.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit e61920dbab10"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "68c9c0798d0cc1fc6ef434c9168977e9c9f051fc",
          "message": "IDX-30: Call a cookie missed for a moment passing\n\nThe second review's follow-ups. A cookie that finds the root's `.git`\naway set `cookie_refused`, so hover called the answer lastingly\nincomplete though the next request answers it whole. `NotFound` is now\ntold from a worktree that takes no cookie (a read-only one), which alone\nkeeps `Progress.cookies` false.\n\nTests now fail when `reread` is never cleared (every later rescan would\nread every file) and when the tick does not tell the repository probe\nthat a root is gone; the fakes count reads and forgotten roots for them.\n\nThe plan, the card and the module doc say how long freeing takes when a\nslow filesystem is among the views: two whole looks, not 4 s. The card\nhas the right count of runs and two notes from the review.\n\nIDX-44 is a new card, after M1: a request on a hung mount stops the\nwhole daemon, SIGTERM included, as it did before IDX-30.\n\nImpact: hover's wording when a worktree's `.git` was away for a moment;\nno change to what is complete, and none on the wire.\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-22T19:19:08Z",
          "tree_id": "1d6bd7ebe32ea083658e402a4c956845698df860",
          "url": "https://github.com/pzmi/jfastlsp/commit/68c9c0798d0cc1fc6ef434c9168977e9c9f051fc"
        },
        "date": 1797968557011,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7593435944,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 68c9c0798d0c; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40161511,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 68c9c0798d0c; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 7762916340,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 68c9c0798d0c; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 33667841,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 68c9c0798d0c; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 3625575857,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 68c9c0798d0c; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 3540186777,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 68c9c0798d0c; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 4050074058,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 68c9c0798d0c; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1236253085,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 68c9c0798d0c; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 114.859375,
            "range": "± 1.9%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 68c9c0798d0c; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 114.859375,
            "range": "± 1.9%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 68c9c0798d0c; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 33.08203125,
            "range": "± 10.6%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 68c9c0798d0c"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 28.934895833333332,
            "range": "± 6.0%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 68c9c0798d0c"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 22.698828125,
            "range": "± 2.9%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 68c9c0798d0c; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 184.8469655,
            "range": "± 1.4%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 68c9c0798d0c"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 598.646846,
            "range": "± 1.8%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 68c9c0798d0c"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 1.812596,
            "range": "± 6.8%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 10 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 68c9c0798d0c"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 2.25289,
            "range": "± 6.5%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 10 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 68c9c0798d0c"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 1.727457,
            "range": "± 6.0%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 10 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 68c9c0798d0c"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 2.113826,
            "range": "± 22.0%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 10 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 68c9c0798d0c"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 407.350375,
            "range": "± 0.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 68c9c0798d0c"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 134.353835,
            "range": "± 1.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 68c9c0798d0c"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 4.6686749999999995,
            "range": "± 11.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 68c9c0798d0c"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 67.20854399999999,
            "range": "± 7.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 68c9c0798d0c"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 4.1236049999999995,
            "range": "± 22.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 68c9c0798d0c"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 5.234796,
            "range": "± 17.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 68c9c0798d0c"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.624417,
            "range": "± 2.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 68c9c0798d0c"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 0.839793,
            "range": "± 6.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 68c9c0798d0c"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 2.9753890000000003,
            "range": "± 3.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 68c9c0798d0c"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 7.907911,
            "range": "± 3.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 68c9c0798d0c"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.687259,
            "range": "± 0.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 68c9c0798d0c"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 2.354928,
            "range": "± 5.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 68c9c0798d0c"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 1.026187,
            "range": "± 0.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 68c9c0798d0c"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.411433,
            "range": "± 17.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 68c9c0798d0c"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.413247,
            "range": "± 3.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 68c9c0798d0c"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 1.762658,
            "range": "± 3.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 68c9c0798d0c"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 10.14778,
            "range": "± 4.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 68c9c0798d0c"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "4afa1a6db7e21a4bbc69acd9466ae18527bb5077",
          "message": "IDX-43: Compare ignored names as core.ignoreCase says\n\ngit init turns core.ignoreCase on where the filesystem ignores case, so\non nearly every Mac. Git then shows Keep.java again for !keep.java; jfl\ncompared case and left the file out under complete=true.\n\nThe walk's matcher ignores the case of ASCII letters when the setting is\non, and pattern.rs reads classes and escapes as wildmatch does then. The\nsetting is git config --get's answer, from the user's and the system's\nconfiguration too, which no other command here reads: Git obeys them and\nthe command runs nothing they name. Unset is off, as in Git. When Git\ndoes not say, either way of comparing can hide a file the other shows, so\nthe view has a gap.\n\nIt is asked once per view, and again when a stat of the repository's\nconfiguration, now in the stat set, or of HEAD has moved: a checkout can\nchange what includeIf onbranch includes. Only another answer is a change\nof the view: a branch that gets an upstream makes no rescan. When Git\ndoes not say, it is asked once in each request.\n\nTwo more places where case decides on such a disk: a file renamed in its\ncase alone, which the index still has under the old name, was in the view\ntwice; and the end of a Pom.xml, found as pom.xml, was not hinted, so the\nbuild directory beside it stayed left out.\n\nNothing of this has run on macOS: the tests force the setting on Linux\nand compare with the installed Git. The sources of 2.32 to 2.56.1 treat\nthe setting alike. They also show that the reading of a pattern changed\nonly in 2.52, but for 2.34.0, whose regression 2.34.1 took back; it is\nnot followed, and pattern.rs and the IDX-42 card say so.\n\nOn a Mac a name can also differ in its Unicode form: older than this and\nfound by reading, so it is a card of its own, IDX-46, and the field test\nhas an optional section for a Mac.\n\nImpact: complete=true no longer leaves out a file Git shows where Git\nignores case. A tree without the setting is listed as before; opening a\nview runs one more git config.\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-22T20:03:40Z",
          "tree_id": "e14042d039f3f4e3920b240112e70c69db5e9bae",
          "url": "https://github.com/pzmi/jfastlsp/commit/4afa1a6db7e21a4bbc69acd9466ae18527bb5077"
        },
        "date": 1797971072652,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7593445746,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 4afa1a6db7e2; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40182689,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 4afa1a6db7e2; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 7763217857,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 4afa1a6db7e2; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 33670521,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 4afa1a6db7e2; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 3625537427,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 4afa1a6db7e2; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 3540271688,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 4afa1a6db7e2; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 4049422091,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 4afa1a6db7e2; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1236087526,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 4afa1a6db7e2; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 113.95703125,
            "range": "± 1.8%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 4afa1a6db7e2; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 113.95703125,
            "range": "± 1.8%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 4afa1a6db7e2; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 34.6796875,
            "range": "± 5.0%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 4afa1a6db7e2"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 26.23046875,
            "range": "± 6.4%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 4afa1a6db7e2"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 22.946875,
            "range": "± 2.2%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 4afa1a6db7e2; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 192.704234,
            "range": "± 0.2%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 4afa1a6db7e2"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 605.7502119999999,
            "range": "± 0.4%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 4afa1a6db7e2"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 1.6461990000000002,
            "range": "± 4.9%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 10 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 4afa1a6db7e2"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 2.253351,
            "range": "± 5.2%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 10 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 4afa1a6db7e2"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 1.682573,
            "range": "± 1.4%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 10 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 4afa1a6db7e2"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 1.7045,
            "range": "± 0.9%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 10 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 4afa1a6db7e2"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 403.798976,
            "range": "± 0.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 4afa1a6db7e2"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 133.525159,
            "range": "± 1.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 4afa1a6db7e2"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 4.775206,
            "range": "± 26.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 4afa1a6db7e2"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 71.412646,
            "range": "± 2.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 4afa1a6db7e2"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 4.315672,
            "range": "± 12.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 4afa1a6db7e2"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 5.532752,
            "range": "± 2.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 4afa1a6db7e2"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.6262610000000001,
            "range": "± 2.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 4afa1a6db7e2"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 0.8202170000000001,
            "range": "± 21.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 4afa1a6db7e2"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 2.8939730000000004,
            "range": "± 3.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 4afa1a6db7e2"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 8.872466000000001,
            "range": "± 12.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 4afa1a6db7e2"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.6896549999999999,
            "range": "± 1.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 4afa1a6db7e2"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 2.267106,
            "range": "± 15.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 4afa1a6db7e2"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 1.038238,
            "range": "± 1.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 4afa1a6db7e2"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.746747,
            "range": "± 41.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 4afa1a6db7e2"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.413448,
            "range": "± 3.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 4afa1a6db7e2"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 1.768309,
            "range": "± 4.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 4afa1a6db7e2"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 9.887458,
            "range": "± 2.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 4afa1a6db7e2"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "7662c1347d540d5fd2f3e03149a99f29e7f47631",
          "message": "IDX-05: Write a test's script where no fork can hold it\n\nshould_resolve_again_when_a_confirmation_failed_once failed about once\nin 300 runs under load, with GitMissing for the failure it scripts. Its\nstand-in for git had not started: Linux refuses to start a file that is\nopen for writing (ETXTBSY), and a fork made by another test of the same\nprocess copies the descriptor the script is being written through and\nholds it until its exec. With that descriptor given to a child on\npurpose the test failed each time, with the same message.\n\nThe test was wrong, not the product: a program that is being written\ncannot start, jfl says so, and it asks again at the next request. A\nshell now writes the script (fixtures::executable), so the test process\nnever has it open. hardening.rs wrote its scripts in the same way and\nuses it too.\n\nOnly cargo test runs the tests of a file in one process; the gate gives\neach its own, so the gate and CI did not meet this.\n\nImpact: none on the product; 1,020 runs under the same load passed.\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-22T20:25:13Z",
          "tree_id": "2a6a3fe2cca8f48fd672431aefae3559064a2489",
          "url": "https://github.com/pzmi/jfastlsp/commit/7662c1347d540d5fd2f3e03149a99f29e7f47631"
        },
        "date": 1797972308638,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7593454390,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7662c1347d54; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40182425,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7662c1347d54; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 7763067981,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7662c1347d54; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 33656228,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7662c1347d54; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 3625567322,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7662c1347d54; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 3540296074,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7662c1347d54; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 4049414383,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7662c1347d54; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1236092444,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7662c1347d54; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 114.12890625,
            "range": "± 1.3%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 7662c1347d54; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 109.4453125,
            "range": "± 2.0%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 7662c1347d54; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 35.32421875,
            "range": "± 7.0%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 7662c1347d54"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 27.368489583333332,
            "range": "± 3.6%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 7662c1347d54"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 23.56640625,
            "range": "± 1.2%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 7662c1347d54; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 206.677247,
            "range": "± 2.5%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 7662c1347d54"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 617.161381,
            "range": "± 1.8%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 7662c1347d54"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 2.038242,
            "range": "± 1.0%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 10 edits); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 7662c1347d54"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 2.507759,
            "range": "± 3.8%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 10 edits); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 7662c1347d54"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 2.04501,
            "range": "± 2.3%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 10 edits); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 7662c1347d54"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 2.192639,
            "range": "± 4.3%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 10 edits); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 7662c1347d54"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 498.172899,
            "range": "± 1.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7662c1347d54"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 170.76612999999998,
            "range": "± 1.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7662c1347d54"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 4.043527,
            "range": "± 20.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7662c1347d54"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 75.203232,
            "range": "± 14.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7662c1347d54"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 3.963974,
            "range": "± 28.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7662c1347d54"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 5.599669,
            "range": "± 17.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7662c1347d54"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.666095,
            "range": "± 3.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7662c1347d54"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 1.20016,
            "range": "± 14.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7662c1347d54"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 3.627056,
            "range": "± 2.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7662c1347d54"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 8.977744,
            "range": "± 3.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7662c1347d54"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.817144,
            "range": "± 1.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7662c1347d54"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 2.942007,
            "range": "± 1.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7662c1347d54"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 1.294492,
            "range": "± 0.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7662c1347d54"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.688344,
            "range": "± 10.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7662c1347d54"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.4989,
            "range": "± 3.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7662c1347d54"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 2.1184350000000003,
            "range": "± 4.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7662c1347d54"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 12.239344,
            "range": "± 4.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 7662c1347d54"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "36819126996ec0b74d2318ccc861d6ceba7f638b",
          "message": "IDX-45: Register a view's inotify watches in batches\n\nA view opens with one inotify watch per directory, 15,221 on large, and\neach was a call answered by notify's thread: the largest part of the\nfirst answer (IDX-40's profile). 256 directories now go in one call\n(Watcher::update_paths). A longer call gains nothing, and notify's\nthread hands on no event while it answers one.\n\ncomplete=true rests on every directory a listing admits being watched\nor named as not. So a batch that fails says nothing, whatever its error\nnames: each of its directories is registered again by itself, and only\nthat answer counts. The watch limit and a directory gone, unreadable or\nreplaced since the walk take that path. Order holds as before: watched\nbefore listed, parents first, events in the kernel's order. No\ntransition of views.qnt changes. macOS keeps its one recursive stream.\n\nFirst answer, alternated with e61920d on a loaded 4 vCPU VM, warm page\ncache, empty store (medians): large 1,156 to 873 ms (24 rounds), five\nlarge worktrees in a row 7,515 to 5,142 ms in all (8 rounds). Medium's\ngain is not shown: 286 and 280 ms. Instruction counts are unchanged.\nThe bench runner's cold rows are not measured yet.\n\nIDX-40 closes as measured and not taken: indexing during the first\nanswer gained about 0.12 s on large, and cost time on top of the\nbatches. Its profile is in doc/bench/README.md.\n\nChecked: just check, just mount-tests, and 50 seeds of the change\nfuzzer in each mode, nothing wrong.\n\nImpact: speed. Large's first answer is about a quarter shorter.\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-22T21:45:27Z",
          "tree_id": "cf93dc5928f158aac68a27fe11c147bff0e6b3e8",
          "url": "https://github.com/pzmi/jfastlsp/commit/36819126996ec0b74d2318ccc861d6ceba7f638b"
        },
        "date": 1797977172669,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7593507616,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6973P-C; junit-framework@e5198f9b098c; commit 36819126996e; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40179738,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6973P-C; junit-framework@e5198f9b098c; commit 36819126996e; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 7762332631,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6973P-C; junit-framework@e5198f9b098c; commit 36819126996e; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 33672233,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6973P-C; junit-framework@e5198f9b098c; commit 36819126996e; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 3625557192,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6973P-C; junit-framework@e5198f9b098c; commit 36819126996e; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 3540284099,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6973P-C; junit-framework@e5198f9b098c; commit 36819126996e; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 4049617369,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6973P-C; junit-framework@e5198f9b098c; commit 36819126996e; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1236151795,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6973P-C; junit-framework@e5198f9b098c; commit 36819126996e; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 115.86328125,
            "range": "± 0.6%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6973P-C; spring-framework@4cb62d893e09; commit 36819126996e; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 115.86328125,
            "range": "± 0.6%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6973P-C; spring-framework@4cb62d893e09; commit 36819126996e; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 30.84375,
            "range": "± 4.1%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6973P-C; spring-framework@4cb62d893e09; commit 36819126996e"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 26.799479166666668,
            "range": "± 1.9%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6973P-C; spring-framework@4cb62d893e09; commit 36819126996e"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 23.514453125,
            "range": "± 0.9%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6973P-C; spring-framework@4cb62d893e09; commit 36819126996e; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 127.1796985,
            "range": "± 0.8%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); Intel(R) Xeon(R) 6973P-C; spring-framework@4cb62d893e09; commit 36819126996e"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 530.168314,
            "range": "± 1.9%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); Intel(R) Xeon(R) 6973P-C; spring-framework@4cb62d893e09; commit 36819126996e"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 1.801148,
            "range": "± 13.2%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 10 edits); Intel(R) Xeon(R) 6973P-C; spring-framework@4cb62d893e09; commit 36819126996e"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 2.409976,
            "range": "± 6.4%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 10 edits); Intel(R) Xeon(R) 6973P-C; spring-framework@4cb62d893e09; commit 36819126996e"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 1.947111,
            "range": "± 10.6%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 10 edits); Intel(R) Xeon(R) 6973P-C; spring-framework@4cb62d893e09; commit 36819126996e"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 2.012395,
            "range": "± 34.1%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 10 edits); Intel(R) Xeon(R) 6973P-C; spring-framework@4cb62d893e09; commit 36819126996e"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 386.423719,
            "range": "± 2.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6973P-C; junit-framework@e5198f9b098c; commit 36819126996e"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 133.98485,
            "range": "± 4.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6973P-C; junit-framework@e5198f9b098c; commit 36819126996e"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 3.73564,
            "range": "± 11.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6973P-C; junit-framework@e5198f9b098c; commit 36819126996e"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 48.455205,
            "range": "± 5.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6973P-C; junit-framework@e5198f9b098c; commit 36819126996e"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 4.235753,
            "range": "± 22.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6973P-C; junit-framework@e5198f9b098c; commit 36819126996e"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 5.98591,
            "range": "± 6.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6973P-C; junit-framework@e5198f9b098c; commit 36819126996e"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.609809,
            "range": "± 6.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6973P-C; junit-framework@e5198f9b098c; commit 36819126996e"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 0.884638,
            "range": "± 9.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6973P-C; junit-framework@e5198f9b098c; commit 36819126996e"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 3.3820170000000003,
            "range": "± 2.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6973P-C; junit-framework@e5198f9b098c; commit 36819126996e"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 8.27867,
            "range": "± 5.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6973P-C; junit-framework@e5198f9b098c; commit 36819126996e"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.870014,
            "range": "± 1.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6973P-C; junit-framework@e5198f9b098c; commit 36819126996e"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 2.707709,
            "range": "± 0.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6973P-C; junit-framework@e5198f9b098c; commit 36819126996e"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 1.2069800000000002,
            "range": "± 0.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6973P-C; junit-framework@e5198f9b098c; commit 36819126996e"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.496736,
            "range": "± 13.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6973P-C; junit-framework@e5198f9b098c; commit 36819126996e"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.463617,
            "range": "± 3.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); Intel(R) Xeon(R) 6973P-C; junit-framework@e5198f9b098c; commit 36819126996e"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 1.830927,
            "range": "± 7.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); Intel(R) Xeon(R) 6973P-C; junit-framework@e5198f9b098c; commit 36819126996e"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 10.703541,
            "range": "± 1.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6973P-C; junit-framework@e5198f9b098c; commit 36819126996e"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "ba22b755ac97277bcddfe9cc10103b44531c5566",
          "message": "LSP-06: Record M1's evidence and the owner's open decisions\n\nSo that the owner can hold the M1 checkpoint from doc/eval/m1.md alone:\n\n- Near the top: on real repositories as they are almost no answer is\n  complete, what holds it shut and what opens each lock. Beside it, the\n  review's count: 106,942 uses javac binds on junit-framework's code\n  under a complete answer, none missing.\n- The known ways to a wrong complete=true. Java that Git ignores,\n  generated code first of all, joins ADR 0041's three (reproduced).\n- The bench runner's cold-index runs, by processor. Large is within 13 s\n  on two of five and medium within 2.5 s on three, so medium's box is\n  open again. Only the reference machine decides, and nobody has run it.\n- References to seven widely used methods, within budget; IDX-45's\n  review; formal.yml with IDX-30 (43 min 44 s of 60).\n- What the last macOS run held, and that nothing since has run there.\n- \"For the checkpoint\": seven decisions for the owner with an advisor's\n  recommendation, none decided here, and what the orchestrator decided:\n  creep is held to values recorded at each checkpoint (BENCH-07), and a\n  widened allowlist needs the commit's reason, not an ADR (fnd 3.5,\n  deny.toml's comment and its pin).\n\nCards: IDX-34 widened to every other JVM language, straight after M1 and\nbefore IDX-13. New, after M1: LSP-13 (hover beside unsaved text), LSP-14\n(an import counted twice), BENCH-07, IDX-47 (one take of a hint lasts as\nlong as directories keep appearing).\n\nThe field-test kit starts with jfl's own tests on a Mac, counts what can\nkeep an answer incomplete, by public names only, and can time an\ninstalled jdtls beside jfl.\n\nThe source tree contract waited 20 s for each case of a deaf watch, so\nthe test runner killed the test and named no case. After the first such\nfailure it now waits 500 ms and says so in the later failures.\n\nImpact: none.\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-22T23:42:35Z",
          "tree_id": "4d88488de60a27f8ccdbcdd870a8549da52db32e",
          "url": "https://github.com/pzmi/jfastlsp/commit/ba22b755ac97277bcddfe9cc10103b44531c5566"
        },
        "date": 1797984028106,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7593489567,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; junit-framework@e5198f9b098c; commit ba22b755ac97; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40179434,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; junit-framework@e5198f9b098c; commit ba22b755ac97; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 7762210494,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; junit-framework@e5198f9b098c; commit ba22b755ac97; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 33663030,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; junit-framework@e5198f9b098c; commit ba22b755ac97; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 3625563337,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; junit-framework@e5198f9b098c; commit ba22b755ac97; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 3540297723,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; junit-framework@e5198f9b098c; commit ba22b755ac97; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 4049661002,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; junit-framework@e5198f9b098c; commit ba22b755ac97; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1236158233,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; junit-framework@e5198f9b098c; commit ba22b755ac97; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 110.70703125,
            "range": "± 0.7%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; spring-framework@4cb62d893e09; commit ba22b755ac97; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 110.70703125,
            "range": "± 0.7%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; spring-framework@4cb62d893e09; commit ba22b755ac97; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 33.59375,
            "range": "± 7.6%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; spring-framework@4cb62d893e09; commit ba22b755ac97"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 27.157552083333332,
            "range": "± 9.4%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; spring-framework@4cb62d893e09; commit ba22b755ac97"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 23.772265625,
            "range": "± 2.3%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; spring-framework@4cb62d893e09; commit ba22b755ac97; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 129.0863275,
            "range": "± 1.2%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; spring-framework@4cb62d893e09; commit ba22b755ac97"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 502.290879,
            "range": "± 0.4%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; spring-framework@4cb62d893e09; commit ba22b755ac97"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 1.927684,
            "range": "± 1.2%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 10 edits); Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; spring-framework@4cb62d893e09; commit ba22b755ac97"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 2.1995449999999996,
            "range": "± 2.1%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 10 edits); Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; spring-framework@4cb62d893e09; commit ba22b755ac97"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 1.885596,
            "range": "± 2.3%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 10 edits); Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; spring-framework@4cb62d893e09; commit ba22b755ac97"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 2.090454,
            "range": "± 2.1%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 10 edits); Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; spring-framework@4cb62d893e09; commit ba22b755ac97"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 521.1015669999999,
            "range": "± 0.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; junit-framework@e5198f9b098c; commit ba22b755ac97"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 185.645106,
            "range": "± 0.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; junit-framework@e5198f9b098c; commit ba22b755ac97"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 3.88357,
            "range": "± 40.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; junit-framework@e5198f9b098c; commit ba22b755ac97"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 50.567857,
            "range": "± 8.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; junit-framework@e5198f9b098c; commit ba22b755ac97"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 4.533613,
            "range": "± 32.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; junit-framework@e5198f9b098c; commit ba22b755ac97"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 5.685223,
            "range": "± 24.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; junit-framework@e5198f9b098c; commit ba22b755ac97"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.620806,
            "range": "± 1.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; junit-framework@e5198f9b098c; commit ba22b755ac97"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 0.981385,
            "range": "± 9.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; junit-framework@e5198f9b098c; commit ba22b755ac97"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 3.2928699999999997,
            "range": "± 2.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; junit-framework@e5198f9b098c; commit ba22b755ac97"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 8.937409,
            "range": "± 6.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; junit-framework@e5198f9b098c; commit ba22b755ac97"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.7376849999999999,
            "range": "± 0.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; junit-framework@e5198f9b098c; commit ba22b755ac97"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 2.739898,
            "range": "± 1.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; junit-framework@e5198f9b098c; commit ba22b755ac97"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 1.249962,
            "range": "± 0.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; junit-framework@e5198f9b098c; commit ba22b755ac97"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.655593,
            "range": "± 5.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; junit-framework@e5198f9b098c; commit ba22b755ac97"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.493926,
            "range": "± 2.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; junit-framework@e5198f9b098c; commit ba22b755ac97"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 2.0506309999999996,
            "range": "± 2.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; junit-framework@e5198f9b098c; commit ba22b755ac97"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 11.897303999999998,
            "range": "± 3.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz; junit-framework@e5198f9b098c; commit ba22b755ac97"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "a36a4dd7ce76dfcd8fe1923efc15a77703ffd7d6",
          "message": "IDX-34: Report the share of complete answers, and rg against them\n\nThe first of three commits; no product code. It gives the numbers before\nthe rule for other languages' files, and the check that will judge it.\n\n`just bench-complete` asks references, hover's counts, implementations and\ndefinitions at 400 seed-picked places of each kind, and reports how many\nanswers are complete, how many have other languages' files as their only\nreason not to be, and every reason. Before: of 1,600 references answers on\neach of junit-framework and spring-framework, none.\n\nIt then holds the references answers against ripgrep: a file of another\nlanguage that holds the target's name is in the answer, or the answer is\nincomplete. No miss today, which is by construction, since nothing is\ncomplete; `plant` takes every answer for complete, and 2,993 are missed.\nThe recipe writes the extensions again instead of taking the registry's, so\nthat the check shares nothing with what it checks. Reported, never gating;\nno pinned file of the gate changes.\n\nWhat the owner reads is corrected. The figures of 85 to 97 % of types and\n69 to 83 % of methods did not follow from the card's own rule: an AspectJ\nfile counts for every target, so spring-framework gains nothing from its 13,\neven with the processor lock opened. The new table is called a ceiling and\nsays how it was counted. The card's rule has the five ways of naming it\nmissed and three more corrections, each with the case that breaks the\nnarrower rule and whether it was run; it says why Gradle's own scripts are\nnot Groovy files for it; its size is L. IDX-48 is the card for narrower rules\nfor AspectJ and for constructors beside Groovy.\n\n`autobenches = false` in jfl-composition, since every bench is named there\nand `benches/completeness.rs` is a module of one.\n\nGate: just check, with the commit in place.\nImpact: a new report; no change to any answer.\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-23T00:39:54Z",
          "tree_id": "4c7cc271ce591f21f7f5dd67247526a57b916f81",
          "url": "https://github.com/pzmi/jfastlsp/commit/a36a4dd7ce76dfcd8fe1923efc15a77703ffd7d6"
        },
        "date": 1797987638358,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7593505311,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit a36a4dd7ce76; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40190078,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit a36a4dd7ce76; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 7762248117,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit a36a4dd7ce76; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 33693436,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit a36a4dd7ce76; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 3625562559,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit a36a4dd7ce76; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 3540303177,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit a36a4dd7ce76; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 4049628770,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit a36a4dd7ce76; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1236180933,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit a36a4dd7ce76; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 112.4609375,
            "range": "± 1.7%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit a36a4dd7ce76; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 112.4609375,
            "range": "± 1.7%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit a36a4dd7ce76; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 32.6875,
            "range": "± 15.9%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit a36a4dd7ce76"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 27.296875,
            "range": "± 2.2%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit a36a4dd7ce76"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 23.54375,
            "range": "± 0.9%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit a36a4dd7ce76; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 190.233326,
            "range": "± 2.0%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit a36a4dd7ce76"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 691.3218274999999,
            "range": "± 0.5%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit a36a4dd7ce76"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 2.227843,
            "range": "± 5.6%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 10 edits); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit a36a4dd7ce76"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 2.634768,
            "range": "± 5.5%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 10 edits); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit a36a4dd7ce76"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 2.204865,
            "range": "± 7.0%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 10 edits); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit a36a4dd7ce76"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 2.353512,
            "range": "± 7.4%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 10 edits); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit a36a4dd7ce76"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 547.51515,
            "range": "± 2.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit a36a4dd7ce76"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 188.337057,
            "range": "± 6.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit a36a4dd7ce76"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 5.578394,
            "range": "± 22.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit a36a4dd7ce76"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 66.172775,
            "range": "± 13.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit a36a4dd7ce76"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 5.295961,
            "range": "± 7.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit a36a4dd7ce76"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 7.113195999999999,
            "range": "± 7.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit a36a4dd7ce76"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.8438519999999999,
            "range": "± 2.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit a36a4dd7ce76"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 1.1674159999999998,
            "range": "± 19.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit a36a4dd7ce76"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 3.885543,
            "range": "± 2.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit a36a4dd7ce76"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 10.204891,
            "range": "± 3.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit a36a4dd7ce76"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.889408,
            "range": "± 0.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit a36a4dd7ce76"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 3.112101,
            "range": "± 5.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit a36a4dd7ce76"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 1.345939,
            "range": "± 0.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit a36a4dd7ce76"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.979521,
            "range": "± 7.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit a36a4dd7ce76"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.554123,
            "range": "± 2.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit a36a4dd7ce76"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 2.228674,
            "range": "± 5.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit a36a4dd7ce76"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 13.712752,
            "range": "± 4.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit a36a4dd7ce76"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "a46a768a5deee38219f9ca69999e793fbf39c2f0",
          "message": "IDX-49: Read a directory that takes a held file's name\n\n`rm k/A.java; mkdir k/A.java` and a source written in it: the hint names\na path the view holds, so it was a file event. The entry became absent,\nnothing listed the directory, and answers said `complete` without the\nuses in it, at once and at rest.\n\nA build with no listing that finds a held file gone now asks what is\nthere, and asks for a rescan when something is. A rescan's own build does\nnot ask, since Git may go on tracking the file under the directory's\nname. For the same reason the stat each request makes of such a file no\nlonger takes the directory for a change, which would rescan every time.\n\nThe change fuzzer makes this change too, drawn apart so that its fixed\nseeds keep meaning what they were chosen for. views.qnt is unchanged: the\nrescan is the Git event it has.\n\nImpact: a `complete` that was wrong is not said. Deleted files cost one\nbatch of stats; nothing else does.\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-23T02:42:03Z",
          "tree_id": "86ca2211edcfd7bdfcae391757147d0a070760e4",
          "url": "https://github.com/pzmi/jfastlsp/commit/a46a768a5deee38219f9ca69999e793fbf39c2f0"
        },
        "date": 1797994836795,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7593456266,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit a46a768a5dee; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40143647,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit a46a768a5dee; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 7762228599,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit a46a768a5dee; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 33687590,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit a46a768a5dee; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 3625542616,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit a46a768a5dee; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 3540279664,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit a46a768a5dee; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 4049407917,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit a46a768a5dee; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1236074449,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit a46a768a5dee; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 110.09765625,
            "range": "± 1.2%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit a46a768a5dee; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 110.09765625,
            "range": "± 1.2%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit a46a768a5dee; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 30.00390625,
            "range": "± 13.1%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit a46a768a5dee"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 26.526041666666668,
            "range": "± 1.6%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit a46a768a5dee"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 22.844140625,
            "range": "± 3.4%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit a46a768a5dee; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 103.015843,
            "range": "± 1.0%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit a46a768a5dee"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 382.6140905,
            "range": "± 0.5%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit a46a768a5dee"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 1.536776,
            "range": "± 3.8%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 10 edits); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit a46a768a5dee"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 1.973234,
            "range": "± 0.5%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 10 edits); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit a46a768a5dee"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 1.448934,
            "range": "± 3.6%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 10 edits); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit a46a768a5dee"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 1.515612,
            "range": "± 2.9%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 10 edits); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit a46a768a5dee"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 343.886485,
            "range": "± 1.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit a46a768a5dee"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 119.186262,
            "range": "± 1.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit a46a768a5dee"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 3.336373,
            "range": "± 30.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit a46a768a5dee"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 37.99878,
            "range": "± 2.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit a46a768a5dee"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 3.495476,
            "range": "± 12.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit a46a768a5dee"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 4.549396,
            "range": "± 17.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit a46a768a5dee"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.464763,
            "range": "± 2.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit a46a768a5dee"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 0.651146,
            "range": "± 5.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit a46a768a5dee"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 2.5909319999999996,
            "range": "± 0.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit a46a768a5dee"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 6.533587000000001,
            "range": "± 2.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit a46a768a5dee"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.588488,
            "range": "± 0.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit a46a768a5dee"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 2.229285,
            "range": "± 0.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit a46a768a5dee"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 0.938095,
            "range": "± 0.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit a46a768a5dee"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.183075,
            "range": "± 1.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit a46a768a5dee"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.388727,
            "range": "± 4.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit a46a768a5dee"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 1.62157,
            "range": "± 7.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit a46a768a5dee"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 9.479204,
            "range": "± 5.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit a46a768a5dee"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "2414e940c06a344fb498662137ab0b632a1c4c68",
          "message": "IDX-34: List where other JVM languages name the target\n\nS1 reads the files of other JVM languages and counts each one that names\na target, so a method Kotlin calls once had no complete answer, and\nnothing said where the call was. Each such place is now a possible\nreference, with the language as its reason, and the file is no reason\nany more: every use it makes of the target is at one of its places, or\nS1's rule already calls it a file that may use the target unnamed.\n\nThree kinds of file had to join those, each found by asking when a\nlisted name is not the whole answer: one that gives the target another\nname (an import with as or =>), one with a type alias or Scala's export\nbeside the type's name, and one that calls a constructor by super. Their\nplaces are listed and the reason stays. A cast looks like a renaming\nimport and counts too: that costs a complete, never gives a wrong one.\n\nImplementations list none of these places. Their answer keeps the reason\nwhatever it lists, since a Kotlin subtype's own subtypes need not name\nthe target, and most places were plain mentions.\n\nEach file's names now carry how many places hold them, so hover counts\nwithout reading a file and equals references. References read each named\nfile again, only while its content is the pinned one. The places rank\nafter every Java candidate, so a list cut for an LSP client loses no\nJava one to them.\n\nA file can be one line of 16 MB. Its places are converted in one sweep\nover the line rather than each from the line's start, and the deadline\nis read at each. Java's sites still pay per site (IDX-51).\n\nImpact: on small 395 of 400 types, 335 methods and 357 fields have a\ncomplete references answer (350, 250 and 313 before); ripgrep finds no\nfile missed on small or medium; references +4.7 % instructions on small,\nthe other gating metrics within 1.4 %.\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-23T14:50:53Z",
          "tree_id": "d8e23d32187df6f47c6cf07bda0312fff15686a0",
          "url": "https://github.com/pzmi/jfastlsp/commit/2414e940c06a344fb498662137ab0b632a1c4c68"
        },
        "date": 1798039045285,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7589409204,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2414e940c06a; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40344027,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2414e940c06a; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 7869930582,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2414e940c06a; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 34042722,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2414e940c06a; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 3626094069,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2414e940c06a; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 3540955153,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2414e940c06a; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 4235767742,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2414e940c06a; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1240562585,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2414e940c06a; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 118.78125,
            "range": "± 2.2%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 2414e940c06a; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 118.78125,
            "range": "± 2.2%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 2414e940c06a; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 29.4765625,
            "range": "± 15.0%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 2414e940c06a"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 26.3359375,
            "range": "± 1.3%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 2414e940c06a"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 23.4578125,
            "range": "± 3.3%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 2414e940c06a; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 119.2801895,
            "range": "± 1.1%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 2414e940c06a"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 461.5385485,
            "range": "± 0.7%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 2414e940c06a"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 1.860827,
            "range": "± 2.5%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 10 edits); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 2414e940c06a"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 2.3010919999999997,
            "range": "± 3.2%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 10 edits); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 2414e940c06a"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 1.902734,
            "range": "± 6.2%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 10 edits); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 2414e940c06a"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 2.105002,
            "range": "± 7.9%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 10 edits); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 2414e940c06a"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 453.9321230000001,
            "range": "± 3.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2414e940c06a"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 133.825363,
            "range": "± 6.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2414e940c06a"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 3.911125,
            "range": "± 16.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2414e940c06a"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 46.566665,
            "range": "± 2.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2414e940c06a"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 3.729536,
            "range": "± 24.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2414e940c06a"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 5.313501,
            "range": "± 12.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2414e940c06a"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.562385,
            "range": "± 7.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2414e940c06a"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 1.0226,
            "range": "± 14.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2414e940c06a"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 2.958421,
            "range": "± 1.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2414e940c06a"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 8.284396,
            "range": "± 4.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2414e940c06a"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.70895,
            "range": "± 1.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2414e940c06a"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 2.583354,
            "range": "± 2.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2414e940c06a"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 1.135547,
            "range": "± 2.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2414e940c06a"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.513059,
            "range": "± 2.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2414e940c06a"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.454171,
            "range": "± 6.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2414e940c06a"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 1.876458,
            "range": "± 4.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2414e940c06a"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 10.706084,
            "range": "± 4.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2414e940c06a"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "9c89c55b2cd3c12fd6a9e4b9353add50109e7f54",
          "message": "IDX-34: Teach the field-test kit about other JVM languages\n\nPlaces in Kotlin and other files are now possible references, and such a\nfile is a reason only when it may use the target unseen. The kit still\nexpected the old behaviour, and one of its tests failed.\n\n- The probe picked any reference to ask a definition from. Asked in a\n  Kotlin file that request is refused, which it counted as jfl's failure.\n  It now picks Java ones. Under `complete` it also looks for the name in\n  the other languages' files, so a place left out there is found.\n- Its tests cover a file that names nothing, one that names every type, a\n  renaming import, an aspect, and the processor rule apart from them.\n- SCENARIOS.md and the README said that these files are not read, and to\n  expect `incomplete` everywhere. The rule for generated code now stands\n  in one sentence there, for IDX-52 to change.\n- No stage ran the kit's tests, so the gate stayed green. They take about\n  7 seconds and are now a test of `integration-tests`, against the `jfl`\n  that stage builds. That makes `python3` a system program the gate needs,\n  as `git` is; it fails without it. A pinned one would not be the one the\n  kit's user has.\n- The probe's temporary directories carry its pid, so that two checkouts'\n  gates can run these tests at the same time.\n\nNo new dependency. Gate: `just check`.\n\nImpact: the field-test kit, and the gate (`integration-tests` needs python3).\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-23T17:38:05Z",
          "tree_id": "a4dd234e4312f3814a1186665975ecab95f6dd27",
          "url": "https://github.com/pzmi/jfastlsp/commit/9c89c55b2cd3c12fd6a9e4b9353add50109e7f54"
        },
        "date": 1798049166093,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7589405770,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 9c89c55b2cd3; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40353227,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 9c89c55b2cd3; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 7869993420,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 9c89c55b2cd3; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 34021830,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 9c89c55b2cd3; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 3626085641,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 9c89c55b2cd3; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 3540940781,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 9c89c55b2cd3; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 4235752943,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 9c89c55b2cd3; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1240521547,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 9c89c55b2cd3; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 113.11328125,
            "range": "± 0.6%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 9c89c55b2cd3; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 113.11328125,
            "range": "± 0.6%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 9c89c55b2cd3; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 27.91796875,
            "range": "± 10.6%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 9c89c55b2cd3"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 28.516927083333332,
            "range": "± 3.7%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 9c89c55b2cd3"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 23.8359375,
            "range": "± 1.3%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 9c89c55b2cd3; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 196.404293,
            "range": "± 1.2%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 9c89c55b2cd3"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 745.884121,
            "range": "± 1.1%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 9c89c55b2cd3"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 2.4690049999999997,
            "range": "± 5.6%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 10 edits); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 9c89c55b2cd3"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 2.962974,
            "range": "± 3.4%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 10 edits); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 9c89c55b2cd3"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 2.476681,
            "range": "± 2.6%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 10 edits); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 9c89c55b2cd3"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 2.551973,
            "range": "± 8.5%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 10 edits); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 9c89c55b2cd3"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 568.3913940000001,
            "range": "± 1.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 9c89c55b2cd3"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 169.41004700000002,
            "range": "± 1.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 9c89c55b2cd3"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 4.649571,
            "range": "± 45.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 9c89c55b2cd3"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 68.97869800000001,
            "range": "± 7.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 9c89c55b2cd3"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 5.26641,
            "range": "± 16.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 9c89c55b2cd3"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 7.220636,
            "range": "± 13.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 9c89c55b2cd3"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.824693,
            "range": "± 1.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 9c89c55b2cd3"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 1.144251,
            "range": "± 9.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 9c89c55b2cd3"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 3.820623,
            "range": "± 2.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 9c89c55b2cd3"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 10.23294,
            "range": "± 4.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 9c89c55b2cd3"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.8950400000000001,
            "range": "± 1.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 9c89c55b2cd3"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 3.074773,
            "range": "± 1.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 9c89c55b2cd3"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 1.4289630000000002,
            "range": "± 1.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 9c89c55b2cd3"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.9827120000000005,
            "range": "± 8.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 9c89c55b2cd3"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.557457,
            "range": "± 4.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 9c89c55b2cd3"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 2.52103,
            "range": "± 7.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 9c89c55b2cd3"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 13.935063,
            "range": "± 2.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 9c89c55b2cd3"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "5498b5fffd82c1ee963b6239e2154c02dd9f0217",
          "message": "LSP-15: Ask a position of the text that answers it\n\nA file opened by the client and then changed by a shell answered nothing\nfor a class, or answered for another name: hover did so as `exact` and\n`complete`. Found by the first field test, 2026-12-23.\n\n`jfl lsp` cut the asked column to its line's end in its own copy of the\ndocument. The daemon then rightly answered from the newer disk text, but\nat the cut column. The session now sends the position as the client gave\nit, and the daemon, which alone knows which text answers, clamps it, as it\nalready did for files that are not open.\n\n- A line past the end of an open document is now -32012, the typed error\n  plan §2.3 asks for, as it was for a file not open; it was -32602.\n- One test pinned the cut column; it now expects the column as sent.\n- Nothing searched for this: the change fuzzer and the oracle speak the\n  daemon's protocol and open no document. Seeded sessions of `jfl lsp` now\n  do, with documents opened as Claude Code opens them and changed by a\n  shell. With the old session the first seed fails at its fourth step.\n  `just fuzz-documents` runs more seeds.\n- No model change: the views model holds neither positions nor overlays.\n\nNo new dependency. Gate: `just check`.\n\nImpact: LSP answers on open documents that a shell changed.\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-23T18:51:31Z",
          "tree_id": "e65d751bce5ee0bc51227b5fa135e97b15b73723",
          "url": "https://github.com/pzmi/jfastlsp/commit/5498b5fffd82c1ee963b6239e2154c02dd9f0217"
        },
        "date": 1798055068810,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7589411103,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 5498b5fffd82; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40353170,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 5498b5fffd82; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 7870082131,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 5498b5fffd82; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 34052304,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 5498b5fffd82; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 3626073212,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 5498b5fffd82; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 3540941253,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 5498b5fffd82; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 4235727661,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 5498b5fffd82; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1240575606,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 5498b5fffd82; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 117.99609375,
            "range": "± 2.1%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 5498b5fffd82; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 117.99609375,
            "range": "± 2.1%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 5498b5fffd82; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 23.7109375,
            "range": "± 14.4%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 5498b5fffd82"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 27.140625,
            "range": "± 2.7%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 5498b5fffd82"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 23.002734375,
            "range": "± 1.3%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 5498b5fffd82; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 171.80307449999998,
            "range": "± 1.8%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 5498b5fffd82"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 687.417872,
            "range": "± 1.3%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 5498b5fffd82"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 2.152048,
            "range": "± 11.6%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 10 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 5498b5fffd82"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 2.883924,
            "range": "± 9.1%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 10 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 5498b5fffd82"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 2.077737,
            "range": "± 19.7%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 10 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 5498b5fffd82"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 2.765848,
            "range": "± 55.7%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 10 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 5498b5fffd82"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 465.476903,
            "range": "± 3.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 5498b5fffd82"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 137.515883,
            "range": "± 2.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 5498b5fffd82"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 4.911251999999999,
            "range": "± 24.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 5498b5fffd82"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 62.459613999999995,
            "range": "± 6.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 5498b5fffd82"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 4.797608,
            "range": "± 11.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 5498b5fffd82"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 6.359424,
            "range": "± 27.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 5498b5fffd82"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.720782,
            "range": "± 2.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 5498b5fffd82"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 1.392159,
            "range": "± 16.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 5498b5fffd82"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 4.22377,
            "range": "± 2.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 5498b5fffd82"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 9.959898,
            "range": "± 5.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 5498b5fffd82"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.853784,
            "range": "± 3.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 5498b5fffd82"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 3.475336,
            "range": "± 4.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 5498b5fffd82"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 1.181681,
            "range": "± 1.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 5498b5fffd82"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 2.027362,
            "range": "± 13.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 5498b5fffd82"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.494979,
            "range": "± 8.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 5498b5fffd82"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 1.998547,
            "range": "± 5.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 5498b5fffd82"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 11.51698,
            "range": "± 9.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 5498b5fffd82"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "69f023787a5d6c5762c6477bb563d2df0cf47f81",
          "message": "LSP-14: Count an import once in hover\n\nAn import's last segment is a reference site, and `imports_naming`\ngave the import for it again, so hover counted `import a.T;` twice. An\nagent is told to search when the list is shorter than the counts, so\neach such type cost a needless search. An import is now given once for\neach qualifier of the name, which no site holds: `import a.T.T;` still\ncounts for both. The counts and the list are compared for every type of\nthe fixture projects, and of junit-framework: 680 of 1,755 types\ndiffered before, none after.\n\nHover's line about the list now says that every hit proved exact is\nsent and only the possible ones are cut, which is what ADR 0040 does.\n\nThe `.gitignore` test for a repository that ignores case failed on\nmacOS, where `d/e` and `d/E` are one directory: both spellings are\nallowed. Its later assertion about `x/.GIT`, never reached there, would\nhave failed too, as that name is a `.git` on such a disk.\n\nNo new dependency. Gate: `just check`.\n\nImpact: hover's counts and wording; tests on macOS.\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-23T23:36:22Z",
          "tree_id": "f8878db19e1cfc85068787672d646c15805a57aa",
          "url": "https://github.com/pzmi/jfastlsp/commit/69f023787a5d6c5762c6477bb563d2df0cf47f81"
        },
        "date": 1798070454360,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7589443397,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 69f023787a5d; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40353120,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 69f023787a5d; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 7869848476,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 69f023787a5d; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 34064519,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 69f023787a5d; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 3626133371,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 69f023787a5d; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 3541001590,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 69f023787a5d; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 4236876504,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 69f023787a5d; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1240526414,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 69f023787a5d; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 114.2421875,
            "range": "± 1.3%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 69f023787a5d; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 109.6640625,
            "range": "± 1.4%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 69f023787a5d; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 38.875,
            "range": "± 11.1%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 69f023787a5d"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 30.201822916666668,
            "range": "± 2.4%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 69f023787a5d"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 24.2140625,
            "range": "± 2.0%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 69f023787a5d; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 135.9498685,
            "range": "± 1.6%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 69f023787a5d"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 590.11111,
            "range": "± 1.5%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 69f023787a5d"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 2.290279,
            "range": "± 4.2%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 10 edits); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 69f023787a5d"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 2.6092709999999997,
            "range": "± 8.2%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 10 edits); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 69f023787a5d"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 2.2074350000000003,
            "range": "± 1.7%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 10 edits); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 69f023787a5d"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 2.3420799999999997,
            "range": "± 3.8%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 10 edits); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 69f023787a5d"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 501.415855,
            "range": "± 2.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 69f023787a5d"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 153.32159,
            "range": "± 0.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 69f023787a5d"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 4.400383,
            "range": "± 9.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 69f023787a5d"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 52.730632,
            "range": "± 5.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 69f023787a5d"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 4.474527,
            "range": "± 11.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 69f023787a5d"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 5.858369000000001,
            "range": "± 10.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 69f023787a5d"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.621549,
            "range": "± 5.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 69f023787a5d"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 1.0719,
            "range": "± 12.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 69f023787a5d"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 4.209467,
            "range": "± 1.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 69f023787a5d"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 9.917783,
            "range": "± 1.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 69f023787a5d"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.794455,
            "range": "± 1.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 69f023787a5d"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 3.656969,
            "range": "± 1.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 69f023787a5d"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 1.260851,
            "range": "± 0.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 69f023787a5d"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.621048,
            "range": "± 5.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 69f023787a5d"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.5088360000000001,
            "range": "± 1.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 69f023787a5d"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 2.115866,
            "range": "± 1.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 69f023787a5d"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 12.110704,
            "range": "± 4.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 69f023787a5d"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "ada8b4aa50cf245af8a695bad768d75741e699dd",
          "message": "LSP-17: Search the worktree last asked about\n\nA session's root is the main checkout and its agents work in worktrees\nbelow it, so `workspaceSymbol` gave each agent the main checkout's\nsymbols and none of its own. The request names no document: Claude\nCode's tool takes a file for the operation, but the server hears of it\nonly when it was not open yet. So the worktree of the document last\nopened, changed or asked about is searched, and the root's before any,\nor when that document is in no worktree.\n\nAgents of one session that ask in turn can still get each other's\nworktree. The paths of the hits show it, and the skill and plan §2.5\nsay so.\n\nNo new dependency. Gate: `just check`.\n\nImpact: LSP capabilities (`workspace/symbol`).\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-24T04:40:34Z",
          "tree_id": "9d084b2e309d2bfe2d772ef8463416547e85b46d",
          "url": "https://github.com/pzmi/jfastlsp/commit/ada8b4aa50cf245af8a695bad768d75741e699dd"
        },
        "date": 1798088371494,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7589420605,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit ada8b4aa50cf; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40301118,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit ada8b4aa50cf; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 7869645182,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit ada8b4aa50cf; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 34021985,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit ada8b4aa50cf; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 3626274427,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit ada8b4aa50cf; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 3540986514,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit ada8b4aa50cf; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 4234521371,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit ada8b4aa50cf; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1240305895,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit ada8b4aa50cf; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 115.21875,
            "range": "± 1.7%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit ada8b4aa50cf; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 115.21875,
            "range": "± 1.7%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit ada8b4aa50cf; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 29.953125,
            "range": "± 15.4%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit ada8b4aa50cf"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 28.319010416666668,
            "range": "± 2.4%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit ada8b4aa50cf"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 23.8328125,
            "range": "± 1.2%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit ada8b4aa50cf; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 112.8321105,
            "range": "± 2.5%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit ada8b4aa50cf"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 507.63287,
            "range": "± 1.3%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit ada8b4aa50cf"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 1.612279,
            "range": "± 2.0%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 10 edits); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit ada8b4aa50cf"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 2.1469620000000003,
            "range": "± 2.3%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 10 edits); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit ada8b4aa50cf"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 1.685982,
            "range": "± 1.2%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 10 edits); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit ada8b4aa50cf"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 1.745362,
            "range": "± 1.5%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 10 edits); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit ada8b4aa50cf"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 371.694644,
            "range": "± 5.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit ada8b4aa50cf"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 111.673725,
            "range": "± 2.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit ada8b4aa50cf"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 3.6004359999999997,
            "range": "± 22.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit ada8b4aa50cf"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 45.284401,
            "range": "± 14.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit ada8b4aa50cf"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 2.986815,
            "range": "± 14.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit ada8b4aa50cf"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 4.581402,
            "range": "± 9.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit ada8b4aa50cf"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.475091,
            "range": "± 9.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit ada8b4aa50cf"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 0.692911,
            "range": "± 16.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit ada8b4aa50cf"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 3.359044,
            "range": "± 1.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit ada8b4aa50cf"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 8.18026,
            "range": "± 2.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit ada8b4aa50cf"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.619564,
            "range": "± 1.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit ada8b4aa50cf"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 2.9081469999999996,
            "range": "± 0.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit ada8b4aa50cf"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 1.008155,
            "range": "± 1.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit ada8b4aa50cf"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.248687,
            "range": "± 3.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit ada8b4aa50cf"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.377673,
            "range": "± 3.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit ada8b4aa50cf"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 1.638422,
            "range": "± 2.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit ada8b4aa50cf"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 9.853704,
            "range": "± 2.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit ada8b4aa50cf"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "8c9afa8b3af3707743f3777fa2c68e16e3b124ed",
          "message": "PREC-01: Send a likely definition where none is proved\n\nOver LSP, about 70 % of the uses of a repository's own declarations had\nno definition on small and medium, and 88 % on large, though the query\noften held what the scope rules bind. ADR 0045 lets `jfl lsp` send it.\n\n- Where nothing is proved, definition sends what the scope rules bind:\n  one declaration or a type's overloads, five at most. A candidate that\n  only shares the name, as a call on a variable has, is never sent.\n- Hover on the same use says `likely, not proved: <why>`. The envelope\n  keeps it `possible`, and `complete` stays false. The rule is the\n  domain's, so hover and definition cannot disagree.\n- `new T(...)` offers T's constructor where T is only a candidate too and\n  the argument count leaves one. Implementations asked there stay T's.\n- The transcripts `hover` and `position-encoding-utf16-astral` change on\n  purpose: both had a use that is now likely. M1's gate, which maps every\n  golden envelope to its LSP answer, states the new rule too.\n\nAgainst javac, on 6,000 uses of each corpus with library names included:\nanswered 71, 70 and 52 % of the uses of the view's declarations (26, 32\nand 12 % before); 1.5, 0.4 and 0.6 % of the likely answers name another\nplace than javac does, most of them where javac's own place is odd.\nInstruction counts within 0.03 %, definition's p50 and p95 unchanged.\n\nNo new dependency. Gate: `just check`.\n\nImpact: LSP capabilities (definition), hover's status line, the candidate\nof `jfl/definition` for `new T(...)`, the plugin's skill.\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-24T05:49:35Z",
          "tree_id": "98f147ef9346929455dde75ce9fc5892471f96bf",
          "url": "https://github.com/pzmi/jfastlsp/commit/8c9afa8b3af3707743f3777fa2c68e16e3b124ed"
        },
        "date": 1798092496574,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7589472727,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 8c9afa8b3af3; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40338214,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 8c9afa8b3af3; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 7870066057,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 8c9afa8b3af3; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 34013452,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 8c9afa8b3af3; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 3626205659,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 8c9afa8b3af3; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 3540900305,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 8c9afa8b3af3; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 4234371018,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 8c9afa8b3af3; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1240522438,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 8c9afa8b3af3; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 115.5,
            "range": "± 1.9%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 8c9afa8b3af3; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 115.5,
            "range": "± 1.9%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 8c9afa8b3af3; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 28.4140625,
            "range": "± 14.8%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 8c9afa8b3af3"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 27.37109375,
            "range": "± 4.4%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 8c9afa8b3af3"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 23.85234375,
            "range": "± 2.1%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 8c9afa8b3af3; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 180.6071895,
            "range": "± 4.2%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 8c9afa8b3af3"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 721.792853,
            "range": "± 1.8%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 8c9afa8b3af3"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 1.941877,
            "range": "± 1.4%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 8c9afa8b3af3"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 4.779396,
            "range": "± 0.7%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 8c9afa8b3af3"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 2.222,
            "range": "± 0.9%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 8c9afa8b3af3"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 4.878839999999999,
            "range": "± 1.1%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 8c9afa8b3af3"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 558.0259520000001,
            "range": "± 1.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 8c9afa8b3af3"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 168.42194999999998,
            "range": "± 1.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 8c9afa8b3af3"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 5.431279,
            "range": "± 18.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 8c9afa8b3af3"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 70.200253,
            "range": "± 7.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 8c9afa8b3af3"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 4.115654,
            "range": "± 11.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 8c9afa8b3af3"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 6.716105,
            "range": "± 11.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 8c9afa8b3af3"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.788416,
            "range": "± 2.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 8c9afa8b3af3"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 1.18417,
            "range": "± 17.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 8c9afa8b3af3"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 4.074166,
            "range": "± 1.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 8c9afa8b3af3"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 10.54817,
            "range": "± 3.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 8c9afa8b3af3"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.872314,
            "range": "± 0.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 8c9afa8b3af3"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 3.5583530000000003,
            "range": "± 1.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 8c9afa8b3af3"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 1.337023,
            "range": "± 0.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 8c9afa8b3af3"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.647888,
            "range": "± 2.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 8c9afa8b3af3"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.537497,
            "range": "± 2.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 8c9afa8b3af3"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 2.200704,
            "range": "± 4.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 8c9afa8b3af3"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 13.202865,
            "range": "± 1.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 8c9afa8b3af3"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "74a17d7d5dfc164a8ce8b8b458a689ebf4ff3fda",
          "message": "IDX-53: Withhold complete when a subtype lends the method\n\n`class Base { public void close() {} }` and `class Sub extends Base\nimplements AutoCloseable {}`: `try (Sub s = …)` calls `Base.close()`\nwithout its name. Its references said `complete` with no use, since the\nrule for such uses looked at the types above a method and never below.\nFound by IDX-52's review; it is older and needs no generated code.\n\n- A type below that does not declare the method again now gives\n  `ImplicitUses`, unless each other supertype of it is proved to be a type\n  of the view that stays in the index and has no method of the name.\n  Whatever is not proved counts: an unproved name, one bound outside, a\n  spent budget. References and hover share the rule.\n- What proves a name is in one place, `denoted.rs`, whose documentation\n  goes through the language specification's rules for type names, each\n  with its proof and its test, and then states the premises. A `javax.`\n  name is not the JDK's by its look, an import gives only a member it can\n  import, and a `java.lang` in the view hides the JDK's.\n- A search that the deadline cut says `deadline` and leaves no hit out:\n  LSP still sends the list.\n- Local classes, bounds and casts of several types lend too, and no\n  summary held them. A summary now keeps their supertypes, only where they\n  can lend. The summariser is version 2 and the store's format 4, so a\n  store is built again once.\n- Implementations had the same fault: the method that a class below an\n  interface inherits from a class outside its hierarchy was left out of a\n  `complete` answer. It is now `possible`, for a local class and for a\n  record's component as well.\n- Two outside types written alike are the same only when their imports say\n  so. Overrides in the member walk and the implementations' `exact` use\n  the same comparison and had the same hole.\n- The table of types by supertype, built for each implementations request,\n  is now the snapshot's and follows an update by the changed files.\n- Random programs, compiled by javac, ask references and implementations:\n  fixed seeds from a recording in the gate, others by `just lent-programs`.\n  8,917 programs gave no wrong `complete`. What they seldom hit has a case\n  of its own.\n\nLeft on cards: a Kotlin or Groovy class that lends a method so (IDX-54);\nimplementations past the deadline in a file of many types, which is older\n(IDX-57); architecture tests that judge the tree they were built from,\nfound when two worktrees shared a target directory (FND-20).\n\nComplete answers of 400 methods on small go from 335 to 332; no gating\ninstruction count moves by more than 0.2 %. References with 100,000\nnested types below take 22 ms.\n\nOne golden changed on purpose: `syntax/Declarations.java` has a bound of\ntwo types.\n\nNo new dependency. Gate: `just check`.\n\nImpact: completeness of references and hover, implementations of an\ninterface's methods, summaries and the store's format.\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-24T08:02:11Z",
          "tree_id": "7f28385a64dc473b118f86d88a8cf83d6e7779a6",
          "url": "https://github.com/pzmi/jfastlsp/commit/74a17d7d5dfc164a8ce8b8b458a689ebf4ff3fda"
        },
        "date": 1798100391042,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7593425177,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 74a17d7d5dfc; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40349014,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 74a17d7d5dfc; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 7873927142,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 74a17d7d5dfc; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 34032103,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 74a17d7d5dfc; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 3625115570,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 74a17d7d5dfc; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 3539830982,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 74a17d7d5dfc; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 4228787178,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 74a17d7d5dfc; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1240335086,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 74a17d7d5dfc; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 115.87109375,
            "range": "± 0.6%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 74a17d7d5dfc; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 115.87109375,
            "range": "± 0.6%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 74a17d7d5dfc; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 32.234375,
            "range": "± 3.9%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 74a17d7d5dfc"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 27.313802083333332,
            "range": "± 3.9%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 74a17d7d5dfc"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 23.27421875,
            "range": "± 1.6%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 74a17d7d5dfc; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 152.405865,
            "range": "± 2.7%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 74a17d7d5dfc"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 607.5781910000001,
            "range": "± 2.6%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 74a17d7d5dfc"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 1.610241,
            "range": "± 2.3%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 74a17d7d5dfc"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 3.923449,
            "range": "± 2.7%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 74a17d7d5dfc"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 1.777342,
            "range": "± 2.4%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 74a17d7d5dfc"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 3.935692,
            "range": "± 3.2%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 74a17d7d5dfc"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 409.40008,
            "range": "± 1.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 74a17d7d5dfc"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 119.799458,
            "range": "± 2.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 74a17d7d5dfc"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 3.992695,
            "range": "± 26.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 74a17d7d5dfc"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 54.319042,
            "range": "± 5.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 74a17d7d5dfc"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 3.831409,
            "range": "± 7.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 74a17d7d5dfc"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 5.227278,
            "range": "± 16.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 74a17d7d5dfc"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.6234149999999999,
            "range": "± 1.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 74a17d7d5dfc"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 0.833685,
            "range": "± 7.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 74a17d7d5dfc"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 3.811729,
            "range": "± 7.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 74a17d7d5dfc"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 8.675523,
            "range": "± 5.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 74a17d7d5dfc"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.706628,
            "range": "± 1.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 74a17d7d5dfc"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 3.100936,
            "range": "± 5.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 74a17d7d5dfc"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 1.1116629999999998,
            "range": "± 0.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 74a17d7d5dfc"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.374929,
            "range": "± 3.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 74a17d7d5dfc"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.420889,
            "range": "± 1.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 74a17d7d5dfc"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 1.751603,
            "range": "± 4.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 74a17d7d5dfc"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 10.201897,
            "range": "± 2.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 74a17d7d5dfc"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "af2602c75539749e73f9da4c56f94d089ada07b2",
          "message": "PREC-02: Hold usefulness to figures measured against javac\n\nbench-gate fails a slower product. Nothing failed one that proves less,\nanswers less or is wrong on real code.\n\n`just precision` has javac 21 attribute a corpus's sources as they are,\nasks the queries at the places javac binds, through jfl lsp's own\ntranslation, and counts: definitions proved, answered right and wrong,\nreferences proved, another class's uses among a list's first 50, and the\nshare of `complete`. Every `exact` that javac binds elsewhere and every\n`complete` list without a known use is listed. On small everything is\nasked, on medium and large a sample. Nothing wrong was found: 0 wrong\nproofs and 0 false `complete` on the three.\n\nA proof at a variable, a type variable or a package is a wrong one too:\ndefinition is asked there as well (small and medium). Every place of a\nproof must be right, not one of them. Proofs that javac cannot judge are\ncounted, so that the zero says what it covers.\n\nOn small each figure has a pin. bench.yml's new job `precision` runs on\nevery push: worse than the pin by more than its allowance fails, better\nasks for the pin in the same commit. Only the owner accepts a worse one.\nIt is a job of its own, so a drop does not keep the times from being\nstored. No deadline can pass in the run, so the figures do not depend on\nthe machine; an answer that a real deadline cuts is not seen.\n\nThe card asked for small's libraries on javac's classpath. They are 20 MB\nmore to fetch on every run for names of libraries, so what javac cannot\nbind without them is left out and counted instead.\n\nNo new dependency.\n\nImpact: CI (`precision`, outside `Required`); no product change.\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-24T08:57:07Z",
          "tree_id": "dd959f2561c275b2269414771bae7c8224ba9fe9",
          "url": "https://github.com/pzmi/jfastlsp/commit/af2602c75539749e73f9da4c56f94d089ada07b2"
        },
        "date": 1798103692053,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7593423170,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit af2602c75539; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40348886,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit af2602c75539; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 7873959818,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit af2602c75539; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 34040942,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit af2602c75539; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 3625119003,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit af2602c75539; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 3539833947,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit af2602c75539; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 4228775184,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit af2602c75539; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1240334318,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit af2602c75539; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 118.16015625,
            "range": "± 0.8%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit af2602c75539; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 118.16015625,
            "range": "± 0.8%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit af2602c75539; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 31.3203125,
            "range": "± 3.6%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit af2602c75539"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 28.4453125,
            "range": "± 2.8%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit af2602c75539"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 22.973828125,
            "range": "± 2.4%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit af2602c75539; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 153.86870349999998,
            "range": "± 1.6%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit af2602c75539"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 613.3719635,
            "range": "± 0.7%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit af2602c75539"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 1.587434,
            "range": "± 1.9%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit af2602c75539"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 3.916872,
            "range": "± 3.5%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit af2602c75539"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 1.837291,
            "range": "± 3.1%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit af2602c75539"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 4.056017000000001,
            "range": "± 4.3%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit af2602c75539"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 410.014177,
            "range": "± 1.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit af2602c75539"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 120.071585,
            "range": "± 0.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit af2602c75539"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 3.865174,
            "range": "± 5.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit af2602c75539"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 52.336132,
            "range": "± 7.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit af2602c75539"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 3.554416,
            "range": "± 14.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit af2602c75539"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 5.228163,
            "range": "± 9.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit af2602c75539"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.61722,
            "range": "± 1.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit af2602c75539"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 0.787287,
            "range": "± 9.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit af2602c75539"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 3.393506,
            "range": "± 2.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit af2602c75539"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 8.403504,
            "range": "± 8.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit af2602c75539"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.688378,
            "range": "± 1.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit af2602c75539"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 2.849667,
            "range": "± 2.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit af2602c75539"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 1.1071,
            "range": "± 0.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit af2602c75539"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.325409,
            "range": "± 15.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit af2602c75539"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.42441,
            "range": "± 1.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit af2602c75539"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 1.731461,
            "range": "± 1.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit af2602c75539"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 10.146611,
            "range": "± 1.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit af2602c75539"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "1ed07488001110f7cafd8e3d353c64d7b60f5388",
          "message": "LSP-20: Replay sessions as Claude Code has them\n\nThe first field test, 2026-12-23, found faults that every test had\npassed, because the tests asked as no real client does.\n\nTwo tests now run the real `jfl lsp`, a process per session, over one\ndaemon, and do what Claude Code does: open a file when it is first asked\nabout, close none, tell nothing of a shell's edits. The module says what\nof that was observed and what is assumed.\n\n- Two sessions over three worktrees that shells edit, one worktree a\n  subagent's and not its session's root, the daemon killed on the way.\n  Every answer is held to the disk, and hover's count to the list. Red\n  without the fix of LSP-14, of LSP-16 or of LSP-17.\n- Five sessions over four worktrees that never stop asking, one started\n  among the busy. Each has its whole worktree within 100 of its own\n  answers, a count and no time. Red without IDX-56's step after a\n  question.\n\nIDX-56's order of views is not caught here, only by its own test.\n\nNo new dependency. Gate: `just check`.\n\nImpact: tests only; about a second and a half in the test stage.\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-24T10:09:31Z",
          "tree_id": "f0f560926592e9fc0dba86dd19199f383bc7ba85",
          "url": "https://github.com/pzmi/jfastlsp/commit/1ed07488001110f7cafd8e3d353c64d7b60f5388"
        },
        "date": 1798108060777,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7593417027,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 1ed074880011; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40349642,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 1ed074880011; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 7873866985,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 1ed074880011; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 34079831,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 1ed074880011; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 3625122157,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 1ed074880011; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 3539841288,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 1ed074880011; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 4228742875,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 1ed074880011; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1240969209,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 1ed074880011; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 115.95703125,
            "range": "± 1.1%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 1ed074880011; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 110.88671875,
            "range": "± 3.7%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 1ed074880011; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 33.234375,
            "range": "± 15.6%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 1ed074880011"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 30.036458333333332,
            "range": "± 5.5%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 1ed074880011"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 24.129296875,
            "range": "± 0.7%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 1ed074880011; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 133.1636585,
            "range": "± 1.5%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 1ed074880011"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 550.5519175000001,
            "range": "± 0.6%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 1ed074880011"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 1.903623,
            "range": "± 2.6%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 1ed074880011"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 4.566977,
            "range": "± 1.8%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 1ed074880011"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 2.0486609999999996,
            "range": "± 2.0%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 1ed074880011"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 4.594191,
            "range": "± 1.1%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 1ed074880011"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 496.69302,
            "range": "± 1.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 1ed074880011"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 151.093978,
            "range": "± 2.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 1ed074880011"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 4.442462,
            "range": "± 17.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 1ed074880011"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 51.645205,
            "range": "± 11.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 1ed074880011"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 3.799346,
            "range": "± 16.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 1ed074880011"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 5.702348000000001,
            "range": "± 8.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 1ed074880011"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.62951,
            "range": "± 4.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 1ed074880011"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 1.117601,
            "range": "± 14.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 1ed074880011"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 4.127165000000001,
            "range": "± 1.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 1ed074880011"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 9.851854,
            "range": "± 3.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 1ed074880011"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.814466,
            "range": "± 1.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 1ed074880011"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 3.681332,
            "range": "± 1.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 1ed074880011"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 1.320269,
            "range": "± 1.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 1ed074880011"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.6504379999999998,
            "range": "± 1.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 1ed074880011"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.483652,
            "range": "± 3.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 1ed074880011"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 2.117637,
            "range": "± 2.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 1ed074880011"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 12.140354,
            "range": "± 1.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 1ed074880011"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "0bf159c8fc952def15b21fb0eb8f1661da3c0f6c",
          "message": "LSP-21: Say when a search or an outline is not whole\n\nAn agent reads `[]` as \"there is none\". A symbol search in a worktree\nstill being indexed, an outline of a file not read and a cut list of\nimplementations looked whole and were not, and nothing said so.\n\nThey now use the lists' mechanism (LSP-09): what asking again mends is\nwaited for and then `ServerCancelled`, the rest is `RequestFailed`. A\nsearch that found the very name asked for is sent at once, with a\nmessage that files are left: an error would send the agent to a text\nsearch for what is already found. The file called by the name is read\nfirst. A refusal names up to five like names with their files, so that\na prefix is no dead end. An empty query asks for no name and gets what\nis read. With every file read, an empty search is refused only when a\nfile that is not searched may write the name.\n\nFirst search of a new worktree, medians of three (doc/bench/README.md):\nan exact name was `[]` and is found, small 46 to 117 ms, medium 106 to\n147 ms; a prefix was `[]` and has its hits, small 0.05 to 0.5 s, medium\n0.1 to 2.2 s. On large a prefix ends in the error after 5 s until the\nworktree is indexed.\n\nProtocol 1.5: `whole` on `jfl/symbols` and `jfl/documentSymbols`. With\nan older daemon the proxy itself refuses the answers that lack it.\n\nNo new dependency. Gate: `just check`.\n\nImpact: agents no longer read a missing symbol as \"does not exist\".\nLSP `workspace/symbol`, `documentSymbol`, `implementation`; protocol 1.5.\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-24T11:05:51Z",
          "tree_id": "cb628fbddffe4461bca053f9eeea578555f13a3d",
          "url": "https://github.com/pzmi/jfastlsp/commit/0bf159c8fc952def15b21fb0eb8f1661da3c0f6c"
        },
        "date": 1798111477015,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7593474086,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 0bf159c8fc95; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40338052,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 0bf159c8fc95; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 7873730801,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 0bf159c8fc95; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 34044165,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 0bf159c8fc95; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 3625137317,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 0bf159c8fc95; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 3539847768,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 0bf159c8fc95; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 4228967505,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 0bf159c8fc95; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1240985951,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 0bf159c8fc95; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 113.3828125,
            "range": "± 1.3%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 0bf159c8fc95; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 113.3828125,
            "range": "± 1.3%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 0bf159c8fc95; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 35.625,
            "range": "± 7.5%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 0bf159c8fc95"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 29.06640625,
            "range": "± 0.9%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 0bf159c8fc95"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 23.68203125,
            "range": "± 3.8%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 0bf159c8fc95; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 183.9477495,
            "range": "± 1.7%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 0bf159c8fc95"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 717.539479,
            "range": "± 1.3%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 0bf159c8fc95"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 1.950282,
            "range": "± 1.2%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 0bf159c8fc95"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 4.756573,
            "range": "± 0.5%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 0bf159c8fc95"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 2.181743,
            "range": "± 2.9%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 0bf159c8fc95"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 4.923456,
            "range": "± 3.2%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 0bf159c8fc95"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 561.4139270000001,
            "range": "± 1.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 0bf159c8fc95"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 168.57213800000002,
            "range": "± 2.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 0bf159c8fc95"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 5.265418,
            "range": "± 17.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 0bf159c8fc95"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 68.778176,
            "range": "± 8.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 0bf159c8fc95"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 5.223319,
            "range": "± 19.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 0bf159c8fc95"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 6.970356,
            "range": "± 12.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 0bf159c8fc95"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.791975,
            "range": "± 1.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 0bf159c8fc95"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 1.011808,
            "range": "± 2.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 0bf159c8fc95"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 4.1819049999999995,
            "range": "± 2.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 0bf159c8fc95"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 10.836339,
            "range": "± 7.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 0bf159c8fc95"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.883227,
            "range": "± 1.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 0bf159c8fc95"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 3.630701,
            "range": "± 1.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 0bf159c8fc95"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 1.339693,
            "range": "± 0.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 0bf159c8fc95"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.685622,
            "range": "± 13.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 0bf159c8fc95"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.5468759999999999,
            "range": "± 2.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 0bf159c8fc95"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 2.2269680000000003,
            "range": "± 3.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 0bf159c8fc95"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 13.116046,
            "range": "± 3.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 0bf159c8fc95"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "02ecd912fe7d7dcb4ce7bda62090bfef43287c8a",
          "message": "IDX-55: Count files that may lend a method unnamed\n\n`class K : Base(), Runnable` in Kotlin, and its like in Groovy and Scala,\nlends `Base.run()` to `Runnable` and holds no `run`, so the file was\ntaken to use nothing and the answer for `Base.run` was `complete` with\nno use. A Java `class Low extends K implements Runnable` does the same\nbelow a type the index does not hold. The fault is older than IDX-53,\nwhich closed it for Java alone.\n\nFor a method that is neither private nor static, a file of another\nlanguage now counts when it names the method's type or a type below it\nthat inherits the method. Through whatever languages a chain of types\ngoes, its first type outside Java extends one of those by name, so the\ntypes after it need not be known.\n\nThe resolver says which types those are (`NameResolver::heirs`), with\nIDX-53's search downwards: a type that overrides the method, a final\nclass, an enum, a record and a local class are left out, each shown to\nlend nothing. Only a proof leaves a type out: one whose supertype's name\nmay mean the method's type is asked for, and only parameters proved the\nsame make an override. When it cannot tell them all, every file counts;\nwhen the deadline cuts it, the answer says so.\n\nKotlin and Groovy lend no class's method that is not public, run with\ntheir compilers, so beside those alone such a method is asked for no\nheirs.\n\nThe rule is blunt: a file that only uses the type counts too. IDX-54 is\nthe narrower one.\n\nRandom programs beside Groovy found the like in implementations: a class\nof another language above a Java one lends its method to an interface,\nand its file names neither. A file that names a type above one found\nbelow the interface now counts, and so does one that is named after it:\na Groovy script's class has no other name.\n\nGroovy can also put an interface on any object at run time:\n`make() as Runnable` runs `Base.run()` and names neither. A Groovy file\nwith `as`, `asType`, `withTraits` or `ProxyGenerator` counts for every\nmethod.\n\nEach file is asked once for all the types, and the deadline is read\nbefore each: it was one question per type and file, with no deadline.\n\nThe golden beside a Kotlin caller changes: that file names the method's\nclass, so the answer is no longer `complete`. A second golden, of a\n`final` class, keeps a complete list beside a Kotlin file. In the LSP\ntranscript beside one the class is now `final`, for the same reason.\n\nFewer answers are `complete`: `references_complete` on small goes from\n86.09 to 84.17, and its pin with it. The owner accepted it on\n2026-12-24, with a rule for such falls, which the bench README now has\nwith a table of them.\n\nImpact: completeness of references, hover and implementations beside\nother JVM languages.\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-24T12:24:46Z",
          "tree_id": "ee3bff3898efaf63d5eb9050a125274b333c3926",
          "url": "https://github.com/pzmi/jfastlsp/commit/02ecd912fe7d7dcb4ce7bda62090bfef43287c8a"
        },
        "date": 1798116104698,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7593413407,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 02ecd912fe7d; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40337847,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 02ecd912fe7d; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 7873834221,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 02ecd912fe7d; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 34097421,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 02ecd912fe7d; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 3625124458,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 02ecd912fe7d; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 3539854325,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 02ecd912fe7d; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 4231477532,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 02ecd912fe7d; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1240973654,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 02ecd912fe7d; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 118.578125,
            "range": "± 0.4%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 02ecd912fe7d; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 112.8671875,
            "range": "± 1.0%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 02ecd912fe7d; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 33.4140625,
            "range": "± 8.8%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 02ecd912fe7d"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 29.470052083333332,
            "range": "± 3.4%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 02ecd912fe7d"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 23.791015625,
            "range": "± 1.7%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 02ecd912fe7d; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 143.7832195,
            "range": "± 2.2%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 02ecd912fe7d"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 576.627973,
            "range": "± 0.2%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 02ecd912fe7d"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 1.309267,
            "range": "± 2.2%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 02ecd912fe7d"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 3.0730269999999997,
            "range": "± 1.7%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 02ecd912fe7d"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 1.447485,
            "range": "± 4.7%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 02ecd912fe7d"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 3.153668,
            "range": "± 5.6%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 02ecd912fe7d"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 349.013174,
            "range": "± 8.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 02ecd912fe7d"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 101.246512,
            "range": "± 13.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 02ecd912fe7d"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 4.11907,
            "range": "± 35.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 02ecd912fe7d"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 50.625769,
            "range": "± 6.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 02ecd912fe7d"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 3.702653,
            "range": "± 28.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 02ecd912fe7d"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 5.282184,
            "range": "± 23.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 02ecd912fe7d"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.5113439999999999,
            "range": "± 2.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 02ecd912fe7d"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 0.647439,
            "range": "± 16.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 02ecd912fe7d"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 3.197536,
            "range": "± 13.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 02ecd912fe7d"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 7.912237000000001,
            "range": "± 3.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 02ecd912fe7d"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.618795,
            "range": "± 4.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 02ecd912fe7d"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 2.545049,
            "range": "± 13.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 02ecd912fe7d"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 1.017609,
            "range": "± 1.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 02ecd912fe7d"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.469085,
            "range": "± 9.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 02ecd912fe7d"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.300365,
            "range": "± 4.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 02ecd912fe7d"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 1.389555,
            "range": "± 7.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 02ecd912fe7d"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 7.759404,
            "range": "± 7.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 02ecd912fe7d"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "43f74ade8ee5cdf56ae3cb030d36916d6d3d9834",
          "message": "IDX-54: Count only files with the type in a header\n\nA Kotlin or Groovy class lends a Java method only if some file gives a\nclass that type for a supertype, or declares the class a Java class\nextends. IDX-55 counted every file that names the type, and most only\ncall it.\n\nEach name now has a bit that says one of its places may be in a class's\nheader, told from what stands before it. Every doubt is a yes: a place\nis ruled out only by a list of what no supertype follows. Kotlin, Groovy\nand jte have such a list; every place of the other languages counts, as\ndoes a file with a typealias, a class delegated by `by` or generated\nmembers.\n\nThe languages' own parsers check it on generated texts: 172,336 that\nparse have the name in a header, and none is missed. The random programs\nfound what the parsers could not: a file that only declares the class a\nJava class extends has to count as well.\n\nAn independent review ran nine compiler versions against it and found\none hole: javac and Groovy 2.5 read `\\u002a/` as the end of a comment.\nA Groovy or jte file with a `\\u` in it has no list, so all of it counts.\n\nNine tests had a file that only uses the type or declares a function of\nits name and expected it to count. Their files now give the type as a\nsupertype, or fewer files count.\n\nImpact: references_complete on small 84.17 to 85.33, wrong answers stay\n0; `open` runs 0.7 % more instructions; the names tables' version is 4.\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-24T17:51:27Z",
          "tree_id": "2ae0da6d5ca045e539a83dee2258f1371519f343",
          "url": "https://github.com/pzmi/jfastlsp/commit/43f74ade8ee5cdf56ae3cb030d36916d6d3d9834"
        },
        "date": 1798136012077,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7593477706,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 43f74ade8ee5; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40338053,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 43f74ade8ee5; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 7932267156,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 43f74ade8ee5; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 34029780,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 43f74ade8ee5; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 3625147975,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 43f74ade8ee5; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 3539877891,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 43f74ade8ee5; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 4231540048,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 43f74ade8ee5; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1240990404,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 43f74ade8ee5; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 113.05859375,
            "range": "± 1.5%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 43f74ade8ee5; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 113.05859375,
            "range": "± 1.5%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 43f74ade8ee5; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 30.1875,
            "range": "± 16.7%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 43f74ade8ee5"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 29.0703125,
            "range": "± 4.4%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 43f74ade8ee5"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 23.91953125,
            "range": "± 2.4%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 43f74ade8ee5; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 175.12976650000002,
            "range": "± 1.0%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 43f74ade8ee5"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 678.8927705000001,
            "range": "± 0.9%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 43f74ade8ee5"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 1.933365,
            "range": "± 0.7%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 43f74ade8ee5"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 4.735105,
            "range": "± 1.7%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 43f74ade8ee5"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 2.153904,
            "range": "± 0.3%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 43f74ade8ee5"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 4.799193,
            "range": "± 0.4%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 43f74ade8ee5"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 544.277025,
            "range": "± 2.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 43f74ade8ee5"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 166.128803,
            "range": "± 2.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 43f74ade8ee5"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 4.858593,
            "range": "± 18.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 43f74ade8ee5"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 61.525322,
            "range": "± 21.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 43f74ade8ee5"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 3.91712,
            "range": "± 21.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 43f74ade8ee5"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 6.617051,
            "range": "± 27.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 43f74ade8ee5"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.803026,
            "range": "± 0.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 43f74ade8ee5"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 1.01428,
            "range": "± 21.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 43f74ade8ee5"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 3.861706,
            "range": "± 0.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 43f74ade8ee5"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 9.64229,
            "range": "± 2.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 43f74ade8ee5"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.8688189999999999,
            "range": "± 0.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 43f74ade8ee5"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 3.423148,
            "range": "± 0.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 43f74ade8ee5"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 1.328436,
            "range": "± 0.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 43f74ade8ee5"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.580936,
            "range": "± 12.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 43f74ade8ee5"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.544666,
            "range": "± 2.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 43f74ade8ee5"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 2.213124,
            "range": "± 1.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 43f74ade8ee5"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 12.845787,
            "range": "± 19.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 43f74ade8ee5"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "f1479329db366d07f95125a7e343992344400283",
          "message": "BENCH-09: Count each operation from zero\n\nname_tables, which gates, read 34 or 80 M instructions for one program.\nThe walk runs on a thread of its own, so callgrind has a second collection\nswitch for it, and that one counted between the operations too. The\nrequests made before name_tables list the checkout again when the watch\noverflowed, and under callgrind another process that only reads the\ncheckout overflows it. The next profile held that walk. It has been so\nsince BENCH-04.\n\ncallgrind now starts each operation from zero (--zero-before). By jfl-bench\non small with eight rg reading the checkout: 80,167,716 before, 34,043,031\nafter. The other operations count what they did.\n\nIDX-60's card records what opens cost the daemon: at normal speed no\nreading overflowed the kernel's queue, but every open wakes the watcher for\nan event that is dropped. No product code changes here.\n\nImpact: benchmarks and docs only. No stored baseline starts again.\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-24T19:34:26Z",
          "tree_id": "4ee8f669d5556a553830357fc5aed8b7822f037f",
          "url": "https://github.com/pzmi/jfastlsp/commit/f1479329db366d07f95125a7e343992344400283"
        },
        "date": 1798142288626,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7593434882,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit f1479329db36; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40347645,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit f1479329db36; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 7932359108,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit f1479329db36; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 34027955,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit f1479329db36; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 3625139301,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit f1479329db36; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 3539854097,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit f1479329db36; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 4231578045,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit f1479329db36; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1240986407,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit f1479329db36; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 119.109375,
            "range": "± 0.9%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit f1479329db36; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 119.109375,
            "range": "± 0.9%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit f1479329db36; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 30.39453125,
            "range": "± 6.6%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit f1479329db36"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 27.880208333333332,
            "range": "± 5.4%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit f1479329db36"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 22.954296875,
            "range": "± 1.4%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit f1479329db36; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 158.668788,
            "range": "± 0.4%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit f1479329db36"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 646.4106415,
            "range": "± 1.3%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit f1479329db36"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 1.789829,
            "range": "± 6.6%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit f1479329db36"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 4.080388,
            "range": "± 3.3%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit f1479329db36"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 2.003674,
            "range": "± 5.3%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit f1479329db36"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 4.328374,
            "range": "± 4.8%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit f1479329db36"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 411.200545,
            "range": "± 1.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit f1479329db36"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 121.532556,
            "range": "± 2.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit f1479329db36"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 4.200816,
            "range": "± 22.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit f1479329db36"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 53.338183,
            "range": "± 2.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit f1479329db36"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 4.093557000000001,
            "range": "± 18.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit f1479329db36"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 5.624517,
            "range": "± 32.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit f1479329db36"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.6205390000000001,
            "range": "± 1.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit f1479329db36"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 0.8193919999999999,
            "range": "± 21.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit f1479329db36"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 3.545967,
            "range": "± 7.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit f1479329db36"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 8.670539,
            "range": "± 7.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit f1479329db36"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.701467,
            "range": "± 2.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit f1479329db36"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 2.829767,
            "range": "± 11.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit f1479329db36"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 1.121639,
            "range": "± 0.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit f1479329db36"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.391018,
            "range": "± 1.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit f1479329db36"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.415114,
            "range": "± 3.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit f1479329db36"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 1.747977,
            "range": "± 4.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit f1479329db36"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 9.942601,
            "range": "± 3.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit f1479329db36"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "a69a82adcbd4cce7af534af66f4d25b377ccb059",
          "message": "IDX-60: Leave opens out of what the watch asks for\n\nThe watch asked the kernel for every open and dropped each one, so a\nsearch, a build or the daemon's own reads woke its thread for nothing,\nand a daemon that did not run for a while had its queue filled by them\nand listed the view again. An open tells of no change: the mask is now\nthe changes and the close after writing.\n\nEach kind of event the views model needs is shown to arrive from the real\ninotify, at a path where nothing else happens, so the test names what is\nlost for each kind taken out. The kernel's overflow is forced too: the\nhandler waits for a lock the test holds while the queue fills, which needs\nno root. The model names no open and stays as it is. FSEvents has no event\nfor one, so macOS is unchanged (not run).\n\nEight `rg` over medium's sources, 20 times each, beside a release daemon:\nthe watch's thread woke 228,445 and 260,574 times for 10.5 and 11.7 s of\nCPU, and now 52 and 53 times for none that can be measured.\n\nImpact: the daemon's CPU while agents search and build; no protocol change\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-24T21:15:35Z",
          "tree_id": "b82afad331889caafdd4aae58077452ab232936d",
          "url": "https://github.com/pzmi/jfastlsp/commit/a69a82adcbd4cce7af534af66f4d25b377ccb059"
        },
        "date": 1798148114338,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7593442908,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit a69a82adcbd4; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40348036,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit a69a82adcbd4; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 7932221653,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit a69a82adcbd4; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 34021282,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit a69a82adcbd4; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 675884874,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit a69a82adcbd4; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 407620774,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit a69a82adcbd4; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 1631638312,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit a69a82adcbd4; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1240897210,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit a69a82adcbd4; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 114.70703125,
            "range": "± 0.7%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit a69a82adcbd4; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 114.70703125,
            "range": "± 0.7%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit a69a82adcbd4; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 35.3046875,
            "range": "± 16.5%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit a69a82adcbd4"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 28.205729166666668,
            "range": "± 2.3%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit a69a82adcbd4"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 23.853125,
            "range": "± 4.0%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit a69a82adcbd4; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 147.653737,
            "range": "± 1.0%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit a69a82adcbd4"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 585.1655905,
            "range": "± 1.1%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit a69a82adcbd4"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 1.5735860000000002,
            "range": "± 1.7%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit a69a82adcbd4"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 3.984879999999999,
            "range": "± 1.6%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit a69a82adcbd4"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 1.737769,
            "range": "± 1.9%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit a69a82adcbd4"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 3.884282,
            "range": "± 1.7%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit a69a82adcbd4"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 406.79194,
            "range": "± 1.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit a69a82adcbd4"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 119.602266,
            "range": "± 3.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit a69a82adcbd4"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 4.226927,
            "range": "± 33.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit a69a82adcbd4"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 53.353414,
            "range": "± 3.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit a69a82adcbd4"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 3.682432,
            "range": "± 13.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit a69a82adcbd4"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 5.046837999999999,
            "range": "± 5.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit a69a82adcbd4"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.57539,
            "range": "± 1.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit a69a82adcbd4"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 0.784299,
            "range": "± 9.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit a69a82adcbd4"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 3.061123,
            "range": "± 5.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit a69a82adcbd4"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 3.736662,
            "range": "± 9.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit a69a82adcbd4"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.660006,
            "range": "± 2.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit a69a82adcbd4"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 2.838715,
            "range": "± 4.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit a69a82adcbd4"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 1.102019,
            "range": "± 0.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit a69a82adcbd4"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.358046,
            "range": "± 15.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit a69a82adcbd4"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.417957,
            "range": "± 1.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit a69a82adcbd4"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 1.729796,
            "range": "± 1.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit a69a82adcbd4"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 10.056791,
            "range": "± 3.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit a69a82adcbd4"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "c2ccaf9a3e24e50e41699bb06ca5c71c53b20cee",
          "message": "PREC-04: Prove a type of the package beside the file\n\nA simple name that no scope, member or single import claims is a type of\nthe file's package. It is now proved when that type's file is in the same\ndirectory, since the files of one directory are compiled together.\n\nIt stays a candidate when the directory is not the package's, when the\nview declares the qualified name again anywhere, when a file of another\nlanguage beside it may declare the name or cannot be read as names, when\na single import, static ones included, has the name, and when an\nenclosing type may inherit a member type from outside the view or uses\nLombok. The tables are asked before a file is parsed, once per file.\n\nSupertypes in the same directory close hierarchies as well, so more\nmembers are proved and more reference lists of methods are complete.\n\nA receiver that is not found on a spent budget is now unknown, not\nabsent: an answer may not claim more because the search was cut.\n\nThe fixture Basket.java moves to a second directory of its package, so\nthat the transcripts still have a likely definition.\n\njust precision, definitions proved (complete): small 40.4 to 47.5 % (26.8\nto 31.5), medium 41.0 to 49.0 % (0), large 18.5 to 22.6 % (13.5 to 16.6);\nno wrong proof, no complete list without a use. just proof-programs: none\nwrong in 1,144 programs with 9,403 proofs.\n\nImpact: more exact; more complete references of methods; references on\ncommon names +5.6 % instructions (jfl-instructions, small).\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-25T01:23:58Z",
          "tree_id": "ee58b7f231c2746c40e6c1cc7f8b566494e48be0",
          "url": "https://github.com/pzmi/jfastlsp/commit/c2ccaf9a3e24e50e41699bb06ca5c71c53b20cee"
        },
        "date": 1798163084619,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7593375891,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit c2ccaf9a3e24; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40338730,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit c2ccaf9a3e24; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 7932373390,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit c2ccaf9a3e24; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 34016826,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit c2ccaf9a3e24; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 674456933,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit c2ccaf9a3e24; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 396399367,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit c2ccaf9a3e24; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 1722888136,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit c2ccaf9a3e24; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1240838093,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit c2ccaf9a3e24; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 117.94921875,
            "range": "± 2.5%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit c2ccaf9a3e24; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 112.8359375,
            "range": "± 0.5%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit c2ccaf9a3e24; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 36.49609375,
            "range": "± 2.1%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit c2ccaf9a3e24"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 28.979166666666668,
            "range": "± 2.7%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit c2ccaf9a3e24"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 23.73203125,
            "range": "± 0.8%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit c2ccaf9a3e24; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 137.5884085,
            "range": "± 0.7%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit c2ccaf9a3e24"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 574.8136529999999,
            "range": "± 1.0%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit c2ccaf9a3e24"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 1.956294,
            "range": "± 0.8%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit c2ccaf9a3e24"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 4.8416179999999995,
            "range": "± 2.1%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit c2ccaf9a3e24"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 2.241031,
            "range": "± 1.5%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit c2ccaf9a3e24"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 5.009239,
            "range": "± 0.5%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit c2ccaf9a3e24"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 510.893496,
            "range": "± 2.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit c2ccaf9a3e24"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 157.21896099999998,
            "range": "± 1.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit c2ccaf9a3e24"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 4.036803,
            "range": "± 11.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit c2ccaf9a3e24"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 50.458591,
            "range": "± 7.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit c2ccaf9a3e24"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 3.152736,
            "range": "± 21.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit c2ccaf9a3e24"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 5.041842,
            "range": "± 13.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit c2ccaf9a3e24"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.5716789999999999,
            "range": "± 5.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit c2ccaf9a3e24"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 0.913654,
            "range": "± 13.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit c2ccaf9a3e24"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 3.824253,
            "range": "± 1.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit c2ccaf9a3e24"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 6.263422,
            "range": "± 16.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit c2ccaf9a3e24"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.74063,
            "range": "± 1.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit c2ccaf9a3e24"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 3.75726,
            "range": "± 1.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit c2ccaf9a3e24"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 1.311157,
            "range": "± 1.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit c2ccaf9a3e24"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.730237,
            "range": "± 15.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit c2ccaf9a3e24"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.51403,
            "range": "± 4.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit c2ccaf9a3e24"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 2.204586,
            "range": "± 2.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit c2ccaf9a3e24"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 12.70028,
            "range": "± 2.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit c2ccaf9a3e24"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "f14cc0c1a03dc95e67b8927f5ea8a676708da600",
          "message": "PREC-04: Prove a test's main types by the source layout\n\nA test that names a type of its package in the module's main sources was left\nlikely: no rule of the language says that `X/src/test/java` is compiled\nagainst `X/src/main/java`, only the build's convention. The question was\nreferred by the owner to the advisor, 2026-12-24; accepted on its\nrecommendation. ADR 0046 (Proposed) records it.\n\nOnly that exact pair, each file in its package's directory, and the qualified\nname declared once in the whole view; a file below `X/src` that is unread or\nunreadable may hold the test's own type of the name, so it refuses too. The\nproof says what it rests on:\n`evidence` and `why` on the hit (protocol 1.6, additive), and `exact by\nstandard source layout` in hover, so that PROJ-02 can check each. It closes\nno hierarchy and makes no list `complete`, which has a reason of its own; a\ndefinition proved so is.\n\nBefore a parse the tables now also say whether the class around may inherit\na type of the name from outside the view, where no such proof can hold.\n\nDefinitions proved: small 47.51 to 47.54 %, medium 49.03 to 52.14 %, large\n22.62 to 22.65 %; uses proved 45.56 to 45.59, 44.77 to 47.48, 19.05 to 19.09 %;\nno wrong proof and no `complete` list without a use. The pins of `just\nprecision small` are what this commit measures, among them two that the\nfirst commit left: common_methods_another_class 60.91 (61.06) and\nlikely_wrong 0.02 (0.01).\n\nImpact: more `exact` in tests; the envelope gains `evidence` and `why`.\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-25T04:42:04Z",
          "tree_id": "2910cd2ee58db2ee78c450be23b671ec4c867bac",
          "url": "https://github.com/pzmi/jfastlsp/commit/f14cc0c1a03dc95e67b8927f5ea8a676708da600"
        },
        "date": 1798174720083,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7593362665,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit f14cc0c1a03d; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40338196,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit f14cc0c1a03d; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 7932844772,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit f14cc0c1a03d; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 34054031,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit f14cc0c1a03d; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 675705678,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit f14cc0c1a03d; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 397630455,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit f14cc0c1a03d; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 1715347937,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit f14cc0c1a03d; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1240899449,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit f14cc0c1a03d; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 119.73828125,
            "range": "± 0.8%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit f14cc0c1a03d; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 119.73828125,
            "range": "± 2.1%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit f14cc0c1a03d; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 30.3046875,
            "range": "± 15.7%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit f14cc0c1a03d"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 26.720052083333332,
            "range": "± 8.5%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit f14cc0c1a03d"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 23.472265625,
            "range": "± 1.7%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit f14cc0c1a03d; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 140.700886,
            "range": "± 1.4%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit f14cc0c1a03d"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 564.949721,
            "range": "± 0.8%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit f14cc0c1a03d"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 1.327378,
            "range": "± 1.4%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit f14cc0c1a03d"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 3.126322,
            "range": "± 2.9%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit f14cc0c1a03d"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 1.588049,
            "range": "± 4.2%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit f14cc0c1a03d"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 3.46924,
            "range": "± 5.0%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit f14cc0c1a03d"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 323.374502,
            "range": "± 4.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit f14cc0c1a03d"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 92.761455,
            "range": "± 5.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit f14cc0c1a03d"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 4.196611,
            "range": "± 23.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit f14cc0c1a03d"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 47.246961,
            "range": "± 5.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit f14cc0c1a03d"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 3.849695,
            "range": "± 21.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit f14cc0c1a03d"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 5.285395,
            "range": "± 10.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit f14cc0c1a03d"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.482577,
            "range": "± 4.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit f14cc0c1a03d"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 0.687076,
            "range": "± 17.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit f14cc0c1a03d"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 2.8476679999999996,
            "range": "± 19.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit f14cc0c1a03d"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 4.578915,
            "range": "± 16.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit f14cc0c1a03d"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.570211,
            "range": "± 8.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit f14cc0c1a03d"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 2.730644,
            "range": "± 18.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit f14cc0c1a03d"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 0.932362,
            "range": "± 3.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit f14cc0c1a03d"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.147804,
            "range": "± 13.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit f14cc0c1a03d"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.287107,
            "range": "± 4.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit f14cc0c1a03d"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 1.273371,
            "range": "± 6.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit f14cc0c1a03d"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 7.915751,
            "range": "± 8.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit f14cc0c1a03d"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "adfaa836a3fd29fa1726336d2c0a11f80af64b1d",
          "message": "LSP-06: Record the owner's five decisions on M1\n\nThe owner took the advised option of decisions 1 to 5 of doc/eval/m1.md\non 2026-12-23. Decision 6 (the fix sent upstream) is open. For 7, the\nfirst field test, run that day at a46a768, found blocking faults: M1 has\nnot passed, and a second, short round follows.\n\n1. ADR 0041 is Accepted: `complete` covers changes made through the\n   view's own paths.\n2. ADR 0043, new and Accepted: `complete` covers the view's files, not\n   code a build would generate, which is named beside the answers it may\n   touch. It records the trap (\"unused, so delete it\") and a guard\n   against it, says that what a processor does inside a view's own file\n   (Lombok) is a use in the view, and replaces that part of ADR 0014.\n   IDX-52 built it.\n3. BENCH-05's cases move from M1's gate to M4's (SEM-07), which now\n   depends on them.\n4. E0 comes after M1. It has never run, so nothing asks for a \"rerun\" of\n   it any more; its three LSP arms move from LSP-06's card to EVAL-04.\n   DEC-02 is a one-page memo after the field test. It no longer waits\n   for E2, E3 and E4, and the cards that were started before it no\n   longer list it as a dependency, which would now be a cycle.\n5. The reference machine is the owner's Mac, idle. The budgets are set\n   again from it at DEC-02, and the cold rows do not hold M1. BENCH-08's\n   `just bench-rows` measures a cold cache and memory there.\n\nWhat is left of ADR 0009's order (product lanes after DEC-02) is for\nDEC-02's own record to supersede; ADR 0043 and DEC-02's card say so.\nm1.md and the kit also say that jfl's own tests ran on a Mac that day,\nand m1.md has the shares of `complete` as measured on 2026-12-25.\n\nImpact: none on the product (decisions, plan, cards and the kit's text).\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-25T08:05:57Z",
          "tree_id": "f5ca803b3e0b6e6c18f04fae80782d1ecd8351f6",
          "url": "https://github.com/pzmi/jfastlsp/commit/adfaa836a3fd29fa1726336d2c0a11f80af64b1d"
        },
        "date": 1798187094402,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7604000788,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit adfaa836a3fd; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40311387,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit adfaa836a3fd; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 8028934111,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit adfaa836a3fd; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 35804894,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit adfaa836a3fd; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 689570381,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit adfaa836a3fd; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 411445233,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit adfaa836a3fd; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 1749171231,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit adfaa836a3fd; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1268256826,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit adfaa836a3fd; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 117.86328125,
            "range": "± 1.4%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit adfaa836a3fd; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 117.86328125,
            "range": "± 1.4%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit adfaa836a3fd; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 32.52734375,
            "range": "± 11.8%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit adfaa836a3fd"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 27.571614583333332,
            "range": "± 3.2%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit adfaa836a3fd"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 23.92734375,
            "range": "± 1.6%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit adfaa836a3fd; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 108.8532855,
            "range": "± 1.1%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit adfaa836a3fd"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 855.8904435,
            "range": "± 2.8%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit adfaa836a3fd"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 1.597948,
            "range": "± 1.4%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit adfaa836a3fd"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 3.765341,
            "range": "± 1.4%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit adfaa836a3fd"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 1.79425,
            "range": "± 2.3%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit adfaa836a3fd"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 3.916073,
            "range": "± 1.3%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit adfaa836a3fd"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 367.351237,
            "range": "± 1.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit adfaa836a3fd"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 110.480047,
            "range": "± 3.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit adfaa836a3fd"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 3.976251,
            "range": "± 29.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit adfaa836a3fd"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 41.573796,
            "range": "± 11.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit adfaa836a3fd"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 3.483715,
            "range": "± 19.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit adfaa836a3fd"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 4.6985719999999995,
            "range": "± 12.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit adfaa836a3fd"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.426214,
            "range": "± 11.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit adfaa836a3fd"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 0.632019,
            "range": "± 11.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit adfaa836a3fd"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 2.914538,
            "range": "± 1.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit adfaa836a3fd"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 4.386783,
            "range": "± 1.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit adfaa836a3fd"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.584366,
            "range": "± 2.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit adfaa836a3fd"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 2.877645,
            "range": "± 1.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit adfaa836a3fd"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 0.999483,
            "range": "± 0.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit adfaa836a3fd"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.260664,
            "range": "± 14.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit adfaa836a3fd"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.3969430000000001,
            "range": "± 6.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit adfaa836a3fd"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 1.700964,
            "range": "± 3.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit adfaa836a3fd"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 9.759634,
            "range": "± 1.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit adfaa836a3fd"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "68dfafc8180fd1c8598f9722cd9c98bf200eb080",
          "message": "IDX-63: Decide what ignore files hide by the tree alone\n\nOne tree could give two listings. A walk holds the rules of at most\n512 KiB of ignore files, and counted what every thread held at that\nmoment: the directory it had just left, and directories beside. Past\nthe bound, a file with room in one walk had none in the next, and what\nit hides was listed and indexed, or not. It showed as a test that\nfailed 45 of 1,000 runs. The listing held too much, never too little,\nso no `complete` was wrong, and the corpus's longest ignore file is\n2.2 KiB.\n\nNow a directory's own rules and those above it have to fit, which the\ntree alone decides. A thread lets go of its last directory's rules\nbefore it reads the next one's. If other threads still leave no room,\none thread makes the listing again, once: it holds nothing but what has\nto fit. Only a tree with more than 512 KiB of ignore files can need it,\nand it costs one more listing. The bound on memory stays.\n\nThe old test expects one file more. Of its four nested files of 200 KiB\nthe third makes 600 KiB with the two above it, and does not fit. The\nfourth does not either: the 400 KiB above still count, since a directory\nbeside the third may need them. Before, it fitted when nothing happened\nto hold them any more. A short fifth file, which fits, is new there.\n\nImpact: none where ignore files are of any usual size; past 512 KiB of\nthem, the same listing every time, for a second walk when threads crowd\neach other out.\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-25T08:40:24Z",
          "tree_id": "c9c393243e763c59453110b4e85f7664d2556101",
          "url": "https://github.com/pzmi/jfastlsp/commit/68dfafc8180fd1c8598f9722cd9c98bf200eb080"
        },
        "date": 1798189093067,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7603942185,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 68dfafc8180f; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40402386,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 68dfafc8180f; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 8029413181,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 68dfafc8180f; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 35799504,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 68dfafc8180f; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 689506840,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 68dfafc8180f; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 411412727,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 68dfafc8180f; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 1748991480,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 68dfafc8180f; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1268116938,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 68dfafc8180f; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 116.5625,
            "range": "± 0.3%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 68dfafc8180f; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 116.5625,
            "range": "± 0.3%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 68dfafc8180f; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 33.1484375,
            "range": "± 5.0%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 68dfafc8180f"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 28.158854166666668,
            "range": "± 1.9%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 68dfafc8180f"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 24.429296875,
            "range": "± 2.3%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 68dfafc8180f; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 121.232447,
            "range": "± 3.3%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 68dfafc8180f"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 888.5073965000001,
            "range": "± 0.4%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 68dfafc8180f"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 1.891313,
            "range": "± 4.2%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 68dfafc8180f"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 4.450751,
            "range": "± 2.2%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 68dfafc8180f"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 2.144884,
            "range": "± 3.3%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 68dfafc8180f"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 4.545395,
            "range": "± 3.6%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 68dfafc8180f"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 481.899479,
            "range": "± 5.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 68dfafc8180f"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 144.27188099999998,
            "range": "± 2.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 68dfafc8180f"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 4.121723,
            "range": "± 12.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 68dfafc8180f"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 46.450154,
            "range": "± 22.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 68dfafc8180f"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 3.030679,
            "range": "± 31.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 68dfafc8180f"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 5.242839,
            "range": "± 22.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 68dfafc8180f"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.536418,
            "range": "± 3.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 68dfafc8180f"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 0.936659,
            "range": "± 15.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 68dfafc8180f"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 3.469944,
            "range": "± 1.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 68dfafc8180f"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 5.739596,
            "range": "± 8.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 68dfafc8180f"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.7080040000000001,
            "range": "± 1.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 68dfafc8180f"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 3.499276,
            "range": "± 0.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 68dfafc8180f"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 1.202142,
            "range": "± 1.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 68dfafc8180f"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.571983,
            "range": "± 1.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 68dfafc8180f"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.483076,
            "range": "± 2.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 68dfafc8180f"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 1.997257,
            "range": "± 5.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 68dfafc8180f"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 11.526587,
            "range": "± 5.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 68dfafc8180f"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "4769abae56e6d077aaa313c5c252e818f4be6f12",
          "message": "IDX-58: Withhold for the view's types Lombok names\n\n@Slf4j makes Lombok write org.slf4j.LoggerFactory.getLogger(...) into\na class, and no file of the view shows it. In a view that declares\nthat type itself, references to it and to its members came back\ncomplete with no use, which is wrong.\n\nLOMBOK_FEATURES gains the qualified names each feature's code writes,\nand one list for what any feature may write. When the view declares\nsuch a type, the type, those nested in it and their members count as\nused by generated code. A Kotlin or Groovy file that may declare it is\nfollowed. The names were compared with what Lombok 1.18.38 writes.\n\nA type that a lombok.config names itself (addNullAnnotations with\nCUSTOM:) stays a known wrong complete, now on its own card, IDX-64.\n\nImpact: complete in a view that declares a library Lombok calls; no\nchange elsewhere.\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-25T09:55:11Z",
          "tree_id": "06cab11d2fc5e3d70c859220e3cf6fa1a4a81b9f",
          "url": "https://github.com/pzmi/jfastlsp/commit/4769abae56e6d077aaa313c5c252e818f4be6f12"
        },
        "date": 1798193545148,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7604000747,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 4769abae56e6; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40403624,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 4769abae56e6; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 8030460053,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 4769abae56e6; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 35852868,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 4769abae56e6; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 689486825,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 4769abae56e6; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 411421646,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 4769abae56e6; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 1748961731,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 4769abae56e6; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1268097441,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 4769abae56e6; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 119.203125,
            "range": "± 0.6%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 4769abae56e6; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 119.203125,
            "range": "± 0.6%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 4769abae56e6; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 32.3828125,
            "range": "± 3.7%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 4769abae56e6"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 26.328125,
            "range": "± 3.5%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 4769abae56e6"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 23.285546875,
            "range": "± 2.2%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 4769abae56e6; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 151.032826,
            "range": "± 1.0%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 4769abae56e6"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 1040.5200934999998,
            "range": "± 1.0%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 4769abae56e6"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 1.78196,
            "range": "± 6.5%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 4769abae56e6"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 4.292467,
            "range": "± 5.6%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 4769abae56e6"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 2.0198080000000003,
            "range": "± 8.2%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 4769abae56e6"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 4.356146,
            "range": "± 6.4%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 4769abae56e6"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 413.478127,
            "range": "± 1.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 4769abae56e6"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 122.641618,
            "range": "± 1.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 4769abae56e6"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 4.687087,
            "range": "± 21.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 4769abae56e6"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 53.737502,
            "range": "± 7.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 4769abae56e6"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 3.912477,
            "range": "± 18.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 4769abae56e6"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 5.574363,
            "range": "± 15.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 4769abae56e6"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.601042,
            "range": "± 1.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 4769abae56e6"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 0.7805989999999999,
            "range": "± 4.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 4769abae56e6"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 3.3868639999999997,
            "range": "± 4.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 4769abae56e6"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 5.456019,
            "range": "± 10.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 4769abae56e6"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.681872,
            "range": "± 1.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 4769abae56e6"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 3.2135800000000003,
            "range": "± 11.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 4769abae56e6"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 1.079893,
            "range": "± 0.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 4769abae56e6"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.487067,
            "range": "± 13.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 4769abae56e6"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.425512,
            "range": "± 2.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 4769abae56e6"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 1.876174,
            "range": "± 6.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 4769abae56e6"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 10.88787,
            "range": "± 4.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 4769abae56e6"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "84277792bc60bfe17effa7c3148d6607ea50ce9a",
          "message": "PREC-04: Ask unread and other files what a type name is\n\nWhat a type's name means was taken from the files that the tables hold.\nA second type of the same qualified name may be in a file they do not\nhold, and a build may compile against that one. Wrong answers of three\nkinds came of it.\n\nA wrong `exact`: an import's proof is now refused when a Java file\nwithout a summary is named `T.java` for the imported top-level type\n`T`, which javac asks of a public type's file, or when a file of\nanother language is seen to declare `T` in the package. An import of\nthe file's own package, which may name a type that is not public, is\nrefused by any Java file without a summary.\n\nA wrong `complete`: `class Sub extends Base implements Quiet` with an\nempty Java `p.Quiet` and a Kotlin `p.Quiet : Runnable` in another\nsource set. The JDK may call `Base.run`, and its references said they\nwere complete. The same held for a static import of a nested type and\nfor a supertype of `Base` itself.\n\nBoth, from a parameter's type: `accept(Date)` in main and in a test\nbelow it are two methods when the tests have a `q.Date` of their own in\nKotlin or Groovy, which beats `import java.util.*`. They were taken for\none. Two files of one directory are compiled together and ask nothing.\n\nBoth languages' cases were compiled (Kotlin 2.0.21, Groovy 3.0.24) and\nrun; Scala's rest on its rules.\n\nThe names kept of a file of another language now say which of them it\nmay declare, a class named by `JvmName` too, and its package, so that a\nuse of a name counts for nothing.\n\nImpact: fewer wrong `exact` and `complete`; no protocol change; the\nnames of other languages' files are read again (their version is 7).\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-25T11:31:15Z",
          "tree_id": "8f7affa64d0791493da70df00e83cf6277764871",
          "url": "https://github.com/pzmi/jfastlsp/commit/84277792bc60bfe17effa7c3148d6607ea50ce9a"
        },
        "date": 1798199445349,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7604020048,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 84277792bc60; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40408908,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 84277792bc60; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 8032239587,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 84277792bc60; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 35889853,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 84277792bc60; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 703444293,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 84277792bc60; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 413076456,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 84277792bc60; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 1771108525,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 84277792bc60; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1268313601,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 84277792bc60; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 117.421875,
            "range": "± 0.6%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 84277792bc60; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 117.421875,
            "range": "± 0.6%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 84277792bc60; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 30.26953125,
            "range": "± 13.4%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 84277792bc60"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 25.489583333333332,
            "range": "± 5.5%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 84277792bc60"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 22.983203125,
            "range": "± 2.3%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 84277792bc60; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 185.654319,
            "range": "± 0.6%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 84277792bc60"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 1254.0204015,
            "range": "± 0.4%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 84277792bc60"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 2.139496,
            "range": "± 0.4%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 84277792bc60"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 5.193045000000001,
            "range": "± 1.1%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 84277792bc60"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 2.662977,
            "range": "± 0.6%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 84277792bc60"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 5.628327,
            "range": "± 1.0%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 84277792bc60"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 518.517609,
            "range": "± 0.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 84277792bc60"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 155.23057,
            "range": "± 1.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 84277792bc60"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 4.968389,
            "range": "± 17.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 84277792bc60"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 62.869497,
            "range": "± 5.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 84277792bc60"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 5.045871,
            "range": "± 22.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 84277792bc60"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 6.579337,
            "range": "± 14.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 84277792bc60"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.757127,
            "range": "± 1.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 84277792bc60"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 1.021363,
            "range": "± 1.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 84277792bc60"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 3.836059,
            "range": "± 2.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 84277792bc60"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 6.043012,
            "range": "± 18.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 84277792bc60"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.855064,
            "range": "± 0.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 84277792bc60"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 3.66309,
            "range": "± 1.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 84277792bc60"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 1.418579,
            "range": "± 0.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 84277792bc60"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.696377,
            "range": "± 6.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 84277792bc60"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.5445270000000001,
            "range": "± 2.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 84277792bc60"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 2.270177,
            "range": "± 2.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 84277792bc60"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 13.099415,
            "range": "± 1.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 84277792bc60"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "01d024ab30ad36f0add50d96a28481517197bd64",
          "message": "DEC-06: Put libraries and generated code before the CLI\n\nThe owner decided on 2026-12-24 that library and generated-code support\ncomes ahead of the command-line tool. ADR 0047 records it and supersedes\nitem 2 of ADR 0044. The milestones keep their names, so M3 now comes\nbefore M2, and the CLI waits for M3's gate, PROJ-05, now a checkpoint.\n\nThe order inside M3 follows a measurement with a prototype of the rules\nagainst javac, its libraries on the classpath. After PREC-06, in per\ncent of the uses proved: Lombok's members 53 to 77 on fineract; the JDK\n32 to 38 on elasticsearch; third-party JARs 38 to 75 there and about 2\nor less on small and medium. They are upper bounds, and lane PROJ says why.\n\n- PROJ-06 (Lombok's members, in two steps) is the first card of M3. It\n  needs IDX-58 and PREC-03 only, both landed, so it may start before\n  the rest of lane PREC.\n- PROJ-01 and PROJ-03 depended on M2's gate, which neither needs. The\n  opt-in's flag on `jfl sync` does need the CLI, so until then the\n  opt-in is an entry in the user's own configuration, never a file of\n  the repository. Its words say that it runs the build's own code.\n- Other new cards: PROJ-07 (`java.*` supertypes, names as a union over\n  releases), PROJ-08 (JARs, only with the project model) and PROJ-09\n  (generated sources on disk, never a proof).\n- PREC-09 waits until after the CLI: it orders and explains, and proves\n  no use more. The lane's last measurement moves to PREC-08.\n- PREC-02's last box: the job's first run on main was green in 3 min\n  17 s.\n\nImpact: none on the product (decisions, plan and cards).\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-25T12:43:54Z",
          "tree_id": "e10e7f6f7624f003b54a665fcc8f79240cd991d5",
          "url": "https://github.com/pzmi/jfastlsp/commit/01d024ab30ad36f0add50d96a28481517197bd64"
        },
        "date": 1798203676060,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7604012647,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 01d024ab30ad; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40461623,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 01d024ab30ad; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 8032440851,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 01d024ab30ad; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 35876160,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 01d024ab30ad; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 703938312,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 01d024ab30ad; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 413537413,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 01d024ab30ad; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 1771939136,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 01d024ab30ad; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1268127374,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 01d024ab30ad; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 116.73828125,
            "range": "± 0.6%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 01d024ab30ad; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 116.73828125,
            "range": "± 0.6%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 01d024ab30ad; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 36.09375,
            "range": "± 3.1%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 01d024ab30ad"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 28.928385416666668,
            "range": "± 2.6%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 01d024ab30ad"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 24.45078125,
            "range": "± 2.1%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 01d024ab30ad; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 138.8703615,
            "range": "± 4.0%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 01d024ab30ad"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 927.7771215,
            "range": "± 4.7%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 01d024ab30ad"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 1.328281,
            "range": "± 0.8%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 01d024ab30ad"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 3.063147,
            "range": "± 2.7%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 01d024ab30ad"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 1.818,
            "range": "± 11.6%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 01d024ab30ad"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 3.702839,
            "range": "± 10.6%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 01d024ab30ad"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 317.230093,
            "range": "± 1.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 01d024ab30ad"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 91.075748,
            "range": "± 3.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 01d024ab30ad"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 3.922698,
            "range": "± 19.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 01d024ab30ad"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 46.652697,
            "range": "± 6.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 01d024ab30ad"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 3.076186,
            "range": "± 44.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 01d024ab30ad"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 4.33925,
            "range": "± 31.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 01d024ab30ad"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.47133,
            "range": "± 2.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 01d024ab30ad"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 0.625713,
            "range": "± 10.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 01d024ab30ad"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 2.911767,
            "range": "± 5.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 01d024ab30ad"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 5.077763,
            "range": "± 11.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 01d024ab30ad"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.561637,
            "range": "± 3.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 01d024ab30ad"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 2.691015,
            "range": "± 7.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 01d024ab30ad"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 0.957152,
            "range": "± 1.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 01d024ab30ad"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.457847,
            "range": "± 3.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 01d024ab30ad"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.293783,
            "range": "± 4.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 01d024ab30ad"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 1.343064,
            "range": "± 6.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 01d024ab30ad"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 7.62327,
            "range": "± 43.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 01d024ab30ad"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "474b7b4d46fe41ec6e35a5585a9567fe3139dafa",
          "message": "IDX-66: Count files that have Groovy proxy an object\n\nA method can run with neither its name nor its type written when\nGroovy's library puts an interface on an object. jfl knew four words\nfor it, and looked for them in Groovy files only. Groovy has more names\nthat do the same (`ProxyGeneratorAdapter`, `Traits.getAsType`, a\ngenerator's methods called on an instance from elsewhere), and Java and\nKotlin can call them too, `DefaultGroovyMethods.asType` included. Each\nwas run on Groovy 3.0.24 and 5.0.0. Such a method's references were\nsaid to be complete, and were not.\n\nSeven names now count in a file of any language, for `private` methods\ntoo: the proxy calls those. `asType` is a common name, so outside Groovy\nit counts only beside `groovy`, or by a class below one of the two that\nhave it.\n\nAsking every Java file costs `name_tables` instructions. A second walk\nover each file's annotations, whose answer the first one already had, is\ngone, which pays for most of it: 35.85 to 36.09 million on small.\n\nNo file of the corpora has one of these names, so no share of\n`complete` moves on small, medium or large.\n\nImpact: fewer wrong `complete`; no protocol change; the names of other\nlanguages' files are read again once.\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-25T13:20:45Z",
          "tree_id": "14ba4c7e90b63a19c3e67b9a524c0609b465e2a0",
          "url": "https://github.com/pzmi/jfastlsp/commit/474b7b4d46fe41ec6e35a5585a9567fe3139dafa"
        },
        "date": 1798205887762,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7603962037,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 474b7b4d46fe; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40472285,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 474b7b4d46fe; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 8033592041,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 474b7b4d46fe; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 36100081,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 474b7b4d46fe; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 703978492,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 474b7b4d46fe; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 413571808,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 474b7b4d46fe; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 1772162104,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 474b7b4d46fe; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1268107878,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 474b7b4d46fe; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 117.4140625,
            "range": "± 1.1%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 474b7b4d46fe; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 117.4140625,
            "range": "± 1.1%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 474b7b4d46fe; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 32.0546875,
            "range": "± 3.7%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 474b7b4d46fe"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 27.145833333333332,
            "range": "± 5.6%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 474b7b4d46fe"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 23.2859375,
            "range": "± 1.3%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 474b7b4d46fe; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 142.5087675,
            "range": "± 0.8%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 474b7b4d46fe"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 1149.5000105,
            "range": "± 2.1%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 474b7b4d46fe"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 2.132424,
            "range": "± 0.5%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 474b7b4d46fe"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 5.0821879999999995,
            "range": "± 1.3%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 474b7b4d46fe"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 2.7791460000000003,
            "range": "± 2.0%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 474b7b4d46fe"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 5.69972,
            "range": "± 1.6%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 474b7b4d46fe"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 516.229999,
            "range": "± 0.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 474b7b4d46fe"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 159.054471,
            "range": "± 0.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 474b7b4d46fe"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 4.714873,
            "range": "± 12.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 474b7b4d46fe"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 52.57227099999999,
            "range": "± 4.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 474b7b4d46fe"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 3.426392,
            "range": "± 17.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 474b7b4d46fe"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 5.403035,
            "range": "± 4.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 474b7b4d46fe"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.601858,
            "range": "± 2.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 474b7b4d46fe"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 0.908495,
            "range": "± 12.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 474b7b4d46fe"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 3.889425,
            "range": "± 3.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 474b7b4d46fe"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 6.146001,
            "range": "± 17.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 474b7b4d46fe"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.767601,
            "range": "± 1.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 474b7b4d46fe"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 3.818639,
            "range": "± 3.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 474b7b4d46fe"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 1.318145,
            "range": "± 1.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 474b7b4d46fe"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.699463,
            "range": "± 4.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 474b7b4d46fe"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.538412,
            "range": "± 2.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 474b7b4d46fe"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 2.254791,
            "range": "± 3.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 474b7b4d46fe"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 12.718695,
            "range": "± 3.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 474b7b4d46fe"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "a3e6a894d3156d46fd6759737b26aa55193e2f0f",
          "message": "PROJ-06: Take the plan review's findings into the card\n\nThe review compiled and ran programs against the plan of step 1 and found\na wrong proof in it: @Builder, @SuperBuilder and @FieldNameConstants write\nfields into a nested type of the source that has no annotation itself. So\na feature that is not listed makes every type nested in its type not known\ntoo, at any depth.\n\n- @Helper refuses the whole file, as @ExtensionMethod does.\n- lombok.config is read by IDX-68's reader, above the worktree too.\n- The question of a getter's calls as possible references of its field is\n  written down, to be decided before step 2.\n\nImpact: none; docs only.\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-25T15:29:48Z",
          "tree_id": "cbc97046f28febaceba1b35b6798deb1806638a5",
          "url": "https://github.com/pzmi/jfastlsp/commit/a3e6a894d3156d46fd6759737b26aa55193e2f0f"
        },
        "date": 1798213786827,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7604000668,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit a3e6a894d315; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40785286,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit a3e6a894d315; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 8033792089,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit a3e6a894d315; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 36669348,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit a3e6a894d315; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 704271335,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit a3e6a894d315; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 413838386,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit a3e6a894d315; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 1772861971,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit a3e6a894d315; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1268111647,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit a3e6a894d315; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 118.984375,
            "range": "± 1.0%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit a3e6a894d315; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 118.984375,
            "range": "± 1.0%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit a3e6a894d315; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 35.28515625,
            "range": "± 12.8%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit a3e6a894d315"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 28.319010416666668,
            "range": "± 3.5%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit a3e6a894d315"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 24.38125,
            "range": "± 1.1%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit a3e6a894d315; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 106.246194,
            "range": "± 2.4%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit a3e6a894d315"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 820.6207115,
            "range": "± 1.1%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit a3e6a894d315"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 1.996484,
            "range": "± 2.6%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit a3e6a894d315"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 4.231587,
            "range": "± 2.0%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit a3e6a894d315"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 2.427995,
            "range": "± 0.6%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit a3e6a894d315"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 4.607166,
            "range": "± 0.8%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit a3e6a894d315"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 370.09558,
            "range": "± 1.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit a3e6a894d315"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 111.373489,
            "range": "± 2.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit a3e6a894d315"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 4.283301,
            "range": "± 38.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit a3e6a894d315"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 38.945585,
            "range": "± 8.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit a3e6a894d315"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 3.214715,
            "range": "± 78.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit a3e6a894d315"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 4.918198,
            "range": "± 52.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit a3e6a894d315"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.441278,
            "range": "± 7.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit a3e6a894d315"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 0.669223,
            "range": "± 7.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit a3e6a894d315"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 2.8910020000000003,
            "range": "± 0.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit a3e6a894d315"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 4.440418,
            "range": "± 17.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit a3e6a894d315"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.5971029999999999,
            "range": "± 1.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit a3e6a894d315"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 2.860548,
            "range": "± 1.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit a3e6a894d315"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 0.9884,
            "range": "± 0.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit a3e6a894d315"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.226441,
            "range": "± 16.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit a3e6a894d315"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.396972,
            "range": "± 7.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit a3e6a894d315"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 1.6665530000000002,
            "range": "± 1.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit a3e6a894d315"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 9.786288,
            "range": "± 5.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit a3e6a894d315"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "2893415f9c1f2805267252d918ff37804b670a50",
          "message": "IDX-62: Read no word in a Groovy comment as a use\n\nA Groovy file with the word `as` anywhere may put an interface on an\nobject, so it withheld `complete` from every method it can see, and a\ntransform's word from every field too. One test resource with \"picked\nup as the default\" in a comment cost medium, without its AspectJ files,\nevery method.\n\nA word in a comment of a Groovy file no longer counts. The comments are\ntold by a small lexer that is certain up to its first doubt; every word\nafter a doubt counts, and so does one in a string. Each doubt has the\ntext that Groovy reads otherwise.\n\nOn medium without its AspectJ files, of 400 references each: methods\nfrom 0 to 258 `complete`, fields from 336 to 348. Small and large do not\nmove. Against the lexers of Groovy 3.0.24 and 5.0.0, on 721 files and\n7.2 million generated texts, no comment is found that is none.\n\n`just precision small` could not see this, since small has no such\nfile. So the `precision` job now holds the same copy of medium to pins\nof its own, with no second build of the bench.\n\nImpact: more `complete` for methods beside Groovy files; the names of\nother languages' files are read again once; a new step in `bench.yml`.\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-25T16:03:11Z",
          "tree_id": "f44ed95e3b185d0d46a71107d4adf1bc71ef32bb",
          "url": "https://github.com/pzmi/jfastlsp/commit/2893415f9c1f2805267252d918ff37804b670a50"
        },
        "date": 1798215688384,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7603947257,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2893415f9c1f; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40823832,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2893415f9c1f; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 8033139888,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2893415f9c1f; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 36704338,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2893415f9c1f; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 704181667,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2893415f9c1f; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 413775445,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2893415f9c1f; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 1772569094,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2893415f9c1f; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1272323520,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2893415f9c1f; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 115.83203125,
            "range": "± 2.3%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 2893415f9c1f; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 115.83203125,
            "range": "± 2.3%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 2893415f9c1f; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 31.19140625,
            "range": "± 7.0%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 2893415f9c1f"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 27.86328125,
            "range": "± 3.5%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 2893415f9c1f"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 23.38515625,
            "range": "± 1.9%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 2893415f9c1f; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 147.1348665,
            "range": "± 0.8%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 2893415f9c1f"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 1185.778676,
            "range": "± 1.1%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 2893415f9c1f"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 2.6547989999999997,
            "range": "± 1.7%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 2893415f9c1f"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 5.652044999999999,
            "range": "± 1.0%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 2893415f9c1f"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 3.343488,
            "range": "± 0.9%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 2893415f9c1f"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 6.286459000000001,
            "range": "± 0.8%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 2893415f9c1f"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 519.846118,
            "range": "± 0.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2893415f9c1f"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 159.876126,
            "range": "± 0.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2893415f9c1f"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 4.63471,
            "range": "± 26.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2893415f9c1f"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 52.915654,
            "range": "± 8.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2893415f9c1f"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 3.238282,
            "range": "± 30.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2893415f9c1f"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 5.760329,
            "range": "± 11.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2893415f9c1f"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.628915,
            "range": "± 3.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2893415f9c1f"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 1.07585,
            "range": "± 12.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2893415f9c1f"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 4.126569,
            "range": "± 1.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2893415f9c1f"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 6.214563999999999,
            "range": "± 3.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2893415f9c1f"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.784181,
            "range": "± 1.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2893415f9c1f"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 3.989697000000001,
            "range": "± 0.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2893415f9c1f"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 1.3220619999999998,
            "range": "± 0.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2893415f9c1f"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.661666,
            "range": "± 7.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2893415f9c1f"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.525123,
            "range": "± 3.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2893415f9c1f"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 2.267285,
            "range": "± 0.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2893415f9c1f"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 12.777979,
            "range": "± 1.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 2893415f9c1f"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "4e7276e5498f80eba58ff160790af8ea95162ab1",
          "message": "FND-20: Refuse to judge a tree the program was not built from\n\nCargo names a workspace crate the same in every worktree and calls it\nfresh by the times of its sources. So of two worktrees that share a\ntarget directory, one may be handed the program the other built. A gate\nfailed so on files of a worktree that was gone, and a comparison of two\nbenches ran one build twice.\n\nThe tests that judge the repository, and jfl-composition's benches, now\ncompare the checkout they are started in with the one compiled into\nthem, and refuse, naming both. The start directory was taken over the\nruntime CARGO_MANIFEST_DIR that the card named: it also catches a\nprogram started by its path, and needs no new grant.\n\nIt cannot see another library linked in from the other tree. One target\ndirectory per worktree stays the rule.\n\nImpact: none on the product; tests, benches and docs.\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-25T16:53:38Z",
          "tree_id": "a6e9ff3735864df134fe25be522bc49320fffafe",
          "url": "https://github.com/pzmi/jfastlsp/commit/4e7276e5498f80eba58ff160790af8ea95162ab1"
        },
        "date": 1798218671636,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7603979960,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 4e7276e5498f; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40840243,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 4e7276e5498f; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 8033073454,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 4e7276e5498f; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 36698851,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 4e7276e5498f; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 704171715,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 4e7276e5498f; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 413791471,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 4e7276e5498f; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 1772770851,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 4e7276e5498f; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1272256590,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 4e7276e5498f; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 118.46484375,
            "range": "± 0.4%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 4e7276e5498f; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 118.46484375,
            "range": "± 0.4%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 4e7276e5498f; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 26.671875,
            "range": "± 4.3%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 4e7276e5498f"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 26.27734375,
            "range": "± 3.7%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 4e7276e5498f"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 23.263671875,
            "range": "± 1.4%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 4e7276e5498f; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 182.4422505,
            "range": "± 3.1%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 4e7276e5498f"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 1224.602822,
            "range": "± 1.0%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 4e7276e5498f"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 2.694162,
            "range": "± 2.8%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 4e7276e5498f"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 5.795426,
            "range": "± 5.2%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 4e7276e5498f"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 3.102745,
            "range": "± 7.0%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 4e7276e5498f"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 6.112385,
            "range": "± 5.3%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 4e7276e5498f"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 558.401826,
            "range": "± 3.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 4e7276e5498f"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 172.466085,
            "range": "± 1.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 4e7276e5498f"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 4.2178629999999995,
            "range": "± 31.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 4e7276e5498f"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 65.07350000000001,
            "range": "± 5.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 4e7276e5498f"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 5.339601999999999,
            "range": "± 18.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 4e7276e5498f"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 6.60367,
            "range": "± 15.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 4e7276e5498f"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.767461,
            "range": "± 2.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 4e7276e5498f"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 1.046812,
            "range": "± 2.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 4e7276e5498f"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 3.983477,
            "range": "± 3.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 4e7276e5498f"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 6.280588,
            "range": "± 18.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 4e7276e5498f"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.882705,
            "range": "± 1.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 4e7276e5498f"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 3.83027,
            "range": "± 3.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 4e7276e5498f"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 1.357331,
            "range": "± 0.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 4e7276e5498f"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.852734,
            "range": "± 7.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 4e7276e5498f"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.548542,
            "range": "± 2.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 4e7276e5498f"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 2.222022,
            "range": "± 2.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 4e7276e5498f"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 13.405793,
            "range": "± 1.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 4e7276e5498f"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "d95e2a1cc527f968b2b1443f3752caef955f351a",
          "message": "PROJ-06: Hold the answers to javac with Lombok\n\n`just precision lombok` has javac run Lombok's own processor over 2,942\nfiles of fineract. What it added is what javac holds after the processor\nand the parser had not read, so jfl's table of features has no part in\nit. An `exact` at a use of such a member is a wrong proof. A call that\nLombok sends elsewhere is held against what is called then, and an\n`exact` at a name that it took away is wrong.\n\njavac then reads the files again without the processor. A use that is\nbound to a written member only because Lombok ran, or to another one had\nit not, is no evidence either way, so an `exact` there is wrong whichever\nof the two it names. Where that reading lacks a generated member's type\nit judges nothing. A pick among overloads is excused only where the type\nthat is selected from has the first reading's method too;\ntools/javac-bindings/lombok has a case of each kind.\n\nWhat javac judges by half, or not at all for want of a library, is\ncounted, and a proof there that is new since the pins is printed to be\nread. lombok.known tells which are new, by hashes that name no place of\nthe corpus. A `complete` definition has to list the declaration that\njavac binds, on small as well.\n\nThe pins are of the product before the rule of PROJ-06: 19.5 % of the\ndefinitions proved, none wrong, no false `complete`, 39 proofs judged\nwith Lombok only and 21 where javac cannot bind the name, all read. No\nfigure of small moved, though a method without parameters now stands for\na field in a record alone.\n\nLombok's JAR (MIT, 1.18.38) is fetched by its checksum and never\ncommitted. CI keeps it in a cache, and a refused download is tried\nagain. The gate's pin gains scripts/test-lombok-fetch.sh. New in CI:\nactions/cache 6.1.0, pinned by its commit.\n\nImpact: CI, one more step in the `precision` job, and a cache of 2 MB.\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-25T17:50:50Z",
          "tree_id": "27361e15ac5fb5218ef1f55ab69f7f1f14c714f8",
          "url": "https://github.com/pzmi/jfastlsp/commit/d95e2a1cc527f968b2b1443f3752caef955f351a"
        },
        "date": 1798222058535,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7603989588,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d95e2a1cc527; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40840495,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d95e2a1cc527; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 8033275291,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d95e2a1cc527; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 36681706,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d95e2a1cc527; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 704156653,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d95e2a1cc527; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 413769217,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d95e2a1cc527; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 1772735665,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d95e2a1cc527; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1272289081,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d95e2a1cc527; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 119.76171875,
            "range": "± 0.5%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit d95e2a1cc527; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 119.76171875,
            "range": "± 0.5%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit d95e2a1cc527; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 32.19140625,
            "range": "± 11.6%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit d95e2a1cc527"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 24.776041666666668,
            "range": "± 8.8%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit d95e2a1cc527"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 23.425,
            "range": "± 2.5%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit d95e2a1cc527; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 150.259071,
            "range": "± 0.8%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit d95e2a1cc527"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 1058.5782224999998,
            "range": "± 0.9%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit d95e2a1cc527"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 2.269583,
            "range": "± 13.9%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit d95e2a1cc527"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 4.911416,
            "range": "± 18.9%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit d95e2a1cc527"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 2.761122,
            "range": "± 16.7%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit d95e2a1cc527"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 5.458439,
            "range": "± 11.7%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit d95e2a1cc527"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 414.89166,
            "range": "± 1.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d95e2a1cc527"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 125.251919,
            "range": "± 2.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d95e2a1cc527"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 4.200416000000001,
            "range": "± 18.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d95e2a1cc527"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 50.970626,
            "range": "± 7.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d95e2a1cc527"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 3.2662910000000003,
            "range": "± 16.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d95e2a1cc527"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 5.107457,
            "range": "± 11.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d95e2a1cc527"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.6007229999999999,
            "range": "± 1.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d95e2a1cc527"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 0.7795719999999999,
            "range": "± 1.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d95e2a1cc527"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 3.044828,
            "range": "± 6.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d95e2a1cc527"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 6.190074,
            "range": "± 8.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d95e2a1cc527"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.6895570000000001,
            "range": "± 1.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d95e2a1cc527"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 2.869715,
            "range": "± 9.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d95e2a1cc527"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 1.12412,
            "range": "± 0.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d95e2a1cc527"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.403139,
            "range": "± 13.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d95e2a1cc527"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.424899,
            "range": "± 2.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d95e2a1cc527"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 1.752804,
            "range": "± 3.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d95e2a1cc527"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 10.411296,
            "range": "± 2.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d95e2a1cc527"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "24a3b02e1064ac9f084ad3bb4ebac3377559bf96",
          "message": "LSP-22: Refuse \"no implementations\" that Kotlin contradicts\n\nAn agent reads `[]` as \"there is none\". A list of implementations was\nsent empty although a Kotlin or Groovy class extends the type, and\nnothing said so: LSP-19's table held that hover does, but hover counts\nreferences. A Kotlin class below a Java subtype never writes the type's\nname, so those counts are rightly complete and say nothing of subtypes.\n\nAn empty list is now `RequestFailed` when such a file is seen to extend\nthe type or one below it. \"Seen\" is read back from the name to the word\nthat declares the type, and for a method the file must override one of\nits name too; the doubts that withhold `complete` (a function\nthat returns the type, an aspect) are no reason to refuse.\n\nOf every type and method with an empty list, small refuses none of\n15,325 and medium 13 of 80,310, each read by hand: 11 are right, 2 are\nwrong (an interface declared in Java and in Kotlin under one name).\nInstructions on small against 4e7276e: `open` +0.24 %, `name_tables`\n+0.01 %, no other above that.\n\nA local class spelled with Unicode escapes is said by a message. The\nplugin's skill says which subtypes no list has, what an empty search\nmeans and what an outline leaves out.\n\nNo new dependency. Gate: `just check`.\n\nImpact: LSP `textDocument/implementation`; no protocol change; the names\nof other languages' files are read again once.\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-25T18:54:16Z",
          "tree_id": "cb9fd3a3542a0e71024f2c503d26fd786f06c0cd",
          "url": "https://github.com/pzmi/jfastlsp/commit/24a3b02e1064ac9f084ad3bb4ebac3377559bf96"
        },
        "date": 1798225832740,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7604016182,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 24a3b02e1064; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40834947,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 24a3b02e1064; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 8052627233,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 24a3b02e1064; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 36674420,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 24a3b02e1064; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 703979810,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 24a3b02e1064; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 413554278,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 24a3b02e1064; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 1772608863,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 24a3b02e1064; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1268200710,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 24a3b02e1064; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 119.5,
            "range": "± 1.4%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 24a3b02e1064; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 118.55078125,
            "range": "± 3.8%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 24a3b02e1064; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 33.62109375,
            "range": "± 11.2%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 24a3b02e1064"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 28.162760416666668,
            "range": "± 4.3%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 24a3b02e1064"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 23.166796875,
            "range": "± 1.4%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 24a3b02e1064; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 157.605853,
            "range": "± 1.5%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 24a3b02e1064"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 1086.2065225,
            "range": "± 1.4%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 24a3b02e1064"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 2.1876759999999997,
            "range": "± 5.8%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 24a3b02e1064"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 4.61373,
            "range": "± 6.6%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 24a3b02e1064"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 2.573991,
            "range": "± 7.2%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 24a3b02e1064"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 5.070316,
            "range": "± 6.3%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 24a3b02e1064"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 406.91747,
            "range": "± 2.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 24a3b02e1064"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 121.687181,
            "range": "± 0.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 24a3b02e1064"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 4.303563,
            "range": "± 16.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 24a3b02e1064"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 52.112152,
            "range": "± 7.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 24a3b02e1064"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 3.333885,
            "range": "± 15.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 24a3b02e1064"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 5.582066,
            "range": "± 38.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 24a3b02e1064"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.613012,
            "range": "± 0.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 24a3b02e1064"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 0.872502,
            "range": "± 3.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 24a3b02e1064"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 3.037018,
            "range": "± 2.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 24a3b02e1064"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 4.882604,
            "range": "± 18.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 24a3b02e1064"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.690168,
            "range": "± 0.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 24a3b02e1064"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 2.900683,
            "range": "± 1.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 24a3b02e1064"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 1.11669,
            "range": "± 0.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 24a3b02e1064"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.4018590000000002,
            "range": "± 2.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 24a3b02e1064"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.428054,
            "range": "± 2.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 24a3b02e1064"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 1.806888,
            "range": "± 3.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 24a3b02e1064"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 10.130337,
            "range": "± 2.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 24a3b02e1064"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "b3378dc20440beb97fe6790035dbb09c11b592fd",
          "message": "FND-21: Make the version of a kept record a card's id\n\nTwo branches raised `NAMES_VERSION` to the same number. Git merges such\nlines without a conflict, by merge, rebase and cherry-pick alike, and\ntwo readings of the same bytes would have shared one key.\n\nThe version is now the id of the card that last changed the record,\n`RaisedBy::card(\"LSP-22\")`: two branches always conflict on that line,\nand their builds share no entry before it is resolved. The inputs of a\nkey have the type, so a new reader cannot bring a number, and an id of\nanother shape does not compile. It holds the names, the summaries, the\nencodings of the keys and the store's format.\n\nThe protocol and the schema are compared as numbers and stay so. A test\nholds that each one's documented history ends in the version and its\ncard, which conflicts the same way.\n\nNo new dependency. Gate: `just check`.\n\nImpact: every daemon indexes its worktrees once more, since all keys and\nthe store's marker change. No protocol change.\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-25T20:22:21Z",
          "tree_id": "fb60815f895dc56415f33bf11fee19f222ea5375",
          "url": "https://github.com/pzmi/jfastlsp/commit/b3378dc20440beb97fe6790035dbb09c11b592fd"
        },
        "date": 1798231306323,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7603974640,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit b3378dc20440; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40831922,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit b3378dc20440; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 8053294385,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit b3378dc20440; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 36026974,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit b3378dc20440; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 690754122,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit b3378dc20440; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 400376135,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit b3378dc20440; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 1757687356,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit b3378dc20440; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1238025578,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit b3378dc20440; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 121.48046875,
            "range": "± 1.1%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit b3378dc20440; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 121.48046875,
            "range": "± 1.1%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit b3378dc20440; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 30.734375,
            "range": "± 8.3%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit b3378dc20440"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 27.845052083333332,
            "range": "± 2.7%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit b3378dc20440"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 23.094140625,
            "range": "± 4.2%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit b3378dc20440; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 147.160556,
            "range": "± 1.1%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit b3378dc20440"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 991.7926305,
            "range": "± 0.3%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit b3378dc20440"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 1.680329,
            "range": "± 0.9%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit b3378dc20440"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 4.000775,
            "range": "± 1.2%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit b3378dc20440"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 2.077259,
            "range": "± 1.4%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit b3378dc20440"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 4.38074,
            "range": "± 0.4%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit b3378dc20440"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 405.138983,
            "range": "± 0.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit b3378dc20440"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 120.435358,
            "range": "± 1.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit b3378dc20440"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 3.953525,
            "range": "± 8.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit b3378dc20440"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 48.900806,
            "range": "± 4.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit b3378dc20440"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 3.343513,
            "range": "± 21.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit b3378dc20440"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 4.659652,
            "range": "± 10.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit b3378dc20440"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.60892,
            "range": "± 1.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit b3378dc20440"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 0.860942,
            "range": "± 6.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit b3378dc20440"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 2.923218,
            "range": "± 1.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit b3378dc20440"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 4.534523,
            "range": "± 3.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit b3378dc20440"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.678926,
            "range": "± 0.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit b3378dc20440"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 2.8126409999999997,
            "range": "± 1.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit b3378dc20440"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 1.105852,
            "range": "± 0.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit b3378dc20440"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.431433,
            "range": "± 16.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit b3378dc20440"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.411212,
            "range": "± 3.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit b3378dc20440"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 1.777577,
            "range": "± 5.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit b3378dc20440"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 10.200467,
            "range": "± 1.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit b3378dc20440"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "dd219b97b4d430aebda6253532a93cc15d32c28e",
          "message": "PROJ-06: Ask what Lombok may add by type\n\nOne import from Lombok ended every proof that met a type of the file.\nNow a lookup asks whether Lombok may have put a member of that name and\nkind into that type: a logger the field `log` or what a lombok.config\nnames, a constructor annotation a constructor, with staticName any\nmethod. Any other feature makes its type and what is nested in it not\nknown. One that changes calls, one that cannot be placed and one spelled\nwith a Unicode escape make the whole file not known.\n\nIt is the most that may be there, so it holds whether Lombok runs or\nnot.\n\nOn fineract, held to javac with Lombok and without it at every use: the\ndefinitions proved go from 19.49 to 22.67 %, the uses that references\nprove from 19.08 to 22.18, no proof wrong and no `complete` false. The\npins move with them. 39 proofs are new that javac judges by half or not\nat all; all were read and are right.\n\nIDX-70's card gains what IDX-68's second review found: a link whose name\ndiffers in case never settles.\n\nImpact: more `exact` in files that use Lombok; no protocol change.\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-25T20:52:56Z",
          "tree_id": "12dd998a8ce3a09c110a744e84ea64e714505e6b",
          "url": "https://github.com/pzmi/jfastlsp/commit/dd219b97b4d430aebda6253532a93cc15d32c28e"
        },
        "date": 1798233167719,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7603982960,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit dd219b97b4d4; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40832776,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit dd219b97b4d4; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 8053627931,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit dd219b97b4d4; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 36204566,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit dd219b97b4d4; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 690532619,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit dd219b97b4d4; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 400156186,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit dd219b97b4d4; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 1757377171,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit dd219b97b4d4; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1238019987,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit dd219b97b4d4; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 121.859375,
            "range": "± 2.9%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit dd219b97b4d4; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 121.859375,
            "range": "± 4.7%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit dd219b97b4d4; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 29.88671875,
            "range": "± 18.8%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit dd219b97b4d4"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 28.7890625,
            "range": "± 11.7%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit dd219b97b4d4"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 23.84765625,
            "range": "± 3.1%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit dd219b97b4d4; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 155.3117685,
            "range": "± 3.5%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit dd219b97b4d4"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 1087.2104945,
            "range": "± 3.0%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit dd219b97b4d4"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 1.772419,
            "range": "± 5.5%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit dd219b97b4d4"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 4.100464,
            "range": "± 3.4%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit dd219b97b4d4"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 2.197889,
            "range": "± 4.3%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit dd219b97b4d4"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 4.630274999999999,
            "range": "± 2.6%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit dd219b97b4d4"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 409.141299,
            "range": "± 1.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit dd219b97b4d4"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 120.955165,
            "range": "± 1.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit dd219b97b4d4"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 4.251341,
            "range": "± 25.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit dd219b97b4d4"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 52.208898,
            "range": "± 3.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit dd219b97b4d4"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 3.322233,
            "range": "± 16.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit dd219b97b4d4"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 5.194775,
            "range": "± 26.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit dd219b97b4d4"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.606463,
            "range": "± 1.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit dd219b97b4d4"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 0.7931849999999999,
            "range": "± 18.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit dd219b97b4d4"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 3.030323,
            "range": "± 6.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit dd219b97b4d4"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 6.27371,
            "range": "± 17.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit dd219b97b4d4"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.688577,
            "range": "± 1.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit dd219b97b4d4"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 2.964666,
            "range": "± 6.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit dd219b97b4d4"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 1.1061249999999998,
            "range": "± 1.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit dd219b97b4d4"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.422702,
            "range": "± 16.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit dd219b97b4d4"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.423788,
            "range": "± 3.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit dd219b97b4d4"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 1.741633,
            "range": "± 4.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit dd219b97b4d4"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 10.098254,
            "range": "± 2.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit dd219b97b4d4"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "b41813301d3559b6636af5bf4318f65810eef4b1",
          "message": "IDX-72: Ask imports once of a file with a processor\n\nA generation's first query on the lombok corpus spent 310 of its 410\nmillion instructions on what each file says of annotation processors.\nThe profile shows that most of it was `passes_on`: for every annotation\nit cut the last segment out of every import, 460,000 times, though no\nimport, package or annotation of the file was of a package that passes\none on. Now it asks that once a file. Three smaller costs of the kind\ngo too, and every file is spared a search of its sites for an\nannotation when its package is no processor's.\n\n`name_tables` goes from 409.7 to 256.7 million instructions on lombok\n(-37 %) and from 36.21 to 36.03 on small. The other operations stay\nas they were.\n\nNo answer moves. Every fact of all 52,258 Java files of small, medium,\nlombok and large is the same with the old code and the new, and so is\neach figure of `just precision` on small and lombok. The new cases pass\non the old code too.\n\nThe card's first idea for this part, one walk of a file's distinct\nstrings before `generator` runs, made small dearer (41.16 million) and\nis taken out again; the card says why.\n\nImpact: speed of the first query after a change; no answer.\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-25T23:59:40Z",
          "tree_id": "aabb68aaa7a2328116990fcaba128bd906f898d3",
          "url": "https://github.com/pzmi/jfastlsp/commit/b41813301d3559b6636af5bf4318f65810eef4b1"
        },
        "date": 1798244504822,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7603998374,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit b41813301d35; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40824344,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit b41813301d35; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 8053418388,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit b41813301d35; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 36054038,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit b41813301d35; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 690570201,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit b41813301d35; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 400170980,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit b41813301d35; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 1757476595,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit b41813301d35; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1238054298,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit b41813301d35; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 121.27734375,
            "range": "± 0.9%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit b41813301d35; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 121.27734375,
            "range": "± 0.9%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit b41813301d35; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 33.74609375,
            "range": "± 10.9%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit b41813301d35"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 28.4921875,
            "range": "± 5.1%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit b41813301d35"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 24.3484375,
            "range": "± 3.8%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit b41813301d35; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 175.8191785,
            "range": "± 1.4%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit b41813301d35"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 1153.181276,
            "range": "± 2.0%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit b41813301d35"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 2.11492,
            "range": "± 0.8%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit b41813301d35"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 4.98355,
            "range": "± 0.8%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit b41813301d35"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 2.5531949999999997,
            "range": "± 1.7%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit b41813301d35"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 5.372240000000001,
            "range": "± 1.3%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit b41813301d35"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 557.644266,
            "range": "± 1.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit b41813301d35"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 169.747106,
            "range": "± 0.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit b41813301d35"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 5.452854,
            "range": "± 21.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit b41813301d35"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 62.138761,
            "range": "± 5.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit b41813301d35"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 5.81304,
            "range": "± 28.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit b41813301d35"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 7.880399999999999,
            "range": "± 22.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit b41813301d35"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.798899,
            "range": "± 1.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit b41813301d35"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 1.059026,
            "range": "± 16.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit b41813301d35"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 3.750107,
            "range": "± 2.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit b41813301d35"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 6.011295,
            "range": "± 7.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit b41813301d35"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.8879549999999999,
            "range": "± 0.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit b41813301d35"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 3.663706,
            "range": "± 3.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit b41813301d35"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 1.348964,
            "range": "± 0.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit b41813301d35"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.680496,
            "range": "± 14.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit b41813301d35"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.553753,
            "range": "± 2.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit b41813301d35"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 2.260924,
            "range": "± 4.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit b41813301d35"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 13.468123,
            "range": "± 2.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit b41813301d35"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "2327ba65788797497c525d3b1a0f189cdd3211a9",
          "message": "PREC-10: Let one unread file no longer stop every import's proof\n\nA Groovy file that the reader does not understand is taken to declare\nevery type, so no import of the view is proved beside it. On fineract\nthat was one file under `buildSrc` with `\\\\p{Lu}` in a string: 0 % of the\nnames in imports were proved, and nothing showed it.\n\n- `seen_to_declare` asks only the files that can see the one that\n  imports, as `seeing` does for `complete`: Gradle puts `buildSrc`'s\n  classes on the build scripts' class path alone. The sources of an\n  included build still count for every file.\n- A backslash before a letter or `_` hides no name in Groovy and\n  BeanShell, tried with 3.0.24 and 2.0b6 of the installed Gradle. Groovy\n  2.5, 4 and 5 were not tried with a verified release. `\\u`, an octal\n  digit and a line's end stay as they were, and so does every other\n  language.\n- `just precision` pins the share proved of names in imports by itself.\n- With the import proved, `A.B.C` of a class that Lombok adds to was\n  answered with `B` for `C`. The rest of the name is now followed.\n\nOn lombok: names in imports proved 0 to 89.7 %, definitions 22.7 to\n45.8 %, references 22.2 to 44.2 %; no wrong proof and no false `complete`\nthere, on small or on medium, whose figures did not move.\n\nNo new dependency. Gate: `just check`.\n\nImpact: more `exact`; no protocol change; the names of other languages'\nfiles are read again once; `imports_proved` is a new pinned figure.\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-26T02:35:15Z",
          "tree_id": "a891974fa82d8bbdc727929dc523759abf389bfa",
          "url": "https://github.com/pzmi/jfastlsp/commit/2327ba65788797497c525d3b1a0f189cdd3211a9"
        },
        "date": 1798253851721,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7603941996,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 2327ba657887; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40824145,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 2327ba657887; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 8053284001,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 2327ba657887; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 36063787,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 2327ba657887; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 690540355,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 2327ba657887; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 400875830,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 2327ba657887; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 1758448351,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 2327ba657887; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1238009659,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 2327ba657887; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 118.21484375,
            "range": "± 3.8%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 2327ba657887; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 118.21484375,
            "range": "± 3.8%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 2327ba657887; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 30.37109375,
            "range": "± 10.7%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 2327ba657887"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 25.442708333333332,
            "range": "± 3.3%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 2327ba657887"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 23.176171875,
            "range": "± 2.8%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 2327ba657887; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 155.092434,
            "range": "± 0.4%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 2327ba657887"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 1053.953552,
            "range": "± 0.8%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 2327ba657887"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 1.6024889999999998,
            "range": "± 5.3%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 2327ba657887"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 3.791221,
            "range": "± 6.4%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 2327ba657887"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 2.0412730000000003,
            "range": "± 6.5%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 2327ba657887"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 4.319441,
            "range": "± 5.7%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit 2327ba657887"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 339.416287,
            "range": "± 2.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 2327ba657887"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 100.920428,
            "range": "± 3.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 2327ba657887"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 3.449764,
            "range": "± 35.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 2327ba657887"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 53.170726,
            "range": "± 6.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 2327ba657887"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 4.20769,
            "range": "± 26.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 2327ba657887"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 5.3147649999999995,
            "range": "± 17.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 2327ba657887"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.529929,
            "range": "± 3.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 2327ba657887"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 0.698053,
            "range": "± 7.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 2327ba657887"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 2.841078,
            "range": "± 9.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 2327ba657887"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 4.553827,
            "range": "± 23.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 2327ba657887"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.631333,
            "range": "± 1.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 2327ba657887"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 2.707546,
            "range": "± 10.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 2327ba657887"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 0.99485,
            "range": "± 1.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 2327ba657887"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.220862,
            "range": "± 14.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 2327ba657887"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.32186600000000004,
            "range": "± 2.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 2327ba657887"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 1.495219,
            "range": "± 5.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 2327ba657887"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 8.690755,
            "range": "± 5.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit 2327ba657887"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "2828be4086137b6e69a471ef107160c36238f16b",
          "message": "PREC-11: Keep an `int...` that an `int[]` overrides\n\n`J.m(int[])` overrides `I.m(int...)`, but `m(1)` is still a call of `I.m`:\nonly that one takes arguments one by one (JLS 8.4.2, 15.12.2.4). The walk\nof the members left `I.m` out as overridden, and by the number of arguments\nalone `J.m` fits, so it was answered `exact` and complete: a wrong proof,\nfound by the review of PREC-11. Static methods had it too.\n\nThe walk now keeps both, so a call of one argument is not proved, and one\nof none or of several is proved to be `I.m`. The other way round, an\n`int...` that overrides an `int[]` takes all that it took, and stays proved.\nImplementations and lent methods ask what runs, and there it does override.\n\nImpact: no `exact` for such a call of one argument, also where it passes an\narray and the answer was right.\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-26T04:21:15Z",
          "tree_id": "36ec2989e3ff6145492e6946a7883871ac348d79",
          "url": "https://github.com/pzmi/jfastlsp/commit/2828be4086137b6e69a471ef107160c36238f16b"
        },
        "date": 1798260085007,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7604000510,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 2828be408613; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40834129,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 2828be408613; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 8053307570,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 2828be408613; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 36034400,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 2828be408613; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 690535078,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 2828be408613; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 400904304,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 2828be408613; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 1758102427,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 2828be408613; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1237982201,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 2828be408613; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 119.2421875,
            "range": "± 0.5%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 2828be408613; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 118.5,
            "range": "± 2.7%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 2828be408613; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 32.4609375,
            "range": "± 5.4%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 2828be408613"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 27.4921875,
            "range": "± 4.2%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 2828be408613"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 24.214453125,
            "range": "± 3.1%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 2828be408613; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 152.990547,
            "range": "± 1.8%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 2828be408613"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 1029.475861,
            "range": "± 0.2%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 2828be408613"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 1.725397,
            "range": "± 0.8%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 2828be408613"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 4.099493,
            "range": "± 1.0%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 2828be408613"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 2.097769,
            "range": "± 0.9%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 2828be408613"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 4.48932,
            "range": "± 1.1%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 2828be408613"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 417.186539,
            "range": "± 1.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 2828be408613"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 124.446358,
            "range": "± 1.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 2828be408613"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 4.270741,
            "range": "± 15.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 2828be408613"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 52.332398000000005,
            "range": "± 6.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 2828be408613"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 3.835584,
            "range": "± 26.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 2828be408613"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 5.705746,
            "range": "± 14.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 2828be408613"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.6014269999999999,
            "range": "± 1.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 2828be408613"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 0.809231,
            "range": "± 11.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 2828be408613"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 3.012403,
            "range": "± 0.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 2828be408613"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 4.946991000000001,
            "range": "± 5.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 2828be408613"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.684853,
            "range": "± 0.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 2828be408613"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 2.899183,
            "range": "± 0.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 2828be408613"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 1.088311,
            "range": "± 0.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 2828be408613"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.33897,
            "range": "± 2.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 2828be408613"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.408636,
            "range": "± 3.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 2828be408613"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 1.820857,
            "range": "± 7.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 2828be408613"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 10.451565,
            "range": "± 2.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 2828be408613"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "71cfc49b2e1fcccb02413884d81887928a019fd7",
          "message": "PREC-11: Parse no file for a name a field may hide\n\nA name before a dot is no type where a type around may inherit a field of the\nname from outside the view, or a static import may name one. That was refused\nonly after the parse, and before it only the top-level type was asked, not the\ntypes in it. Both are asked of the tables first now.\n\nNo answer changes: definition and hover at 1,050 random places of small are\nthe same to the last field. A parse is spared at 4 of 415 places, and the\nbench's 50 places need 16 files where the rules needed 17.\n\nWith this the card is done, and its pins move for all of it. `just\nprecision`, before and after the card, definitions proved: small 47.5 to\n53.2 %, medium 52.1 to 59.9 %, lombok 45.8 to 53.6 %; no wrong proof and no\nfalse `complete`. `just bench jfl-instructions small`: `definition` +3.3 %,\n`hover` +0.6 %, `references` -7.9 %. The bench page also has the cold\nfigures: its five rounds over the same places measure repeats.\n\nImpact: fewer parses for definitions and hovers; the answers stay.\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-26T06:24:00Z",
          "tree_id": "18a943b365e6ad3f7c8af2851e5e032a7cb7f201",
          "url": "https://github.com/pzmi/jfastlsp/commit/71cfc49b2e1fcccb02413884d81887928a019fd7"
        },
        "date": 1798267323335,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7603995874,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 71cfc49b2e1f; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40824278,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 71cfc49b2e1f; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 8053217584,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 71cfc49b2e1f; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 35955489,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 71cfc49b2e1f; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 713043234,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 71cfc49b2e1f; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 403300454,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 71cfc49b2e1f; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 1619593659,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 71cfc49b2e1f; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1238021723,
            "unit": "instructions",
            "extra": "1 run; INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 71cfc49b2e1f; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 118.78515625,
            "range": "± 1.7%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 71cfc49b2e1f; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 112.32421875,
            "range": "± 1.9%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 71cfc49b2e1f; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 38.46484375,
            "range": "± 4.8%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 71cfc49b2e1f"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 31.74609375,
            "range": "± 2.3%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 71cfc49b2e1f"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 25.137109375,
            "range": "± 0.3%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 71cfc49b2e1f; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 120.801269,
            "range": "± 1.1%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 71cfc49b2e1f"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 865.502279,
            "range": "± 1.2%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 71cfc49b2e1f"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 1.834522,
            "range": "± 0.7%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 71cfc49b2e1f"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 4.1341470000000005,
            "range": "± 1.2%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 71cfc49b2e1f"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 2.232552,
            "range": "± 3.0%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 71cfc49b2e1f"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 4.634436,
            "range": "± 0.6%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); INTEL(R) XEON(R) PLATINUM 8573C; spring-framework@4cb62d893e09; commit 71cfc49b2e1f"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 433.443305,
            "range": "± 3.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 71cfc49b2e1f"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 131.450064,
            "range": "± 4.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 71cfc49b2e1f"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 3.81081,
            "range": "± 13.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 71cfc49b2e1f"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 45.21548,
            "range": "± 10.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 71cfc49b2e1f"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 3.454201,
            "range": "± 43.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 71cfc49b2e1f"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 5.1691009999999995,
            "range": "± 30.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 71cfc49b2e1f"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.533496,
            "range": "± 2.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 71cfc49b2e1f"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 0.87256,
            "range": "± 17.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 71cfc49b2e1f"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 3.099268,
            "range": "± 0.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 71cfc49b2e1f"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 3.826179,
            "range": "± 0.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 71cfc49b2e1f"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.673662,
            "range": "± 0.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 71cfc49b2e1f"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 3.136513,
            "range": "± 0.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 71cfc49b2e1f"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 1.122863,
            "range": "± 0.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 71cfc49b2e1f"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.385162,
            "range": "± 5.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 71cfc49b2e1f"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.45529,
            "range": "± 4.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 71cfc49b2e1f"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 1.841718,
            "range": "± 6.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 71cfc49b2e1f"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 10.31207,
            "range": "± 4.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); INTEL(R) XEON(R) PLATINUM 8573C; junit-framework@e5198f9b098c; commit 71cfc49b2e1f"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "b078228307545ac5d4e7984200ce879fa8c57810",
          "message": "IDX-74: Find `X.Y::new` among a constructor's references\n\nThe grammar reads `X.Y` before `::new` as a field of `X`, and the index\ntook no type's name from one. The place was in no answer for the\nconstructor `Y(...)`, which said `complete` all the same: 1,351 places\nof the bench corpus, 1,346 of them in elasticsearch.\n\nA new fixture has every way to have a constructor run, and the javac\nrecordings now also say where one runs without a name bound to it. An\nenum constant and an unwritten `super()` have no place in an answer: it\nsays that it is not complete, and the tests now hold it to that.\n\nA query alone can change what is stored of the same bytes. A test pins\na digest of the queries, so that such a change asks for a raise of\nSUMMARISER_VERSION.\n\nImpact: fewer wrong `complete`; `definition` at such a place names the\nconstructor; every worktree's sources are read once more\n(SUMMARISER_VERSION is IDX-74); no protocol change.\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-26T07:44:07Z",
          "tree_id": "78319154060c2d05baa6ad32985bcd9cba189487",
          "url": "https://github.com/pzmi/jfastlsp/commit/b078228307545ac5d4e7984200ce879fa8c57810"
        },
        "date": 1798272295497,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7646581865,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit b07822830754; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40826127,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit b07822830754; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 8095882307,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit b07822830754; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 35949690,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit b07822830754; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 713133243,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit b07822830754; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 403388783,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit b07822830754; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 1619763068,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit b07822830754; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1238145125,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit b07822830754; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 118.453125,
            "range": "± 0.4%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit b07822830754; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 118.453125,
            "range": "± 0.4%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit b07822830754; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 33.4375,
            "range": "± 10.1%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit b07822830754"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 26.76953125,
            "range": "± 5.1%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit b07822830754"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 23.3171875,
            "range": "± 3.0%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit b07822830754; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 174.5750605,
            "range": "± 1.3%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit b07822830754"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 1153.745501,
            "range": "± 0.3%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit b07822830754"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 2.088719,
            "range": "± 0.9%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit b07822830754"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 4.982801,
            "range": "± 1.2%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit b07822830754"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 2.5454369999999997,
            "range": "± 1.2%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit b07822830754"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 5.396217,
            "range": "± 3.7%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit b07822830754"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 555.260831,
            "range": "± 1.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit b07822830754"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 170.3934,
            "range": "± 4.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit b07822830754"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 5.419529,
            "range": "± 11.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit b07822830754"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 59.010733,
            "range": "± 4.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit b07822830754"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 3.868028,
            "range": "± 11.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit b07822830754"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 6.398193,
            "range": "± 18.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit b07822830754"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.786561,
            "range": "± 1.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit b07822830754"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 1.009633,
            "range": "± 20.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit b07822830754"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 3.484814,
            "range": "± 1.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit b07822830754"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 4.343693,
            "range": "± 0.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit b07822830754"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.858109,
            "range": "± 0.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit b07822830754"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 3.538553,
            "range": "± 0.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit b07822830754"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 1.320761,
            "range": "± 0.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit b07822830754"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.5922690000000002,
            "range": "± 12.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit b07822830754"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.5415660000000001,
            "range": "± 2.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit b07822830754"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 2.213104,
            "range": "± 4.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit b07822830754"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 13.048776,
            "range": "± 3.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit b07822830754"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "ded4ba16070aff74ce30dbda4fe61bade6df997c",
          "message": "FND-22: Keep the field-test kit safe beside a new worktree\n\n`git worktree add` creates `commondir` and then writes it. In between,\nwhatever reads the list of worktrees dies with \"failed to read ...\ncommondir\", another add or remove too. The kit's self-test polled the\nlist in that moment and failed now and then.\n\nThe kit had the same fault, and a worse one: stopped while Git added its\nworktree, it killed Git, which can leave the empty file for good, and\nthen no worktree can be listed, added or removed. It now asks again on\nthat message, stops Git with SIGTERM and waits for its cleanup,\nholds a signal back until there is a process to stop, says so when it\ncannot read the list at the end, and leaves out a worktree that is still\nbeing added.\n\nEach case is forced by a test; eight planted faults are caught.\n\nImpact: the field-test kit only.\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-26T12:52:54Z",
          "tree_id": "420979b4d1df792f91d66109a0f0e4226b1113ad",
          "url": "https://github.com/pzmi/jfastlsp/commit/ded4ba16070aff74ce30dbda4fe61bade6df997c"
        },
        "date": 1798291261806,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7646996405,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit ded4ba16070a; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40835858,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit ded4ba16070a; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 8096539215,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit ded4ba16070a; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 35940169,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit ded4ba16070a; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 713099007,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit ded4ba16070a; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 403319603,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit ded4ba16070a; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 1605705782,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit ded4ba16070a; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1238124773,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit ded4ba16070a; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 118.1171875,
            "range": "± 3.0%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit ded4ba16070a; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 118.1171875,
            "range": "± 3.0%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit ded4ba16070a; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 37.890625,
            "range": "± 4.9%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit ded4ba16070a"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 28.395833333333332,
            "range": "± 7.4%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit ded4ba16070a"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 24.73203125,
            "range": "± 2.2%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit ded4ba16070a; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 147.47952750000002,
            "range": "± 3.8%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit ded4ba16070a"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 945.9530945,
            "range": "± 5.4%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit ded4ba16070a"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 1.408252,
            "range": "± 2.0%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit ded4ba16070a"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 3.227063,
            "range": "± 1.8%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit ded4ba16070a"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 1.772972,
            "range": "± 4.6%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit ded4ba16070a"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 3.681849,
            "range": "± 2.6%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit ded4ba16070a"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 331.541068,
            "range": "± 2.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit ded4ba16070a"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 95.020863,
            "range": "± 3.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit ded4ba16070a"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 4.130553,
            "range": "± 36.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit ded4ba16070a"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 53.263319,
            "range": "± 8.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit ded4ba16070a"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 3.642438,
            "range": "± 20.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit ded4ba16070a"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 5.226204,
            "range": "± 20.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit ded4ba16070a"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.513484,
            "range": "± 4.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit ded4ba16070a"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 0.678522,
            "range": "± 16.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit ded4ba16070a"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 2.304902,
            "range": "± 4.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit ded4ba16070a"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 3.4549559999999997,
            "range": "± 15.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit ded4ba16070a"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.576138,
            "range": "± 4.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit ded4ba16070a"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 2.5388960000000003,
            "range": "± 14.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit ded4ba16070a"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 0.948268,
            "range": "± 2.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit ded4ba16070a"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.133608,
            "range": "± 4.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit ded4ba16070a"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.290678,
            "range": "± 1.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit ded4ba16070a"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 1.271556,
            "range": "± 4.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit ded4ba16070a"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 7.574604000000001,
            "range": "± 4.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit ded4ba16070a"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "2c4870f174eeba2608aec58040064cfd479511fa",
          "message": "PREC-05: Prove members behind a local or a parameter\n\n`x.f()` and `x.y` were never proved: the text says no more of `x` than\nits name. The tree that a query parses has the variable whose scope\nholds the use, and the type written for it. That type is proved as any\nname of one is, and the member is looked up in it. Fields, `new` and\ncasts follow in two more landings.\n\nRefused: `var` and Lombok's `val`, arrays, a type variable, a local\ntype, several caught types, and a type whose parents leave the view.\n\n`provable`, the filter before a parse, is now told the target, so a\nquery for references parses a file for such a use only where the\nwritten type may have it.\n\nIn a lambda, a `switch` and an initializer (PREC-06) a variable is read\nthe same way, a lambda's parameter where its type is written.\n\nDefinitions proved: small 56.5 to 59.1 %, medium 63.2 to 68.8 %, lombok\n58.1 to 60.2 %; no wrong proof. Instructions on small: `references`\n+0.9 %, the others within 0.2 %. A place asked for the first time costs\n6.6 % more on average, for the files parsed that were not before.\n\nThe pins of `just precision` move with it. The 29 new proofs on lombok\nthat javac cannot judge were read, and each is right. The differential\nof references now counts the recording's `run` lines, so one that finds\nno place or constructor fails. PREC-13 is a new card.\n\nThree LSP transcripts and three daemon tests asked at a call that is now\nproved. They expect the proof, and each has a call beside it that is\nstill not proved.\n\nImpact: more `exact`; no protocol change.\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-26T14:05:35Z",
          "tree_id": "b06f81187e42982c69e48d9333753a2aec134824",
          "url": "https://github.com/pzmi/jfastlsp/commit/2c4870f174eeba2608aec58040064cfd479511fa"
        },
        "date": 1798295290935,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7647173576,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 2c4870f174ee; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40804611,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 2c4870f174ee; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 8096580858,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 2c4870f174ee; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 35949222,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 2c4870f174ee; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 713794661,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 2c4870f174ee; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 403998182,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 2c4870f174ee; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 1619786052,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 2c4870f174ee; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1238010019,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 2c4870f174ee; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 118.49609375,
            "range": "± 1.0%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 2c4870f174ee; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 118.49609375,
            "range": "± 1.0%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 2c4870f174ee; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 35.40625,
            "range": "± 14.3%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 2c4870f174ee"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 28.286458333333332,
            "range": "± 2.3%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 2c4870f174ee"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 24.7484375,
            "range": "± 0.8%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 2c4870f174ee; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 110.332712,
            "range": "± 3.3%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 2c4870f174ee"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 872.4176385000001,
            "range": "± 5.8%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 2c4870f174ee"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 1.5747300000000002,
            "range": "± 1.6%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 2c4870f174ee"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 3.754455,
            "range": "± 0.4%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 2c4870f174ee"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 1.95818,
            "range": "± 2.3%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 2c4870f174ee"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 4.259663000000001,
            "range": "± 1.9%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 2c4870f174ee"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 369.486248,
            "range": "± 1.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 2c4870f174ee"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 112.448397,
            "range": "± 3.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 2c4870f174ee"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 3.248661,
            "range": "± 55.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 2c4870f174ee"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 40.008478,
            "range": "± 6.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 2c4870f174ee"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 3.002498,
            "range": "± 17.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 2c4870f174ee"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 4.671125,
            "range": "± 25.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 2c4870f174ee"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.468489,
            "range": "± 10.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 2c4870f174ee"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 0.724087,
            "range": "± 6.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 2c4870f174ee"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 2.7638010000000004,
            "range": "± 1.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 2c4870f174ee"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 3.577081,
            "range": "± 1.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 2c4870f174ee"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.575639,
            "range": "± 2.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 2c4870f174ee"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 2.903242,
            "range": "± 1.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 2c4870f174ee"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 0.978413,
            "range": "± 1.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 2c4870f174ee"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.232345,
            "range": "± 5.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 2c4870f174ee"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.371422,
            "range": "± 8.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 2c4870f174ee"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 1.6863169999999998,
            "range": "± 5.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 2c4870f174ee"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 9.84743,
            "range": "± 2.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 2c4870f174ee"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "e5b0817ec3e013f5c50ba362d69ebbb36ba39063",
          "message": "PREC-05: Prove members behind a field\n\n`x.f()` and `this.x.f()` were not proved where `x` is a field, though\nits declaration writes its type. The field is proved as a bare name is,\nin this file or another, its type is read from the summary's signature\nand proved where the field is declared, since the name may mean another\ntype where it is used. After `this` a variable of the name is not asked.\n\nRefused: `val`, arrays, a type variable, an enum constant, a field that\nLombok may make lazy, and one that a parent outside the view may have.\n\nA type variable behind an annotation (`<@N T>`) was not seen: the clause\nwas read by the annotation's name, so a field `T x` would have taken a\nclass `T`. The clause is now read past annotations, and one that cannot\nbe followed counts as declaring the name.\n\nThe filter before a parse asks the tables for the field, so a use behind\nan inherited one is proved among the references too.\n\nDefinitions proved: small 59.1 to 59.9 %, medium 68.8 to 71.0 %, lombok\n60.2 to 63.0 %; no wrong proof. Instructions on small: `references`\n+1.0 %, the others within 0.4 %. A place asked for the first time costs\n6.4 % more for `definition` and 7.7 % for `hover` than before PREC-06.\n\nThe pins of `just precision` move with it. Of the 701 new proofs on\nlombok that javac alone cannot judge, a script that shares no code with\nthe product confirmed 688 and the other 13 were read; all are right.\n\nThree goldens of the gate of M1 prove more, and one that asked at an\nunproved call behind a field now names its method.\n\nImpact: more `exact`; no protocol change.\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-28T08:23:00Z",
          "tree_id": "98f90e8de2ca3842fcc143d994a268cae277bf94",
          "url": "https://github.com/pzmi/jfastlsp/commit/e5b0817ec3e013f5c50ba362d69ebbb36ba39063"
        },
        "date": 1798447316583,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7647034386,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit e5b0817ec3e0; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40843434,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit e5b0817ec3e0; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 8096615597,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit e5b0817ec3e0; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 35959957,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit e5b0817ec3e0; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 714677428,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit e5b0817ec3e0; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 404931499,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit e5b0817ec3e0; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 1636509878,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit e5b0817ec3e0; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1238144992,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit e5b0817ec3e0; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 117.83203125,
            "range": "± 1.3%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit e5b0817ec3e0; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 117.83203125,
            "range": "± 1.3%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit e5b0817ec3e0; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 38.24609375,
            "range": "± 5.4%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit e5b0817ec3e0"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 29.541666666666668,
            "range": "± 4.7%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit e5b0817ec3e0"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 24.55234375,
            "range": "± 0.9%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit e5b0817ec3e0; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 146.8442505,
            "range": "± 3.1%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit e5b0817ec3e0"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 993.81693,
            "range": "± 0.7%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit e5b0817ec3e0"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 1.624941,
            "range": "± 4.1%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit e5b0817ec3e0"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 3.473986,
            "range": "± 5.3%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit e5b0817ec3e0"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 2.058746,
            "range": "± 3.3%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit e5b0817ec3e0"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 4.114497,
            "range": "± 0.9%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); AMD EPYC 9V45 96-Core Processor; spring-framework@4cb62d893e09; commit e5b0817ec3e0"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 326.298315,
            "range": "± 4.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit e5b0817ec3e0"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 96.014192,
            "range": "± 2.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit e5b0817ec3e0"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 3.800984,
            "range": "± 27.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit e5b0817ec3e0"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 48.452317,
            "range": "± 5.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit e5b0817ec3e0"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 4.035858,
            "range": "± 8.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit e5b0817ec3e0"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 5.087415,
            "range": "± 8.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit e5b0817ec3e0"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.5022880000000001,
            "range": "± 2.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit e5b0817ec3e0"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 0.6588040000000001,
            "range": "± 16.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit e5b0817ec3e0"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 2.742818,
            "range": "± 20.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit e5b0817ec3e0"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 3.91097,
            "range": "± 9.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit e5b0817ec3e0"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.591933,
            "range": "± 6.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit e5b0817ec3e0"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 3.077403,
            "range": "± 11.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit e5b0817ec3e0"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 0.945747,
            "range": "± 2.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit e5b0817ec3e0"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.3846889999999998,
            "range": "± 9.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit e5b0817ec3e0"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.308155,
            "range": "± 9.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit e5b0817ec3e0"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 1.295203,
            "range": "± 30.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit e5b0817ec3e0"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 7.587786,
            "range": "± 4.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V45 96-Core Processor; junit-framework@e5198f9b098c; commit e5b0817ec3e0"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "cfd80272bb83bb9b17a0ecc23b2097b255cd096d",
          "message": "PROJ-06: Prove beside Lombok's accessors by name\n\nA type with `@Getter`, `@Setter`, `@Data` or `@Accessors` counted as one\nthat may hold any method, so no call of a written method was proved in\nit, below it or on a value of it. Now only the names that an accessor of\none of its fields may have are refused, in the widest reading: with\n`get`, `is` or `set`, by a field's name alone or an end of it where\n`fluent` or `prefix` is set in the file or in a `lombok.config`, and for\na logger too. `@ToString`, `@EqualsAndHashCode` and `@Data` add their\nfour methods. A getter made lazily still refuses everything, since it\nchanges the type of its field.\n\nA method of a type above stops no accessor: in an enum with `@Getter`,\n`getCode()` is not the interface's. Only one that the type writes itself,\nwith as many arguments, does.\n\nProofs and implementation lists ask one rule for the names.\n`lombok.accessors.fluent` and `lombok.accessors.prefix` are read. That\nother versions of Lombok add no more than this is a premise from its\nchangelog; only 1.18.38 was run.\n\nThe builders and `@Value` are a card of their own, PROJ-10.\n\nImpact: on the lombok corpus definitions proved 63.0 to 68.9 %,\n`complete` 39.1 to 42.8 %, references proved 61.0 to 66.6 %; no wrong\nproof and no false `complete`. `references` there costs 2.0 % more\ninstructions; small is unchanged.\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-28T11:27:16Z",
          "tree_id": "0c7f510f657f8130522c1d0124d822e1f1379a25",
          "url": "https://github.com/pzmi/jfastlsp/commit/cfd80272bb83bb9b17a0ecc23b2097b255cd096d"
        },
        "date": 1798459449025,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7647187459,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit cfd80272bb83; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40824029,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit cfd80272bb83; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 8096532149,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit cfd80272bb83; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 35966474,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit cfd80272bb83; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 715022552,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit cfd80272bb83; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 405287170,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit cfd80272bb83; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 1636983288,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit cfd80272bb83; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1238156841,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit cfd80272bb83; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 119.7421875,
            "range": "± 1.1%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit cfd80272bb83; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 119.7421875,
            "range": "± 3.4%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit cfd80272bb83; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 27.1484375,
            "range": "± 17.1%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit cfd80272bb83"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 25.364583333333332,
            "range": "± 5.1%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit cfd80272bb83"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 23.86640625,
            "range": "± 2.0%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit cfd80272bb83; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 180.477479,
            "range": "± 0.9%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit cfd80272bb83"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 1210.794475,
            "range": "± 0.6%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit cfd80272bb83"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 2.169918,
            "range": "± 2.3%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit cfd80272bb83"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 5.206413,
            "range": "± 3.2%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit cfd80272bb83"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 2.730362,
            "range": "± 21.8%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit cfd80272bb83"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 6.077886,
            "range": "± 19.8%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit cfd80272bb83"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 568.285518,
            "range": "± 0.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit cfd80272bb83"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 174.23846600000002,
            "range": "± 1.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit cfd80272bb83"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 5.174952,
            "range": "± 21.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit cfd80272bb83"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 62.939256,
            "range": "± 7.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit cfd80272bb83"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 4.642624,
            "range": "± 22.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit cfd80272bb83"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 6.575551,
            "range": "± 13.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit cfd80272bb83"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.7989400000000001,
            "range": "± 3.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit cfd80272bb83"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 1.328347,
            "range": "± 21.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit cfd80272bb83"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 3.5627139999999997,
            "range": "± 3.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit cfd80272bb83"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 5.034599,
            "range": "± 11.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit cfd80272bb83"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.892474,
            "range": "± 2.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit cfd80272bb83"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 4.01027,
            "range": "± 8.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit cfd80272bb83"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 1.344367,
            "range": "± 1.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit cfd80272bb83"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.820255,
            "range": "± 7.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit cfd80272bb83"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.5505669999999999,
            "range": "± 1.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit cfd80272bb83"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 2.285152,
            "range": "± 3.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit cfd80272bb83"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 13.48959,
            "range": "± 2.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit cfd80272bb83"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "d1af8f90b0f4b6dcca9400d1d36bce244fc5f93f",
          "message": "PREC-14: Parse the member a name is in, not its file\n\nOf a first definition that parses its file, the parse was 80 % of the\ntime, and every rule that proves more parses more files. tree-sitter is\nnow given the text without the members, types and imports that hold no\nname asked for. What to leave out is read from the file's summary, and\nthe offsets stay the file's.\n\nThe grammar has members, types and imports as plain repetitions, so\nwithout one of them the rest is read from the same states: a member that\nthe grammar misreads goes or stays as one. A cut needs a byte on both\nsides that cannot grow together with another. Where the summary does not\ntell the parts, the whole file is parsed. At most 256 pieces are cut,\nthe largest, since the parser looks through all of them at each token\nand no budget counts that. The cache keeps a tree by the text and the\npart of it.\n\nThat a part gives the whole's facts is held for good: in the gate over\nthe fixtures, the recorded programs and drawn layouts, and by `just\nprecision small` over the corpus, with two new pins at 0. None of 2.5\nmillion names of small, medium and lombok has other facts, or none.\n\nThe 1,000 first asks of small take 70 % less time than at 71cfc49, for\ndefinition and for hover; the instructions of references fall by 44 %.\nNo share of `just precision` moves.\n\nPREC-05's first figures for its second landing were taken on a more\nloaded machine and were too low; its table has fourteen rounds now.\n\nImpact: the time of a first definition, hover and references in a file;\nno answer changes.\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-28T12:44:35Z",
          "tree_id": "afc3f8ded59d9964f1b58ab8665ac83f9a18f4c3",
          "url": "https://github.com/pzmi/jfastlsp/commit/d1af8f90b0f4b6dcca9400d1d36bce244fc5f93f"
        },
        "date": 1798464023269,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7646922852,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit d1af8f90b0f4; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40797896,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit d1af8f90b0f4; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 8096340299,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit d1af8f90b0f4; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 35957346,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit d1af8f90b0f4; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 439396890,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit d1af8f90b0f4; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 407852780,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit d1af8f90b0f4; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 914334383,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit d1af8f90b0f4; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1241978269,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit d1af8f90b0f4; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 120.140625,
            "range": "± 2.9%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit d1af8f90b0f4; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 120.140625,
            "range": "± 2.9%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit d1af8f90b0f4; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 33.46875,
            "range": "± 11.6%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit d1af8f90b0f4"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 27.658854166666668,
            "range": "± 5.4%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit d1af8f90b0f4"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 24.6125,
            "range": "± 1.5%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit d1af8f90b0f4; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 115.860574,
            "range": "± 2.6%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit d1af8f90b0f4"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 955.7986345,
            "range": "± 1.8%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit d1af8f90b0f4"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 1.617836,
            "range": "± 1.0%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit d1af8f90b0f4"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 3.762743,
            "range": "± 0.1%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit d1af8f90b0f4"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 2.027241,
            "range": "± 1.6%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit d1af8f90b0f4"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 4.307781,
            "range": "± 1.2%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit d1af8f90b0f4"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 365.641653,
            "range": "± 1.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit d1af8f90b0f4"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 110.357869,
            "range": "± 0.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit d1af8f90b0f4"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 3.716528,
            "range": "± 29.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit d1af8f90b0f4"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 38.919892,
            "range": "± 11.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit d1af8f90b0f4"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 4.583144,
            "range": "± 46.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit d1af8f90b0f4"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 5.495070999999999,
            "range": "± 31.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit d1af8f90b0f4"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.440215,
            "range": "± 9.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit d1af8f90b0f4"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 0.711348,
            "range": "± 5.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit d1af8f90b0f4"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 2.76084,
            "range": "± 1.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit d1af8f90b0f4"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 3.581386,
            "range": "± 1.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit d1af8f90b0f4"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.577984,
            "range": "± 1.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit d1af8f90b0f4"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 2.863595,
            "range": "± 1.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit d1af8f90b0f4"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 0.998767,
            "range": "± 0.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit d1af8f90b0f4"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.236121,
            "range": "± 1.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit d1af8f90b0f4"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.399311,
            "range": "± 6.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit d1af8f90b0f4"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 1.701212,
            "range": "± 4.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit d1af8f90b0f4"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 10.003972999999998,
            "range": "± 2.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit d1af8f90b0f4"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "23139d9254997597206ca19ade97d000bfe34649",
          "message": "PREC-05: Prove members behind new, a cast and var\n\n`new T(…).m`, `((T) o).m`, and `x.m` where `var x = new T(…)` say the\ntype of what is before the dot in the text itself. It is now proved as\none written before a variable is, and the member in it. A creation with\na class body, `outer.new T()`, a cast to several types, an array and the\n`var` of an enhanced loop stay unproved: the member may be another's.\n\nThe filter before the parse reads the same back from the dot. A reading\nthat is asked for each place of a text has a window now: the review\nfound one that was quadratic in a comment of 234 KiB. The tests count\nthe bytes that each reading asks for, over 27 repeated tokens. Five\nolder ones without a bound are IDX-77.\n\nDefinitions proved: small 59.9 to 60.1 %, medium 71.0 to 71.2 %, lombok\n68.9 to 69.1 %; none wrong there, nor in 2,264 random programs. The\n1,000 first asks of small stay 70 % below the commit before PREC-06. At\na place that is proved only now, a first ask takes 0.35 ms for 0.28 ms.\n\nThe pins of `just precision` move up with the figures; the javac\nrecordings are made again for the new cases.\n\nImpact: more `exact` in definition, references and hover; no protocol\nchange, nothing stored changes.\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-28T16:49:45Z",
          "tree_id": "1beef7b8500b0169b160d49e2ab806b5d50aed32",
          "url": "https://github.com/pzmi/jfastlsp/commit/23139d9254997597206ca19ade97d000bfe34649"
        },
        "date": 1798478358305,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7646938852,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6973P-C; junit-framework@e5198f9b098c; commit 23139d925499; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40827606,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6973P-C; junit-framework@e5198f9b098c; commit 23139d925499; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 8096364114,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6973P-C; junit-framework@e5198f9b098c; commit 23139d925499; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 35951625,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6973P-C; junit-framework@e5198f9b098c; commit 23139d925499; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 439477581,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6973P-C; junit-framework@e5198f9b098c; commit 23139d925499; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 407893421,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6973P-C; junit-framework@e5198f9b098c; commit 23139d925499; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 915385703,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6973P-C; junit-framework@e5198f9b098c; commit 23139d925499; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1242098135,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6973P-C; junit-framework@e5198f9b098c; commit 23139d925499; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 118.9375,
            "range": "± 1.8%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6973P-C; spring-framework@4cb62d893e09; commit 23139d925499; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 118.9375,
            "range": "± 1.8%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6973P-C; spring-framework@4cb62d893e09; commit 23139d925499; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 32.09375,
            "range": "± 8.8%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6973P-C; spring-framework@4cb62d893e09; commit 23139d925499"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 26.85546875,
            "range": "± 3.6%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6973P-C; spring-framework@4cb62d893e09; commit 23139d925499"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 23.116796875,
            "range": "± 1.1%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6973P-C; spring-framework@4cb62d893e09; commit 23139d925499; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 125.6489085,
            "range": "± 2.0%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); Intel(R) Xeon(R) 6973P-C; spring-framework@4cb62d893e09; commit 23139d925499"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 1070.982848,
            "range": "± 1.5%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); Intel(R) Xeon(R) 6973P-C; spring-framework@4cb62d893e09; commit 23139d925499"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 1.930359,
            "range": "± 1.5%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); Intel(R) Xeon(R) 6973P-C; spring-framework@4cb62d893e09; commit 23139d925499"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 4.270526,
            "range": "± 3.4%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); Intel(R) Xeon(R) 6973P-C; spring-framework@4cb62d893e09; commit 23139d925499"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 2.558494,
            "range": "± 5.2%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); Intel(R) Xeon(R) 6973P-C; spring-framework@4cb62d893e09; commit 23139d925499"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 5.029350999999999,
            "range": "± 2.7%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); Intel(R) Xeon(R) 6973P-C; spring-framework@4cb62d893e09; commit 23139d925499"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 381.852786,
            "range": "± 5.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6973P-C; junit-framework@e5198f9b098c; commit 23139d925499"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 115.554348,
            "range": "± 3.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6973P-C; junit-framework@e5198f9b098c; commit 23139d925499"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 3.458103,
            "range": "± 16.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6973P-C; junit-framework@e5198f9b098c; commit 23139d925499"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 46.240719,
            "range": "± 1.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6973P-C; junit-framework@e5198f9b098c; commit 23139d925499"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 4.2430259999999995,
            "range": "± 15.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6973P-C; junit-framework@e5198f9b098c; commit 23139d925499"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 5.435567,
            "range": "± 34.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6973P-C; junit-framework@e5198f9b098c; commit 23139d925499"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.595385,
            "range": "± 6.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6973P-C; junit-framework@e5198f9b098c; commit 23139d925499"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 0.891146,
            "range": "± 9.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6973P-C; junit-framework@e5198f9b098c; commit 23139d925499"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 3.07793,
            "range": "± 2.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6973P-C; junit-framework@e5198f9b098c; commit 23139d925499"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 4.075767,
            "range": "± 2.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6973P-C; junit-framework@e5198f9b098c; commit 23139d925499"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.760742,
            "range": "± 1.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6973P-C; junit-framework@e5198f9b098c; commit 23139d925499"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 3.275677,
            "range": "± 2.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6973P-C; junit-framework@e5198f9b098c; commit 23139d925499"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 1.142328,
            "range": "± 2.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6973P-C; junit-framework@e5198f9b098c; commit 23139d925499"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.497697,
            "range": "± 13.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6973P-C; junit-framework@e5198f9b098c; commit 23139d925499"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.466591,
            "range": "± 2.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); Intel(R) Xeon(R) 6973P-C; junit-framework@e5198f9b098c; commit 23139d925499"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 1.835508,
            "range": "± 5.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); Intel(R) Xeon(R) 6973P-C; junit-framework@e5198f9b098c; commit 23139d925499"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 10.256624,
            "range": "± 2.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6973P-C; junit-framework@e5198f9b098c; commit 23139d925499"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "97f3a76e6b8508f8c9b879c49aa1f0028792ec5d",
          "message": "PROJ-06: Lead a call of an accessor to its field\n\nA call of `getTotal()` that only Lombok writes led nowhere, or to a list of\nmethods of the same name. A definition and a hover there now lead to the field,\nas likely and with the reason `generated_member`; never as proved, for the call\nbinds to a method that no source has.\n\nTwo questions are kept apart. Which accessors may be there is asked as widely as\nbefore, and proofs rest on it alone. Which one surely is, where Lombok runs, is\nnew and narrow: the exact names of 1.18.38, with each condition met by what the\nview tells. The nearest class that may have the method ends the search.\n\nA type above that the view does not have may change an annotation's meaning, a\nvalue's type or an interface's setter. It is passed over, and the reason says\nthat it was not read. A type whose count of type arguments differs is refused\n(`Entry<K, V>` below a map).\n\nOn the lombok corpus 69.07 % of 11,014 calls of an accessor lead to their field\nand none to another; no proof changes. `just precision lombok` judges these\ncalls from now on and pins both figures.\n\nCases and random programs are held against javac with Lombok. No new dependency.\n\nImpact: more likely definitions and hovers in code with Lombok. The first answer\nat such a call takes about 0.6 ms longer; instructions of definition and hover\n+0.03 % on small, at most +0.14 % on lombok. Nothing stored changes.\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-28T20:41:02Z",
          "tree_id": "af59f1c42eabe1bbac796b0b737b7de9592492cd",
          "url": "https://github.com/pzmi/jfastlsp/commit/97f3a76e6b8508f8c9b879c49aa1f0028792ec5d"
        },
        "date": 1798492009414,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7646820595,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 97f3a76e6b85; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40841680,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 97f3a76e6b85; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 8096350943,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 97f3a76e6b85; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 35950582,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 97f3a76e6b85; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 439341063,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 97f3a76e6b85; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 407785593,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 97f3a76e6b85; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 915165598,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 97f3a76e6b85; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1238046578,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 97f3a76e6b85; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 121.234375,
            "range": "± 0.8%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 97f3a76e6b85; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 121.234375,
            "range": "± 0.8%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 97f3a76e6b85; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 31.703125,
            "range": "± 4.0%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 97f3a76e6b85"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 27.774739583333332,
            "range": "± 1.8%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 97f3a76e6b85"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 23.262890625,
            "range": "± 0.8%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 97f3a76e6b85; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 150.7041625,
            "range": "± 1.0%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 97f3a76e6b85"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 1028.088372,
            "range": "± 0.3%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 97f3a76e6b85"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 1.7319220000000002,
            "range": "± 1.6%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 97f3a76e6b85"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 4.2007140000000005,
            "range": "± 2.6%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 97f3a76e6b85"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 2.140328,
            "range": "± 2.3%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 97f3a76e6b85"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 4.73648,
            "range": "± 3.2%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit 97f3a76e6b85"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 405.1230900000001,
            "range": "± 1.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 97f3a76e6b85"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 122.683777,
            "range": "± 1.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 97f3a76e6b85"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 4.123012,
            "range": "± 10.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 97f3a76e6b85"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 51.729358000000005,
            "range": "± 8.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 97f3a76e6b85"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 3.312673,
            "range": "± 23.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 97f3a76e6b85"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 5.138329,
            "range": "± 25.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 97f3a76e6b85"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.626963,
            "range": "± 1.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 97f3a76e6b85"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 0.853483,
            "range": "± 2.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 97f3a76e6b85"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 2.800218,
            "range": "± 1.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 97f3a76e6b85"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 3.707322,
            "range": "± 4.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 97f3a76e6b85"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.687634,
            "range": "± 0.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 97f3a76e6b85"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 2.848604,
            "range": "± 2.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 97f3a76e6b85"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 1.107445,
            "range": "± 0.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 97f3a76e6b85"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.523932,
            "range": "± 17.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 97f3a76e6b85"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.420803,
            "range": "± 2.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 97f3a76e6b85"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 1.775739,
            "range": "± 2.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 97f3a76e6b85"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 10.302754,
            "range": "± 1.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit 97f3a76e6b85"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "5134f9863e829d6f572a8c5114ff2b3898850a8a",
          "message": "PREC-15: Refuse a proof where the overridden method may be meant\n\n`class S<T> extends B<T> { void f(Object v) }` overrides `B<T>.f(T)`,\nbut on an `S<Integer>` javac binds `p.f(1)` to `B.f`, the more specific\none there. The index has parameter types erased, so `B.f` was left out\nas overridden, and the answer was `S.f`, `exact` and `complete`: a wrong\nproof, and wrong exact references of `S.f` with it.\n\nThe method above is now left out only where the two are certain to be\nthe same on every receiver: both write plain types alone, or no type\naround either has type parameters and both write the same, each name the\nsame plain type on both sides. Otherwise both stay possible. It is an\nallowlist because a list of dangerous shapes leaked in four versions.\nWhat is written is read from the stored signature, so the summaries stay\nas they are.\n\nThe random programs had no method that takes its class's variable;\n`erased_generator.rs` writes such ones, and `Erased.java` has each form.\n\nIt costs nothing on small and lombok. On medium definitions proved fall\nby 0.07 points and common methods proved by 0.26, for methods in generic\ntypes.\n\nWith its programs the comparison of parts ran into the limit of 120 s.\nThe tests compiled the grammar's queries again for each world and each\nsummary; they share one grammar now, and that comparison is four tests,\neach world in one of them.\n\nTwo new cards: PREC-16, a method over a generic parent's that is not\nproved, `handle(Order)` over `handle(T)`; and PREC-17, the same\nparameters in a generic type, which this change no longer proves.\n\nImpact: fewer wrong `exact` and `complete`; no protocol change.\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-28T21:18:17Z",
          "tree_id": "baba6db9cbd697412fcde7b0fdd28ccb9837c57d",
          "url": "https://github.com/pzmi/jfastlsp/commit/5134f9863e829d6f572a8c5114ff2b3898850a8a"
        },
        "date": 1798494193089,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7646913554,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 5134f9863e82; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40828460,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 5134f9863e82; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 8096213266,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 5134f9863e82; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 35954993,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 5134f9863e82; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 439392689,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 5134f9863e82; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 407818985,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 5134f9863e82; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 919468604,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 5134f9863e82; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1237988690,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 5134f9863e82; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 117.421875,
            "range": "± 1.1%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 5134f9863e82; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 117.421875,
            "range": "± 1.1%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 5134f9863e82; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 36.98046875,
            "range": "± 14.6%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 5134f9863e82"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 27.200520833333332,
            "range": "± 9.0%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 5134f9863e82"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 23.639453125,
            "range": "± 0.3%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 5134f9863e82; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 176.06150150000002,
            "range": "± 1.1%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 5134f9863e82"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 1160.2743115,
            "range": "± 1.0%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 5134f9863e82"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 2.111219,
            "range": "± 2.5%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 5134f9863e82"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 5.126188,
            "range": "± 2.9%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 5134f9863e82"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 2.6038300000000003,
            "range": "± 1.8%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 5134f9863e82"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 5.7877279999999995,
            "range": "± 3.5%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 5134f9863e82"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 550.758968,
            "range": "± 1.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 5134f9863e82"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 168.079938,
            "range": "± 1.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 5134f9863e82"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 5.459464,
            "range": "± 22.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 5134f9863e82"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 61.416134,
            "range": "± 4.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 5134f9863e82"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 4.2521119999999994,
            "range": "± 28.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 5134f9863e82"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 6.614635,
            "range": "± 15.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 5134f9863e82"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.7942859999999999,
            "range": "± 2.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 5134f9863e82"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 1.098475,
            "range": "± 25.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 5134f9863e82"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 3.344297,
            "range": "± 0.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 5134f9863e82"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 4.395604,
            "range": "± 0.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 5134f9863e82"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.8545780000000001,
            "range": "± 0.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 5134f9863e82"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 3.442229,
            "range": "± 1.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 5134f9863e82"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 1.319809,
            "range": "± 1.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 5134f9863e82"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.7487119999999998,
            "range": "± 8.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 5134f9863e82"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.53452,
            "range": "± 2.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 5134f9863e82"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 2.25,
            "range": "± 4.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 5134f9863e82"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 13.062256,
            "range": "± 1.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 5134f9863e82"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "f648e14460b4ff78f4eeff16e206b3856d2a30fd",
          "message": "IDX-79: Count the slices in a view that is not watched\n\nThe test of requests between slices (tests/daemon.rs) failed once, with\nfive generations where it expected four. A view whose watch was refused\nis listed again once it is watched, and a listing publishes a generation\nof its own; the test promised that only slices publish.\n\nIt now reads from each answer how many files it has and whether the view\nis watched. The count stays exact: one generation per slice, and one\nmore where the view was not watched and then is. The rule for a view\nthat is never watched has a test with no daemon and no clock.\n\nWhat had the view listed again in that run is not known; a watch refused\nat the open and set up again before the last slice gives the same\nfailure every time.\n\nImpact: tests only.\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-28T22:15:58Z",
          "tree_id": "69324c4abd4196109fcc7e3461ae004454795938",
          "url": "https://github.com/pzmi/jfastlsp/commit/f648e14460b4ff78f4eeff16e206b3856d2a30fd"
        },
        "date": 1798497961746,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7646871219,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit f648e14460b4; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40819699,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit f648e14460b4; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 8096200952,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit f648e14460b4; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 35957645,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit f648e14460b4; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 439304672,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit f648e14460b4; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 407764494,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit f648e14460b4; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 919213042,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit f648e14460b4; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 1237858911,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit f648e14460b4; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 118.17578125,
            "range": "± 1.7%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit f648e14460b4; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 118.17578125,
            "range": "± 1.7%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit f648e14460b4; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 35.171875,
            "range": "± 5.3%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit f648e14460b4"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 30.1328125,
            "range": "± 3.1%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit f648e14460b4"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 24.394921875,
            "range": "± 2.6%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit f648e14460b4; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 109.3018125,
            "range": "± 1.4%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit f648e14460b4"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 836.3205495,
            "range": "± 0.3%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit f648e14460b4"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 1.617242,
            "range": "± 3.2%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit f648e14460b4"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 3.746527,
            "range": "± 1.9%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit f648e14460b4"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 1.968544,
            "range": "± 2.8%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit f648e14460b4"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 4.232947,
            "range": "± 2.0%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit f648e14460b4"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 363.9665839999999,
            "range": "± 1.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit f648e14460b4"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 111.764563,
            "range": "± 2.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit f648e14460b4"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 3.970631,
            "range": "± 25.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit f648e14460b4"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 40.738105,
            "range": "± 6.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit f648e14460b4"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 2.882758,
            "range": "± 42.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit f648e14460b4"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 5.09391,
            "range": "± 24.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit f648e14460b4"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.434433,
            "range": "± 6.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit f648e14460b4"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 0.680312,
            "range": "± 4.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit f648e14460b4"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 2.74831,
            "range": "± 0.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit f648e14460b4"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 3.495831,
            "range": "± 0.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit f648e14460b4"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.565538,
            "range": "± 3.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit f648e14460b4"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 2.858897,
            "range": "± 0.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit f648e14460b4"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 0.971712,
            "range": "± 1.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit f648e14460b4"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.22715,
            "range": "± 16.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit f648e14460b4"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.395749,
            "range": "± 5.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit f648e14460b4"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 1.637854,
            "range": "± 3.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit f648e14460b4"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 10.06287,
            "range": "± 3.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit f648e14460b4"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "12a1d4564e364df7d5f19acb93739199272ac32d",
          "message": "IDX-80: Say that a limit was reached on EMFILE\n\ninotify_init gives EMFILE when the user has no inotify instance left, as\nevery open does when the process has no descriptor left. The log called\nboth `io`, which sends the reader to the disk. Both are a limit, so both\nare `limit_reached` now, the mount table's open included, which is what\nfails first when no descriptor is left. Nothing but the log looks at the\nreason.\n\nImpact: a word in the daemon's log.\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-29T02:02:45Z",
          "tree_id": "53b9cc3fa430b7d51a876dbb6a11beb462264f0c",
          "url": "https://github.com/pzmi/jfastlsp/commit/12a1d4564e364df7d5f19acb93739199272ac32d"
        },
        "date": 1798511182541,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7646882185,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 12a1d4564e36; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40823975,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 12a1d4564e36; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 8096250116,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 12a1d4564e36; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 35012945,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 12a1d4564e36; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 283402625,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 12a1d4564e36; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 251860718,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 12a1d4564e36; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 740173371,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 12a1d4564e36; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 884473821,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 12a1d4564e36; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 121.57421875,
            "range": "± 0.9%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 12a1d4564e36; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 121.57421875,
            "range": "± 0.9%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 12a1d4564e36; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 30.89453125,
            "range": "± 20.7%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 12a1d4564e36"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 26.322916666666668,
            "range": "± 8.3%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 12a1d4564e36"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 23.97421875,
            "range": "± 2.0%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 12a1d4564e36; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 176.8653625,
            "range": "± 1.6%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 12a1d4564e36"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 1146.072489,
            "range": "± 0.2%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 12a1d4564e36"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 2.092524,
            "range": "± 0.7%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 12a1d4564e36"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 4.952232,
            "range": "± 0.9%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 12a1d4564e36"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 2.544461,
            "range": "± 1.3%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 12a1d4564e36"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 5.50205,
            "range": "± 1.0%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 12a1d4564e36"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 555.78728,
            "range": "± 0.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 12a1d4564e36"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 170.955723,
            "range": "± 1.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 12a1d4564e36"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 4.2325870000000005,
            "range": "± 14.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 12a1d4564e36"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 62.896406,
            "range": "± 6.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 12a1d4564e36"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 4.899316,
            "range": "± 16.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 12a1d4564e36"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 6.226717,
            "range": "± 4.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 12a1d4564e36"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.780069,
            "range": "± 1.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 12a1d4564e36"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 1.000051,
            "range": "± 10.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 12a1d4564e36"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 3.354314,
            "range": "± 1.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 12a1d4564e36"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 4.243457,
            "range": "± 4.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 12a1d4564e36"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.848968,
            "range": "± 1.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 12a1d4564e36"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 3.485008,
            "range": "± 2.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 12a1d4564e36"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 1.321923,
            "range": "± 1.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 12a1d4564e36"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.545481,
            "range": "± 10.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 12a1d4564e36"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.536013,
            "range": "± 2.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 12a1d4564e36"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 2.25625,
            "range": "± 3.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 12a1d4564e36"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 12.952938,
            "range": "± 0.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 12a1d4564e36"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "96340dcd792a25c0a657545700c230ec36cb6ed1",
          "message": "IDX-81: List what implements an annotation's element\n\nAn annotation's type is an interface (JLS 9.6), so a class may implement\nits elements. The query took only a method for a method: the implementations\nof an element were empty and `complete`, which was wrong.\n\nAn element is now asked as an interface's method is, with what a class\nabove lends and what a generated accessor implements. Where the target is\nread every kind of declaration is named, with no rule for the rest, so a\nnew kind does not compile until its answer is decided. A constructor, a\nfield, an enum's constant and a record's component have no implementations,\nand that is the whole answer.\n\nThe references of an element have a gap of the same shape, where Lombok's\n@Cleanup calls it by no name; the card has it as left.\n\nImpact: a wrong `complete` less; no protocol change, nothing stored\nchanges.\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-29T04:15:04Z",
          "tree_id": "0667d74d2c190a81525629f59291cdb680ca601b",
          "url": "https://github.com/pzmi/jfastlsp/commit/96340dcd792a25c0a657545700c230ec36cb6ed1"
        },
        "date": 1798519117258,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7646875060,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 96340dcd792a; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40824777,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 96340dcd792a; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 8096227626,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 96340dcd792a; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 34982772,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 96340dcd792a; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 283362732,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 96340dcd792a; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 251859449,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 96340dcd792a; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 740258035,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 96340dcd792a; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 884497923,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 96340dcd792a; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 119.54296875,
            "range": "± 1.3%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 96340dcd792a; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 119.54296875,
            "range": "± 1.3%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 96340dcd792a; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 32.66015625,
            "range": "± 4.0%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 96340dcd792a"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 28.713541666666668,
            "range": "± 7.8%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 96340dcd792a"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 23.811328125,
            "range": "± 0.3%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 96340dcd792a; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 180.590089,
            "range": "± 1.1%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 96340dcd792a"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 1178.4247,
            "range": "± 0.3%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 96340dcd792a"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 2.097416,
            "range": "± 1.6%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 96340dcd792a"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 4.895311,
            "range": "± 0.5%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 96340dcd792a"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 2.570002,
            "range": "± 0.8%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 96340dcd792a"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 5.469235,
            "range": "± 0.6%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); AMD EPYC 7763 64-Core Processor; spring-framework@4cb62d893e09; commit 96340dcd792a"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 555.418334,
            "range": "± 1.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 96340dcd792a"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 170.459539,
            "range": "± 0.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 96340dcd792a"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 5.18922,
            "range": "± 10.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 96340dcd792a"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 64.401265,
            "range": "± 3.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 96340dcd792a"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 5.228025,
            "range": "± 23.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 96340dcd792a"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 6.667504999999999,
            "range": "± 11.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 96340dcd792a"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.801755,
            "range": "± 0.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 96340dcd792a"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 0.987008,
            "range": "± 3.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 96340dcd792a"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 3.411912,
            "range": "± 2.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 96340dcd792a"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 4.356082,
            "range": "± 7.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 96340dcd792a"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.876404,
            "range": "± 1.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 96340dcd792a"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 3.54,
            "range": "± 4.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 96340dcd792a"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 1.336747,
            "range": "± 2.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 96340dcd792a"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.692717,
            "range": "± 6.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 96340dcd792a"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.547234,
            "range": "± 1.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 96340dcd792a"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 2.231765,
            "range": "± 3.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 96340dcd792a"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 13.088423,
            "range": "± 2.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 7763 64-Core Processor; junit-framework@e5198f9b098c; commit 96340dcd792a"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "d786b7de693ec023b3c962aa83a25e2848b61601",
          "message": "PROJ-10: Work out @Value, @FieldDefaults and @With\n\nEach of the three had its type, and all that is nested in it, count as\nholding anything, which ended every proof there.\n\nThey are now counted by what they write. `@Value` is `@Data` without\nsetters, `@With` a `withX` for each field, `@FieldDefaults` no member.\nBut the first and the last change the access of a field written with\nnone, so lifting the refusal alone would prove wrongly, both ways:\n`private` takes the field from a class below, whose use then means one\nfurther out, and `PUBLIC` or `PROTECTED` gives it to a class of another\npackage, where the text gives the name to one further out.\n\n`Snapshot::keeps_access` says what must hold: an inherited field with no\naccess written is neither proved nor passed over unless its type is\nknown to have been given nothing that changes one. A feature that is not\nknown or not worked out, and a file that is not read, refuse by\nthemselves. It is asked before another package's fields are left out,\nand the field's uses are looked for in every package. A tool other than\nLombok that rewrites written classes is not noticed, and the card says\nso.\n\n`@Value`'s getters and `withX` lead to their field, `possible`.\n\nHeld against javac with Lombok 1.18.38 and without it: the hand cases,\nand random programs over two packages, recorded in\n`lombok-fields.txt` with the proofs of each feature counted. The pinned\ncounts that move are calls that now lead to the right field: 63 to 72\nhand cases (nine new), 217 to 238 of the random calls, and one more\nimplementation listed (10 to 11). No dependency is added.\n\nImpact: more `exact` in types with these annotations and below them, and\nmore likely definitions; a field under `@FieldDefaults` or `@Builder` is\nlooked for in every package. Nothing stored changes.\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-29T06:55:42Z",
          "tree_id": "ba120f92b993fbf87c23c271264d9e16baa2b864",
          "url": "https://github.com/pzmi/jfastlsp/commit/d786b7de693ec023b3c962aa83a25e2848b61601"
        },
        "date": 1798528669801,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7646854476,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d786b7de693e; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40824815,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d786b7de693e; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 8096359104,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d786b7de693e; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 34981896,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d786b7de693e; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 283367463,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d786b7de693e; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 251873026,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d786b7de693e; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 740195502,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d786b7de693e; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 884463059,
            "unit": "instructions",
            "extra": "1 run; AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d786b7de693e; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 120.390625,
            "range": "± 2.1%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit d786b7de693e; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 117.0234375,
            "range": "± 1.3%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit d786b7de693e; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 36.1484375,
            "range": "± 8.9%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit d786b7de693e"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 28.369791666666668,
            "range": "± 2.7%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit d786b7de693e"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 24.151953125,
            "range": "± 3.4%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit d786b7de693e; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 173.62891100000002,
            "range": "± 3.6%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit d786b7de693e"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 1207.859586,
            "range": "± 3.6%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit d786b7de693e"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 2.254171,
            "range": "± 10.2%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit d786b7de693e"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 4.746608999999999,
            "range": "± 7.5%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit d786b7de693e"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 3.169373,
            "range": "± 3.1%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit d786b7de693e"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 5.8672189999999995,
            "range": "± 2.1%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); AMD EPYC 9V74 80-Core Processor; spring-framework@4cb62d893e09; commit d786b7de693e"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 423.970146,
            "range": "± 0.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d786b7de693e"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 125.743041,
            "range": "± 1.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d786b7de693e"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 4.561148,
            "range": "± 13.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d786b7de693e"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 55.804654,
            "range": "± 4.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d786b7de693e"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 4.470186,
            "range": "± 20.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d786b7de693e"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 6.140362,
            "range": "± 11.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d786b7de693e"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.660721,
            "range": "± 2.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d786b7de693e"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 0.831878,
            "range": "± 3.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d786b7de693e"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 4.248674,
            "range": "± 1.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d786b7de693e"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 5.564417000000001,
            "range": "± 0.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d786b7de693e"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.889124,
            "range": "± 1.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d786b7de693e"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 4.628253,
            "range": "± 2.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d786b7de693e"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 1.205188,
            "range": "± 0.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d786b7de693e"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.6451829999999998,
            "range": "± 11.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d786b7de693e"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.5016229999999999,
            "range": "± 5.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d786b7de693e"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 2.010717,
            "range": "± 6.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d786b7de693e"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 11.449587,
            "range": "± 6.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); AMD EPYC 9V74 80-Core Processor; junit-framework@e5198f9b098c; commit d786b7de693e"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "1c64e30e8f896f7ba758deaa46c859afa3fa00d1",
          "message": "PREC-18: Withhold a definition that the call cannot fit\n\nOn large, 7.35 % of the likely definitions are of another place than\njavac's, not 0.09 %. `just precision` gives javac no library, so it left\nthose calls unbound, and an answer at an unbound use counts neither\nright nor wrong. With Lucene's and JUnit's JARs, 2,751 of them go to a\nmethod that a library class above has, nearly all from one test base\nclass.\n\nWhere a type that is not read may have the method, a call is now offered\nnone of its candidates when none can take it: by the number of\narguments, or by an argument that is one literal alone. What is not\nknown fits, and one overload that fits is enough. An anonymous class\naround the call counts as not read, for no summary holds its methods.\nDefinition and hover alone ask this; references do not, for a use left\nout there is lost. Nothing becomes exact or complete by it.\n\nBeside a static import on demand whose type is read, a candidate now\nsays that the scope rules bound it, not that a supertype is missing.\n\nCompared answer by answer: 1,304 wrong ones fewer on large (4.05 %), 4\nfewer on medium, none on small and lombok, and no right one lost.\n\nThe cards PREC-19 (a judge that counts what it cannot judge, and the\nlibraries of large) and PROJ-11 (cached JARs for likely definitions) are\nnew. Withholding every candidate below an unread type was weighed and\nleft: it costs 12,731 right answers on large.\n\nImpact: LSP definition and hover, jfl/definition's candidates.\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-29T07:35:11Z",
          "tree_id": "106daf3316face83c6aee4762b50b81d6df1d6bf",
          "url": "https://github.com/pzmi/jfastlsp/commit/1c64e30e8f896f7ba758deaa46c859afa3fa00d1"
        },
        "date": 1798530968015,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7646873773,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 1c64e30e8f89; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40788064,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 1c64e30e8f89; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 8096168622,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 1c64e30e8f89; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 34971291,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 1c64e30e8f89; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 283385586,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 1c64e30e8f89; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 251847382,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 1c64e30e8f89; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 740202381,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 1c64e30e8f89; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 884310997,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 1c64e30e8f89; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 119.89453125,
            "range": "± 1.5%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 1c64e30e8f89; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 119.89453125,
            "range": "± 1.5%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 1c64e30e8f89; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 36.8671875,
            "range": "± 15.8%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 1c64e30e8f89"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 28.294270833333332,
            "range": "± 2.9%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 1c64e30e8f89"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 24.500390625,
            "range": "± 0.8%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 1c64e30e8f89; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 106.907724,
            "range": "± 1.8%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 1c64e30e8f89"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 845.6763435,
            "range": "± 1.3%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 1c64e30e8f89"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 1.569784,
            "range": "± 1.1%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 1c64e30e8f89"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 3.746889,
            "range": "± 0.5%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 1c64e30e8f89"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 1.948073,
            "range": "± 0.4%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 1c64e30e8f89"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 4.251388,
            "range": "± 1.2%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 1c64e30e8f89"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 359.904013,
            "range": "± 2.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 1c64e30e8f89"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 108.913848,
            "range": "± 2.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 1c64e30e8f89"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 3.462148,
            "range": "± 24.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 1c64e30e8f89"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 38.748086,
            "range": "± 9.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 1c64e30e8f89"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 3.650065,
            "range": "± 10.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 1c64e30e8f89"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 4.585372,
            "range": "± 6.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 1c64e30e8f89"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.434296,
            "range": "± 8.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 1c64e30e8f89"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 0.665657,
            "range": "± 5.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 1c64e30e8f89"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 2.7104310000000003,
            "range": "± 1.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 1c64e30e8f89"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 3.458202,
            "range": "± 0.3%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 1c64e30e8f89"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.576214,
            "range": "± 1.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 1c64e30e8f89"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 2.854072,
            "range": "± 0.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 1c64e30e8f89"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 0.973155,
            "range": "± 0.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 1c64e30e8f89"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.180666,
            "range": "± 3.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 1c64e30e8f89"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.391203,
            "range": "± 7.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 1c64e30e8f89"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 1.635358,
            "range": "± 5.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 1c64e30e8f89"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 9.546952,
            "range": "± 1.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 1c64e30e8f89"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "pzmi@users.noreply.github.com",
            "name": "Patryk Żmigrodzki",
            "username": "pzmi"
          },
          "committer": {
            "email": "noreply@anthropic.com",
            "name": "Claude",
            "username": "claude"
          },
          "distinct": true,
          "id": "3de335518ae70f0de2a59dfecf5a4586eab616b3",
          "message": "BENCH-08: Test a session's deadline on each platform\n\nOn macOS a session starts with perl's alarm, for there is no `timeout`.\nThe test of the command line expected coreutils' words everywhere, so\n`just platform-tests` failed on a Mac since 17e1078; the code was right.\n\nOne test now holds jfl's own words behind the deadline, on every\nplatform, and one for each platform the words of the deadline.\n\nRead for the same fault, a Linux word, path or `/proc` expected on every\nplatform: the tests of tools/ and crates/, by search. None other was\nfound; that is no run. The jdtls arm starts `timeout` on macOS too, and\nno page says that it is for Linux alone: a line on the card.\n\nType-checked with clippy for aarch64-apple-darwin, tests included, with\na stand-in for the C compiler. Not run on a Mac. No dependency is added.\n\nImpact: tests only.\n\nSigned-off-by: Patryk Żmigrodzki <pzmi@users.noreply.github.com>\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_011NYv2pmFLnAdJADNhmWWKP",
          "timestamp": "2026-12-29T10:43:05Z",
          "tree_id": "dd80b2d468fe8819f1eb8788050363e93c54be48",
          "url": "https://github.com/pzmi/jfastlsp/commit/3de335518ae70f0de2a59dfecf5a4586eab616b3"
        },
        "date": 1798542617571,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "jfl-instructions/small/index",
            "value": 7646837280,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 3de335518ae7; gates"
          },
          {
            "name": "jfl-instructions/small/walk",
            "value": 40787543,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 3de335518ae7; gates"
          },
          {
            "name": "jfl-instructions/small/open",
            "value": 8096243129,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 3de335518ae7; gates"
          },
          {
            "name": "jfl-instructions/small/name_tables",
            "value": 34979623,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 3de335518ae7; gates"
          },
          {
            "name": "jfl-instructions/small/definition",
            "value": 283831224,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 3de335518ae7; gates"
          },
          {
            "name": "jfl-instructions/small/hover",
            "value": 252301124,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 3de335518ae7; gates"
          },
          {
            "name": "jfl-instructions/small/references",
            "value": 740503622,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 3de335518ae7; gates"
          },
          {
            "name": "jfl-instructions/small/symbols",
            "value": 884299089,
            "unit": "instructions",
            "extra": "1 run; Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 3de335518ae7; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base_peak",
            "value": 119.96875,
            "range": "± 0.3%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 3de335518ae7; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_base",
            "value": 119.96875,
            "range": "± 0.3%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 3de335518ae7; gates"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/1",
            "value": 32.984375,
            "range": "± 9.1%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 3de335518ae7"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/3",
            "value": 28.959635416666668,
            "range": "± 3.1%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 3de335518ae7"
          },
          {
            "name": "jfl-worktrees/medium/rss_per_worktree/10",
            "value": 24.7109375,
            "range": "± 0.9%",
            "unit": "MiB",
            "extra": "median of 3 sessions (1 run); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 3de335518ae7; gates"
          },
          {
            "name": "jfl-worktrees/medium/first_answer",
            "value": 114.3624885,
            "range": "± 1.6%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 3de335518ae7"
          },
          {
            "name": "jfl-worktrees/medium/whole",
            "value": 945.1615895,
            "range": "± 2.2%",
            "unit": "ms",
            "extra": "median of 3 sessions (median over 10 worktrees); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 3de335518ae7"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p50",
            "value": 1.61794,
            "range": "± 1.6%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 3de335518ae7"
          },
          {
            "name": "jfl-worktrees/medium/freshness/edited_file/p95",
            "value": 3.801,
            "range": "± 1.3%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 3de335518ae7"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p50",
            "value": 2.083054,
            "range": "± 1.0%",
            "unit": "ms",
            "extra": "median of 3 sessions (p50 over 60 edits); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 3de335518ae7"
          },
          {
            "name": "jfl-worktrees/medium/freshness/other_file/p95",
            "value": 4.4148,
            "range": "± 0.6%",
            "unit": "ms",
            "extra": "median of 3 sessions (p95 over 60 edits); Intel(R) Xeon(R) 6975P-C; spring-framework@4cb62d893e09; commit 3de335518ae7"
          },
          {
            "name": "jfl-lsp/small/whole_ms",
            "value": 367.430752,
            "range": "± 2.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 3de335518ae7"
          },
          {
            "name": "jfl-lsp/small/settle_request_max_ms",
            "value": 110.970308,
            "range": "± 1.8%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 3de335518ae7"
          },
          {
            "name": "jfl-lsp/small/initialize_ms",
            "value": 4.330668,
            "range": "± 13.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 3de335518ae7"
          },
          {
            "name": "jfl-lsp/small/first_definition_ms",
            "value": 45.066861,
            "range": "± 2.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 3de335518ae7"
          },
          {
            "name": "jfl-lsp/small/initialize_warm_ms",
            "value": 4.094117000000001,
            "range": "± 43.1%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 3de335518ae7"
          },
          {
            "name": "jfl-lsp/small/first_definition_warm_ms",
            "value": 4.951083000000001,
            "range": "± 29.7%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 3de335518ae7"
          },
          {
            "name": "jfl-lsp/small/definition/p50",
            "value": 0.497462,
            "range": "± 9.5%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 3de335518ae7"
          },
          {
            "name": "jfl-lsp/small/definition/p95",
            "value": 0.7142999999999999,
            "range": "± 8.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 3de335518ae7"
          },
          {
            "name": "jfl-lsp/small/references/p50",
            "value": 2.855224,
            "range": "± 1.2%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 3de335518ae7"
          },
          {
            "name": "jfl-lsp/small/references/p95",
            "value": 3.616357,
            "range": "± 0.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 3de335518ae7"
          },
          {
            "name": "jfl-lsp/small/hover/p50",
            "value": 0.595287,
            "range": "± 1.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 3de335518ae7"
          },
          {
            "name": "jfl-lsp/small/hover/p95",
            "value": 2.946417,
            "range": "± 1.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 3de335518ae7"
          },
          {
            "name": "jfl-lsp/small/symbol/p50",
            "value": 0.997565,
            "range": "± 1.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 3de335518ae7"
          },
          {
            "name": "jfl-lsp/small/symbol/p95",
            "value": 1.251148,
            "range": "± 4.6%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 200 requests (20 sites x 10 rounds)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 3de335518ae7"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p50",
            "value": 0.38833,
            "range": "± 5.0%",
            "unit": "ms",
            "extra": "median of 5 sessions (p50 over 182 breaking didChange to publishDiagnostics (182 files)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 3de335518ae7"
          },
          {
            "name": "jfl-lsp/small/diagnostics/p95",
            "value": 1.700588,
            "range": "± 7.4%",
            "unit": "ms",
            "extra": "median of 5 sessions (p95 over 182 breaking didChange to publishDiagnostics (182 files)); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 3de335518ae7"
          },
          {
            "name": "jfl-lsp/small/diagnostics/largest_ms",
            "value": 9.529139,
            "range": "± 1.9%",
            "unit": "ms",
            "extra": "median of 5 sessions (1 run); Intel(R) Xeon(R) 6975P-C; junit-framework@e5198f9b098c; commit 3de335518ae7"
          }
        ]
      }
    ]
  }
}