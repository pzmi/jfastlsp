#!/usr/bin/env bash
# `just bench-rows` (BENCH-08): the steps that measure plan §1.7's rows on this machine, then
# `jfl-bench rows`, which reads what they left. Runs under macOS's bash 3.2.
#
# Usage: scripts/bench-rows.sh no|purge OUT CARGO...   (CARGO: the cargo command, in words)
#
# A step that fails is named in OUT/<time>/failed, and the others still run. A refused password is
# final: sudo is asked once, and only before the first cold step.
#
# Pinned by: scripts/test-bench-rows.sh
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

[ $# -ge 3 ] || { echo "usage: scripts/bench-rows.sh no|purge OUT CARGO..." >&2; exit 2; }
cold="$1"
dir="$2/$(date -u +%Y%m%dT%H%M%SZ)"
shift 2
cargo=("$@")
case "$cold" in no | purge) ;; *) echo "bench-rows: cold must be no or purge" >&2; exit 2 ;; esac
mkdir -p "$dir"
# Not asleep halfway through; it ends with this script.
if [ "$(uname -s)" = Darwin ]; then caffeinate -i -w $$ & fi

if [ "$cold" = purge ]; then
  echo "bench-rows: sudo asks for your password once, when the download and the builds are done" >&2
fi
bash scripts/bench-corpus.sh fetch medium
bash scripts/bench-corpus.sh fetch large
"${cargo[@]}" build --locked --release --bin jfl
"${cargo[@]}" build --locked --profile bench-tool -p jfl-bench
"${cargo[@]}" bench --locked -p jfl-composition --bench view_service --no-run
target="${CARGO_TARGET_DIR:-target}"
bench="$target/bench-tool/jfl-bench"

if [ "$cold" = purge ] && [ "$(id -u)" != 0 ]; then
  echo "bench-rows: sudo, to empty this machine's file cache; other programs read from the disk again after it" >&2
  if ! sudo -v; then
    cold=refused
    echo "bench-rows: no sudo: the cold rows will not be measured" >&2
  fi
fi

step() {
  local name="$1"
  shift
  echo "bench-rows: $name" >&2
  "$bench" load "$name" >>"$dir/load.jsonl"
  "$@" >"$dir/$name.log" 2>&1 || { echo "$name" >>"$dir/failed"; tail -n 5 "$dir/$name.log" >&2; }
}
suite() { step "$1-$2" "$bench" run "$1" "$2" --out "$dir" --jfl "$target/release/jfl" --sessions 3; }
views() {
  local root
  root="$(bash scripts/bench-corpus.sh path "$1")" || return
  { printf '%s\n' "$root"; git -C "$root" ls-files -z -- '*.java'; } \
    | "${cargo[@]}" bench --locked -p jfl-composition --bench view_service -- "$2"
}

# First, while the password still counts: each use renews it, and no step here takes its five minutes.
# Each size is cold straight after its warm run: the sources are in memory, so emptying shows.
for size in medium large; do
  step "views-$size" views "$size" warm
  if [ "$cold" = purge ]; then step "views-cold-$size" views "$size" cold; fi
done
for size in medium large; do
  suite jfl-lsp "$size"
  suite rows-files "$size"
done
suite jfl-memory large
suite jfl-worktrees medium
"$bench" load end >>"$dir/load.jsonl"
"$bench" rows "$dir" --date "$(date -u +%F)" --cold "$cold"
if [ -s "$dir/failed" ]; then
  echo "bench-rows: failed: $(tr '\n' ' ' <"$dir/failed")(logs in $dir)" >&2
  exit 1
fi
