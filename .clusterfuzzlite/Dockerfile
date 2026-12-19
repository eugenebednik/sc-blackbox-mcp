# SPDX-FileCopyrightText: 2026 eugenebednik and contributors
# SPDX-License-Identifier: MIT

# The image in which ClusterFuzzLite builds the fuzz targets (.github/workflows/fuzz.yml).
#
# OSS-Fuzz's builder for Rust has a nightly Rust and cargo-fuzz. It is pinned to one
# digest, so every build starts from the same image. The tag in front says which line of
# images the digest comes from.
FROM gcr.io/oss-fuzz-base/base-builder-rust:v1@sha256:3ed8bf79986e2c6b008d871c387303c9f9a01d21f92a559dc5e4ce17ea5a2ef8

# unzip unpacks protoc, below.
RUN apt-get update && apt-get install -y --no-install-recommends unzip

COPY . $SRC/sc-blackbox-mcp
WORKDIR $SRC/sc-blackbox-mcp

# The build needs the Protocol Buffers compiler. This is the release and the checksum that
# CI uses (scripts/ci/install-protoc.sh). The script writes the folder it put protoc in to
# the file named by GITHUB_PATH.
RUN RUNNER_TEMP=/opt GITHUB_PATH=/opt/protoc-folder bash scripts/ci/install-protoc.sh \
    && ln -s "$(cat /opt/protoc-folder)/protoc" /usr/local/bin/protoc

COPY .clusterfuzzlite/build.sh $SRC/
