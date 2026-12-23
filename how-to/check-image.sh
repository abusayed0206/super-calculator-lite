#!/usr/bin/env bash
# Says which calculator an image belongs to, using how-to/images.csv.
# Usage: how-to/check-image.sh <file> [--install]
# Exit codes: 0 known file, 1 unknown or bad file, 2 bad usage.
set -u
cd "$(dirname "$0")/.." || exit 2
csv=how-to/images.csv

if [ $# -lt 1 ]; then
  echo "Says which calculator an image belongs to, using how-to/images.csv."
  echo "Usage: how-to/check-image.sh <file> [--install]"
  echo "Exit codes: 0 known file, 1 unknown or bad file, 2 bad usage."
  exit 2
fi
file=$1
install=no
[ "${2:-}" = "--install" ] && install=yes

if [ ! -f "$file" ]; then
  echo "No such file: $file"
  exit 1
fi

bytes=$(wc -c < "$file" | tr -d ' ')
sha256=$(sha256sum "$file" | cut -d' ' -f1)
sha1=$(sha1sum "$file" | cut -d' ' -f1)
md5=$(md5sum "$file" | cut -d' ' -f1)

echo "file   $file"
echo "bytes  $bytes"
echo "sha256 $sha256"
echo "sha1   $sha1"
echo "md5    $md5"
echo

matches=$(awk -F, -v h="$sha256" 'NR > 1 && $7 == h' "$csv")
if [ -z "$matches" ]; then
  echo "No row in $csv has this SHA-256, so the app will refuse this file."
  same=$(awk -F, -v b="$bytes" 'NR > 1 && $6 == b { print "  " $1 " (" $2 ")" }' "$csv")
  count=$(echo "$same" | grep -c . || true)
  if [ "$count" -gt 0 ]; then
    echo
    echo "$count models in the table use $bytes bytes. Read the notes for each of them:"
    echo "$same" | head -n 12
    if [ "$count" -gt 12 ]; then
      echo "  and $((count - 12)) more. List them all with:"
      echo "  awk -F, -v b=$bytes 'NR > 1 && \$6 == b' $csv"
    fi
  fi
  echo
  echo "Read how-to/AGENTS.md before you look for another copy."
  exit 1
fi

row=$(echo "$matches" | head -n 1)
id=$(echo "$row" | cut -d, -f1)
name=$(echo "$row" | cut -d, -f2)
maker=$(echo "$row" | cut -d, -f3)
version=$(echo "$row" | cut -d, -f4)
path=$(echo "$row" | cut -d, -f5)
others=$(echo "$matches" | tail -n +2 | cut -d, -f1 | tr '\n' ' ')

echo "match  $name ($maker, $version)"
echo "id     $id"
echo "target $path"
if [ -n "$others" ]; then
  echo "also   the same file opens as: $(echo $others)"
fi

if [ "$install" = yes ]; then
  mkdir -p "$(dirname "$path")"
  cp "$file" "$path"
  echo
  echo "Copied to $path"
  echo "Start the app and open $name, or run:"
  echo "  cargo run --release -p super-calculator -- --firmware $path"
else
  echo
  echo "To place it, run:"
  echo "  how-to/check-image.sh \"$file\" --install"
fi
exit 0
