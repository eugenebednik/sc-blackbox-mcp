#!/usr/bin/env bash
# Makes one release archive: the program, and the texts that must go along with it.
#
#   scripts/ci/package.sh <system> <built program> <folder for the archive>
#
# <system> is the system as the download is named: windows-x86_64, macos-arm64,
# macos-x86_64 or linux-x86_64. The archive is sc-blackbox-mcp-<system>.zip for Windows
# and sc-blackbox-mcp-<system>.tar.gz for the others. The program is at the top of the
# archive, so that it can be taken out by its name alone:
#
#   sc-blackbox-mcp               the program (sc-blackbox-mcp.exe on Windows)
#   README.md                     what it does, its limits, what it does with data
#   LICENSE                       this project's own licence
#   LICENSING.md                  which parts are CIG's, and under which terms
#   sdk/<release>/LICENSE         CIG's licence and notice, unchanged: the program
#   sdk/<release>/NOTICE          contains CIG's crates and documents, and CIG's licence
#   sdk/<release>/PROVENANCE.md   asks that both go along with every copy
#   THIRD-PARTY-NOTICES.txt       the licences of the other crates built into the program
#
# Used by .github/workflows/release.yml. It prints the path of the archive it made.

set -euo pipefail

if [ "$#" -ne 3 ]; then
  echo "Usage: scripts/ci/package.sh <system> <built program> <folder for the archive>" >&2
  exit 2
fi

system="$1"
program="$2"
out="$3"
name="sc-blackbox-mcp-$system"

cd "$(git rev-parse --show-toplevel)"

missing() {
  echo "package: $1 is missing. $2" >&2
  exit 1
}

[ -f "$program" ] || missing "$program" "Build the program first: cargo build --release --locked"

mkdir -p "$out"
out="$(cd "$out" && pwd)"
stage="$out/$name.unpacked"
rm -rf "$stage"
mkdir -p "$stage"
cp "$program" "$stage/"

for file in README.md LICENSE LICENSING.md; do
  [ -f "$file" ] || missing "$file" "Every archive carries it: a release without it would be wrong."
  cp "$file" "$stage/"
done

releases=0
for folder in sdk/*/; do
  folder="${folder%/}"
  [ -d "$folder" ] || continue
  mkdir -p "$stage/$folder"
  for file in LICENSE NOTICE PROVENANCE.md; do
    [ -f "$folder/$file" ] || missing "$folder/$file" "CIG's licence and notice go along with every copy of CIG's files."
    cp "$folder/$file" "$stage/$folder/$file"
  done
  releases=$((releases + 1))
done
[ "$releases" -gt 0 ] || missing "sdk/<release>/" "The copies of CIG's SDK files, with CIG's licence, belong there."

node scripts/ci/third-party-notices.mjs "$stage/THIRD-PARTY-NOTICES.txt" >&2

# Everything at the top of the folder goes to the top of the archive, by name, so that
# "tar -xzf <archive> sc-blackbox-mcp" finds the program.
cd "$stage"
contents=(*)

case "$system" in
  windows-*)
    archive="$name.zip"
    rm -f "$out/$archive"
    if command -v 7z >/dev/null 2>&1; then
      7z a -tzip -bso0 -bsp0 "$out/$archive" "${contents[@]}"
    elif command -v zip >/dev/null 2>&1; then
      zip -r -q -X "$out/$archive" "${contents[@]}"
    else
      echo "package: neither 7z nor zip is here to make $archive." >&2
      exit 1
    fi
    ;;
  *)
    archive="$name.tar.gz"
    # COPYFILE_DISABLE keeps macOS from adding its own hidden files to the archive.
    COPYFILE_DISABLE=1 tar -czf "$out/$archive" "${contents[@]}"
    ;;
esac

cd "$out"
rm -rf "$stage"
echo "$out/$archive"
