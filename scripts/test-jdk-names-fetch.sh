#!/usr/bin/env bash
# Self-test of scripts/jdk-names-fetch.sh (PROJ-04), without the network: a stand-in archive with its checksum rewritten
# into a copy of the script checks that nothing unverified is unpacked or left in place, and that a download is tried
# once. The real fetch is `bash scripts/jdk-names-fetch.sh`, which `just jdk-names check table` runs.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -P)"
script="$here/jdk-names-fetch.sh"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
fail() { echo "FAIL: $*" >&2; exit 1; }
sha256_of() {
  if command -v sha256sum >/dev/null 2>&1; then sha256sum "$1" | cut -d' ' -f1
  else shasum -a 256 "$1" | cut -d' ' -f1; fi
}

mkdir -p "$tmp/jdk-27/bin" "$tmp/bin" "$tmp/elsewhere"
echo java >"$tmp/jdk-27/bin/java"
tar -czf "$tmp/good.tar.gz" -C "$tmp" jdk-27
echo other >"$tmp/jdk-27/bin/java"
tar -czf "$tmp/tampered.tar.gz" -C "$tmp" jdk-27
# The script takes the pinned platform alone, and this test runs on each that has the gate.
printf '#!/bin/sh\necho "Linux x86_64"\n' >"$tmp/bin/uname"
printf '#!/bin/sh\necho "Darwin arm64"\n' >"$tmp/elsewhere/uname"
printf '#!/bin/sh\necho "$@" >>"%s"\nexit 22\n' "$tmp/asked" >"$tmp/bin/curl"
# Unpacking is noted, so that a refusal is seen to come before it.
printf '#!/bin/sh\necho unpacked >>"%s"\nexec "%s" "$@"\n' "$tmp/unpacked" "$(command -v tar)" >"$tmp/bin/tar"
chmod +x "$tmp/bin/uname" "$tmp/bin/curl" "$tmp/bin/tar" "$tmp/elsewhere/uname"
test_script="$tmp/jdk-names-fetch.sh"
sed -e "s/^JDK_SHA256=.*/JDK_SHA256=\"$(sha256_of "$tmp/good.tar.gz")\"/" "$script" >"$test_script"
dest="$tmp/cache/jdk"
err="$tmp/err"
fetch() { PATH="$tmp/bin:$PATH" bash "$test_script" "$@" 2>"$err"; }

# given an archive that is not the pinned one, when fetched, then it is refused before it is unpacked, and nothing is left
if fetch --dest "$dest" --archive "$tmp/tampered.tar.gz" >"$tmp/out"; then fail "tampered archive accepted"; fi
grep -q "checksum mismatch" "$err" || fail "tampered: wrong reason"
[ ! -s "$tmp/out" ] || fail "tampered: a path was printed"
[ ! -e "$tmp/unpacked" ] || fail "tampered archive unpacked"
[ -z "$(find "$tmp/cache" -mindepth 1)" ] || fail "tampered archive left something behind"

# given a download that fails, when fetched, then it was tried once and says that no code is at fault
if fetch --dest "$dest" >"$tmp/out"; then fail "failed download accepted"; fi
grep -q "download failed.*no code is at fault" "$err" || fail "failed download: wrong reason"
[ "$(wc -l <"$tmp/asked" | tr -d ' ')" = 1 ] || fail "failed download: not tried once"
if grep -q -- "--retry" "$tmp/asked"; then fail "failed download: curl was told to try again"; fi
[ -z "$(find "$tmp/cache" -mindepth 1)" ] || fail "failed download left something behind"

# given another platform, when fetched, then it is refused with nothing downloaded
if PATH="$tmp/elsewhere:$tmp/bin:$PATH" bash "$test_script" --dest "$dest" >"$tmp/out" 2>"$err"; then fail "another platform accepted"; fi
grep -q "for Linux x64, not Darwin arm64" "$err" || fail "another platform: wrong reason"
[ "$(wc -l <"$tmp/asked" | tr -d ' ')" = 1 ] || fail "another platform: a download was tried"

# given the pinned archive, when fetched, then the JDK is in place and its path is printed
[ "$(fetch --dest "$dest" --archive "$tmp/good.tar.gz")" = "$dest" ] || { cat "$err" >&2; fail "fetch"; }
[ "$(cat "$dest/bin/java")" = java ] || fail "the JDK is not the archive's"
[ "$(find "$tmp/cache" -mindepth 1 -maxdepth 1)" = "$dest" ] || fail "work directory left behind"

# when fetched again, then nothing is downloaded or unpacked, and the same path is printed
[ "$(fetch --dest "$dest")" = "$dest" ] || fail "second fetch"
[ "$(wc -l <"$tmp/asked" | tr -d ' ')" = 1 ] || fail "second fetch: a download was tried"
[ "$(wc -l <"$tmp/unpacked" | tr -d ' ')" = 1 ] || fail "second fetch: unpacked again"

# given a directory that is not a verified JDK, when fetched, then it is refused and left as it was
echo else >"$dest/.verified"
if fetch --dest "$dest" --archive "$tmp/good.tar.gz" >"$tmp/out"; then fail "unverified directory accepted"; fi
grep -q "not the pinned JDK, and not replaced: $dest" "$err" || fail "unverified directory: wrong reason"
[ "$(cat "$dest/.verified")" = else ] || fail "unverified directory was changed"

echo "test-jdk-names-fetch: ok" >&2
