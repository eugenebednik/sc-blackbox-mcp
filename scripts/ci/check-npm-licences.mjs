#!/usr/bin/env node
// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

// Checks the licences of the npm packages the examples and the site install.
//
//   node scripts/ci/check-npm-licences.mjs
//
// This project must stay free to use and to pass on, so a package may come in only under
// a licence that allows that without conditions on the rest of the code. The script
// reads every package-lock.json in the repository (npm writes each package's licence
// into it) and fails when a package has a licence that is not on the list below, or none.
// deny.toml holds the same rule for the Rust crates.
//
// Exit code 0 when every package is fine, 1 when one is not, 2 when the script itself
// could not run. No package is needed, only Node 22.18 or newer and git.

import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import path from 'node:path';
import process from 'node:process';

/**
 * The licences a package may have. Add one only after reading it: it must allow free use
 * and free redistribution and ask for no more than keeping its notice.
 */
const ALLOWED = new Set(['MIT', 'Apache-2.0', 'BSD-3-Clause', 'ISC']);

/**
 * Packages whose lock entry names no licence, with the licence found by reading the
 * package itself. Each entry is for one version only: a new version is read again.
 */
const READ_BY_HAND = {
  // Its package.json uses the old "licenses" list, which npm does not copy into the lock
  // file. The LICENSE file in the package is the Apache License 2.0.
  'qrcode-terminal@0.12.0': 'Apache-2.0',
};

let root;
let lockFiles;
try {
  root = execFileSync('git', ['rev-parse', '--show-toplevel'], { encoding: 'utf8' }).trim();
  lockFiles = execFileSync(
    'git',
    ['-C', root, 'ls-files', '-z', '--cached', '--others', '--exclude-standard', '--', '*package-lock.json'],
    { encoding: 'utf8' },
  )
    .split('\0')
    .filter((name) => name !== '');
} catch {
  console.error('check-npm-licences: this is not a git repository, or git is not installed.');
  process.exit(2);
}

/**
 * Whether a licence expression is allowed: with "OR" one side is enough, with "AND" every
 * part must be on the list.
 */
function isAllowed(expression) {
  return expression
    .replace(/[()]/g, ' ')
    .split(/\s+OR\s+/i)
    .some((choice) => choice.trim().split(/\s+AND\s+/i).every((part) => ALLOWED.has(part.trim())));
}

const problems = [];
let packages = 0;

for (const lockFile of lockFiles) {
  const lock = JSON.parse(readFileSync(path.join(root, lockFile), 'utf8'));
  if (lock.lockfileVersion < 2 || lock.packages === undefined) {
    problems.push(`${lockFile}: its format (version ${lock.lockfileVersion}) does not list licences. Write it again with a current npm: npm install --package-lock-only`);
    continue;
  }
  for (const [where, entry] of Object.entries(lock.packages)) {
    if (where === '' || entry.link === true) {
      continue; // the example itself, or a link to a folder of this repository
    }
    packages += 1;
    const name = entry.name ?? where.slice(where.lastIndexOf('node_modules/') + 'node_modules/'.length);
    const id = `${name}@${entry.version}`;
    const licence = typeof entry.license === 'string' ? entry.license : READ_BY_HAND[id];
    if (licence === undefined) {
      problems.push(
        `${lockFile}: ${id} names no licence. Read the licence in the package, and if it fits, add "${id}" to READ_BY_HAND in scripts/ci/check-npm-licences.mjs.`,
      );
    } else if (!isAllowed(licence)) {
      problems.push(
        `${lockFile}: ${id} has the licence "${licence}", which is not on the list (${[...ALLOWED].join(', ')}). Use another package, or read the licence and, if it fits a free tool, add it to ALLOWED in scripts/ci/check-npm-licences.mjs.`,
      );
    }
  }
}

if (lockFiles.length === 0) {
  console.error('check-npm-licences: found no package-lock.json. The examples have one each; without them nothing was checked.');
  process.exit(1);
}

for (const problem of problems) {
  console.error(problem);
  if (process.env.GITHUB_ACTIONS === 'true') {
    console.log(`::error::${problem}`);
  }
}
console.log(`Read ${lockFiles.length} lock ${lockFiles.length === 1 ? 'file' : 'files'} (${lockFiles.join(', ')}) with ${packages} packages.`);
if (problems.length > 0) {
  console.error(`${problems.length} ${problems.length === 1 ? 'package needs' : 'packages need'} a look.`);
  process.exit(1);
}
console.log(`Every package has one of these licences: ${[...ALLOWED].join(', ')}.`);
