#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 eugenebednik and contributors
# SPDX-License-Identifier: MIT

# Builds the program for one system exactly as a release does, so that the same commit
# gives the same bytes wherever it is built. docs/development.md, "Rebuild a release",
# says how to use it to check a release.
#
#   scripts/ci/build-release.sh <system>
#
# <system> is windows-x86_64, macos-arm64, macos-x86_64 or linux-x86_64. It prints the
# path of the built program on standard output, and its SHA-256 on standard error.
# Windows is built on Windows (in Git Bash), macOS on a Mac, and Linux in Docker on any
# computer that runs Linux containers for x86_64.
#
# What the bytes depend on, and how each is held still:
#
#   Rust          the version in RUST_VERSION, the official build from rustup. The script
#                 installs it with rustup if it is missing. Homebrew's Rust is another
#                 build and gives other bytes.
#   protoc        the release that scripts/ci/install-protoc.sh fetches and checks. The
#                 script fetches it itself.
#   folders       rustc writes the paths of source files into the program, for its panic
#                 messages. --remap-path-prefix writes this folder as "." and CARGO_HOME
#                 as "/cargo", and the target folder is always "target" in this folder.
#   macOS         Apple's linker computes the program's UUID before the symbols are
#                 stripped, over a debug map that names every object file by its full
#                 path. -Wl,-S leaves the debug map out; strip removes it anyway.
#                 What is left is the Xcode: its SDK and linker versions are written into
#                 the program, and `vtool -show-build` shows them.
#   Windows       Microsoft's linker writes the time of the link into the program, and a
#                 new random id for its PDB file. /Brepro writes a hash of the content
#                 instead. What is left is the version of Visual Studio's build tools and
#                 of the Windows SDK.
#   Linux         built in the container image LINUX_IMAGE, named by its digest, so that
#                 its linker and its Rust are exactly the same on every computer.
#   your settings the script clears RUSTFLAGS and the CARGO_ variables that change a
#                 build. A config.toml of cargo's own in CARGO_HOME or in a folder above
#                 this one still counts: build without one.
#
# The settings of [profile.release] in Cargo.toml are not touched.
#
# After the build, the script fails when the program contains the path of the target
# folder, of the crates in CARGO_HOME or of the Rust in RUSTUP_HOME.
# scripts/ci/check-reproducible.sh builds a second time elsewhere and compares the two.
#
# To move releases to a newer Rust: change RUST_VERSION, and LINUX_IMAGE to the image of
# the same version (`docker buildx imagetools inspect rust:<version>-trixie` shows the
# digest of its linux/amd64 manifest). Both in one pull request.
#
# Used by .github/workflows/release.yml and ci.yml.

set -euo pipefail

RUST_VERSION="1.100.1"
LINUX_IMAGE="docker.io/library/rust:1.100.1-trixie@sha256:8bece81029a52ffc1e021b36a8488a00df85aed23332054ac1040d83d6f23e16"

if [ "$#" -ne 1 ]; then
  echo "Usage: scripts/ci/build-release.sh <system>" >&2
  echo "  <system> is windows-x86_64, macos-arm64, macos-x86_64 or linux-x86_64." >&2
  exit 2
fi
system="$1"

case "$system" in
  windows-x86_64)
    target=x86_64-pc-windows-msvc
    program=sc-blackbox-mcp.exe
    # crt-static: no separate Microsoft runtime files are needed to start the program.
    flags=(-C target-feature=+crt-static -C link-arg=/Brepro)
    ;;
  macos-arm64)
    target=aarch64-apple-darwin
    program=sc-blackbox-mcp
    flags=(-C 'link-arg=-Wl,-S')
    ;;
  macos-x86_64)
    target=x86_64-apple-darwin
    program=sc-blackbox-mcp
    flags=(-C 'link-arg=-Wl,-S')
    ;;
  linux-x86_64)
    # musl: one file that runs on any x86_64 Linux, whatever its C library.
    target=x86_64-unknown-linux-musl
    program=sc-blackbox-mcp
    flags=()
    ;;
  *)
    echo "build-release: no system \"$system\". It is windows-x86_64, macos-arm64, macos-x86_64 or linux-x86_64." >&2
    exit 2
    ;;
esac

# Windows hands paths over with backslashes, and rustc and cargo see them so.
native_path() {
  if command -v cygpath >/dev/null 2>&1; then cygpath -w "$1"; else printf '%s\n' "$1"; fi
}

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$root"
built="target/$target/release/$program"

# Linux: the same script runs again inside the container image.
if [ "$system" = linux-x86_64 ] && [ -z "${SC_BLACKBOX_IN_BUILD_IMAGE:-}" ]; then
  if ! command -v docker >/dev/null 2>&1; then
    echo "build-release: the Linux program is built in Docker, and docker is not here." >&2
    exit 1
  fi
  # The folder is mounted at the same path inside, so that the path printed at the end
  # is right outside too. BUILD_IMAGE_CARGO_HOME lets a second build use another one.
  docker run --rm --platform linux/amd64 \
    --user "$(id -u):$(id -g)" \
    --env HOME=/tmp/home \
    --env CARGO_HOME="${BUILD_IMAGE_CARGO_HOME:-/usr/local/cargo}" \
    --env SC_BLACKBOX_IN_BUILD_IMAGE=1 \
    --env CARGO_TERM_COLOR="${CARGO_TERM_COLOR:-auto}" \
    --volume "$root:$root" --workdir "$root" \
    "$LINUX_IMAGE" bash scripts/ci/build-release.sh "$system"
  exit 0
fi

# Settings of your own that would change the build.
unset RUSTFLAGS RUSTC RUSTC_WRAPPER RUSTC_WORKSPACE_WRAPPER RUSTC_BOOTSTRAP MACOSX_DEPLOYMENT_TARGET
while IFS= read -r name; do
  case "$name" in
    CARGO_HOME | CARGO_TERM_* | CARGO_NET_* | CARGO_HTTP_* | CARGO_REGISTRIES_*) ;;
    *) unset "$name" ;;
  esac
done < <(env | sed -n 's/^\(CARGO_[A-Za-z0-9_]*\)=.*/\1/p')

if ! command -v rustup >/dev/null 2>&1; then
  echo "build-release: rustup is needed, to install the official Rust $RUST_VERSION. Install it from https://rustup.rs" >&2
  exit 1
fi
rustup toolchain install "$RUST_VERSION" --profile minimal --target "$target" --no-self-update >&2
export RUSTUP_TOOLCHAIN="$RUST_VERSION"
case "$(rustc --version)" in
  "rustc $RUST_VERSION "*) ;;
  *)
    echo "build-release: rustc says \"$(rustc --version)\", not $RUST_VERSION." >&2
    exit 1
    ;;
esac

# protoc, fetched and checked by its own script, into a folder of its own.
protoc_work="$(mktemp -d)"
trap 'rm -rf "$protoc_work"' EXIT
protoc_version="$(sed -n 's/^VERSION="\([^"]*\)".*/\1/p' scripts/ci/install-protoc.sh)"
RUNNER_TEMP="$(native_path "$protoc_work")" GITHUB_PATH='' bash scripts/ci/install-protoc.sh >&2
PROTOC="$(native_path "$protoc_work/protoc-$protoc_version/bin/protoc")"
export PROTOC

export CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}"
CARGO_HOME="$(native_path "$CARGO_HOME")"
here="$(native_path "$root")"
flags+=("--remap-path-prefix=$here=." "--remap-path-prefix=$CARGO_HOME=/cargo")
# One flag per field, so that a space in a path cannot split one.
CARGO_ENCODED_RUSTFLAGS="$(IFS=$'\x1f'; printf '%s' "${flags[*]}")"
export CARGO_ENCODED_RUSTFLAGS

{
  echo "Building $program for $target from $(git rev-parse --verify --quiet HEAD 2>/dev/null || echo 'a folder without a git commit')"
  rustc --version --verbose
  cargo --version
  "$PROTOC" --version
  case "$system" in
    macos-*)
      echo "Xcode: $( (xcodebuild -version 2>/dev/null || echo 'none, the command line tools only') | tr '\n' ' ')"
      echo "macOS SDK: $(xcrun --show-sdk-version)"
      echo "Linker: $(ld -v 2>&1 | head -n 1)"
      ;;
    windows-*)
      vswhere="/c/Program Files (x86)/Microsoft Visual Studio/Installer/vswhere.exe"
      if [ -x "$vswhere" ]; then
        vs="$("$vswhere" -latest -products '*' -property installationPath | tr -d '\r')"
        echo "Visual Studio: $("$vswhere" -latest -products '*' -property catalog_productDisplayVersion | tr -d '\r')"
        echo "MSVC tools: $(tr -d '\r' < "$(cygpath -u "$vs")/VC/Auxiliary/Build/Microsoft.VCToolsVersion.default.txt")"
      fi
      echo "Windows SDKs: $(cd '/c/Program Files (x86)/Windows Kits/10/Lib' 2>/dev/null && printf '%s ' *)"
      ;;
    linux-*)
      echo "Image: $LINUX_IMAGE"
      echo "Linker: $(ld --version | head -n 1)"
      ;;
  esac
  echo "Flags for rustc: ${flags[*]}"
} >&2

cargo build --release --locked --target "$target" --target-dir "$here/target" >&2

# A path of this computer in the program would make it differ from a build elsewhere.
# These are the paths that release 0.1.0's programs held: the target folder, the crates
# in CARGO_HOME, and the Rust in RUSTUP_HOME. On Windows with either separator.
sep=/
if command -v cygpath >/dev/null 2>&1; then sep="\\"; fi
rustup_home="$(native_path "${RUSTUP_HOME:-$HOME/.rustup}")"
paths=("$here${sep}target${sep}$target" "$rustup_home${sep}toolchains")
# A CARGO_HOME of /cargo is what the build writes in its place anyway.
if [ "$CARGO_HOME" != /cargo ]; then paths+=("$CARGO_HOME${sep}registry" "$CARGO_HOME${sep}git"); fi
leaks=0
for path in "${paths[@]}"; do
  forms=("$path")
  if [ "$sep" != / ]; then forms+=("${path//\\//}"); fi
  for form in "${forms[@]}"; do
    if grep -q -a -F -- "$form" "$built"; then
      echo "build-release: $built contains the path $form. A build in another folder would give other bytes." >&2
      leaks=1
    fi
  done
done
[ "$leaks" -eq 0 ] || exit 1

if command -v sha256sum >/dev/null 2>&1; then
  sha256sum "$built" >&2
else
  shasum -a 256 "$built" >&2
fi
echo "$built"
