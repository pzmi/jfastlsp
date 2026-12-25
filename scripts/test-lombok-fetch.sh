#!/usr/bin/env bash
# Self-test of scripts/lombok-fetch.sh (PROJ-06), without the network: a stand-in file with its checksum
# rewritten into a copy of the script checks that nothing unverified is put or left in place. The real
# fetch is `bash scripts/lombok-fetch.sh`, which `just precision lombok` runs.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -P)"
script="$here/lombok-fetch.sh"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
fail() { echo "FAIL: $*" >&2; exit 1; }
sha256_of() {
  if command -v sha256sum >/dev/null 2>&1; then sha256sum "$1" | cut -d' ' -f1
  else shasum -a 256 "$1" | cut -d' ' -f1; fi
}

echo jar >"$tmp/good.jar"
echo other >"$tmp/tampered.jar"
test_script="$tmp/lombok-fetch.sh"
sed -e "s/^LOMBOK_SHA256=.*/LOMBOK_SHA256=\"$(sha256_of "$tmp/good.jar")\"/" "$script" >"$test_script"
dest="$tmp/cache/lombok"
err="$tmp/err"

# given a file that is not the pinned one, when fetched, then it is refused and nothing is in place
if bash "$test_script" --dest "$dest" --archive "$tmp/tampered.jar" >"$tmp/out" 2>"$err"; then fail "tampered file accepted"; fi
grep -q "checksum mismatch" "$err" || fail "tampered: wrong reason"
[ ! -s "$tmp/out" ] || fail "tampered: a path was printed"
[ ! -e "$dest" ] || fail "tampered file left something behind"

# given the pinned file, when fetched, then it is in place and its path is printed
jar="$(bash "$test_script" --dest "$dest" --archive "$tmp/good.jar" 2>"$err")" || { cat "$err" >&2; fail "fetch"; }
cmp -s "$jar" "$tmp/good.jar" || fail "the printed path is not the file"

# when fetched again, then it is a cached no-op that prints the same path
[ "$(bash "$test_script" --dest "$dest" --archive "$tmp/missing.jar" 2>"$err")" = "$jar" ] || fail "second fetch"

# given a cached file that was changed, when fetched, then it is refused
echo more >>"$jar"
if bash "$test_script" --dest "$dest" --archive "$tmp/good.jar" >"$tmp/out" 2>"$err"; then fail "changed cached file accepted"; fi
grep -q "checksum mismatch" "$err" || fail "changed cached file: wrong reason"
grep -q "delete it.*$jar" "$err" || fail "changed cached file: not said what helps"

# given a download that fails, when fetched with nothing cached, then it says that the download failed, having asked for more tries
mkdir "$tmp/bin"
printf '#!/bin/sh\necho "$@" >"%s"\nexit 22\n' "$tmp/asked" >"$tmp/bin/curl"
chmod +x "$tmp/bin/curl"
if PATH="$tmp/bin:$PATH" bash "$test_script" --dest "$tmp/none" >"$tmp/out" 2>"$err"; then fail "failed download accepted"; fi
grep -q "download failed.*nothing was measured" "$err" || fail "failed download: wrong reason"
grep -q -- "--retry 5" "$tmp/asked" || fail "failed download: no second try"
[ ! -e "$tmp/none" ] || fail "failed download left a directory, which a cache would keep"

# given the same with another version's JAR, when fetched, then it fails too, and only that JAR is there
mkdir "$tmp/older"
cp "$tmp/good.jar" "$tmp/older/lombok-0.0.1.jar"
if PATH="$tmp/bin:$PATH" bash "$test_script" --dest "$tmp/older" >"$tmp/out" 2>"$err"; then fail "failed download accepted beside an older JAR"; fi
grep -q "download failed.*nothing was measured" "$err" || fail "older JAR: wrong reason"
[ ! -s "$tmp/out" ] || fail "older JAR: a path was printed"
[ "$(find "$tmp/older" -mindepth 1)" = "$tmp/older/lombok-0.0.1.jar" ] || fail "older JAR: not left as it was"

# given the same with a cached JAR, when fetched, then nothing is downloaded
cp "$tmp/good.jar" "$jar"
[ "$(PATH="$tmp/bin:$PATH" bash "$test_script" --dest "$dest" 2>"$err")" = "$jar" ] || fail "cached, and still downloaded"

[ -z "$(find "$dest" -maxdepth 1 -name '.lombok-fetch.*')" ] || fail "work directory left behind"
echo "test-lombok-fetch: ok" >&2
