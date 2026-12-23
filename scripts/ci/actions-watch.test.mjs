// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

// The tests of actions-watch.mjs, without the internet: node --test scripts/ci/actions-watch.test.mjs

import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { test } from 'node:test';

import { compareTags, GUIDE_PART, markerFor, newestRelease, ownList, readActions, versionOf, watch } from './actions-watch.mjs';
import { UPDATE_GUIDE } from './sdk-watch.mjs';

const repositoryFolder = path.join(import.meta.dirname, '..', '..');
const own = ownList(repositoryFolder);
const [major, minor, patch] = versionOf(own.tag);
const NEXT = `v${major}.${minor}.${patch + 1}`;

const run = (text, issues = async () => []) =>
  watch({
    repositoryFolder,
    repository: 'made-up/repository',
    releases: async () => [{ tag_name: own.tag }, { tag_name: NEXT }],
    list: async (tag) => {
      assert.equal(tag, NEXT);
      return text;
    },
    issues,
  });

test('the newest release is the highest version that is no draft and no pre-release', () => {
  assert.ok(compareTags('v1.10.0', 'v1.9.9') > 0);
  assert.equal(compareTags('v1.0.1', 'v1.0.1'), 0);
  const releases = [
    { tag_name: 'v1.9.0' },
    { tag_name: 'v1.10.0' },
    { tag_name: 'v2.0.0', prerelease: true },
    { tag_name: 'v3.0.0', draft: true },
    { tag_name: 'nightly' },
  ];
  assert.equal(newestRelease(releases).tag_name, 'v1.10.0');
  assert.equal(newestRelease([{ tag_name: 'nightly' }]), null);
});

test('the copy in this repository is read whole', () => {
  const actions = readActions(own.text);
  assert.equal(actions.size, own.text.match(/^\[\[action\]\]$/gm).length);
  assert.deepEqual(actions.get('v_invoke_ping'), { category: 'spaceship_radar', holdable: true });
  assert.throws(() => readActions('# nothing\n'), /has no action/);
});

test('the same release, and a newer one with the same actions, are nothing to do', async () => {
  const same = await watch({
    repositoryFolder,
    repository: 'made-up/repository',
    releases: async () => [{ tag_name: own.tag }],
    list: () => assert.fail('nothing is fetched'),
    issues: () => assert.fail('no issue is looked for'),
  });
  assert.equal(same.issue, null);
  assert.match(same.lines.at(-1), /^Nothing to do: this project has CIG's newest list/);
  const newer = await run(`# another comment\n${own.text}`);
  assert.equal(newer.issue, null);
  assert.match(newer.lines.at(-1), /has the same actions\.$/);
});

test('every new, changed and removed action is named in the issue', async () => {
  const text = own.text
    .replace(/\[\[action\]\]\nname\s*= "v_lights"\ncategory = "[^"]+"\n/, '')
    .replace(/(name\s*= "v_eject"\ncategory = )"[^"]+"/, '$1"made_up_category"')
    .concat('\n[[action]]\nname     = "v_made_up"\ncategory = "spaceship_made_up"\nholdable = true\n');
  const { issue, lines } = await run(text);
  assert.equal(issue.title, `New list of actions: StarDeck ${NEXT}`);
  assert.ok(issue.body.startsWith(markerFor(NEXT)));
  assert.match(issue.body, /\*\*Add to the fake game:\*\*\n\n- \[ \] `v_made_up` \(spaceship_made_up, can be held\)\n/);
  assert.match(issue.body, /- \[ \] `v_eject` \(made_up_category\)/);
  assert.match(issue.body, /\*\*No longer on the list:\*\*\n\n- \[ \] `v_lights`\n/);
  assert.ok(lines.includes('To do: add to the fake game. New actions: v_made_up.'));

  // Never a second issue about the same release, also when the first one was closed.
  const again = await run(text, async () => [{ number: 7, title: 'Another title', state: 'closed', body: issue.body }]);
  assert.equal(again.issue, null);
  assert.match(again.lines.at(-1), /#7, "Another title"\. No second one is opened\.$/);
});

test('the guide has the part that the issue links', () => {
  const slugs = readFileSync(path.join(repositoryFolder, UPDATE_GUIDE), 'utf8')
    .split('\n')
    .filter((line) => line.startsWith('## '))
    .map((line) => line.slice(3).toLowerCase().replace(/[^\w\s-]/g, '').replace(/\s/g, '-'));
  assert.ok(slugs.includes(GUIDE_PART), slugs.join(', '));
});
