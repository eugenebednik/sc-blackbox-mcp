#!/usr/bin/env node
// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

// Checks that the documents name the files a release really has.
//
//   node scripts/ci/check-release-names.mjs
//
// The install steps tell people and agents to fetch release files by name, and an agent
// follows them to the letter. A name in a document that the release does not have sends
// them to a file that is not there. The names are written down once, in
// scripts/ci/release-files.txt, which the release workflow also holds itself to. This
// script reads every Markdown file, every llms.txt and the built pages of the site, and
// fails when one names a release file that is not in that list.
//
// Two texts list every file of a release for people: the table in the release notes and
// the list at the top of the release workflow (COMPLETE below). The script also fails
// when one of them leaves out a file of the list, so that a new file of a release is
// described where people look for it.
//
// CIG's files, copied unchanged into folders named "sdk", are not read.
//
// Exit code 0 when every name is in the list, 1 when one is not, 2 when the script itself
// could not run. No package is needed, only Node 22.18 or newer and git.

import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import process from 'node:process';

const LIST = 'scripts/ci/release-files.txt';
const CIG_COPY = /(^|\/)sdk\//;

/** The texts that must name every file of a release. */
const COMPLETE = ['.github/release-notes-footer.md', '.github/workflows/release.yml'];

/**
 * What a release file looks like in a text: a program archive, the skill archive, the
 * list of dependencies (SBOM), the coverage for the badge, the checksums.
 */
const LOOKS_LIKE = [
  /sc-blackbox-mcp-[a-z0-9_]+-[a-z0-9_]+\.(?:zip|tar\.gz|tgz|tar\.xz)/g,
  /sc-blackbox-skill[\w.-]*?\.(?:zip|tar\.gz|tgz)/g,
  /\bsc-blackbox[\w.-]*?\.cdx\.(?:json|xml)\b/g,
  /\bcoverage\.json\b/g,
  /\bSHA256SUMS(?:\.[a-z0-9]+)?\b/g,
];

let root;
let files;
try {
  root = execFileSync('git', ['rev-parse', '--show-toplevel'], { encoding: 'utf8' }).trim();
  files = execFileSync('git', ['-C', root, 'ls-files', '-z', '--cached', '--others', '--exclude-standard'], {
    encoding: 'utf8',
    maxBuffer: 64 * 1024 * 1024,
  })
    .split('\0')
    .filter((name) => name !== '' && existsSync(path.join(root, name)));
} catch {
  console.error('check-release-names: this is not a git repository, or git is not installed.');
  process.exit(2);
}

if (!existsSync(path.join(root, LIST))) {
  console.error(`check-release-names: ${LIST} is missing. It lists the files of a release, one on each line.`);
  process.exit(2);
}
const released = new Set(
  readFileSync(path.join(root, LIST), 'utf8')
    .split('\n')
    .map((line) => line.trim())
    .filter((line) => line !== ''),
);

const isRead = (file) =>
  COMPLETE.includes(file) ||
  (!CIG_COPY.test(file) &&
    (file.endsWith('.md') ||
      path.posix.basename(file) === 'llms.txt' ||
      (file.startsWith('site/dist/') && (file.endsWith('.html') || file.endsWith('.txt')))));

const wrong = [];
let read = 0;
let named = 0;

for (const file of files.sort()) {
  if (!isRead(file)) {
    continue;
  }
  read += 1;
  readFileSync(path.join(root, file), 'utf8')
    .split('\n')
    .forEach((line, index) => {
      for (const pattern of LOOKS_LIKE) {
        for (const match of line.matchAll(pattern)) {
          named += 1;
          if (!released.has(match[0])) {
            wrong.push({ file, line: index + 1, name: match[0] });
          }
        }
      }
    });
}

/** Whether a text names a file: its whole name, and not a part of a longer name. */
const escaped = (text) => text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
const names = (text, file) => new RegExp(`(^|[^\\w.-])${escaped(file)}($|[^\\w-])`, 'm').test(text);

const incomplete = [];
for (const file of COMPLETE) {
  if (!existsSync(path.join(root, file))) {
    incomplete.push({ file, missing: [...released] });
    continue;
  }
  const text = readFileSync(path.join(root, file), 'utf8');
  const missing = [...released].filter((name) => !names(text, name));
  if (missing.length > 0) {
    incomplete.push({ file, missing });
  }
}

for (const { file, line, name } of wrong) {
  const message = `"${name}" is not a file of a release.`;
  console.error(`${file}:${line}: ${message}`);
  if (process.env.GITHUB_ACTIONS === 'true') {
    console.log(`::error file=${file},line=${line}::${message} A release has: ${[...released].join(', ')}.`);
  }
}

for (const { file, missing } of incomplete) {
  const message = `lists the files of a release, and leaves out ${missing.join(', ')}.`;
  console.error(`${file}: ${message}`);
  if (process.env.GITHUB_ACTIONS === 'true') {
    console.log(`::error file=${file}::This file ${message} Add a line for each.`);
  }
}

console.log(`Read ${read} files. Found ${named} mentions of a release file.`);
if (incomplete.length > 0) {
  console.error(
    `${incomplete.length === 1 ? 'One text that lists' : `${incomplete.length} texts that list`} the files of a release ` +
      `${incomplete.length === 1 ? 'does' : 'do'} not name all of ${LIST}. Add a line for each file that is left out.`,
  );
}
if (wrong.length > 0) {
  console.error(
    `${wrong.length} ${wrong.length === 1 ? 'mention names' : 'mentions name'} a file that a release does not have.\n` +
      `A release has: ${[...released].join(', ')}.\n` +
      `Write one of these names in the document. To change what a release is called, change ${LIST}, ` +
      'the "system" names in .github/workflows/release.yml, and every document together.',
  );
  process.exit(1);
}
if (incomplete.length > 0) {
  process.exit(1);
}
console.log(`Every one is in ${LIST}, and ${COMPLETE.join(' and ')} name every file of it.`);
