#!/bin/sh
# Agentic Word Clearing: fetch Webster's 1913 Unabridged (public domain)
# from Project Gutenberg, ebook 29765, and import it.
# Usage: scripts/fetch-webster-1913.sh [path-to-awc]
# The dictionary is downloaded to your own machine. It is not part of this
# repository. Run this once; the program never uses the network again.
set -u

AWC="${1:-awc}"
URLS="https://www.gutenberg.org/cache/epub/29765/pg29765.txt
https://www.gutenberg.org/files/29765/29765-0.txt
https://gutenberg.pglaf.org/2/9/7/6/29765/29765-0.txt
https://www.mirrorservice.org/sites/ftp.ibiblio.org/pub/docs/books/gutenberg/2/9/7/6/29765/29765-0.txt"
MIN_BYTES=20000000
EXPECTED_SHA256=4d9c7a6f3b27add378aea8db3afc4d9190c2f4a6bd4341755b514155ab91873a

if ! command -v "$AWC" >/dev/null 2>&1 && [ ! -x "$AWC" ]; then
  echo "fetch: cannot find the awc program ($AWC). Build it first: cargo build --release" >&2
  echo "fetch: then run: scripts/fetch-webster-1913.sh target/release/awc" >&2
  exit 2
fi

TMP="$(mktemp -d 2>/dev/null)" || { echo "fetch: cannot make a temporary folder" >&2; exit 5; }
trap 'rm -rf "$TMP"' EXIT INT TERM
OUT="$TMP/pg29765.txt"

get() {
  if command -v curl >/dev/null 2>&1; then
    curl -fsSL --retry 2 --max-time 900 -o "$OUT" "$1"
  elif command -v wget >/dev/null 2>&1; then
    wget -q -T 900 -O "$OUT" "$1"
  else
    echo "fetch: neither curl nor wget is installed" >&2
    exit 2
  fi
}

sha256_of() {
  if command -v shasum >/dev/null 2>&1; then
    shasum -a 256 "$1" | awk '{print $1}'
  elif command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | awk '{print $1}'
  else
    return 1
  fi
}

ok=0
for url in $URLS; do
  echo "fetch: trying $url"
  rm -f "$OUT"
  if ! get "$url"; then
    echo "fetch: that address did not answer; trying the next one" >&2
    continue
  fi
  size=$(wc -c < "$OUT" | tr -d ' ')
  if [ "$size" -lt "$MIN_BYTES" ]; then
    echo "fetch: got only $size bytes (the dictionary is about 28 MB); the site may be down for maintenance. Trying the next one" >&2
    continue
  fi
  if ! grep -q '^\*\*\* START OF' "$OUT"; then
    echo "fetch: the file has no '*** START OF' line; it is not the dictionary. Trying the next one" >&2
    continue
  fi
  got_hash=$(sha256_of "$OUT") || got_hash=""
  if [ -n "$got_hash" ]; then
    echo "fetch: sha256 $got_hash"
    if [ "$got_hash" = "$EXPECTED_SHA256" ]; then
      echo "fetch: sha256 matches the recorded copy"
    else
      echo "fetch: note: sha256 differs from the recorded copy ($EXPECTED_SHA256); Gutenberg re-issues files, so it is accepted" >&2
    fi
  else
    echo "fetch: note: no sha256 tool found; the hash was not checked" >&2
  fi
  ok=1
  break
done

if [ "$ok" -ne 1 ]; then
  echo "fetch: the dictionary could not be downloaded from any address. Nothing was changed. Try again later." >&2
  exit 5
fi

echo "fetch: downloaded $size bytes; importing"
"$AWC" import-webster "$OUT"
