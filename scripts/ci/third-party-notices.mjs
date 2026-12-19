#!/usr/bin/env node
// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

// Writes the licence texts of every crate that is built into the program.
//
//   node scripts/ci/third-party-notices.mjs THIRD-PARTY-NOTICES.txt
//
// Most of these licences ask that their text goes along with every copy of the program.
// The release workflow puts this file beside the program in each archive.
//
// Which crates: everything the program depends on for one of the released systems,
// followed through ordinary dependencies. Crates that only run at build time or in the
// tests are not in the program and are left out.
//
// Where the texts come from: the licence files each crate ships (LICENSE, COPYING, NOTICE
// and the like), read from cargo's own copy of the crate. For a crate that ships none,
// the file says so and names the licence and where the crate comes from.
//
// CIG's crates come first, with CIG's licence and notice as the SDK release has them.
//
// Needs cargo and Node 22.18 or newer. cargo fetches the crates if they are not there yet.

import { execFileSync } from 'node:child_process';
import { existsSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import process from 'node:process';

/** The systems a release is built for. Keep in step with .github/workflows/release.yml and deny.toml. */
const TARGETS = [
  'x86_64-pc-windows-msvc',
  'aarch64-apple-darwin',
  'x86_64-apple-darwin',
  'x86_64-unknown-linux-musl',
];

const LICENCE_FILE = /^(licen[cs]e|copying|copyright|notice|unlicense|authors)([-._].*)?$/i;

const output = process.argv[2];
if (output === undefined) {
  console.error('Usage: node scripts/ci/third-party-notices.mjs <file to write>');
  process.exit(2);
}

const root = execFileSync('git', ['rev-parse', '--show-toplevel'], { encoding: 'utf8' }).trim();

function metadata(target) {
  const json = execFileSync(
    'cargo',
    ['metadata', '--format-version', '1', '--locked', '--filter-platform', target],
    { cwd: root, encoding: 'utf8', maxBuffer: 256 * 1024 * 1024 },
  );
  return JSON.parse(json);
}

/** Every package built into the program for any released system, by its id. */
const packages = new Map();
for (const target of TARGETS) {
  const { packages: all, resolve } = metadata(target);
  const byId = new Map(all.map((one) => [one.id, one]));
  const nodes = new Map(resolve.nodes.map((node) => [node.id, node]));
  const waiting = [resolve.root];
  const seen = new Set(waiting);
  while (waiting.length > 0) {
    const node = nodes.get(waiting.pop());
    for (const dependency of node.deps) {
      // "kind: null" is an ordinary dependency; "build" and "dev" are not in the program.
      const ordinary = dependency.dep_kinds.some((kind) => kind.kind === null);
      if (ordinary && !seen.has(dependency.pkg)) {
        seen.add(dependency.pkg);
        waiting.push(dependency.pkg);
      }
    }
  }
  seen.delete(resolve.root);
  for (const id of seen) {
    packages.set(id, byId.get(id));
  }
}

/** The licence files of a package: { name, text }. */
function licenceFiles(one) {
  const folder = path.dirname(one.manifest_path);
  const found = new Map();
  for (const entry of readdirSync(folder, { withFileTypes: true })) {
    if (entry.isFile() && LICENCE_FILE.test(entry.name)) {
      found.set(path.join(folder, entry.name), entry.name);
    }
  }
  // A crate may name its licence file somewhere else, as the crates of a workspace do.
  if (one.license_file !== null && one.license_file !== undefined) {
    const named = path.resolve(folder, one.license_file);
    if (existsSync(named)) {
      found.set(named, path.basename(named));
      const notice = path.join(path.dirname(named), 'NOTICE');
      if (existsSync(notice)) {
        found.set(notice, 'NOTICE');
      }
    }
  }
  return [...found]
    .sort((a, b) => (a[1] < b[1] ? -1 : a[1] > b[1] ? 1 : 0))
    .map(([file, name]) => ({ name, text: readFileSync(file, 'utf8').replace(/\r\n/g, '\n').trimEnd() }));
}

const isCig = (one) => (one.source ?? '').includes('github.com/cig-oss/');
// Compared letter by letter, so that the order is the same on every system.
const order = (a, b) => (a < b ? -1 : a > b ? 1 : 0);
const sorted = [...packages.values()].sort(
  (a, b) => Number(isCig(b)) - Number(isCig(a)) || order(a.name, b.name) || order(a.version, b.version),
);

const rule = '='.repeat(78);
const parts = [
  'Third-party notices for sc-blackbox-mcp',
  '',
  'The program contains the software listed below. Each entry names the crate, its',
  'version, its licence and where it comes from, followed by the licence files the',
  'crate ships.',
  '',
  "CIG's crates come first. sc-blackbox-mcp is unofficial and independent. It is neither",
  'endorsed nor supported by Roberts Space Industries or Cloud Imperium Games.',
  '',
];
const without = [];

for (const one of sorted) {
  const files = licenceFiles(one);
  const licence = one.license ?? (files.length > 0 ? 'see the text below' : 'not stated');
  const from = one.repository ?? (isCig(one) ? 'https://github.com/cig-oss/starcitizen-sdk' : `https://crates.io/crates/${one.name}`);
  parts.push(rule, `${one.name} ${one.version}`, `Licence: ${licence}`, `From: ${from}`, rule, '');
  if (files.length === 0) {
    without.push(`${one.name} ${one.version}`);
    parts.push(
      'This crate ships no licence file. Its licence is the one named above;',
      `the text is at https://crates.io/crates/${one.name}/${one.version} and in its repository.`,
      '',
    );
  }
  for (const file of files) {
    parts.push(`--- ${file.name} ---`, '', file.text, '');
  }
}

writeFileSync(output, `${parts.join('\n')}\n`);
console.log(`Wrote ${output}: ${sorted.length} crates for ${TARGETS.join(', ')}.`);
if (without.length > 0) {
  console.log(`${without.length} ship no licence file and are listed with their licence only: ${without.join(', ')}.`);
}
