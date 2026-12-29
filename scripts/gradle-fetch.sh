#!/usr/bin/env bash
# Fetch a pinned Gradle for `just gradle-tests` (PROJ-01): it runs our init script over the fixture builds,
# and is never a part of jfl. Downloads the distribution from services.gradle.org, checks its SHA-256
# before it is moved into place, and prints its path. Apache-2.0; never vendored, linked or committed.
#
#   scripts/gradle-fetch.sh VERSION [--dest DIR] [--archive FILE]
#
# VERSION    one of the pinned ones below
# --dest     the directory it goes in (default: ${XDG_CACHE_HOME:-$HOME/.cache}/jfastlsp/gradle)
# --archive  check and take this file instead of downloading (offline use, the self-test)
#
# A cached archive is checked again on each call, and one that is not the pinned one is refused; so the caller
# unpacks it each time, into a directory of its own. The checksums are those that Gradle publishes beside each
# archive (`<archive>.sha256`).
#
# Pinned by: scripts/test-gradle-fetch.sh
set -euo pipefail

die() { echo "gradle-fetch: $*" >&2; exit 1; }

case "${1:-}" in
  8.14.3) sha256="bd71102213493060956ec229d946beee57158dbd89d0e62b91bca0fa2c5f3531" ;;
  9.9.1) sha256="d8a18a7a841dd5df825d35a685fad6f2d7f12ac0c280e57b67c27b4a520ba228" ;;
  -h | --help) sed -n '2,16p' "$0"; exit 0 ;;
  *) die "no pinned Gradle is called '${1:-}'" ;;
esac
file="gradle-$1-bin.zip"
url="https://services.gradle.org/distributions/$file"
shift

dest=""
archive=""
while [ "$#" -gt 0 ]; do
  case "$1" in
    --dest) [ "$#" -ge 2 ] || die "--dest needs a value"; dest="$2"; shift 2 ;;
    --archive) [ "$#" -ge 2 ] || die "--archive needs a value"; archive="$2"; shift 2 ;;
    *) die "unknown argument: $1" ;;
  esac
done
if [ -z "$dest" ]; then
  cache="${XDG_CACHE_HOME:-}"
  [ -n "$cache" ] || cache="${HOME:?HOME is not set}/.cache"
  dest="$cache/jfastlsp/gradle"
fi

# check FILE: fail unless it is the pinned archive
check() {
  local actual
  if command -v sha256sum >/dev/null 2>&1; then actual="$(sha256sum "$1" | cut -d' ' -f1)"
  else actual="$(shasum -a 256 "$1" | cut -d' ' -f1)"; fi
  [ "$actual" = "$sha256" ] || die "checksum mismatch of $1: expected $sha256, got $actual"
}

zip="$dest/$file"
if [ -e "$zip" ]; then
  # In a subshell, whose `die` leaves this one to say what helps.
  (check "$zip") || die "the cached archive is not the pinned one; delete it, and the next run fetches it again: $zip"
  echo "$zip"
  exit 0
fi

mkdir -p "$dest"
work="$(mktemp -d "$dest/.gradle-fetch.XXXXXX")"
trap 'rm -rf "$work"; rmdir "$dest" 2>/dev/null || true' EXIT
if [ -z "$archive" ]; then
  echo "gradle-fetch: fetching $url" >&2
  curl --fail --silent --show-error --location --proto '=https' --tlsv1.2 \
    --retry 5 --retry-delay 10 --retry-max-time 120 --retry-all-errors --connect-timeout 20 \
    --output "$work/$file" "$url" \
    || die "the download failed and no copy of this version is cached: nothing was tested, and no code is at fault"
else
  [ -f "$archive" ] || die "no archive at $archive"
  cp "$archive" "$work/$file"
fi
check "$work/$file"
mv "$work/$file" "$zip"
echo "gradle-fetch: verified $file" >&2
echo "$zip"
