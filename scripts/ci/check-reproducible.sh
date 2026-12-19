#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 eugenebednik and contributors
# SPDX-License-Identifier: MIT

# Builds the program a second time, somewhere else, and fails unless it has exactly the
# bytes of the first build.
#
#   scripts/ci/check-reproducible.sh <system> <program built by build-release.sh>
#
# The second build runs on a copy of the files that git tracks here, in another folder
# with another name, with another CARGO_HOME, another HOME and a Rust that rustup
# installs anew into another RUSTUP_HOME. For Linux the copy is built in the same
# container image, with another CARGO_HOME inside it. So a path, a time or anything
# else of the first build that gets into the program shows up as a difference.
#
# Used by .github/workflows/ci.yml, on every change to the code, and by release.yml,
# before anything is published. It needs what build-release.sh needs, and the internet,
# to fetch the crates and Rust again: about as long as the first build.

set -euo pipefail

if [ "$#" -ne 2 ]; then
  echo "Usage: scripts/ci/check-reproducible.sh <system> <program built by build-release.sh>" >&2
  exit 2
fi
system="$1"
first="$2"

cd "$(git rev-parse --show-toplevel)"
[ -f "$first" ] || { echo "check-reproducible: $first is missing. Build it first: bash scripts/ci/build-release.sh $system" >&2; exit 1; }

sha256() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | cut -d ' ' -f 1
  else
    shasum -a 256 "$1" | cut -d ' ' -f 1
  fi
}

# On a computer of your own the second build goes into a new temporary folder, which is
# removed when the two builds are the same: it holds a copy, the crates and a Rust.
if [ -n "${RUNNER_TEMP:-}" ]; then
  base="$RUNNER_TEMP"
  if command -v cygpath >/dev/null 2>&1; then base="$(cygpath -u "$base")"; fi
  base="$base/second-build"
  mkdir -p "$base"
  temporary=false
else
  base="$(mktemp -d)"
  temporary=true
fi
other="$base/elsewhere/another-copy"
mkdir -p "$other"

# Windows programs such as cargo and rustup want paths with backslashes.
native_path() {
  if command -v cygpath >/dev/null 2>&1; then cygpath -w "$1"; else printf '%s\n' "$1"; fi
}

# The files that git tracks, as they are in this folder.
git ls-files -z | tar --null -T - -cf - | tar -xf - -C "$other"
mkdir -p "$base/home"

echo "Second build of $system in $other" >&2
second_path="$(
  cd "$other"
  HOME="$base/home" \
  CARGO_HOME="$(native_path "$base/cargo-home")" \
  RUSTUP_HOME="$(native_path "$base/rustup-home")" \
  BUILD_IMAGE_CARGO_HOME=/tmp/another-cargo-home \
    bash scripts/ci/build-release.sh "$system"
)"
second="$other/$second_path"

one="$(sha256 "$first")"
two="$(sha256 "$second")"
echo "First build:  $one  $first" >&2
echo "Second build: $two  $second" >&2

if [ "$one" = "$two" ]; then
  echo "The two builds of $system are the same, byte for byte."
  if [ "$temporary" = true ]; then rm -rf "$base"; fi
  exit 0
fi

echo "::error::The two builds of $system differ. A release would not be reproducible."
ls -l "$first" "$second" >&2
echo "Bytes that differ: $(cmp -l "$first" "$second" 2>/dev/null | wc -l | tr -d ' ')" >&2
if command -v strings >/dev/null 2>&1; then
  echo "Text that differs (first lines):" >&2
  diff <(strings -a "$first") <(strings -a "$second") | head -n 40 >&2 || true
fi
if [ "$temporary" = true ]; then
  echo "The second build is kept in $other. Delete $base when you are done with it." >&2
fi
exit 1
