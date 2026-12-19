#!/usr/bin/env node
// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

// Checks that every link inside the repository leads somewhere.
//
//   node scripts/ci/check-links.mjs
//
// It reads every Markdown file, every llms.txt and the built pages of the site, and
// looks at three kinds of link:
//
//   - a relative link to a file or a folder of this repository ("docs/install.md"),
//     with its heading if it names one ("docs/install.md#windows");
//   - a full address of this repository on GitHub that names a file on main
//     (".../blob/main/docs/install.md");
//   - a full address of the project's site, which must be a file in site/dist, or one of
//     the files that the site's server provides itself (FROM_THE_HOST in site/settings.mjs).
//
// Any other address on the internet is left alone: a run of CI must not fail because
// somebody else's server is slow.
//
// CIG's files, copied unchanged into folders named "sdk", are not read: their links
// point into CIG's own repository. Nor is an HTML file that the site carries as a copy
// of a file of the skill: it is a file to read there, not a page of the site, and its
// links count from the example app's own server.
//
// Exit code 0 when every link resolves, 1 when one does not, 2 when the script itself
// could not run. No package is needed, only Node 22.18 or newer and git.

import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import process from 'node:process';
import { FROM_THE_HOST, LOOK } from '../../site/settings.mjs';

/** Where this repository lives on GitHub, and the branch whose files a link may name. */
const REPOSITORY = 'https://github.com/eugenebednik/sc-blackbox-mcp';
const RAW = 'https://raw.githubusercontent.com/eugenebednik/sc-blackbox-mcp';
const BRANCHES = ['main', 'HEAD', 'refs/heads/main'];

/** The project's site, and the folder of this repository it is served from. */
const SITE = 'https://blackbox.development.sc';
const SITE_FOLDER = 'site/dist';

/** The skill, and where the site carries a copy of its files. */
const SKILL_FOLDER = 'skills/sc-blackbox';
const SKILL_ON_SITE = `${SITE_FOLDER}/skill`;

/**
 * Files of the look that the web server provides and the site does not carry (LOOK in
 * site/settings.mjs; site/serving.md says which). A page's link to one of them is left alone.
 */
const FROM_THE_SERVER = new Set([
  ...[...LOOK.stylesheets, ...LOOK.scripts].filter((file) => !existsSync(`site/look${file}`)),
  ...FROM_THE_HOST,
]);

/** Folders with CIG's unchanged files, at any depth. */
const CIG_COPY = /(^|\/)sdk\//;

const posix = path.posix;

function git(...args) {
  return execFileSync('git', args, { encoding: 'utf8', maxBuffer: 64 * 1024 * 1024 });
}

let root;
try {
  root = git('rev-parse', '--show-toplevel').trim();
} catch {
  console.error('check-links: this is not a git repository, or git is not installed.');
  process.exit(2);
}

// The files GitHub will have: tracked ones, and new ones that are not ignored. Names are
// compared exactly as written, so a link that differs only in upper and lower case fails
// here as it would on GitHub, also on a disk that does not tell the two apart.
const files = new Set(
  git('-C', root, 'ls-files', '-z', '--cached', '--others', '--exclude-standard')
    .split('\0')
    .filter((name) => name !== '' && existsSync(path.join(root, name))),
);
const folders = new Set(['']);
for (const file of files) {
  let folder = posix.dirname(file);
  while (folder !== '.' && !folders.has(folder)) {
    folders.add(folder);
    folder = posix.dirname(folder);
  }
}

const hasSite = folders.has(SITE_FOLDER);
const inSite = (file) => file.startsWith(`${SITE_FOLDER}/`);

function isRead(file) {
  if (CIG_COPY.test(file)) {
    return false;
  }
  if (file.endsWith('.md') || posix.basename(file) === 'llms.txt') {
    return true;
  }
  if (!inSite(file) || !file.endsWith('.html')) {
    return false;
  }
  // Under the site's copy of the skill, a page is one the build wrote: a list of files.
  // An HTML file that the skill has too belongs to the skill's example app.
  return !(file.startsWith(`${SKILL_ON_SITE}/`) && files.has(`${SKILL_FOLDER}/${file.slice(SKILL_ON_SITE.length + 1)}`));
}

/** The text of a file, or null for a file that is not text. */
const texts = new Map();
function textOf(file) {
  if (!texts.has(file)) {
    texts.set(file, readFileSync(path.join(root, file), 'utf8'));
  }
  return texts.get(file);
}

/**
 * The lines of a Markdown file with code taken out: fenced blocks become empty lines
 * and `inline code` becomes spaces, so that line numbers stay right.
 */
function withoutCode(text) {
  const lines = text.split('\n');
  let fence = null;
  return lines.map((line) => {
    const mark = /^\s{0,3}(`{3,}|~{3,})/.exec(line);
    if (fence !== null) {
      if (mark !== null && mark[1][0] === fence[0] && mark[1].length >= fence.length) {
        fence = null;
      }
      return '';
    }
    if (mark !== null) {
      fence = mark[1];
      return '';
    }
    return line.replace(/(`+)(?:(?!\1).)+\1/g, (code) => ' '.repeat(code.length));
  });
}

/** The name GitHub gives a heading in a link, before it numbers repeated ones. */
function slugOf(heading) {
  return heading
    .replace(/<[^>]*>/g, '')
    .replace(/!?\[((?:[^\]\\]|\\.)*)\]\([^)]*\)/g, '$1')
    .replace(/[`*]/g, '')
    .trim()
    .toLowerCase()
    .replace(/[^\p{L}\p{M}\p{N}\p{Pc} -]/gu, '')
    .replace(/ /g, '-');
}

/** Every name a link may put after "#" for this file. */
const anchors = new Map();
function anchorsOf(file) {
  if (anchors.has(file)) {
    return anchors.get(file);
  }
  const found = new Set();
  const text = textOf(file);
  for (const match of text.matchAll(/\b(?:id|name)\s*=\s*["']([^"']+)["']/g)) {
    found.add(match[1]);
  }
  if (file.endsWith('.md')) {
    const seen = new Map();
    const add = (heading) => {
      const slug = slugOf(heading);
      const count = seen.get(slug) ?? 0;
      seen.set(slug, count + 1);
      found.add(count === 0 ? slug : `${slug}-${count}`);
    };
    // Headings are read with inline code kept, because its text is part of the name.
    const plain = withoutCode(text);
    const lines = text.split('\n');
    for (let index = 0; index < lines.length; index += 1) {
      if (plain[index] === '' && lines[index] !== '') {
        continue; // inside a fenced block
      }
      const atx = /^\s{0,3}#{1,6}\s+(.*?)(?:\s+#+)?\s*$/.exec(lines[index]);
      if (atx !== null) {
        add(atx[1]);
      } else if (index > 0 && /^\s{0,3}(=+|-+)\s*$/.test(lines[index]) && lines[index - 1].trim() !== '') {
        add(lines[index - 1]);
      }
    }
  }
  anchors.set(file, found);
  return found;
}

function decoded(text) {
  try {
    return decodeURIComponent(text);
  } catch {
    return text;
  }
}

/**
 * Checks a path inside the repository, with an optional heading.
 * Returns null when it is fine, or the reason it is not.
 */
function checkPath(target, anchor, { indexPage = false } = {}) {
  let file = target.replace(/\/+$/, '');
  if (!files.has(file)) {
    if (!folders.has(file)) {
      return `there is no "${target || '.'}" in the repository`;
    }
    if (!indexPage) {
      return null; // a folder: GitHub shows its listing
    }
    file = file === '' ? 'index.html' : `${file}/index.html`;
    if (!files.has(file)) {
      return `the folder "${target}" has no index.html`;
    }
  }
  if (anchor !== '' && (file.endsWith('.md') || file.endsWith('.html'))) {
    const wanted = decoded(anchor);
    const known = anchorsOf(file);
    if (!known.has(wanted) && !known.has(wanted.toLowerCase())) {
      return `"${file}" has no heading or id that makes "#${anchor}"`;
    }
  }
  return null;
}

/** Splits "path?query#anchor" into the path and the anchor. */
function split(link) {
  const hash = link.indexOf('#');
  const anchor = hash === -1 ? '' : link.slice(hash + 1);
  const before = hash === -1 ? link : link.slice(0, hash);
  const query = before.indexOf('?');
  return { target: decoded(query === -1 ? before : before.slice(0, query)), anchor };
}

const counts = { files: 0, relative: 0, repository: 0, site: 0, siteNotBuilt: 0, elsewhere: 0 };

/** Checks one link found in `file`. Returns null when it is fine or not ours to check. */
function check(file, link) {
  if (link.startsWith(`${REPOSITORY}/`) || link.startsWith(`${RAW}/`)) {
    const rest = link.startsWith(`${RAW}/`)
      ? link.slice(RAW.length + 1)
      : (/^(?:blob|tree|raw)\/(.*)$/.exec(link.slice(REPOSITORY.length + 1)) ?? [])[1];
    if (rest === undefined) {
      counts.elsewhere += 1; // issues, releases and the like: not files
      return null;
    }
    const branch = BRANCHES.find((name) => rest === name || rest.startsWith(`${name}/`));
    if (branch === undefined) {
      counts.elsewhere += 1; // a tag or another branch: its files are not these files
      return null;
    }
    counts.repository += 1;
    const { target, anchor } = split(rest.slice(branch.length + 1));
    return checkPath(target, anchor);
  }
  if (link === SITE || link.startsWith(`${SITE}/`) || link.startsWith(`${SITE}#`)) {
    if (!hasSite) {
      counts.siteNotBuilt += 1;
      return null;
    }
    const { target, anchor } = split(link.slice(SITE.length).replace(/^\//, ''));
    if (FROM_THE_HOST.includes(`/${target}`)) {
      counts.elsewhere += 1; // the server's own file, not one of site/dist
      return null;
    }
    counts.site += 1;
    return checkPath(posix.join(SITE_FOLDER, target), anchor, { indexPage: true });
  }
  if (/^[a-zA-Z][a-zA-Z0-9+.-]*:/.test(link) || link.startsWith('//')) {
    counts.elsewhere += 1;
    return null;
  }
  counts.relative += 1;
  const { target, anchor } = split(link);
  if (target === '') {
    return checkPath(file, anchor);
  }
  // A link that starts with "/" counts from the top: of the site for its pages, of the
  // repository for everything else.
  if (inSite(file) && FROM_THE_SERVER.has(target)) {
    counts.elsewhere += 1; // served by the web server, not a file of the site
    return null;
  }
  const top = inSite(file) ? SITE_FOLDER : '';
  const joined = target.startsWith('/')
    ? posix.join(top, target).replace(/^\/+/, '')
    : posix.join(posix.dirname(file), target);
  const normal = posix.normalize(joined);
  if (normal === '..' || normal.startsWith('../')) {
    return 'it leads outside the repository';
  }
  const resolved = normal === '.' ? '' : normal;
  return checkPath(resolved, anchor, { indexPage: inSite(file) });
}

/** Every link in a file, as { line, link }. */
function linksIn(file) {
  const text = textOf(file);
  const found = [];
  const seen = new Set();
  const add = (line, raw) => {
    let link = raw.trim();
    if (link.startsWith('<') && link.endsWith('>')) {
      link = link.slice(1, -1).trim();
    }
    if (link === '' || seen.has(`${line} ${link}`)) {
      return;
    }
    seen.add(`${line} ${link}`);
    found.push({ line, link });
  };

  const all = text.split('\n');
  const lines = file.endsWith('.html') ? all : withoutCode(text);
  lines.forEach((line, index) => {
    const number = index + 1;
    if (!file.endsWith('.html')) {
      for (const match of line.matchAll(/\]\(\s*(<[^>]+>|[^\s)]+)/g)) {
        add(number, match[1]);
      }
      const definition = /^\s{0,3}\[[^\]]+\]:\s*(<[^>]+>|\S+)/.exec(line);
      if (definition !== null) {
        add(number, definition[1]);
      }
    }
    for (const match of line.matchAll(/\b(?:href|src)\s*=\s*["']([^"']+)["']/g)) {
      add(number, match[1]);
    }
  });
  // Addresses of this repository and of the site count wherever they stand, also in a
  // command inside a code block: a person or an agent will follow them.
  all.forEach((line, index) => {
    for (const start of [`${REPOSITORY}/`, `${RAW}/`, SITE]) {
      let from = line.indexOf(start);
      while (from !== -1) {
        const address = /^[^\s<>"'`)\]]+/.exec(line.slice(from))[0].replace(/[.,;:!?*]+$/, '');
        add(index + 1, address);
        from = line.indexOf(start, from + start.length);
      }
    }
  });
  return found;
}

const broken = [];
for (const file of [...files].sort()) {
  if (!isRead(file)) {
    continue;
  }
  counts.files += 1;
  for (const { line, link } of linksIn(file)) {
    const reason = check(file, link);
    if (reason !== null) {
      broken.push({ file, line, link, reason });
    }
  }
}

for (const { file, line, link, reason } of broken) {
  console.error(`${file}:${line}: the link "${link}" does not resolve: ${reason}.`);
  if (process.env.GITHUB_ACTIONS === 'true') {
    console.log(`::error file=${file},line=${line}::The link "${link}" does not resolve: ${reason}.`);
  }
}

const checked = counts.relative + counts.repository + counts.site;
console.log(
  `Read ${counts.files} files. Checked ${checked} links: ${counts.relative} relative, ` +
    `${counts.repository} to this repository on GitHub, ${counts.site} to the site. ` +
    `Left alone: ${counts.elsewhere} to other places.`,
);
if (counts.siteNotBuilt > 0) {
  console.log(
    `Not checked: ${counts.siteNotBuilt} links to ${SITE}, because there is no ${SITE_FOLDER} to compare them with.`,
  );
}
if (broken.length > 0) {
  console.error(
    `${broken.length} ${broken.length === 1 ? 'link does' : 'links do'} not resolve. ` +
      'Correct the link, or add the file it names.',
  );
  process.exit(1);
}
console.log('Every checked link resolves.');
