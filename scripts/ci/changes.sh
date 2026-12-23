#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 eugenebednik and contributors
# SPDX-License-Identifier: MIT

# Says what a pull request or a push changed, so that CI can leave out the jobs the
# change cannot break. macOS and Windows runners cost many times what a Linux runner
# costs, so they run only when something they could break was touched.
#
# Every changed file is one of three kinds:
#   documents  Markdown, docs/, guides/, skills/, site/, llms.txt, the templates in .github
#   examples   the example apps under examples/
#   code       everything else, the workflows and these scripts included
#
# What runs:
#   Linux      always: fmt, clippy and the tests, because the tests also compare the
#              copies in the skill and the pointer files with their sources
#   macOS and Windows, the build with the minimum Rust version, the check that two
#              release builds are the same (reproducible), and the coverage
#              only when code changed
#   the examples' tests
#              when code or an example changed
#
# When the changed files cannot be found out (a first push, a run started by hand),
# everything runs.
#
# Reads EVENT_NAME (pull_request, push, anything else) and, for a push, BEFORE (the commit
# main pointed at before). Prints lines for $GITHUB_OUTPUT on standard output and an
# explanation on standard error.
#
# To try it: EVENT_NAME=push BEFORE=<commit> scripts/ci/changes.sh

set -euo pipefail

every_system='["ubuntu-latest","macos-latest","windows-latest"]'
linux_only='["ubuntu-latest"]'

changed_files() {
  case "${EVENT_NAME:-}" in
    pull_request)
      # A pull request is checked out as its merge into the target branch: the first
      # parent is the target branch, so this is exactly what the pull request changes.
      # --no-renames: a moved file counts at its old path too, so that code moved to a
      # document's path still counts as code.
      git diff --no-renames --name-only HEAD^1 HEAD
      ;;
    push)
      if [ -n "${BEFORE:-}" ] && git cat-file -e "${BEFORE}^{commit}" 2>/dev/null; then
        git diff --no-renames --name-only "$BEFORE" HEAD
      else
        return 1
      fi
      ;;
    *)
      return 1
      ;;
  esac
}

kind_of() {
  case "$1" in
    .github/workflows/* | scripts/ci/*) echo code ;;
    examples/*/README.md | examples/*/screenshots/*) echo documents ;;
    examples/*) echo examples ;;
    *.md | docs/* | guides/* | skills/* | site/* | llms.txt | LICENSE | .github/*) echo documents ;;
    *) echo code ;;
  esac
}

code=false
examples=false
reason=""

if files="$(changed_files)"; then
  while IFS= read -r file; do
    [ -n "$file" ] || continue
    case "$(kind_of "$file")" in
      code)
        code=true
        [ -n "$reason" ] || reason="$file"
        ;;
      examples) examples=true ;;
    esac
  done <<< "$files"
  count="$(printf '%s\n' "$files" | sed '/^$/d' | wc -l | tr -d ' ')"
else
  code=true
  count="unknown"
fi

if [ "$code" = true ] && [ -z "$reason" ]; then
  examples=true
  systems="$every_system"
  summary="What changed could not be found out (a first push, or a run started by hand): every job runs, on Linux, macOS and Windows."
elif [ "$code" = true ]; then
  examples=true
  systems="$every_system"
  summary="Code changed ($reason): every job runs, on Linux, macOS and Windows."
elif [ "$examples" = true ]; then
  systems="$linux_only"
  summary="Only documents and examples changed: the macOS and Windows jobs, the build with the minimum Rust version and the coverage are left out."
else
  systems="$linux_only"
  summary="Only documents changed: the macOS and Windows jobs, the build with the minimum Rust version, the coverage and the examples' tests are left out."
fi

echo "Changed files: $count. $summary" >&2
if [ -n "${GITHUB_STEP_SUMMARY:-}" ]; then
  echo "$summary" >> "$GITHUB_STEP_SUMMARY"
fi

echo "code=$code"
echo "examples=$examples"
echo "systems=$systems"
