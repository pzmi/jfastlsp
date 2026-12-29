#!/usr/bin/env bash
# Fetch the pinned JDK 27 that `just jdk-names` makes and compares the table of the JDK's names with (PROJ-04): its
# lib/ct.sym has releases 8 to 27. Checks the archive's SHA-256 before anything unpacks it, and prints the JDK's
# directory. Linux x64 only. Never a part of jfl, and nothing of it is committed but the table's names.
#
#   scripts/jdk-names-fetch.sh [--dest DIR] [--archive FILE]
#
# --dest     the JDK's directory (default: ${XDG_CACHE_HOME:-$HOME/.cache}/jfastlsp/jdk-names/<version>)
# --archive  check and unpack this file instead of downloading (offline use)
#
# A download is tried once: a refusal, a 429 too, is a failure and not waited out.
#
# Pinned by: scripts/test-jdk-names-fetch.sh
set -euo pipefail

JDK_VERSION="27.0.1.1_4"
JDK_SHA256="005e57ee860978acfeeff1be2b30f770664fe2b941e9b803c61c76992086d107"
JDK_FILE="OpenJDK27U-jdk_x64_linux_hotspot_${JDK_VERSION}.tar.gz"
JDK_URL="https://github.com/adoptium/temurin27-binaries/releases/download/jdk-27.0.1.1%2B4/${JDK_FILE}"

die() { echo "jdk-names-fetch: $*" >&2; exit 1; }

dest=""
archive=""
while [ "$#" -gt 0 ]; do
  case "$1" in
    --dest) [ "$#" -ge 2 ] || die "--dest needs a value"; dest="$2"; shift 2 ;;
    --archive) [ "$#" -ge 2 ] || die "--archive needs a value"; archive="$2"; shift 2 ;;
    -h | --help) sed -n '2,11p' "$0"; exit 0 ;;
    *) die "unknown argument: $1" ;;
  esac
done
[ "$(uname -sm)" = "Linux x86_64" ] || die "the pinned JDK is for Linux x64, not $(uname -sm)"
if [ -z "$dest" ]; then
  cache="${XDG_CACHE_HOME:-}"
  [ -n "$cache" ] || cache="${HOME:?HOME is not set}/.cache"
  dest="$cache/jfastlsp/jdk-names/$JDK_VERSION"
fi
if [ -e "$dest" ]; then
  # Put in place whole, after its check, or not at all.
  [ "$(cat "$dest/.verified" 2>/dev/null)" = "$JDK_SHA256" ] || die "not the pinned JDK, and not replaced: $dest"
  echo "$dest"
  exit 0
fi

mkdir -p "$(dirname "$dest")"
work="$(mktemp -d "$(dirname "$dest")/.jdk-names-fetch.XXXXXX")"
trap 'rm -rf "$work"' EXIT
if [ -z "$archive" ]; then
  echo "jdk-names-fetch: fetching $JDK_URL" >&2
  archive="$work/$JDK_FILE"
  curl --fail --silent --show-error --location --proto '=https' --tlsv1.2 --connect-timeout 20 --max-time 600 \
    --output "$archive" "$JDK_URL" || die "the download failed: nothing was compared, and no code is at fault"
fi
if command -v sha256sum >/dev/null 2>&1; then actual="$(sha256sum "$archive" | cut -d' ' -f1)"
else actual="$(shasum -a 256 "$archive" | cut -d' ' -f1)"; fi
[ "$actual" = "$JDK_SHA256" ] || die "checksum mismatch of $archive: expected $JDK_SHA256, got $actual"
mkdir "$work/jdk"
tar -xzf "$archive" -C "$work/jdk" --strip-components=1
echo "$JDK_SHA256" >"$work/jdk/.verified"
mv "$work/jdk" "$dest"
echo "jdk-names-fetch: verified $JDK_VERSION" >&2
echo "$dest"
