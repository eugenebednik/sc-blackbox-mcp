#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 eugenebednik and contributors
# SPDX-License-Identifier: MIT

# Makes one release archive: the program, and the texts that must go along with it.
#
#   scripts/ci/package.sh <system> <built program> <folder for the archive>
#   scripts/ci/package.sh skill <folder for the archive>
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
#   logo/logo.svg                 the logo that README.md shows at its top, for a dark
#   logo/logo-light.svg           and for a light ground, where README.md looks for it
#   sdk/<release>/LICENSE         CIG's licence and notice, unchanged: the program
#   sdk/<release>/NOTICE          contains CIG's crates and documents, and CIG's licence
#   sdk/<release>/PROVENANCE.md   asks that both go along with every copy
#   THIRD-PARTY-NOTICES.txt       the licences of the other crates built into the program
#
# The second form makes sc-blackbox-skill.zip: the folder skills/sc-blackbox, with the
# files that git tracks there.
#
# The same files give the same archive, byte for byte. Every file and folder in it has
# the time of the newest commit (or SOURCE_DATE_EPOCH, when it is set), the owner 0, the
# permissions 755 for folders and programs and 644 for the rest, and the archive lists
# them in one fixed order. gzip leaves out the name and the time of its input. zip runs
# with the time zone UTC, because a zip archive holds local times. Both compress as much
# as they can (-9).
#
# Every archive is made on Linux, whatever system its program is for, with GNU tar, GNU
# gzip and Info-ZIP zip: other tools write other bytes. The script stops when one of
# them is another.
#
# Used by .github/workflows/release.yml. It prints the path of the archive it made.

set -euo pipefail

usage() {
  echo "Usage: scripts/ci/package.sh <system> <built program> <folder for the archive>" >&2
  echo "       scripts/ci/package.sh skill <folder for the archive>" >&2
  exit 2
}

if [ "${1:-}" = skill ]; then
  [ "$#" -eq 2 ] || usage
  system=skill
  program=""
  out="$2"
  name="sc-blackbox-skill"
else
  [ "$#" -eq 3 ] || usage
  system="$1"
  program="$2"
  out="$3"
  name="sc-blackbox-mcp-$system"
fi

cd "$(git rev-parse --show-toplevel)"

missing() {
  echo "package: $1 is missing. $2" >&2
  exit 1
}

# The tools that write the same bytes for the same files.
tar --version 2>/dev/null | head -n 1 | grep -q 'GNU tar' ||
  missing "GNU tar" "The archives are made on Linux, where tar is GNU tar."
gzip --version 2>/dev/null | head -n 1 | grep -q '^gzip ' ||
  missing "GNU gzip" "The archives are made on Linux, where gzip is GNU gzip."
zip -v 2>/dev/null | grep -q 'Info-ZIP' ||
  missing "zip (Info-ZIP)" "Install it with your system's packages, for example: sudo apt install zip"

echo "Archive tools: $(tar --version | head -n 1), $(gzip --version | head -n 1), $(zip -v | grep -o 'Zip [0-9.]*' | head -n 1)" >&2

epoch="${SOURCE_DATE_EPOCH:-$(git log -1 --format=%ct)}"

mkdir -p "$out"
out="$(cd "$out" && pwd)"
stage="$out/$name.unpacked"
rm -rf "$stage"
mkdir -p "$stage"

if [ "$system" = skill ]; then
  [ -f skills/sc-blackbox/SKILL.md ] || missing "skills/sc-blackbox/SKILL.md" "Without it there is no skill to attach."
  git ls-files -z -- skills/sc-blackbox | tar --null -T - -cf - | tar -xf - -C "$stage" --strip-components=1
else
  [ -f "$program" ] || missing "$program" "Build the program first: bash scripts/ci/build-release.sh $system"
  cp "$program" "$stage/"
  chmod 0755 "$stage/$(basename "$program")"

  for file in README.md LICENSE LICENSING.md; do
    [ -f "$file" ] || missing "$file" "Every archive carries it: a release without it would be wrong."
    cp "$file" "$stage/"
  done

  # The two drawings of the logo that README.md shows at its top, in the folder it names.
  mkdir -p "$stage/logo"
  for file in logo/logo.svg logo/logo-light.svg; do
    [ -f "$file" ] || missing "$file" "README.md shows it at its top: without it, the README in the archive shows a broken picture."
    cp "$file" "$stage/$file"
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
fi

# The same permissions and the same time for every entry, whatever the copies got here.
find "$stage" -type d -exec chmod 0755 {} +
find "$stage" -type f ! -perm -u+x -exec chmod 0644 {} +
find "$stage" -type f -perm -u+x -exec chmod 0755 {} +
find "$stage" -exec touch -h -d "@$epoch" {} +

# Every entry by its path inside the archive, in one fixed order. Everything at the top
# of the folder goes to the top of the archive, so that "tar -xzf <archive>
# sc-blackbox-mcp" finds the program.
cd "$stage"
entries="$out/$name.entries"
find . -mindepth 1 | sed 's#^\./##' | LC_ALL=C sort > "$entries"

case "$system" in
  windows-* | skill)
    archive="$name.zip"
    rm -f "$out/$archive"
    TZ=UTC zip -X -q -9 "$out/$archive" -@ < "$entries"
    ;;
  *)
    archive="$name.tar.gz"
    tar --create --format=gnu --no-recursion --owner=0 --group=0 --numeric-owner \
      --mtime="@$epoch" --files-from="$entries" | gzip -n -9 > "$out/$archive"
    ;;
esac

cd "$out"
rm -rf "$stage" "$entries"
echo "$out/$archive"
