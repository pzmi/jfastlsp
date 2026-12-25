#!/usr/bin/env bash
# Fetch the pinned Lombok for `just precision lombok` (PROJ-06): its processor is the oracle of what
# Lombok adds, never a part of jfl. Downloads the JAR from Maven Central, checks its SHA-256 before it is
# moved into place, and prints its path. MIT; never vendored, linked or committed.
#
#   scripts/lombok-fetch.sh [--dest DIR] [--archive FILE]
#
# --dest     the directory it goes in (default: ${XDG_CACHE_HOME:-$HOME/.cache}/jfastlsp/lombok)
# --archive  check and take this file instead of downloading (offline use, the self-test)
#
# A cached JAR is checked again on each call, and one that is not the pinned one is refused. A download is tried
# again for two minutes at most, as Maven Central refuses a busy address for a while (429).
#
# Pinned by: scripts/test-lombok-fetch.sh
set -euo pipefail

LOMBOK_VERSION="1.18.38"
LOMBOK_SHA256="1e1e427c36ff63c44fd30ef292d9e773ea3154460ab6265d3fed7e6f5bc50fb9"
LOMBOK_FILE="lombok-${LOMBOK_VERSION}.jar"
LOMBOK_URL="https://repo1.maven.org/maven2/org/projectlombok/lombok/${LOMBOK_VERSION}/${LOMBOK_FILE}"

die() { echo "lombok-fetch: $*" >&2; exit 1; }

dest=""
archive=""
while [ "$#" -gt 0 ]; do
  case "$1" in
    --dest) [ "$#" -ge 2 ] || die "--dest needs a value"; dest="$2"; shift 2 ;;
    --archive) [ "$#" -ge 2 ] || die "--archive needs a value"; archive="$2"; shift 2 ;;
    -h | --help) sed -n '2,14p' "$0"; exit 0 ;;
    *) die "unknown argument: $1" ;;
  esac
done
if [ -z "$dest" ]; then
  cache="${XDG_CACHE_HOME:-}"
  [ -n "$cache" ] || cache="${HOME:?HOME is not set}/.cache"
  dest="$cache/jfastlsp/lombok"
fi

# check FILE: fail unless it is the pinned JAR
check() {
  local actual
  if command -v sha256sum >/dev/null 2>&1; then actual="$(sha256sum "$1" | cut -d' ' -f1)"
  else actual="$(shasum -a 256 "$1" | cut -d' ' -f1)"; fi
  [ "$actual" = "$LOMBOK_SHA256" ] || die "checksum mismatch of $1: expected $LOMBOK_SHA256, got $actual"
}

jar="$dest/$LOMBOK_FILE"
if [ -e "$jar" ]; then
  # In a subshell, whose `die` leaves this one to say what helps.
  (check "$jar") || die "the cached JAR is not the pinned one; delete it, and the next run fetches it again: $jar"
  echo "$jar"
  exit 0
fi

mkdir -p "$dest"
work="$(mktemp -d "$dest/.lombok-fetch.XXXXXX")"
# A directory left empty would be kept by CI's cache as if it held the JAR.
trap 'rm -rf "$work"; rmdir "$dest" 2>/dev/null || true' EXIT
if [ -z "$archive" ]; then
  echo "lombok-fetch: fetching $LOMBOK_URL" >&2
  curl --fail --silent --show-error --location --proto '=https' --tlsv1.2 \
    --retry 5 --retry-delay 10 --retry-max-time 120 --retry-all-errors --connect-timeout 20 \
    --output "$work/$LOMBOK_FILE" "$LOMBOK_URL" \
    || die "the download failed and no copy of this version is cached: nothing was measured, and no code is at fault"
else
  [ -f "$archive" ] || die "no archive at $archive"
  cp "$archive" "$work/$LOMBOK_FILE"
fi
check "$work/$LOMBOK_FILE"
mv "$work/$LOMBOK_FILE" "$jar"
echo "lombok-fetch: verified $LOMBOK_VERSION" >&2
echo "$jar"
