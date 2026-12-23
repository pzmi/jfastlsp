#!/usr/bin/env bash
# Self-test of scripts/bench-rows.sh (BENCH-08) with stand-ins for everything it starts: cargo, sudo,
# jfl-bench and the corpus. Nothing is measured, no file cache is emptied. Needs only git.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -P)"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
fail() { echo "FAIL: $*" >&2; cat "$tmp/calls" "$tmp/err" >&2; exit 1; }

repo="$tmp/repo"
mkdir -p "$repo/scripts" "$tmp/bin" "$tmp/target/bench-tool" "$tmp/corpus"
cp "$here/bench-rows.sh" "$repo/scripts/"
git -C "$tmp/corpus" init -q

# Each stand-in records its call; one named in $tmp/fails fails.
stand_in() {
  cat >"$1" <<STUB
#!/usr/bin/env bash
echo "$2 \$*" >>"$tmp/calls"
$3
if grep -qxF -- "$2 \$*" "$tmp/fails"; then exit 1; fi
STUB
  chmod +x "$1"
}
stand_in "$repo/scripts/bench-corpus.sh" corpus "if [ \"\$1\" = path ]; then echo '$tmp/corpus'; fi"
stand_in "$tmp/bin/sudo" sudo ''
stand_in "$tmp/bin/cargo" cargo "case \"\$*\" in *' warm' | *' cold') cat >/dev/null ;; esac"
stand_in "$tmp/bin/caffeinate" caffeinate ''
stand_in "$tmp/target/bench-tool/jfl-bench" jfl-bench ''
printf '#!/bin/sh\necho 501\n' >"$tmp/bin/id"
chmod +x "$tmp/bin/id"

# run COLD [FAILING CALL]: the recipe's exit code, its calls in $tmp/calls
run() {
  rm -rf "$tmp/out"
  : >"$tmp/calls"
  printf '%s\n' "${2:-none}" >"$tmp/fails"
  code=0
  PATH="$tmp/bin:$PATH" CARGO_TARGET_DIR="$tmp/target" \
    bash "$repo/scripts/bench-rows.sh" "$1" "$tmp/out" "$tmp/bin/cargo" 2>"$tmp/err" || code=$?
}
called() { grep -cE -- "$1" "$tmp/calls" || true; }
views="cargo bench --locked -p jfl-composition --bench view_service --"

# when nobody asks for the cold rows, then sudo is never called and the text is told so
run no
[ "$code" = 0 ] || fail "a run where every step passes exits $code"
[ "$(called '^sudo')" = 0 ] || fail "sudo without purge"
[ "$(called "^$views cold")" = 0 ] || fail "a cold step without purge"
[ "$(called '^jfl-bench rows .* --cold no$')" = 1 ] || fail "rows not told --cold no"

# when they are asked for, then sudo is asked once, after the builds, and each size is cold right
# after its warm run, before any suite
run purge
[ "$code" = 0 ] || fail "purge exits $code"
order="$(grep -E "^sudo|^$views|^cargo build|^jfl-bench run" "$tmp/calls" | sed "s/^$views //; s/ --.*//" | tr '\n' ,)"
case "$order" in
  "cargo build,cargo build,cargo bench,sudo -v,warm,cold,warm,cold,jfl-bench run "*) ;;
  *) fail "wrong order: $order" ;;
esac
[ "$(called '^sudo')" = 1 ] || fail "sudo asked more than once"
[ "$(called '^jfl-bench load end$')" = 1 ] || fail "idleness not checked at the end"

# when sudo is refused, then it is not asked again, no cold step runs, and the text is told so
run purge "sudo -v"
[ "$code" = 0 ] || fail "a refused sudo exits $code"
[ "$(called '^sudo')" = 1 ] || fail "a refused sudo is asked again"
[ "$(called "^$views cold")" = 0 ] || fail "a cold step after a refusal"
[ "$(called '^jfl-bench rows .* --cold refused$')" = 1 ] || fail "rows not told of the refusal"

# when a step fails, then the others run, it is named for the text, and the run fails
run purge "$views cold"
[ "$code" = 1 ] || fail "a failed step exits $code"
[ "$(cat "$tmp"/out/*/failed)" = "views-cold-medium
views-cold-large" ] || fail "the failed steps are not named"
[ "$(called '^jfl-bench run')" = 6 ] || fail "a failed step stopped the others"
[ "$(called '^jfl-bench rows')" = 1 ] || fail "no text after a failed step"

# when the argument is neither, then nothing starts
run cold
[ "$code" = 2 ] || fail "an unknown argument exits $code"
[ ! -s "$tmp/calls" ] || fail "an unknown argument started something"
echo "bench-rows: ok"
