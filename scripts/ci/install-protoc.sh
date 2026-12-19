#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 eugenebednik and contributors
# SPDX-License-Identifier: MIT

# Puts the Protocol Buffers compiler (protoc) on the PATH of a CI job.
#
# The build needs protoc twice: build.rs compiles the copied SDK schemas with it, and so
# do CIG's own crates. This script fetches one fixed release from the protobuf project's
# GitHub releases and refuses a file whose SHA-256 is not the one written down here, so
# every system builds with the same compiler and nothing unexpected is run.
#
# Used by .github/workflows/ci.yml and release.yml. On your own computer you do not need
# it: install protoc the way CONTRIBUTING.md says.
#
# To move to a newer protoc: change VERSION, and replace the four checksums with the ones
# of the new files (download each and run `shasum -a 256` on it, or read the "digest" the
# release page shows beside the file).

set -euo pipefail

VERSION="37.0"

case "$(uname -s)/$(uname -m)" in
  Linux/x86_64)
    file="protoc-${VERSION}-linux-x86_64.zip"
    sha256="afa8f4004b4c8f446c03359258f6819d57bf061e6a92d5d52b42949a28c6ba88"
    ;;
  Darwin/arm64)
    file="protoc-${VERSION}-osx-aarch_64.zip"
    sha256="72926acc267c6da43ae81b8d1ba099c700a6a453d517e44ee12980f05cd59be5"
    ;;
  Darwin/x86_64)
    file="protoc-${VERSION}-osx-x86_64.zip"
    sha256="2ae4e1a0ca71e5739b744671869cce9fde774191d49da2fe88a945c2f8429cea"
    ;;
  MINGW*/x86_64 | MSYS*/x86_64 | CYGWIN*/x86_64)
    file="protoc-${VERSION}-win64.zip"
    sha256="52c6d9c7e3172f1b4fdd4fe4701f6f743acd95a0cb8cbc8d780cf540ce98ec54"
    ;;
  *)
    echo "install-protoc: no protoc is written down here for $(uname -s) on $(uname -m)." >&2
    echo "Add its file name and SHA-256 to scripts/ci/install-protoc.sh." >&2
    exit 1
    ;;
esac

# Windows hands paths over with backslashes; the tools below want the other form.
unix_path() {
  if command -v cygpath >/dev/null 2>&1; then cygpath -u "$1"; else printf '%s\n' "$1"; fi
}
native_path() {
  if command -v cygpath >/dev/null 2>&1; then cygpath -w "$1"; else printf '%s\n' "$1"; fi
}

if [ -n "${RUNNER_TEMP:-}" ]; then
  work="$(unix_path "$RUNNER_TEMP")"
else
  work="$(mktemp -d)"
fi
dest="$work/protoc-$VERSION"
archive="$work/$file"

curl --fail --silent --show-error --location --retry 3 \
  --output "$archive" \
  "https://github.com/protocolbuffers/protobuf/releases/download/v${VERSION}/${file}"

if command -v sha256sum >/dev/null 2>&1; then
  found="$(sha256sum "$archive" | cut -d ' ' -f 1)"
else
  found="$(shasum -a 256 "$archive" | cut -d ' ' -f 1)"
fi
if [ "$found" != "$sha256" ]; then
  echo "install-protoc: $file is not the file that was checked when this script was written." >&2
  echo "  SHA-256 expected: $sha256" >&2
  echo "  SHA-256 found:    $found" >&2
  echo "Nothing was unpacked. If the protobuf project replaced the file, look at its release page before changing the checksum here." >&2
  exit 1
fi

rm -rf "$dest"
mkdir -p "$dest"
if command -v unzip >/dev/null 2>&1; then
  unzip -q "$archive" -d "$dest"
elif command -v 7z >/dev/null 2>&1; then
  7z x -y "-o$dest" "$archive" >/dev/null
else
  echo "install-protoc: neither unzip nor 7z is here to unpack $file." >&2
  exit 1
fi
chmod +x "$dest/bin/protoc"* 2>/dev/null || true

# Later steps of the job find protoc on the PATH. Outside GitHub Actions the folder is
# only printed.
if [ -n "${GITHUB_PATH:-}" ]; then
  native_path "$dest/bin" >> "$GITHUB_PATH"
fi

echo "protoc is in $dest/bin: $("$dest/bin/protoc" --version)"
