#!/usr/bin/env bash
# In the place of a C compiler and an archiver of the Mac target, for the `nostd` stage's look at the code for a Mac
# (tools/xtask/src/stages.rs, `clippy_for_a_mac`). It compiles nothing: each file asked for is made, empty. That is enough
# to check, which links nothing, and it needs no SDK of a Mac. **What is built with it does not run.**
set -euo pipefail
while [ $# -gt 0 ]; do
  case "$1" in
    -o)
      : > "$2"
      shift
      ;;
    *.a) : > "$1" ;;
  esac
  shift
done
