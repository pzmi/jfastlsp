#!/usr/bin/env bash
# Self-test of scripts/gradle-fetch.sh (PROJ-01), without the network: a stand-in file with its checksum
# rewritten into a copy of the script checks that nothing unverified is put or left in place. The real
# fetch is `just gradle-tests`'s.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -P)"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
fail() { echo "FAIL: $*" >&2; exit 1; }
sha256_of() {
  if command -v sha256sum >/dev/null 2>&1; then sha256sum "$1" | cut -d' ' -f1
  else shasum -a 256 "$1" | cut -d' ' -f1; fi
}

echo zip >"$tmp/good.zip"
echo other >"$tmp/tampered.zip"
script="$tmp/gradle-fetch.sh"
sed -e "s/^\(  8.14.3) sha256=\)\"[0-9a-f]*\"/\1\"$(sha256_of "$tmp/good.zip")\"/" "$here/gradle-fetch.sh" >"$script"
dest="$tmp/cache/gradle"
err="$tmp/err"

# given a file that is not the pinned one, when fetched, then it is refused and nothing is in place
if bash "$script" 8.14.3 --dest "$dest" --archive "$tmp/tampered.zip" >"$tmp/out" 2>"$err"; then fail "tampered file accepted"; fi
grep -q "checksum mismatch" "$err" || fail "tampered: wrong reason"
[ ! -s "$tmp/out" ] || fail "tampered: a path was printed"
[ ! -e "$dest" ] || fail "tampered file left something behind"

# given the archive of one version, when it is given for the other, then it is refused
if bash "$script" 9.9.1 --dest "$dest" --archive "$tmp/good.zip" >"$tmp/out" 2>"$err"; then fail "another version's file accepted"; fi
grep -q "checksum mismatch" "$err" || fail "another version: wrong reason"

# given a version that is not pinned, when fetched, then it is refused before anything is downloaded
mkdir "$tmp/bin"
printf '#!/bin/sh\necho "$@" >"%s"\nexit 22\n' "$tmp/asked" >"$tmp/bin/curl"
chmod +x "$tmp/bin/curl"
if PATH="$tmp/bin:$PATH" bash "$script" 8.0 --dest "$dest" >"$tmp/out" 2>"$err"; then fail "a version that is not pinned accepted"; fi
grep -q "no pinned Gradle is called '8.0'" "$err" || fail "not pinned: wrong reason"
[ ! -e "$tmp/asked" ] || fail "not pinned, and still downloaded"

# given a download that fails, when fetched with nothing cached, then it says that the download failed
if PATH="$tmp/bin:$PATH" bash "$script" 8.14.3 --dest "$tmp/none" >"$tmp/out" 2>"$err"; then fail "failed download accepted"; fi
grep -q "download failed.*nothing was tested" "$err" || fail "failed download: wrong reason"
grep -q "https://services.gradle.org/distributions/gradle-8.14.3-bin.zip" "$tmp/asked" || fail "failed download: wrong address"
[ ! -e "$tmp/none" ] || fail "failed download left a directory"

# given the pinned file, when fetched, then it is in place and its path is printed
zip="$(bash "$script" 8.14.3 --dest "$dest" --archive "$tmp/good.zip" 2>"$err")" || { cat "$err" >&2; fail "fetch"; }
cmp -s "$zip" "$tmp/good.zip" || fail "the printed path is not the file"

# when fetched again, then nothing is downloaded and the same path is printed
[ "$(PATH="$tmp/bin:$PATH" bash "$script" 8.14.3 --dest "$dest" 2>"$err")" = "$zip" ] || fail "second fetch"

# given a cached file that was changed, when fetched, then it is refused
echo more >>"$zip"
if bash "$script" 8.14.3 --dest "$dest" --archive "$tmp/good.zip" >"$tmp/out" 2>"$err"; then fail "changed cached file accepted"; fi
grep -q "delete it.*$zip" "$err" || fail "changed cached file: not said what helps"

[ -z "$(find "$dest" -maxdepth 1 -name '.gradle-fetch.*')" ] || fail "work directory left behind"
echo "test-gradle-fetch: ok" >&2
