#!/usr/bin/env node
// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

// Looks whether CIG has released a newer Star Citizen SDK than the one this project is
// built on, and whether CIG's newest release has a part that the server does not cover.
//
//   node scripts/ci/sdk-watch.mjs [--body FILE]
//
// It compares three things:
//
//   - the tag of CIG's newest release with the tag that Cargo.toml pins CIG's crates to;
//   - the crates in the folder crates/ of that release with the crates that Cargo.toml
//     takes from CIG's repository;
//   - the schema packages of every .proto file of that release with those of the copies
//     under sdk/<pinned tag>/.
//
// When there is a newer release, it also fetches the pinned one and lists what the newer
// one adds: every reading (a field of a message or of the field catalog), every value of a
// state, and every action it names. Each of them must be added to the fake game, so the
// issue names them one by one. The tests in src/telemetry/scenario.rs and
// src/telemetry/mock.rs then fail until the readings, the states and the actions of the
// schema files are there.
//
// A newer tag means: move to it, as guides/general/updating-the-sdk.md says. A crate or a
// schema package that the server does not cover is the sign of a new API: after the move,
// guides/general/adding-an-api.md.
//
// The game's full list of actions is not in the SDK. scripts/ci/actions-watch.mjs watches the
// one that CIG publishes with its Stream Deck plugin.
//
// It asks GitHub's API for CIG's releases, and fetches the newest one with git into a
// temporary folder, which it removes again. It changes nothing in this repository. A
// release marked as a draft or a pre-release, and a tag that is not "sc-" and a version,
// are left out.
//
// The workflow .github/workflows/sdk-watch.yml runs it once a week. When there is
// something to do, the script writes the text of an issue into FILE, made from the
// checklist in .github/ISSUE_TEMPLATE/sdk-release.md, and the workflow opens it. With
// GITHUB_REPOSITORY set, it first looks through every issue of that repository, open or
// closed, and asks for no issue when one about the same tag is there already.
//
// Environment, all of it optional:
//   GH_TOKEN or GITHUB_TOKEN  sent to GitHub's API. Without it GitHub allows 60 requests an
//                             hour, which is plenty for a run by hand.
//   GITHUB_REPOSITORY         owner/name of the repository whose issues are looked through.
//   GITHUB_OUTPUT             receives the lines issue=true or issue=false, tag= and title=.
//
// Exit code 0 when the comparison was made, whatever it found; 2 when it could not be made.
// No package is needed, only Node 22.18 or newer, git and the internet.
//
// Its tests need no internet: node --test scripts/ci/sdk-watch.test.mjs

import { execFileSync } from 'node:child_process';
import { appendFileSync, existsSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import process from 'node:process';
import { fileURLToPath } from 'node:url';

/** CIG's repository: where the releases are, and where Cargo.toml takes CIG's crates from. */
export const CIG_REPOSITORY = 'cig-oss/starcitizen-sdk';
const CIG_URL = `https://github.com/${CIG_REPOSITORY}`;

/** This project's repository, for the links in an issue when GITHUB_REPOSITORY is not set. */
export const THIS_REPOSITORY = 'eugenebednik/sc-blackbox-mcp';

/** The guide for a new release, the guide for a new API, and the checklist an issue carries. */
export const UPDATE_GUIDE = 'guides/general/updating-the-sdk.md';
export const API_GUIDE = 'guides/general/adding-an-api.md';
export const TEMPLATE = '.github/ISSUE_TEMPLATE/sdk-release.md';

/** Folders of a release that hold no part of the SDK: git's own, and what a build leaves. */
const NOT_READ = new Set(['.git', 'target', 'node_modules']);

/** The most pages of a list that are read from GitHub's API, a hundred entries each. */
const MOST_PAGES = 50;

/**
 * The numbers of a release tag, such as [1, 2, 3] for "sc-1.2.3", or null for a tag that
 * is not "sc-" and a version.
 */
export function versionOf(tag) {
  const match = /^sc-(\d+(?:\.\d+)*)$/.exec(tag ?? '');
  return match ? match[1].split('.').map(Number) : null;
}

/** Below 0 when tag a is the older release, 0 when both are the same, above 0 when a is newer. */
export function compareTags(a, b) {
  const [first, second] = [versionOf(a), versionOf(b)];
  for (let index = 0; index < Math.max(first.length, second.length); index += 1) {
    const difference = (first[index] ?? 0) - (second[index] ?? 0);
    if (difference !== 0) {
      return Math.sign(difference);
    }
  }
  return 0;
}

/**
 * The tag that Cargo.toml pins CIG's crates to, and the names of those crates. Throws when
 * Cargo.toml takes no crate from CIG, or not all of them at one tag.
 */
export function pinnedSdk(cargoToml) {
  const crates = [];
  for (const line of cargoToml.split('\n')) {
    const entry = /^([A-Za-z0-9_-]+)\s*=\s*\{(.*)\}\s*$/.exec(line.trim());
    const git = entry && /\bgit\s*=\s*"([^"]+)"/.exec(entry[2]);
    if (!git || git[1].replace(/\.git$/, '').replace(/\/$/, '') !== CIG_URL) {
      continue;
    }
    const tag = /\btag\s*=\s*"([^"]+)"/.exec(entry[2]);
    crates.push({ name: entry[1], tag: tag ? tag[1] : null });
  }
  if (crates.length === 0) {
    throw new Error(`Cargo.toml takes no crate from ${CIG_URL}, so there is no pinned release to compare.`);
  }
  const tags = new Set(crates.map((crate) => crate.tag));
  if (tags.size !== 1 || tags.has(null)) {
    const each = crates.map((crate) => `${crate.name} ${crate.tag ? `at ${crate.tag}` : 'with no tag'}`);
    throw new Error(`Cargo.toml must pin every crate from ${CIG_URL} to one tag. It has: ${each.join(', ')}.`);
  }
  const [tag] = tags;
  if (!versionOf(tag)) {
    throw new Error(`Cargo.toml pins CIG's crates to "${tag}", which is not "sc-" and a version.`);
  }
  return { tag, crates: crates.map((crate) => crate.name).sort() };
}

/**
 * The newest of CIG's releases, as GitHub's API lists them, and the tags that were left out
 * because they are not "sc-" and a version. Drafts and pre-releases do not count.
 */
export function newestRelease(releases) {
  const usable = [];
  const leftOut = [];
  for (const release of releases) {
    if (release.draft || release.prerelease) {
      continue;
    }
    if (versionOf(release.tag_name)) {
      usable.push(release);
    } else {
      leftOut.push(release.tag_name);
    }
  }
  usable.sort((a, b) => compareTags(b.tag_name, a.tag_name));
  return { newest: usable[0] ?? null, leftOut };
}

/** The package a schema file declares, such as "sc.game.telemetry.v1", or null. */
export function schemaPackage(protoText) {
  const match = /^\s*package\s+([A-Za-z_][\w.]*)\s*;/m.exec(protoText);
  return match ? match[1] : null;
}

/** Every file below a folder whose name passes the test, without the folders in NOT_READ. */
function filesBelow(folder, wanted) {
  const found = [];
  for (const entry of readdirSync(folder, { withFileTypes: true })) {
    const full = path.join(folder, entry.name);
    if (entry.isDirectory()) {
      if (!NOT_READ.has(entry.name)) {
        found.push(...filesBelow(full, wanted));
      }
    } else if (wanted(entry.name)) {
      found.push(full);
    }
  }
  return found;
}

/** The schema packages of every .proto file below a folder, sorted, each once. */
export function packagesBelow(folder) {
  const packages = new Set();
  for (const file of filesBelow(folder, (name) => name.endsWith('.proto'))) {
    const declared = schemaPackage(readFileSync(file, 'utf8'));
    if (declared) {
      packages.add(declared);
    }
  }
  return [...packages].sort();
}

/** The name in the [package] part of a crate's Cargo.toml, or null. */
function crateName(manifest) {
  const part = manifest.split(/^\[/m).find((section) => section.startsWith('package]'));
  const name = part && /^\s*name\s*=\s*"([^"]+)"/m.exec(part);
  return name ? name[1] : null;
}

/**
 * What a release of CIG's SDK holds, unpacked in a folder: its crates (each folder under
 * crates/ with a Cargo.toml, by the crate's name) and the schema packages of its .proto
 * files. A Rust program elsewhere in the release, such as CIG's viewer under tools/, is
 * no crate of the SDK.
 */
export function sdkParts(folder) {
  const crates = [];
  const cratesFolder = path.join(folder, 'crates');
  if (existsSync(cratesFolder)) {
    for (const entry of readdirSync(cratesFolder, { withFileTypes: true })) {
      const manifest = path.join(cratesFolder, entry.name, 'Cargo.toml');
      if (entry.isDirectory() && existsSync(manifest)) {
        crates.push(crateName(readFileSync(manifest, 'utf8')) ?? entry.name);
      }
    }
  }
  return { crates: crates.sort(), packages: packagesBelow(folder) };
}

/** The text of a schema file or of fields.toml without its comments. */
const withoutComments = (text, mark) =>
  text
    .split('\n')
    .map((line) => (line.includes(mark) ? line.slice(0, line.indexOf(mark)) : line))
    .join('\n');

/**
 * The fields and the enum values that a schema file defines, as "Message.field" and
 * "Enum.VALUE", with the messages and enums around them in front: "Outer.Inner.field".
 */
export function schemaNames(protoText) {
  const fields = [];
  const values = [];
  const around = [];
  const text = withoutComments(protoText.replace(/\/\*[\s\S]*?\*\//g, ' '), '//');
  // A block's start, a block's end, or one statement up to its semicolon.
  for (const [piece] of text.matchAll(/[^;{}]*\{|\}|[^;{}]+;/g)) {
    if (piece === '}') {
      around.pop();
      continue;
    }
    if (piece.endsWith('{')) {
      const block = /\b(message|enum|oneof|service|extend)\s+([\w.]+)\s*\{$/.exec(piece);
      around.push({ kind: block?.[1] ?? 'other', name: block?.[2] ?? '' });
      continue;
    }
    // A oneof is no part of a field's name: its fields belong to the message around it.
    const inside = around.filter((block) => block.kind === 'message' || block.kind === 'enum');
    const innermost = around.findLast((block) => block.kind !== 'oneof');
    const statement = /(?:^|\s)(\w+)\s*=\s*-?(?:0x[0-9a-fA-F]+|\d+)\s*(?:\[[\s\S]*\])?\s*;$/.exec(piece);
    if (!statement || !innermost || /^\s*(?:option|reserved|extensions)\b/.test(piece)) {
      continue;
    }
    const name = [...inside.map((block) => block.name), statement[1]].join('.');
    if (innermost.kind === 'enum') {
      values.push(name);
    } else if (innermost.kind === 'message') {
      fields.push(name);
    }
  }
  return { fields, values };
}

/**
 * Every action that a text of the SDK names. Two kinds: a quoted name in an `access` line
 * of fields.toml, whatever it looks like, and a word that starts with "v_", as the game's
 * vehicle actions do, anywhere, comments included.
 */
export function actionNames(text) {
  const names = new Set();
  for (const [line] of text.matchAll(/^\s*access\s*=.*$/gm)) {
    for (const [, name] of line.matchAll(/\b(?:Toggle|action|forward|back)\s*=\s*"([^"]+)"/g)) {
      names.add(name);
    }
  }
  for (const [name] of text.matchAll(/\bv_[a-z0-9]+(?:_[a-z0-9]+)*\b/g)) {
    names.add(name);
  }
  return [...names];
}

/**
 * What a release of the SDK, unpacked in a folder, can show and do: its names, sorted. With
 * `packages`, only the schema files of these packages count: a new API has no place in this
 * fake game, and gets one of its own.
 */
export function sdkNames(folder, packages = null) {
  const fields = new Set();
  const values = new Set();
  const catalog = new Set();
  const actions = new Set();
  for (const file of filesBelow(folder, (name) => name.endsWith('.proto') || name === 'fields.toml')) {
    const text = readFileSync(file, 'utf8');
    if (packages && file.endsWith('.proto') && !packages.includes(schemaPackage(text))) {
      continue;
    }
    actionNames(text).forEach((name) => actions.add(name));
    if (file.endsWith('.proto')) {
      const names = schemaNames(text);
      names.fields.forEach((name) => fields.add(name));
      names.values.forEach((name) => values.add(name));
    } else {
      for (const [, id] of withoutComments(text, '#').matchAll(/^\s*id\s*=\s*"([^"]+)"/gm)) {
        catalog.add(id);
      }
    }
  }
  const sorted = (names) => [...names].sort();
  return { fields: sorted(fields), values: sorted(values), catalog: sorted(catalog), actions: sorted(actions) };
}

/** The names of `next` that `previous` does not have, kind by kind. */
export function addedNames(previous, next) {
  const added = {};
  for (const kind of Object.keys(next)) {
    added[kind] = next[kind].filter((name) => !previous[kind].includes(name));
  }
  return added;
}

/** The kinds of names, and how a sentence calls each. */
const KINDS = [
  ['fields', 'New readings (fields of the schemas)'],
  ['values', 'New values of a state'],
  ['catalog', 'New values of the field catalog'],
  ['actions', 'New actions'],
];

/** The marker an issue of this script carries, so that it is found again whatever its title. */
export function markerFor(tag) {
  return `<!-- sdk-watch: ${tag} -->`;
}

/**
 * An issue, open or closed, about the release with this tag: one that carries the marker,
 * or one whose title says "SDK release" and names the tag. The tag must stand alone in the
 * title: an issue about sc-1.2.30 is not one about sc-1.2.3.
 */
export function earlierIssue(issues, tag) {
  const escaped = tag.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  const named = new RegExp(`(?<![\\w.-])${escaped}(?![\\w-]|\\.\\d)`);
  return (
    issues.find((issue) => {
      const title = issue.title ?? '';
      return (issue.body ?? '').includes(markerFor(tag)) || (/SDK release/i.test(title) && named.test(title));
    }) ?? null
  );
}

/** The text of the issue template without its front matter. */
export function templateBody(template) {
  const match = /^---\r?\n[\s\S]*?\r?\n---\r?\n/.exec(template);
  return (match ? template.slice(match[0].length) : template).trim();
}

/**
 * What there is to do: whether the newest release is newer than the pinned one, and which
 * crates and schema packages of the newest release the server does not cover, or no longer
 * finds there.
 */
export function compareParts({ pinned, newestTag, parts, covered }) {
  return {
    newer: compareTags(newestTag, pinned.tag) > 0,
    behind: compareTags(newestTag, pinned.tag) < 0,
    newCrates: parts.crates.filter((crate) => !covered.crates.includes(crate)),
    newPackages: parts.packages.filter((name) => !covered.packages.includes(name)),
    goneCrates: covered.crates.filter((crate) => !parts.crates.includes(crate)),
    gonePackages: covered.packages.filter((name) => !parts.packages.includes(name)),
  };
}

/** The title of the issue for these findings, or null when there is nothing to do. */
export function issueTitle(tag, findings) {
  const uncovered = findings.newCrates.length + findings.newPackages.length > 0;
  if (findings.newer && uncovered) {
    return `New SDK release: ${tag}, with a part the server does not cover`;
  }
  if (findings.newer) {
    return `New SDK release: ${tag}`;
  }
  if (uncovered) {
    return `SDK release ${tag} has a part the server does not cover`;
  }
  return null;
}

const listed = (names) => names.map((name) => `\`${name}\``).join(', ');

/** The text of the issue: what was found, then the checklist of the template. */
export function issueBody({ repository, pinned, newest, findings, added = null, template }) {
  const guide = (file) => `https://github.com/${repository}/blob/main/${file}`;
  const lines = [markerFor(newest.tag_name), '', 'The weekly check `.github/workflows/sdk-watch.yml` found this:', ''];
  const published = (newest.published_at ?? '').slice(0, 10);
  lines.push(
    `- CIG's newest SDK release is [\`${newest.tag_name}\`](${newest.html_url ?? `${CIG_URL}/releases/tag/${newest.tag_name}`})` +
      (published ? `, published on ${published}.` : '.'),
  );
  lines.push(`- This project is built on \`${pinned.tag}\`: \`Cargo.toml\` pins CIG's crates to it.`);
  if (findings.newCrates.length > 0) {
    lines.push(`- \`${newest.tag_name}\` has crates that the server does not use: ${listed(findings.newCrates)}.`);
  }
  if (findings.newPackages.length > 0) {
    lines.push(`- \`${newest.tag_name}\` has schema packages that the server does not cover: ${listed(findings.newPackages)}.`);
  }
  if (findings.goneCrates.length > 0) {
    lines.push(`- \`${newest.tag_name}\` no longer has crates that the server uses: ${listed(findings.goneCrates)}.`);
  }
  if (findings.gonePackages.length > 0) {
    lines.push(`- \`${newest.tag_name}\` no longer has schema packages that the server covers: ${listed(findings.gonePackages)}.`);
  }
  if (added) {
    lines.push('', '**Add to the fake game:**', '');
    const found = KINDS.filter(([kind]) => added[kind].length > 0);
    for (const [kind, words] of found) {
      lines.push(`- [ ] ${words}: ${listed(added[kind])}`);
    }
    lines.push(
      found.length > 0
        ? '\nEvery one of them belongs in the fake game, so that people can build with it: step 6 of the guide says where.'
        : `Nothing: what the server covers of \`${newest.tag_name}\` has no reading, no state and no action that \`${pinned.tag}\` does not have.`,
    );
  }
  if (findings.newer) {
    lines.push('', `Move to \`${newest.tag_name}\` with the guide [Updating to a new SDK release](${guide(UPDATE_GUIDE)}).`);
  }
  if (findings.newCrates.length + findings.newPackages.length > 0) {
    lines.push(
      '',
      `A crate or a schema package that the server does not cover is the sign of a new API. ` +
        `${findings.newer ? 'After the move, read' : 'Read'} the guide [Adding an API to this server](${guide(API_GUIDE)}).`,
    );
  }
  lines.push('', '---', '', templateBody(template), '');
  return lines.join('\n');
}

/**
 * The whole comparison. Every source is handed in, so that the test can run it without the
 * internet:
 *
 *   repositoryFolder  the top of this repository
 *   repository        owner/name, for the links in the issue
 *   releases()        CIG's releases, as GitHub's API lists them
 *   fetchSdk(tag)     a folder with that release of the SDK
 *   issues()          every issue of the repository, open or closed; null when not looked up
 *
 * It returns the lines to print, the newest tag, and the issue to open, or null.
 */
export async function watch({ repositoryFolder, repository, releases, fetchSdk, issues }) {
  const lines = [];
  const pinned = pinnedSdk(readFileSync(path.join(repositoryFolder, 'Cargo.toml'), 'utf8'));
  lines.push(`Cargo.toml pins CIG's crates to ${pinned.tag}.`);

  const copies = path.join(repositoryFolder, 'sdk', pinned.tag);
  if (!existsSync(copies)) {
    throw new Error(`sdk/${pinned.tag}/ is missing. Cargo.toml pins ${pinned.tag}, so the copies of CIG's files belong there.`);
  }
  const covered = { crates: pinned.crates, packages: packagesBelow(copies) };

  const { newest, leftOut } = newestRelease(await releases());
  for (const tag of leftOut) {
    lines.push(`Left out: the release ${tag}, because its tag is not "sc-" and a version.`);
  }
  if (!newest) {
    throw new Error(`${CIG_URL} lists no release whose tag is "sc-" and a version.`);
  }
  const published = (newest.published_at ?? '').slice(0, 10);
  lines.push(`CIG's newest release is ${newest.tag_name}${published ? `, published on ${published}` : ''}.`);

  const newestFolder = await fetchSdk(newest.tag_name);
  const parts = sdkParts(newestFolder);
  const findings = compareParts({ pinned, newestTag: newest.tag_name, parts, covered });
  const crateNote = findings.newCrates.length > 0 ? `The server does not use ${findings.newCrates.join(', ')}.` : 'The server uses each of them.';
  const packageNote =
    findings.newPackages.length > 0 ? `The server does not cover ${findings.newPackages.join(', ')}.` : 'The server covers each of them.';
  lines.push(`Crates in ${newest.tag_name}: ${parts.crates.join(', ') || 'none'}. ${crateNote}`);
  lines.push(`Schema packages in ${newest.tag_name}: ${parts.packages.join(', ') || 'none'}. ${packageNote}`);
  if (findings.goneCrates.length > 0) {
    lines.push(`${newest.tag_name} no longer has ${findings.goneCrates.join(', ')}, which the server uses.`);
  }
  if (findings.gonePackages.length > 0) {
    lines.push(`${newest.tag_name} no longer has ${findings.gonePackages.join(', ')}, which the server covers.`);
  }

  const title = issueTitle(newest.tag_name, findings);
  if (!title) {
    lines.push(
      findings.behind
        ? `Nothing to do: Cargo.toml pins ${pinned.tag}, which is newer than CIG's newest release.`
        : "Nothing to do: this project is on CIG's newest release and covers all of it.",
    );
    return { lines, tag: newest.tag_name, issue: null };
  }
  if (findings.newer) {
    lines.push(`To do: move from ${pinned.tag} to ${newest.tag_name}, as ${UPDATE_GUIDE} says.`);
  }
  const added = findings.newer ? addedNames(sdkNames(await fetchSdk(pinned.tag), covered.packages), sdkNames(newestFolder, covered.packages)) : null;
  if (added) {
    const found = KINDS.filter(([kind]) => added[kind].length > 0);
    for (const [kind, words] of found) {
      lines.push(`To do: add to the fake game. ${words}: ${added[kind].join(', ')}.`);
    }
    if (found.length === 0) {
      lines.push(`Nothing to add to the fake game: what the server covers of ${newest.tag_name} has no new reading, state or action.`);
    }
  }
  if (findings.newCrates.length + findings.newPackages.length > 0) {
    lines.push(`To do: a part that the server does not cover is the sign of a new API. ${API_GUIDE} says what to do.`);
  }

  const known = issues ? await issues() : null;
  if (known === null) {
    lines.push('No issue was looked for: GITHUB_REPOSITORY is not set.');
  } else {
    const earlier = earlierIssue(known, newest.tag_name);
    if (earlier) {
      lines.push(`An issue about ${newest.tag_name} is there already: #${earlier.number}, "${earlier.title}". No second one is opened.`);
      return { lines, tag: newest.tag_name, issue: null };
    }
  }
  const template = readFileSync(path.join(repositoryFolder, TEMPLATE), 'utf8');
  return {
    lines,
    tag: newest.tag_name,
    issue: { title, body: issueBody({ repository, pinned, newest, findings, added, template }) },
  };
}

/** One answer of GitHub's API. */
async function askGithub(address, token, accept) {
  const headers = { Accept: accept, 'X-GitHub-Api-Version': '2022-11-28', 'User-Agent': 'sdk-watch' };
  if (token) {
    headers.Authorization = `Bearer ${token}`;
  }
  const answer = await fetch(address, { headers });
  if (!answer.ok) {
    throw new Error(`GitHub answered ${answer.status} ${answer.statusText} for ${address}.`);
  }
  return answer;
}

/** The text of one file from GitHub's API. */
export async function githubText(address, token) {
  return (await askGithub(`https://api.github.com${address}`, token, 'application/vnd.github.raw+json')).text();
}

/** Every entry of a list from GitHub's API, page by page. */
export async function githubList(address, token) {
  const entries = [];
  let next = `https://api.github.com${address}`;
  for (let page = 0; next && page < MOST_PAGES; page += 1) {
    const answer = await askGithub(next, token, 'application/vnd.github+json');
    entries.push(...(await answer.json()));
    next = /<([^>]+)>;\s*rel="next"/.exec(answer.headers.get('link') ?? '')?.[1] ?? null;
  }
  return entries;
}

/** The arguments of this script and of actions-watch.mjs. */
export function readArguments(argv) {
  let body = null;
  for (let index = 0; index < argv.length; index += 1) {
    if (argv[index] === '--body' && argv[index + 1]) {
      body = argv[index + 1];
      index += 1;
    } else {
      throw new Error(`"${argv[index]}" is not an argument of this script. Its only one is --body FILE.`);
    }
  }
  return { body };
}

async function main() {
  const { body } = readArguments(process.argv.slice(2));
  const repositoryFolder = execFileSync('git', ['rev-parse', '--show-toplevel'], { encoding: 'utf8' }).trim();
  const token = process.env.GH_TOKEN || process.env.GITHUB_TOKEN || '';
  const repository = process.env.GITHUB_REPOSITORY || '';
  const work = mkdtempSync(path.join(os.tmpdir(), 'sdk-watch-'));
  try {
    const result = await watch({
      repositoryFolder,
      repository: repository || THIS_REPOSITORY,
      releases: () => githubList(`/repos/${CIG_REPOSITORY}/releases?per_page=100`, token),
      fetchSdk: (tag) => {
        const folder = path.join(work, tag);
        // A shallow clone of an annotated tag makes git warn that the tag is no commit.
        // That warning is no failure, so git's messages are shown only when it fails.
        try {
          execFileSync('git', ['-c', 'advice.detachedHead=false', 'clone', '--quiet', '--depth', '1', '--branch', tag, `${CIG_URL}.git`, folder], {
            stdio: ['ignore', 'ignore', 'pipe'],
          });
        } catch (error) {
          throw new Error(`git could not fetch ${tag} from ${CIG_URL}: ${String(error.stderr ?? error.message).trim()}`);
        }
        return folder;
      },
      issues: repository ? () => githubList(`/repos/${repository}/issues?state=all&per_page=100`, token) : null,
    });
    if (result.issue && body) {
      writeFileSync(body, result.issue.body);
      result.lines.push(`The text of the issue "${result.issue.title}" is in ${body}.`);
    }
    for (const line of result.lines) {
      console.log(line);
    }
    if (process.env.GITHUB_OUTPUT) {
      appendFileSync(
        process.env.GITHUB_OUTPUT,
        `issue=${result.issue ? 'true' : 'false'}\ntag=${result.tag}\ntitle=${result.issue?.title ?? ''}\n`,
      );
    }
    if (process.env.GITHUB_STEP_SUMMARY) {
      appendFileSync(process.env.GITHUB_STEP_SUMMARY, `${result.lines.join('\n\n')}\n`);
    }
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main().catch((error) => {
    console.error(`sdk-watch: ${error.message}`);
    if (process.env.GITHUB_ACTIONS === 'true') {
      console.log(`::error::${error.message}`);
    }
    process.exit(2);
  });
}
