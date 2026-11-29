#!/bin/sh
# Agentic Word Clearing: fetch the English Wiktionary data, once.
# The file is kaikki.org's JSONL extract of the English Wiktionary; it holds
# the senses, the tags and the etymologies (derivations). Licence: Creative
# Commons Attribution-ShareAlike 4.0 (CC BY-SA).
# Usage: scripts/fetch-wiktionary.sh [path-to-awc]
# The file is larger than 2 GB; make sure there is room for it and for the
# dictionary the import writes. It is downloaded to your own machine and is
# not part of this repository. Run this once; the program never uses the
# network again.
set -u

AWC="${1:-awc}"
URL="https://kaikki.org/dictionary/English/kaikki.org-dictionary-English.jsonl"
MIN_BYTES=200000000

if ! command -v "$AWC" >/dev/null 2>&1 && [ ! -x "$AWC" ]; then
  echo "fetch: cannot find the awc program ($AWC). Build it first: cargo build --release" >&2
  echo "fetch: then run: scripts/fetch-wiktionary.sh target/release/awc" >&2
  exit 2
fi

TMP="$(mktemp -d 2>/dev/null)" || { echo "fetch: cannot make a temporary folder" >&2; exit 5; }
trap 'rm -rf "$TMP"' EXIT INT TERM
OUT="$TMP/kaikki.org-dictionary-English.jsonl"

get() {
  if command -v curl >/dev/null 2>&1; then
    curl -fsSL --retry 2 --max-time 3600 -o "$OUT" "$1"
  elif command -v wget >/dev/null 2>&1; then
    wget -q -T 3600 -O "$OUT" "$1"
  else
    echo "fetch: neither curl nor wget is installed" >&2
    exit 2
  fi
}

echo "fetch: downloading $URL (more than 2 GB)"
if ! get "$URL"; then
  echo "fetch: the file could not be downloaded. Nothing was changed. Try again later." >&2
  exit 5
fi
size=$(wc -c < "$OUT" | tr -d ' ')
if [ "$size" -lt "$MIN_BYTES" ]; then
  echo "fetch: got only $size bytes; the file is larger. The download was cut short. Nothing was changed." >&2
  exit 5
fi
if [ "$(head -c 1 "$OUT")" != "{" ]; then
  echo "fetch: the file does not begin with a JSON line. Nothing was changed." >&2
  exit 5
fi

echo "fetch: importing (this can take several minutes)"
"$AWC" import-wiktionary "$OUT"
