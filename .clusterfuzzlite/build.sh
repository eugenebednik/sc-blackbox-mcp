#!/bin/bash -eu
# SPDX-FileCopyrightText: 2026 eugenebednik and contributors
# SPDX-License-Identifier: MIT

# Builds the fuzz targets in fuzz/ for ClusterFuzzLite. It runs inside the image of
# .clusterfuzzlite/Dockerfile, in the project's folder, and leaves one program for each
# target in $OUT.

# The fuzz crate has no Cargo.lock of its own. With a copy of the project's, the code is
# fuzzed with the same crates the program is built with.
cp Cargo.lock fuzz/Cargo.lock

# -O builds optimised, as fuzzing wants. --debug-assertions makes the code's own checks and
# arithmetic that overflows stop a run too.
cargo fuzz build -O --debug-assertions

for target in fuzz/fuzz_targets/*.rs; do
  name="$(basename "$target" .rs)"
  cp "fuzz/target/x86_64-unknown-linux-gnu/release/$name" "$OUT/"
done
