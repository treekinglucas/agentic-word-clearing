#!/bin/sh
# Agentic Word Clearing: fetch the Simple English Wiktionary dump, once.
# Simple English Wiktionary is the simplest dictionary this program ranks, and
# the one the source's step 7 points to when a clearing keeps sending you into
# other words. Licence: Creative Commons Attribution-ShareAlike 4.0 (CC BY-SA).
# Usage: scripts/fetch-simple-wiktionary.sh [path-to-awc]
# The dump is downloaded and decompressed on your own machine; it is not part
# of this repository. Run this once; the program never uses the network again.
set -u

AWC="${1:-awc}"
URL="https://dumps.wikimedia.org/simplewiktionary/latest/simplewiktionary-latest-pages-articles.xml.bz2"
MIN_BYTES=5000000

if ! command -v "$AWC" >/dev/null 2>&1 && [ ! -x "$AWC" ]; then
  echo "fetch: cannot find the awc program ($AWC). Build it first: cargo build --release" >&2
  echo "fetch: then run: scripts/fetch-simple-wiktionary.sh target/release/awc" >&2
  exit 2
fi
if ! command -v bunzip2 >/dev/null 2>&1; then
  echo "fetch: bunzip2 is not installed; it comes with bzip2" >&2
  exit 2
fi

TMP="$(mktemp -d 2>/dev/null)" || { echo "fetch: cannot make a temporary folder" >&2; exit 5; }
trap 'rm -rf "$TMP"' EXIT INT TERM
OUT="$TMP/simplewiktionary.xml.bz2"
XML="$TMP/simplewiktionary.xml"

get() {
  if command -v curl >/dev/null 2>&1; then
    curl -fsSL --retry 2 --max-time 1800 -o "$OUT" "$1"
  elif command -v wget >/dev/null 2>&1; then
    wget -q -T 1800 -O "$OUT" "$1"
  else
    echo "fetch: neither curl nor wget is installed" >&2
    exit 2
  fi
}

echo "fetch: downloading $URL"
if ! get "$URL"; then
  echo "fetch: the dump could not be downloaded. Nothing was changed. Try again later." >&2
  exit 5
fi
size=$(wc -c < "$OUT" | tr -d ' ')
if [ "$size" -lt "$MIN_BYTES" ]; then
  echo "fetch: got only $size bytes; the dump is larger. The download was cut short. Nothing was changed." >&2
  exit 5
fi
if [ "$(head -c 3 "$OUT")" != "BZh" ]; then
  echo "fetch: the file is not bzip2 data. Nothing was changed." >&2
  exit 5
fi

echo "fetch: decompressing"
if ! bunzip2 -c "$OUT" > "$XML"; then
  echo "fetch: the dump could not be decompressed. Nothing was changed." >&2
  exit 5
fi

echo "fetch: importing (this takes a few minutes)"
"$AWC" import-simple-wiktionary "$XML"
