#!/usr/bin/env node
// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

// Looks whether CIG has published a newer list of the game's actions than the one that the
// fake game lists.
//
//   node scripts/ci/actions-watch.mjs [--body FILE]
//
// The list is the file actions.toml of CIG's Stream Deck plugin, StarDeck. This repository
// has an unchanged copy of it in sdk/stardeck-<tag>/. The script asks GitHub's API for the
// plugin's releases, reads the file of the newest one, and compares the two: which actions
// are new, which are gone, and which have another category or another hold. A release with
// the same actions is nothing to do.
//
// scripts/ci/sdk-watch.mjs does the same for the SDK. The workflow
// .github/workflows/sdk-watch.yml runs both once a week and opens an issue when there is
// something to do. The issue names every new action, because each belongs in the fake game,
// and links the part of guides/general/updating-the-sdk.md with the steps. There is never a
// second issue about the same release.
//
// It changes nothing in this repository. The environment and the exit codes are those of
// sdk-watch.mjs. No package is needed, only Node 22.18 or newer, git and the internet.
//
// Its tests need no internet: node --test scripts/ci/actions-watch.test.mjs

import { execFileSync } from 'node:child_process';
import { appendFileSync, existsSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import process from 'node:process';
import { fileURLToPath } from 'node:url';

import { githubList, githubText, readArguments, THIS_REPOSITORY, UPDATE_GUIDE } from './sdk-watch.mjs';

/** CIG's repository with the list, and the list's path in it. */
export const STARDECK_REPOSITORY = 'cig-oss/sc-stardeck-plugin';
export const LIST = 'actions.toml';

/** The heading of the guide's part about a new list, as GitHub writes it in a link. */
export const GUIDE_PART = 'when-only-cigs-list-of-actions-is-new';

/** The numbers of a tag, such as [1, 0, 1] for "v1.0.1", or null for any other tag. */
export function versionOf(tag) {
  const match = /^v(\d+)\.(\d+)\.(\d+)$/.exec(tag);
  return match ? match.slice(1).map(Number) : null;
}

/** Below 0 when the first tag is older, above 0 when it is newer, 0 for the same version. */
export function compareTags(a, b) {
  const [left, right] = [versionOf(a), versionOf(b)];
  const at = left.findIndex((number, index) => number !== right[index]);
  return at < 0 ? 0 : left[at] - right[at];
}

/** The newest release that is no draft and no pre-release, or null. */
export function newestRelease(releases) {
  const usable = releases.filter((release) => !release.draft && !release.prerelease && versionOf(release.tag_name));
  return usable.sort((a, b) => compareTags(b.tag_name, a.tag_name))[0] ?? null;
}

/** The actions of the list, by name: `{ category, holdable }`. */
export function readActions(text) {
  const actions = new Map();
  for (const block of text.split(/^\[\[action\]\][^\n]*$/m).slice(1)) {
    const value = (key) => new RegExp(`^\\s*${key}\\s*=\\s*"([^"]+)"`, 'm').exec(block)?.[1];
    const name = value('name');
    if (!name) {
      throw new Error(`${LIST} has an action without a name.`);
    }
    actions.set(name, { category: value('category') ?? '', holdable: /^\s*holdable\s*=\s*true\b/m.test(block) });
  }
  if (actions.size === 0) {
    throw new Error(`${LIST} has no action, so it is not the list this script knows.`);
  }
  return actions;
}

/** What is new, gone and different from one list to the next. */
export function compareLists(previous, next) {
  const same = (a, b) => a.category === b.category && a.holdable === b.holdable;
  return {
    added: [...next.keys()].filter((name) => !previous.has(name)),
    gone: [...previous.keys()].filter((name) => !next.has(name)),
    changed: [...next.keys()].filter((name) => previous.has(name) && !same(previous.get(name), next.get(name))),
  };
}

/** The copy in this repository: its folder's tag and its text. */
export function ownList(repositoryFolder) {
  const folders = readdirSync(path.join(repositoryFolder, 'sdk')).filter((name) => versionOf(name.replace(/^stardeck-/, '')));
  const file = folders.length === 1 ? path.join(repositoryFolder, 'sdk', folders[0], LIST) : null;
  if (!file || !existsSync(file)) {
    throw new Error(`sdk/ must have one folder "stardeck-" and a tag, with ${LIST} in it. It has: ${folders.join(', ') || 'none'}.`);
  }
  return { tag: folders[0].replace(/^stardeck-/, ''), text: readFileSync(file, 'utf8') };
}

/** The marker an issue of this script carries, so that it is found again whatever its title. */
export const markerFor = (tag) => `<!-- actions-watch: ${tag} -->`;

const described = (name, { category, holdable }) => `\`${name}\` (${category}${holdable ? ', can be held' : ''})`;

/** The text of the issue. */
export function issueBody({ repository, own, newest, differences, actions }) {
  const { added, gone, changed } = differences;
  const lines = [
    markerFor(newest.tag_name),
    '',
    'The weekly check `.github/workflows/sdk-watch.yml` found this:',
    '',
    `- CIG's newest release of StarDeck is [\`${newest.tag_name}\`](https://github.com/${STARDECK_REPOSITORY}/releases/tag/${newest.tag_name}). Its file \`${LIST}\` is CIG's list of the game's actions.`,
    `- The fake game lists the actions of \`${own.tag}\`: \`sdk/stardeck-${own.tag}/${LIST}\`.`,
    '',
  ];
  if (added.length > 0) {
    lines.push('**Add to the fake game:**', '', ...added.map((name) => `- [ ] ${described(name, actions.get(name))}`), '');
  }
  if (changed.length > 0) {
    lines.push('**Another category, or another hold:**', '', ...changed.map((name) => `- [ ] ${described(name, actions.get(name))}`), '');
  }
  if (gone.length > 0) {
    lines.push('**No longer on the list:**', '', ...gone.map((name) => `- [ ] \`${name}\``), '');
  }
  lines.push(
    `One copied file does all of it: follow the part [When only CIG's list of actions is new](https://github.com/${repository}/blob/main/${UPDATE_GUIDE}#${GUIDE_PART}) of the guide.`,
    '',
    'This page is public. Never paste a passphrase here, and never paste or attach a capture or a log of a real game.',
    '',
  );
  return lines.join('\n');
}

/**
 * The whole comparison. Every source is handed in, so that the test can run it without the
 * internet:
 *
 *   repositoryFolder  the top of this repository
 *   repository        owner/name, for the link in the issue
 *   releases()        StarDeck's releases, as GitHub's API lists them
 *   list(tag)         the text of actions.toml in that release
 *   issues()          every issue of the repository, open or closed; null when not looked up
 *
 * It returns the lines to print, the newest tag, and the issue to open, or null.
 */
export async function watch({ repositoryFolder, repository, releases, list, issues }) {
  const own = ownList(repositoryFolder);
  const before = readActions(own.text);
  const lines = [`The fake game lists the ${before.size} actions of StarDeck ${own.tag}.`];
  const newest = newestRelease(await releases());
  if (!newest) {
    throw new Error(`https://github.com/${STARDECK_REPOSITORY} lists no release whose tag is "v" and a version.`);
  }
  lines.push(`CIG's newest release of StarDeck is ${newest.tag_name}.`);
  const nothing = (why) => ({ lines: [...lines, `Nothing to do: ${why}`], tag: newest.tag_name, issue: null });
  if (compareTags(newest.tag_name, own.tag) <= 0) {
    return nothing("this project has CIG's newest list of actions.");
  }

  const actions = readActions(await list(newest.tag_name));
  const differences = compareLists(before, actions);
  const { added, gone, changed } = differences;
  if (added.length + gone.length + changed.length === 0) {
    return nothing(`the list of ${newest.tag_name} has the same actions.`);
  }
  if (added.length > 0) {
    lines.push(`To do: add to the fake game. New actions: ${added.join(', ')}.`);
  }
  if (changed.length > 0) {
    lines.push(`To do: these actions have another category or another hold: ${changed.join(', ')}.`);
  }
  if (gone.length > 0) {
    lines.push(`To do: these actions are no longer on the list: ${gone.join(', ')}.`);
  }
  lines.push(`${UPDATE_GUIDE} has the steps, in its part "When only CIG's list of actions is new".`);

  const known = issues ? await issues() : null;
  if (known === null) {
    lines.push('No issue was looked for: GITHUB_REPOSITORY is not set.');
  }
  const earlier = known?.find((issue) => (issue.body ?? '').includes(markerFor(newest.tag_name)));
  if (earlier) {
    lines.push(`An issue about StarDeck ${newest.tag_name} is there already: #${earlier.number}, "${earlier.title}". No second one is opened.`);
    return { lines, tag: newest.tag_name, issue: null };
  }
  return {
    lines,
    tag: newest.tag_name,
    issue: {
      title: `New list of actions: StarDeck ${newest.tag_name}`,
      body: issueBody({ repository, own, newest, differences, actions }),
    },
  };
}

async function main() {
  const { body } = readArguments(process.argv.slice(2));
  const repositoryFolder = execFileSync('git', ['rev-parse', '--show-toplevel'], { encoding: 'utf8' }).trim();
  const token = process.env.GH_TOKEN || process.env.GITHUB_TOKEN || '';
  const repository = process.env.GITHUB_REPOSITORY || '';
  const result = await watch({
    repositoryFolder,
    repository: repository || THIS_REPOSITORY,
    releases: () => githubList(`/repos/${STARDECK_REPOSITORY}/releases?per_page=100`, token),
    list: (tag) => githubText(`/repos/${STARDECK_REPOSITORY}/contents/${LIST}?ref=${tag}`, token),
    issues: repository ? () => githubList(`/repos/${repository}/issues?state=all&per_page=100`, token) : null,
  });
  if (result.issue && body) {
    writeFileSync(body, result.issue.body);
    result.lines.push(`The text of the issue "${result.issue.title}" is in ${body}.`);
  }
  result.lines.forEach((line) => console.log(line));
  if (process.env.GITHUB_OUTPUT) {
    appendFileSync(process.env.GITHUB_OUTPUT, `issue=${result.issue ? 'true' : 'false'}\ntag=${result.tag}\ntitle=${result.issue?.title ?? ''}\n`);
  }
  if (process.env.GITHUB_STEP_SUMMARY) {
    appendFileSync(process.env.GITHUB_STEP_SUMMARY, `${result.lines.join('\n\n')}\n`);
  }
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main().catch((error) => {
    console.error(`actions-watch: ${error.message}`);
    if (process.env.GITHUB_ACTIONS === 'true') {
      console.log(`::error::${error.message}`);
    }
    process.exit(2);
  });
}
