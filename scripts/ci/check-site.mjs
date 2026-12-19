#!/usr/bin/env node
// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

// Builds the site again and fails when site/dist was not what the build makes.
//
//   node scripts/ci/check-site.mjs
//
// The pages in site/dist are made by a script from the repository's own documents and
// are committed, so that the site cannot say something different from the documents.
// This check keeps that true: it runs the build and compares site/dist before and after.
// When they differ, somebody changed a document and did not build the site again, or
// changed a built page by hand.
//
// How the site is built is found in this order:
//   1. the "build" script in site/package.json (run with npm, after "npm ci" when the
//      site has a package-lock.json);
//   2. site/build.mjs, site/build.js, site/build.cjs or site/build.ts (run with node from
//      the top of the repository).
// If the site is built another way, name it in BUILD_FILES below.
//
// Exit code 0 when site/dist is up to date, 1 when it is not, 2 when the script itself
// could not run. Needs Node 22.18 or newer and git.

import { execFileSync, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import path from 'node:path';
import process from 'node:process';

const SITE = 'site';
const BUILT = 'site/dist';
const BUILD_FILES = ['build.mjs', 'build.js', 'build.cjs', 'build.ts'];

let root;
try {
  root = execFileSync('git', ['rev-parse', '--show-toplevel'], { encoding: 'utf8' }).trim();
} catch {
  console.error('check-site: this is not a git repository, or git is not installed.');
  process.exit(2);
}
const at = (...parts) => path.join(root, ...parts);

function fail(message) {
  console.error(message);
  if (process.env.GITHUB_ACTIONS === 'true') {
    console.log(`::error::${message.split('\n')[0]}`);
  }
  process.exit(1);
}

if (!existsSync(at(SITE))) {
  fail(
    `There is no ${SITE}/ folder, so the site was not checked.\n` +
      `The site's pages belong in ${BUILT}, made by a script in ${SITE}/.`,
  );
}

/** What to run to build the site: { words, program, args, cwd }. */
function findBuild() {
  const manifest = at(SITE, 'package.json');
  if (existsSync(manifest)) {
    const scripts = JSON.parse(readFileSync(manifest, 'utf8')).scripts ?? {};
    if (typeof scripts.build === 'string') {
      return { words: `npm run build (in ${SITE}/)`, program: 'npm', args: ['run', 'build'], cwd: at(SITE), npm: true };
    }
  }
  for (const file of BUILD_FILES) {
    if (existsSync(at(SITE, file))) {
      return { words: `node ${SITE}/${file}`, program: process.execPath, args: [`${SITE}/${file}`], cwd: root, npm: false };
    }
  }
  return null;
}

const build = findBuild();
if (build === null) {
  fail(
    `CI does not know how to build the site: ${SITE}/ has no package.json with a "build" script ` +
      `and none of ${BUILD_FILES.join(', ')}.\n` +
      'Name the build script in BUILD_FILES in scripts/ci/check-site.mjs.',
  );
}

/** One hash over every file under site/dist: its name and its bytes. */
function fingerprint() {
  if (!existsSync(at(BUILT))) {
    return { hash: null, count: 0 };
  }
  const names = readdirSync(at(BUILT), { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile())
    .map((entry) => path.relative(at(BUILT), path.join(entry.parentPath, entry.name)).split(path.sep).join('/'))
    .sort();
  const hash = createHash('sha256');
  for (const name of names) {
    hash.update(`${name}\0`);
    hash.update(readFileSync(at(BUILT, name)));
    hash.update('\0');
  }
  return { hash: hash.digest('hex'), count: names.length };
}

function run(program, args, cwd) {
  // npm is a script on Windows, which needs a shell to start.
  const result = spawnSync(program, args, { cwd, stdio: 'inherit', shell: program === 'npm' && process.platform === 'win32' });
  if (result.status !== 0) {
    fail(`"${[path.basename(program), ...args].join(' ')}" failed: the site could not be built. Its own messages are above.`);
  }
}

const before = fingerprint();

if (build.npm && existsSync(at(SITE, 'package-lock.json'))) {
  run('npm', ['ci', '--ignore-scripts'], at(SITE));
}
console.log(`Building the site: ${build.words}`);
run(build.program, build.args, build.cwd);

const after = fingerprint();

if (!existsSync(at(BUILT, 'index.html'))) {
  fail(`The build made no ${BUILT}/index.html. The site's front page must be there.`);
}

if (before.hash !== after.hash) {
  const changed = execFileSync('git', ['-C', root, 'status', '--short', '--untracked-files=all', '--', BUILT], {
    encoding: 'utf8',
  }).trimEnd();
  fail(
    `${BUILT} was not what the build makes from the documents.\n` +
      (changed === '' ? '' : `${changed}\n`) +
      `The build has written it again. On your computer: run "${build.words}", look at "git diff -- ${BUILT}", and commit ${BUILT} together with the document you changed.`,
  );
}

console.log(`${BUILT} is what the build makes: ${after.count} files, unchanged.`);
