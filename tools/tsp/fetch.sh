#!/usr/bin/env bash
# Fetch the TSP speech database (P. Kabal, McGill University, v2 2018-11; CC BY 4.0 / Simplified
# BSD, "Copyright (c) 2018 Peter Kabal") at 48 kHz, for `chimera compare tsp`.
#   tools/tsp/fetch.sh [dir]     (default ~/datasets/tsp; the files land in <dir>/48k/<speaker>/)
set -euo pipefail
dir="${1:-$HOME/datasets/tsp}"
url="https://www.mmsp.ece.mcgill.ca/Documents/Data/TSP-Speech-Database/48k.zip"
sha="9cfb3a3a13014c8ff90770a5d1923f376da73ac927b9100f09826f60cf06cf43"
# sha256sum is GNU coreutils; macOS ships shasum
sha256_ok() { if command -v sha256sum >/dev/null 2>&1; then echo "$1  $2" | sha256sum -c --status 2>/dev/null; else echo "$1  $2" | shasum -a 256 -c --status 2>/dev/null; fi; }
mkdir -p "$dir"
cd "$dir"
if ! sha256_ok "$sha" 48k.zip; then
  echo "downloading 48k.zip (254 MB) to $dir"
  curl -fL -C - -o 48k.zip "$url"
  sha256_ok "$sha" 48k.zip || { echo "48k.zip: unexpected sha256" >&2; exit 1; }
fi
unzip -qo 48k.zip
echo "unpacked $(find 48k -name '*.wav' | wc -l) recordings to $dir/48k"
