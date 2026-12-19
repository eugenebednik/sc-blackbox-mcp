#!/usr/bin/env node
// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

// Says how much of the Rust code the tests run, from the summary that cargo-llvm-cov writes.
//
//   cargo llvm-cov --locked --json --summary-only --output-path target/coverage-summary.json
//   node scripts/ci/coverage.mjs target/coverage-summary.json [coverage.json]
//
// It prints the line coverage, such as
//   Line coverage of the Rust code: 81.4% (9,876 of 12,130 lines).
// and adds the same line to the summary of the job when it runs on GitHub. When the summary
// counts branches too, as cargo llvm-cov --branch writes it with a nightly Rust, it prints a
// second line for them:
//   Branch coverage of the Rust code: 80.2% (1,234 of 1,539 branches).
//
// With a second argument it also writes that file in the form shields.io reads for a
// badge, an "endpoint":
//   {"schemaVersion":1,"label":"coverage","message":"81%","color":"green"}
// The badge shows whole percent, rounded down, so that it never claims more than was
// measured. The release attaches this file as coverage.json, and the site's server serves
// it at https://blackbox.development.sc/badges/coverage.json (site/serving.md).
//
// It reports and never judges: a low number is no failure, there is no threshold.
// Exit code 0 when it read the summary, 2 when it could not. Needs Node 22.18 or newer.

import { appendFileSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import process from 'node:process';

const [summaryFile, badgeFile] = process.argv.slice(2);
if (summaryFile === undefined) {
  console.error('Usage: node scripts/ci/coverage.mjs <summary from cargo llvm-cov --json --summary-only> [coverage.json to write]');
  process.exit(2);
}

let lines;
let branches;
try {
  const summary = JSON.parse(readFileSync(summaryFile, 'utf8'));
  lines = summary.data[0].totals.lines;
  branches = summary.data[0].totals.branches;
  if (!Number.isInteger(lines.count) || !Number.isInteger(lines.covered) || lines.count === 0) {
    throw new Error('it counts no lines');
  }
} catch (error) {
  console.error(
    `coverage: ${summaryFile} is not a summary of cargo-llvm-cov (${error.message}). ` +
      'Write one with: cargo llvm-cov --locked --json --summary-only --output-path FILE',
  );
  process.exit(2);
}

const percent = (100 * lines.covered) / lines.count;
const line =
  `Line coverage of the Rust code: ${(Math.floor(percent * 10) / 10).toFixed(1)}% ` +
  `(${lines.covered.toLocaleString('en-US')} of ${lines.count.toLocaleString('en-US')} lines).`;
console.log(line);
if (process.env.GITHUB_STEP_SUMMARY) {
  appendFileSync(process.env.GITHUB_STEP_SUMMARY, `${line}\n`);
}

// Without --branch the summary counts no branches, and this line is left out.
if (Number.isInteger(branches?.count) && Number.isInteger(branches?.covered) && branches.count > 0) {
  const share = (100 * branches.covered) / branches.count;
  const branchLine =
    `Branch coverage of the Rust code: ${(Math.floor(share * 10) / 10).toFixed(1)}% ` +
    `(${branches.covered.toLocaleString('en-US')} of ${branches.count.toLocaleString('en-US')} branches).`;
  console.log(branchLine);
  if (process.env.GITHUB_STEP_SUMMARY) {
    appendFileSync(process.env.GITHUB_STEP_SUMMARY, `${branchLine}\n`);
  }
}

if (badgeFile !== undefined) {
  const whole = Math.floor(percent);
  const color = [
    [90, 'brightgreen'],
    [80, 'green'],
    [70, 'yellowgreen'],
    [60, 'yellow'],
    [50, 'orange'],
  ].find(([from]) => whole >= from)?.[1] ?? 'red';
  mkdirSync(path.dirname(path.resolve(badgeFile)), { recursive: true });
  writeFileSync(badgeFile, `${JSON.stringify({ schemaVersion: 1, label: 'coverage', message: `${whole}%`, color })}\n`);
  console.log(`Wrote ${badgeFile}: ${whole}%, ${color}.`);
}
