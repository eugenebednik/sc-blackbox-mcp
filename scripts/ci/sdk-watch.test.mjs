// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

// Tests of scripts/ci/sdk-watch.mjs. They need no internet: CIG's releases, the SDK and
// the issues are made up, in temporary folders that are removed again.
//
//   node --test scripts/ci/sdk-watch.test.mjs
//
// The last two tests read this repository's own Cargo.toml, guide and issue template.

import assert from 'node:assert/strict';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { after, describe, test } from 'node:test';
import { fileURLToPath } from 'node:url';

import {
  API_GUIDE,
  TEMPLATE,
  UPDATE_GUIDE,
  actionNames,
  addedNames,
  compareTags,
  earlierIssue,
  markerFor,
  newestRelease,
  pinnedSdk,
  schemaNames,
  sdkNames,
  sdkParts,
  templateBody,
  versionOf,
  watch,
} from './sdk-watch.mjs';

const REPOSITORY = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..', '..');
const CIG = 'https://github.com/cig-oss/starcitizen-sdk';
const CRATES = ['sc-field-catalog', 'sc-telemetry-client', 'sc-telemetry-mock', 'sc-telemetry-proto'];

const folders = [];
after(() => {
  for (const folder of folders) {
    rmSync(folder, { recursive: true, force: true });
  }
});

/** Writes files, given as { 'relative/path': 'text' }, into a new temporary folder. */
function folderWith(files) {
  const folder = mkdtempSync(path.join(os.tmpdir(), 'sdk-watch-test-'));
  folders.push(folder);
  for (const [name, text] of Object.entries(files)) {
    mkdirSync(path.dirname(path.join(folder, name)), { recursive: true });
    writeFileSync(path.join(folder, name), text);
  }
  return folder;
}

const cargoToml = (tag) =>
  [
    '[package]',
    'name = "made-up"',
    '',
    '[dependencies]',
    ...CRATES.map((crate) => `${crate} = { git = "${CIG}", tag = "${tag}" }`),
    'tokio = { version = "1", features = ["macros"] }',
    '',
  ].join('\n');

const proto = (name) => `syntax = "proto3";\n\npackage ${name};\n\nmessage Made {}\n`;

/** A repository like this one, built on `tag`, with schema files of `packages`. */
function repositoryAt(tag, packages = ['sc.game.telemetry.v1']) {
  const files = {
    'Cargo.toml': cargoToml(tag),
    [TEMPLATE]: '---\nname: New SDK release\ntitle: "New SDK release: sc-"\n---\n\n- [ ] 1. The first step.\n',
  };
  for (const name of packages) {
    files[`sdk/${tag}/crates/proto/${name.replaceAll('.', '/')}/api.proto`] = proto(name);
  }
  return folderWith(files);
}

/** A release of the SDK with these crates and schema packages. */
function sdkWith(crates = CRATES, packages = ['sc.game.telemetry.v1']) {
  const files = { 'README.md': 'A made-up SDK.\n' };
  for (const crate of crates) {
    files[`crates/${crate}/Cargo.toml`] = `[package]\nname = "${crate}"\nversion = "0.2.0"\n\n[dependencies]\nname-of-nothing = "1"\n`;
  }
  for (const name of packages) {
    files[`crates/sc-telemetry-proto/proto/${name.replaceAll('.', '/')}/api.proto`] = proto(name);
  }
  // A program of CIG's beside the crates, and a build's leftovers: neither is part of the SDK.
  files['tools/viewer/src-tauri/Cargo.toml'] = '[package]\nname = "telemetry-viewer"\n';
  files['target/debug/build/old.proto'] = proto('left.over.v1');
  return folderWith(files);
}

const release = (tag, extra = {}) => ({
  tag_name: tag,
  draft: false,
  prerelease: false,
  published_at: '2027-01-04T10:00:00Z',
  html_url: `${CIG}/releases/tag/${tag}`,
  ...extra,
});

/** Runs the whole comparison with made-up sources. */
function watchWith({ pinned = 'sc-7.0.4', releases, sdk = sdkWith(), before = sdk, issues = [] }) {
  const fetched = [];
  return watch({
    repositoryFolder: repositoryAt(pinned),
    repository: 'someone/sc-blackbox-mcp',
    releases: async () => releases,
    fetchSdk: async (tag) => {
      fetched.push(tag);
      return tag === pinned ? before : sdk;
    },
    issues: issues === null ? null : async () => issues,
  }).then((result) => ({ ...result, fetched }));
}

describe('release tags', () => {
  test('a tag is "sc-" and a version, and versions are compared number by number', () => {
    assert.deepEqual(versionOf('sc-7.0.4'), [7, 0, 4]);
    assert.equal(versionOf('v5.0.4'), null);
    assert.equal(versionOf('sc-7.0.4-ptu'), null);
    assert.ok(compareTags('sc-7.0.10', 'sc-7.0.9') > 0, '10 comes after 9, not before it as text');
    assert.ok(compareTags('sc-7.1', 'sc-7.0.4') > 0);
    assert.ok(compareTags('sc-6.9.9', 'sc-7.0.0') < 0);
    assert.equal(compareTags('sc-7.0', 'sc-7.0.0'), 0);
  });

  test('the newest release is the highest version that is neither a draft nor a pre-release', () => {
    const { newest, leftOut } = newestRelease([
      release('sc-7.0.9', { published_at: '2027-02-01T00:00:00Z' }),
      release('sc-7.0.10', { published_at: '2027-01-01T00:00:00Z' }),
      release('sc-7.1.0', { prerelease: true }),
      release('sc-8.0.0', { draft: true }),
      release('nightly'),
    ]);
    assert.equal(newest.tag_name, 'sc-7.0.10', 'the version decides, not the date');
    assert.deepEqual(leftOut, ['nightly']);
    assert.equal(newestRelease([release('sc-7.1.0', { prerelease: true })]).newest, null);
  });
});

describe("what Cargo.toml pins", () => {
  test("the tag of CIG's crates, and their names", () => {
    assert.deepEqual(pinnedSdk(cargoToml('sc-7.0.4')), { tag: 'sc-7.0.4', crates: CRATES });
  });

  test('crates at two tags, a crate with no tag, or no crate of CIG at all is an error', () => {
    const twoTags = cargoToml('sc-7.0.4').replace(/(sc-telemetry-mock = .*)sc-7\.0\.4/, '$1sc-7.0.3');
    assert.throws(() => pinnedSdk(twoTags), /one tag.*sc-telemetry-mock at sc-7\.0\.3/);
    const noTag = cargoToml('sc-7.0.4').replace(', tag = "sc-7.0.4" }', ', branch = "main" }');
    assert.throws(() => pinnedSdk(noTag), /with no tag/);
    assert.throws(() => pinnedSdk('[dependencies]\ntokio = "1"\n'), /takes no crate from/);
  });

  test("this repository's Cargo.toml pins four crates to one release", () => {
    const pinned = pinnedSdk(readFileSync(path.join(REPOSITORY, 'Cargo.toml'), 'utf8'));
    assert.ok(versionOf(pinned.tag), pinned.tag);
    assert.deepEqual(pinned.crates, CRATES);
  });
});

describe('the parts of a release', () => {
  test('crates are the folders under crates/ by their names, packages come from every schema file', () => {
    const parts = sdkParts(sdkWith([...CRATES, 'sc-made-up-client'], ['sc.game.telemetry.v1', 'sc.game.made_up.v1']));
    assert.deepEqual(parts.crates, [...CRATES, 'sc-made-up-client'].sort());
    assert.deepEqual(parts.packages, ['sc.game.made_up.v1', 'sc.game.telemetry.v1'], 'nothing from target/');
  });
});

describe('what a release can show and do', () => {
  const schema = `syntax = "proto3";
package sc.game.telemetry.v1;
/* message Old { bool gone = 1; } */
message Ship { // carries v_reset_everything
    enum Mode { MODE_UNSPECIFIED = 0; MODE_SCM = 1 [deprecated = true]; }
    reserved 2, 5 to 7;
    optional float speed = 1; // m/s = metres
    map<string, uint32> boxes = 3;
    oneof target { string place = 4; Ship other = 8 [json_name = "o"]; }
    option (made.up) = 5;
}
service Made { rpc Do(Ship) returns (Ship) {} }
`;
  const catalog = `# id = "not_this"; the action v_only_in_a_comment is real
[[field]]
id     = "speed"
access = { Toggle = { action = "v_speed_toggle", invert = true } }
[[field]]
id     = "door"
access = { Cycle = { forward = "door_open", back = "door_close" } }
`;

  test('fields and enum values are read with the messages around them', () => {
    assert.deepEqual(schemaNames(schema), {
      fields: ['Ship.speed', 'Ship.boxes', 'Ship.place', 'Ship.other'],
      values: ['Ship.Mode.MODE_UNSPECIFIED', 'Ship.Mode.MODE_SCM'],
    });
  });

  test('actions are read from the access lines, whatever their name, and from comments', () => {
    assert.deepEqual(actionNames(catalog).sort(), ['door_close', 'door_open', 'v_only_in_a_comment', 'v_speed_toggle']);
  });

  test('what a newer release adds is found, kind by kind', () => {
    const before = sdkNames(folderWith({ 'crates/a/api.proto': 'message Ship { bool on = 1; }', 'crates/b/fields.toml': '' }));
    const after = sdkNames(folderWith({ 'crates/a/api.proto': schema, 'crates/b/fields.toml': catalog }));
    assert.deepEqual(addedNames(before, after), {
      fields: ['Ship.boxes', 'Ship.other', 'Ship.place', 'Ship.speed'],
      values: ['Ship.Mode.MODE_SCM', 'Ship.Mode.MODE_UNSPECIFIED'],
      catalog: ['door', 'speed'],
      actions: ['door_close', 'door_open', 'v_only_in_a_comment', 'v_reset_everything', 'v_speed_toggle'],
    });
  });

  test('the issue lists every new reading, state and action to add to the fake game', async () => {
    const sdk = sdkWith();
    writeFileSync(path.join(sdk, 'crates/sc-field-catalog/fields.toml'), catalog);
    writeFileSync(path.join(sdk, 'crates/sc-telemetry-proto/proto/sc/game/telemetry/v1/types.proto'), schema);
    const result = await watchWith({ releases: [release('sc-7.0.5')], sdk, before: sdkWith() });
    const body = result.issue.body;
    assert.ok(body.includes('**Add to the fake game:**'));
    assert.ok(body.includes('- [ ] New readings (fields of the schemas): `Ship.boxes`, `Ship.other`, `Ship.place`, `Ship.speed`'));
    assert.ok(body.includes('- [ ] New actions: `door_close`, `door_open`, `v_only_in_a_comment`, `v_reset_everything`, `v_speed_toggle`'));
    assert.ok(result.lines.some((line) => line.startsWith('To do: add to the fake game. New actions: door_close')));
  });

  test('the names of a new API are not for the fake game of this one', async () => {
    const sdk = sdkWith(CRATES, ['sc.game.telemetry.v1', 'sc.game.made_up.v1']);
    mkdirSync(path.join(sdk, 'crates/sc-made-up-proto'), { recursive: true });
    writeFileSync(
      path.join(sdk, 'crates/sc-made-up-proto/offer.proto'),
      'package sc.game.made_up.v1;\nmessage Offer { int32 price = 1; }\n',
    );
    const result = await watchWith({ releases: [release('sc-7.0.5')], sdk, before: sdkWith() });
    assert.ok(!result.issue.body.includes('Offer.price'), result.issue.body);
    assert.ok(result.issue.body.includes('has schema packages that the server does not cover: `sc.game.made_up.v1`'));
  });

  test('a newer release that adds nothing says so', async () => {
    const result = await watchWith({ releases: [release('sc-7.0.5')] });
    assert.ok(result.issue.body.includes('Nothing: what the server covers of `sc-7.0.5` has no reading, no state and no action that `sc-7.0.4` does not have.'));
  });
});

describe('earlier issues', () => {
  test('an issue counts when it carries the marker, or its title says "SDK release" and names the tag', () => {
    const tag = 'sc-7.0.5';
    assert.equal(earlierIssue([{ number: 1, title: 'Renamed by somebody', body: `x\n${markerFor(tag)}\n` }], tag).number, 1);
    assert.equal(earlierIssue([{ number: 2, title: 'New SDK release: sc-7.0.5', body: null }], tag).number, 2);
    assert.equal(earlierIssue([{ number: 3, title: 'SDK release sc-7.0.5.', body: '' }], tag).number, 3);
    assert.equal(earlierIssue([{ number: 4, title: 'New SDK release: sc-7.0.50', body: '' }], tag), null);
    assert.equal(earlierIssue([{ number: 5, title: 'New SDK release: sc-7.0.5.1', body: '' }], tag), null);
    assert.equal(earlierIssue([{ number: 6, title: 'The fuel is wrong in sc-7.0.5', body: '' }], tag), null);
    assert.equal(earlierIssue([{ number: 7, title: 'New SDK release: sc-7.0.4', body: markerFor('sc-7.0.4') }], tag), null);
  });
});

describe('the whole comparison', () => {
  test('on the newest release, with every part covered, there is nothing to do', async () => {
    const result = await watchWith({ releases: [release('sc-7.0.4'), release('sc-7.0.3')] });
    assert.equal(result.issue, null);
    assert.deepEqual(result.fetched, ['sc-7.0.4']);
    assert.equal(result.lines.at(-1), "Nothing to do: this project is on CIG's newest release and covers all of it.");
  });

  test('a newer release asks for one issue that links the guide for a move and carries the checklist', async () => {
    const result = await watchWith({ releases: [release('sc-7.0.4'), release('sc-7.0.5')] });
    assert.deepEqual(result.fetched, ['sc-7.0.5', 'sc-7.0.4'], 'the newest release, then the one in use, to compare');
    assert.equal(result.issue.title, 'New SDK release: sc-7.0.5');
    const body = result.issue.body;
    assert.ok(body.startsWith(markerFor('sc-7.0.5')), 'the marker finds the issue again');
    assert.match(body, /newest SDK release is \[`sc-7\.0\.5`\]\(https:\/\/github\.com\/cig-oss\/starcitizen-sdk\/releases\/tag\/sc-7\.0\.5\), published on 2027-01-04\./);
    assert.match(body, /built on `sc-7\.0\.4`/);
    assert.ok(body.includes(`https://github.com/someone/sc-blackbox-mcp/blob/main/${UPDATE_GUIDE}`));
    assert.ok(!body.includes(API_GUIDE), 'no new API, so no link to its guide');
    assert.ok(body.includes('- [ ] 1. The first step.'), 'the checklist of the template');
    assert.ok(!body.includes('name: New SDK release'), 'without the front matter of the template');
    assert.ok(result.lines.some((line) => line.startsWith('To do: move from sc-7.0.4 to sc-7.0.5')));
  });

  test('a new crate or schema package is named, and the issue links the guide for a new API too', async () => {
    const sdk = sdkWith([...CRATES, 'sc-made-up-client'], ['sc.game.telemetry.v1', 'sc.game.made_up.v1']);
    const result = await watchWith({ releases: [release('sc-7.0.5')], sdk });
    assert.equal(result.issue.title, 'New SDK release: sc-7.0.5, with a part the server does not cover');
    assert.match(result.issue.body, /crates that the server does not use: `sc-made-up-client`\./);
    assert.match(result.issue.body, /schema packages that the server does not cover: `sc\.game\.made_up\.v1`\./);
    assert.ok(result.issue.body.includes(UPDATE_GUIDE));
    assert.ok(result.issue.body.includes(`After the move, read the guide [Adding an API to this server]`));
    assert.ok(result.issue.body.includes(API_GUIDE));
  });

  test('a part not covered in the release in use asks for an issue too, about that release', async () => {
    const sdk = sdkWith([...CRATES, 'sc-made-up-client']);
    const result = await watchWith({ releases: [release('sc-7.0.4')], sdk });
    assert.equal(result.issue.title, 'SDK release sc-7.0.4 has a part the server does not cover');
    assert.ok(!result.issue.body.includes(UPDATE_GUIDE), 'there is nothing to move to');
    assert.ok(result.issue.body.includes(API_GUIDE));
  });

  test('a crate or package the server uses and the release no longer has is named in the issue', async () => {
    const sdk = sdkWith(CRATES.filter((crate) => crate !== 'sc-telemetry-mock'));
    const result = await watchWith({ releases: [release('sc-7.0.5')], sdk });
    assert.match(result.issue.body, /no longer has crates that the server uses: `sc-telemetry-mock`\./);
  });

  test('an issue about the same release, open or closed, means no second one', async () => {
    const issues = [
      { number: 8, title: 'Something else', body: '' },
      { number: 9, title: 'New SDK release: sc-7.0.5', body: markerFor('sc-7.0.5'), state: 'closed' },
    ];
    const result = await watchWith({ releases: [release('sc-7.0.5')], issues });
    assert.equal(result.issue, null);
    assert.equal(result.lines.at(-1), 'An issue about sc-7.0.5 is there already: #9, "New SDK release: sc-7.0.5". No second one is opened.');
  });

  test('without a repository to look through, the issue is still written, and the lines say so', async () => {
    const result = await watchWith({ releases: [release('sc-7.0.5')], issues: null });
    assert.equal(result.issue.title, 'New SDK release: sc-7.0.5');
    assert.ok(result.lines.includes('No issue was looked for: GITHUB_REPOSITORY is not set.'));
  });

  test('a pinned release newer than CIG\'s newest is nothing to do', async () => {
    const result = await watchWith({ pinned: 'sc-7.0.6', releases: [release('sc-7.0.5')] });
    assert.equal(result.issue, null);
    assert.match(result.lines.at(-1), /pins sc-7\.0\.6, which is newer than CIG's newest release/);
  });

  test('no usable release, or no copies for the pinned tag, stops the comparison with the reason', async () => {
    await assert.rejects(watchWith({ releases: [release('nightly')] }), /lists no release whose tag is "sc-" and a version/);
    const repositoryFolder = repositoryAt('sc-7.0.4');
    writeFileSync(path.join(repositoryFolder, 'Cargo.toml'), cargoToml('sc-7.0.5'));
    await assert.rejects(
      watch({ repositoryFolder, repository: 'x/y', releases: async () => [], fetchSdk: async () => '', issues: null }),
      /sdk\/sc-7\.0\.5\/ is missing/,
    );
  });
});

describe("this repository's template and guide", () => {
  test('the template has one item for each step of the guide, in the same order and words', () => {
    const guide = readFileSync(path.join(REPOSITORY, UPDATE_GUIDE), 'utf8');
    const steps = [...guide.matchAll(/^## (\d+)\. (.+)$/gm)].map(([, number, title]) => `${number}. ${title}`);
    assert.ok(steps.length >= 5, `the guide has numbered steps: ${steps.length}`);
    const items = templateBody(readFileSync(path.join(REPOSITORY, TEMPLATE), 'utf8'))
      .split('\n')
      .filter((line) => line.startsWith('- [ ] '))
      .map((line) => line.slice('- [ ] '.length));
    assert.equal(items.length, steps.length, `${TEMPLATE} has one item for each step of ${UPDATE_GUIDE}`);
    steps.forEach((step, index) => {
      assert.ok(items[index].startsWith(step), `item ${index + 1} of ${TEMPLATE} starts with "${step}", the step's heading`);
    });
  });

  test('the template keeps the reminder about passphrases and links the guide', () => {
    const body = templateBody(readFileSync(path.join(REPOSITORY, TEMPLATE), 'utf8'));
    assert.ok(body.startsWith('<!-- This page is public. Never paste a passphrase here'));
    assert.ok(body.includes(`https://github.com/eugenebednik/sc-blackbox-mcp/blob/main/${UPDATE_GUIDE}`));
  });
});
