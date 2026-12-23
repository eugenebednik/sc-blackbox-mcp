// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

/**
 * Tests for the client, run with `npm test`.
 *
 * The first group needs nothing. The second group starts sc-blackbox-mcp, lets it run its
 * fake game, makes that fake game fail in the ways the SDK's mock can, and checks what the
 * client does. No test connects to a real game.
 */

import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, readFileSync } from 'node:fs';
import { after, before, describe, test } from 'node:test';
import { fileURLToPath } from 'node:url';

import {
  AUTH_RETRY_GAP_MS,
  BACKOFF_JITTER,
  BACKOFF_MAX_MS,
  BACKOFF_MIN_MS,
  CONNECT_TIMEOUT_MS,
  LAUNCH_RETRY_CAP_MS,
  MAX_MESSAGE_BYTES,
  PASSPHRASE_HINT,
  PASSPHRASE_MAX,
  RPC_TIMEOUT_MS,
  SDK_RELEASE,
  TelemetryClient,
  absorbContract,
  backoffBase,
  backoffDelay,
  parseAddress,
  parseFakeGameAddress,
  parsePassphrase,
  retryDelay,
} from '../src/telemetry-client.ts';
import type { ConnectionStatus, Frame, TrackedContract } from '../src/telemetry-client.ts';
import { Blackbox, sleep, until } from './blackbox.ts';

const EXAMPLE = fileURLToPath(new URL('..', import.meta.url));

/** A made-up passphrase for the fake game. */
const MADE_UP = 'pilot-test-passphrase';

type Counters = {
  stream_opens: number;
  frames_sent: number;
  rejected_calls: number;
  list_actions_calls: number;
  trigger_calls: number;
};

/** A client that also keeps every status it went through, with the time. */
function watchedClient(address: string, passphrase: string | null) {
  const statuses: { at: number; status: ConnectionStatus }[] = [];
  const frames: Frame[] = [];
  const client = new TelemetryClient({
    address,
    passphrase,
    handlers: {
      onStatus: (status) => statuses.push({ at: Date.now(), status }),
      onFrame: (frame) => frames.push(frame),
    },
  });
  const sawState = (state: ConnectionStatus['state'], from = 0) =>
    statuses.slice(from).find((entry) => entry.status.state === state);
  return { client, statuses, frames, sawState };
}

function frameWithContract(contract: { revision: number; title?: string } | null): Frame {
  return {
    actor: {
      state: {
        locomotion: 'ACTOR_LOCOMOTION_STATE_SEATED',
        player_name: 'mock_pilot',
        ...(contract === null
          ? {}
          : {
              tracked_contract: {
                revision: contract.revision,
                ...(contract.title === undefined
                  ? {}
                  : {
                      details: {
                        contract_id: 'mock',
                        title: contract.title,
                        giver_name: 'Mock Logistics',
                        objectives_completed: 0,
                        objectives_total: 1,
                      },
                    }),
              },
            }),
      },
    },
  };
}

describe('without the fake game', () => {
  test('the waits double from 1 s to 30 s', () => {
    assert.deepEqual(
      [0, 1, 2, 3, 4, 5, 6, 50].map(backoffBase),
      [1_000, 2_000, 4_000, 8_000, 16_000, 30_000, 30_000, 30_000],
    );
  });

  test('the jitter stays within a fifth each way and the bands of two tries do not overlap', () => {
    for (let attempt = 0; attempt < 8; attempt += 1) {
      const base = backoffBase(attempt);
      assert.equal(backoffDelay(attempt, 0), Math.round(base * (1 - BACKOFF_JITTER)));
      assert.equal(backoffDelay(attempt, 1), Math.round(base * (1 + BACKOFF_JITTER)));
      assert.equal(backoffDelay(attempt, -3), backoffDelay(attempt, 0));
      assert.equal(backoffDelay(attempt, 7), backoffDelay(attempt, 1));
    }
    for (let attempt = 0; attempt < 5; attempt += 1) {
      assert.ok(backoffDelay(attempt, 1) < backoffDelay(attempt + 1, 0), `try ${attempt} can outlast try ${attempt + 1}`);
    }
  });

  test('while the game is starting no wait is longer than 2 s', () => {
    const now = 1_000_000;
    for (let attempt = 0; attempt < 10; attempt += 1) {
      assert.ok(retryDelay(attempt, now, now + 60_000, 1) <= LAUNCH_RETRY_CAP_MS);
    }
    assert.ok(retryDelay(5, now, now - 1, 0) > LAUNCH_RETRY_CAP_MS, 'after the window the full wait applies');
    assert.ok(retryDelay(5, now, null, 0) > LAUNCH_RETRY_CAP_MS, 'with no window the full wait applies');
  });

  test('a passphrase is trimmed, must be printable ASCII and at most 128 bytes', () => {
    assert.deepEqual(parsePassphrase('  pilot-vanguard-missile\n'), { ok: true, passphrase: 'pilot-vanguard-missile' });
    assert.deepEqual(parsePassphrase(' \t '), { ok: true, passphrase: null });
    assert.deepEqual(parsePassphrase('a b'), { ok: true, passphrase: 'a b' });
    assert.equal(parsePassphrase('a'.repeat(PASSPHRASE_MAX)).ok, true);
    const tooLong = parsePassphrase('a'.repeat(PASSPHRASE_MAX + 1));
    assert.ok(!tooLong.ok && tooLong.error === 'too_long');
    for (const text of ['pilot-v\u00e4nguard', 'pilot\u0007x']) {
      const refused = parsePassphrase(text);
      assert.ok(!refused.ok && refused.error === 'not_printable_ascii');
    }
  });

  test('an address is host:port, and https is refused', () => {
    assert.deepEqual(parseAddress('127.0.0.1:2942'), { ok: true, address: '127.0.0.1:2942' });
    assert.deepEqual(parseAddress(' http://localhost:50123/ '), { ok: true, address: 'localhost:50123' });
    const secure = parseAddress('https://127.0.0.1:2942');
    assert.ok(!secure.ok && secure.message.includes('does not encrypt'));
    for (const text of ['127.0.0.1', 'host:0', 'host:70000', 'a b:1', '']) {
      assert.equal(parseAddress(text).ok, false, text);
    }
  });

  test("the fake game is taken only on this computer, and never at the game's own port", () => {
    for (const text of ['127.0.0.1:54638', 'localhost:54638', '[::1]:54638', 'http://127.0.0.1:54638/']) {
      assert.equal(parseFakeGameAddress(text).ok, true, text);
    }
    assert.deepEqual(parseFakeGameAddress('LocalHost:54638'), { ok: true, address: 'localhost:54638' });
    for (const text of ['192.168.1.50:54638', '10.0.0.5:54638', 'example.org:54638', '127.0.0.2:54638', '[fe80::1]:54638']) {
      const refused = parseFakeGameAddress(text);
      assert.ok(!refused.ok && refused.reason === 'not_this_computer', text);
    }
    for (const text of ['127.0.0.1:2942', 'localhost:2942', '[::1]:2942']) {
      const refused = parseFakeGameAddress(text);
      assert.ok(!refused.ok && refused.reason === 'game_port', text);
      assert.match(refused.message, /never reaches the real game/);
    }
    const notOne = parseFakeGameAddress('127.0.0.1');
    assert.ok(!notOne.ok && notOne.reason === 'not_an_address');
  });

  test("the program refuses --mock with another computer or the game's own port, and dials nothing", async () => {
    const elsewhere = await run(['--mock', '192.168.1.50:54638', '--passphrase', MADE_UP, '--seconds', '1']);
    assert.equal(elsewhere.code, 2, elsewhere.text);
    assert.match(elsewhere.text, /^--mock: 192\.168\.1\.50:54638 is not this computer\./m);
    const gamePort = await run(['--mock', '127.0.0.1:2942', '--passphrase', MADE_UP, '--seconds', '1']);
    assert.equal(gamePort.code, 2, gamePort.text);
    assert.match(gamePort.text, /^--mock: 2942 is the game's own port\. --mock is only for the fake game/m);
    assert.match(gamePort.text, /^For your own game, use --game instead/m);
    for (const output of [elsewhere, gamePort]) {
      assert.doesNotMatch(output.text, /status:/, 'nothing was dialled');
    }
  });

  test('contract details are kept while only the revision comes', () => {
    let kept: TrackedContract | null = null;
    kept = absorbContract(kept, frameWithContract({ revision: 3, title: 'Cargo Haul' }));
    const first = kept;
    kept = absorbContract(kept, frameWithContract({ revision: 3 }));
    assert.equal(kept, first, 'nothing changed');
    assert.equal(kept?.details?.title, 'Cargo Haul');
    assert.equal(kept?.detailsRevision, kept?.revision);
  });

  test('a new revision keeps the old details until its own arrive', () => {
    let kept = absorbContract(null, frameWithContract({ revision: 3, title: 'Cargo Haul' }));
    kept = absorbContract(kept, frameWithContract({ revision: 4 }));
    assert.equal(kept?.revision, 4);
    assert.equal(kept?.detailsRevision, 3, 'the details still belong to revision 3');
    assert.equal(kept?.details?.title, 'Cargo Haul');
    kept = absorbContract(kept, frameWithContract({ revision: 4, title: 'Cargo Haul II' }));
    assert.equal(kept?.detailsRevision, 4);
    assert.equal(kept?.details?.title, 'Cargo Haul II');
  });

  test('a revision without details yet has nothing to show, and no contract clears it', () => {
    const pending = absorbContract(null, frameWithContract({ revision: 7 }));
    assert.deepEqual(pending, { revision: 7, details: null, detailsRevision: 0 });
    const kept = absorbContract(null, frameWithContract({ revision: 3, title: 'Cargo Haul' }));
    assert.equal(absorbContract(kept, frameWithContract(null)), null);
    assert.equal(absorbContract(kept, {}), null, 'a frame without a player');
    assert.equal(absorbContract(kept, frameWithContract({ revision: 0 })), null, 'revision 0');
  });

  test("the schema files are CIG's, unchanged", () => {
    const folder = `${EXAMPLE}sdk/${SDK_RELEASE}/`;
    const provenance = readFileSync(`${folder}PROVENANCE.md`, 'utf8');
    const rows = [...provenance.matchAll(/^\| `([^`]+)` \| `([0-9a-f]{64})` \|$/gm)];
    assert.equal(rows.length, 4, 'PROVENANCE.md lists four files');
    for (const [, file, hash] of rows) {
      const bytes = readFileSync(`${folder}${file}`);
      assert.equal(createHash('sha256').update(bytes).digest('hex'), hash, file);
      // Inside the repository, the copy must also equal the repository's own copy.
      const original = `${EXAMPLE}../../sdk/${SDK_RELEASE}/${file}`;
      if (existsSync(original)) {
        assert.ok(bytes.equals(readFileSync(original)), `${file} differs from sdk/${SDK_RELEASE}/${file}`);
      }
    }
  });
});

describe('against the fake game of sc-blackbox-mcp', () => {
  let blackbox: Blackbox;
  const clients: TelemetryClient[] = [];

  const connect = (address: string, passphrase: string | null) => {
    const watched = watchedClient(address, passphrase);
    clients.push(watched.client);
    watched.client.start();
    return watched;
  };
  const counters = async (): Promise<Counters> =>
    (await blackbox.call<{ counters: Counters }>('telemetry_mock_status')).counters;

  before(async () => {
    blackbox = await Blackbox.start();
  });

  after(async () => {
    for (const client of clients) {
      client.stop();
    }
    await blackbox.stopFakeGame();
    blackbox.close();
  });

  test("the numbers are the SDK's own", async () => {
    const sdk = await blackbox.call<{
      sdk_release: string;
      address: { default: string };
      passphrase: { PASSPHRASE_MAX: number; PASSPHRASE_HINT: string };
      timeouts_ms: { CONNECT_TIMEOUT: number; RPC_TIMEOUT: number; AUTH_RETRY_GAP: number };
      limits: { MAX_MESSAGE_BYTES: number };
      backoff: {
        BACKOFF_MIN_ms: number;
        BACKOFF_MAX_ms: number;
        BACKOFF_JITTER: number;
        LAUNCH_RETRY_CAP_ms: number;
        table: { attempt: number; backoff_base_ms: number }[];
      };
    }>('telemetry_client_constants', { attempts: 12 });
    assert.equal(sdk.sdk_release, SDK_RELEASE);
    assert.equal(sdk.timeouts_ms.CONNECT_TIMEOUT, CONNECT_TIMEOUT_MS);
    assert.equal(sdk.timeouts_ms.RPC_TIMEOUT, RPC_TIMEOUT_MS);
    assert.equal(sdk.timeouts_ms.AUTH_RETRY_GAP, AUTH_RETRY_GAP_MS);
    assert.equal(sdk.limits.MAX_MESSAGE_BYTES, MAX_MESSAGE_BYTES);
    assert.equal(sdk.passphrase.PASSPHRASE_MAX, PASSPHRASE_MAX);
    assert.equal(sdk.passphrase.PASSPHRASE_HINT, PASSPHRASE_HINT);
    assert.equal(sdk.backoff.BACKOFF_MIN_ms, BACKOFF_MIN_MS);
    assert.equal(sdk.backoff.BACKOFF_MAX_ms, BACKOFF_MAX_MS);
    assert.equal(sdk.backoff.BACKOFF_JITTER, BACKOFF_JITTER);
    assert.equal(sdk.backoff.LAUNCH_RETRY_CAP_ms, LAUNCH_RETRY_CAP_MS);
    for (const row of sdk.backoff.table) {
      assert.equal(backoffBase(row.attempt), row.backoff_base_ms, `try ${row.attempt}`);
    }
  });

  test('it connects, lists the actions and receives frames, with the passphrase in every call', async () => {
    const address = await blackbox.startFakeGame({ passphrase: MADE_UP });
    const { client, frames, statuses } = connect(address, MADE_UP);
    await until('frames', () => frames.length >= 5);
    assert.deepEqual(
      statuses.map((entry) => entry.status.state),
      ['connecting', 'connected'],
    );
    assert.equal(client.actions?.length, 194);
    assert.ok(client.actions?.some((action) => action.action_name === 'v_invoke_ping' && action.holdable));
    assert.equal(frames[0]?.header?.sequence, '1000', 'the first frame of the made-up flight');
    const seen = await counters();
    assert.equal(seen.rejected_calls, 0, 'no call went out without the passphrase');
    assert.equal(seen.list_actions_calls, 1);
    assert.equal(seen.stream_opens, 1);
    assert.equal(seen.trigger_calls, 0, 'this client triggers nothing');
    client.stop();
    assert.equal(client.frame, null, 'without a connection there is no frame');
  });

  test('it goes to the game itself, never through a proxy that the environment names', async () => {
    const address = await blackbox.startFakeGame({ passphrase: MADE_UP });
    // Nothing listens at port 9: a client that obeyed the variables would never connect.
    const before = new Map(['http_proxy', 'https_proxy', 'grpc_proxy', 'no_proxy', 'no_grpc_proxy'].map((name) => [name, process.env[name]]));
    for (const name of before.keys()) {
      process.env[name] = name.startsWith('no_') ? '' : 'http://127.0.0.1:9';
    }
    try {
      const { client, frames } = connect(address, MADE_UP);
      await until('frames', () => frames.length >= 1);
      client.stop();
    } finally {
      for (const [name, value] of before) {
        if (value === undefined) {
          delete process.env[name];
        } else {
          process.env[name] = value;
        }
      }
    }
  });

  test('absent is not zero', async () => {
    const onThePad = {
      header: { sequence: 1, game_time_unix_ms: 1 },
      game: { state: 'GAME_STATE_IN_GAME' },
      vehicle: { state: { name: 'Mock Runner', flight: { instruments: { speed: 0, hydrogen_fuel: 0 } } } },
    };
    const address = await blackbox.startFakeGame({ frames: 'json', frames_json: JSON.stringify([onThePad]) });
    const { client, frames } = connect(address, null);
    await until('a frame', () => frames.length >= 1);
    const frame = frames[0];
    const instruments = frame?.vehicle?.state?.flight?.instruments;
    assert.equal(instruments?.speed, 0, 'a plain number in a part that is present is 0');
    assert.equal(instruments?.hydrogen_fuel, 0);
    assert.equal(instruments?.altitude, undefined, 'an optional field that was not sent is left out');
    assert.equal(instruments?.quantum_fuel, undefined);
    assert.equal(frame?.vehicle?.state?.health, undefined);
    assert.ok(frame?.actor == null, 'a part that was not sent is null or undefined');
    assert.equal(frame?.game?.menu_open, false);
    client.stop();
  });

  test('after a refused passphrase it makes no further call', async () => {
    const address = await blackbox.startFakeGame({ passphrase: MADE_UP });
    const { client, statuses } = connect(address, 'not-the-passphrase');
    await until('the refusal', () => client.status.state === 'unauthenticated');
    assert.equal((await counters()).rejected_calls, 1);
    // Long enough for two tries of the schedule (1 s, then 2 s) if the client retried.
    await sleep(2_600);
    assert.equal((await counters()).rejected_calls, 1, 'the refused passphrase was not sent again');
    assert.equal(statuses.at(-1)?.status.state, 'unauthenticated');
    client.reconnectNow();
    await sleep(300);
    assert.equal((await counters()).rejected_calls, 1, 'reconnectNow does nothing after a refusal');

    // A new passphrase: the first call waits one second.
    const given = Date.now();
    client.setPassphrase(MADE_UP);
    await until('the connection', () => client.status.state === 'connected');
    assert.ok(Date.now() - given >= AUTH_RETRY_GAP_MS, `connected ${Date.now() - given} ms after the new passphrase`);
    assert.equal((await counters()).rejected_calls, 1);
    client.stop();
  });

  test('a new passphrase made in the game ends the stream, and the client stops', async () => {
    const address = await blackbox.startFakeGame({ passphrase: MADE_UP });
    const { client, frames } = connect(address, MADE_UP);
    await until('frames', () => frames.length >= 3);
    await blackbox.call('telemetry_mock_reconfigure', { passphrase: 'a-new-made-up-passphrase' });
    await until('the refusal', () => client.status.state === 'unauthenticated');
    assert.equal(client.frame, null);
    const refused = (await counters()).rejected_calls;
    await sleep(1_500);
    assert.equal((await counters()).rejected_calls, refused, 'no further call with the old passphrase');
    client.stop();
  });

  test('when the stream ends it tries again after about 1 s, then about 2 s', async () => {
    // One frame, then the stream ends with OK: each connection is shorter than a second.
    const address = await blackbox.startFakeGame({ frames: 'sdk_sample', sample_count: 1, after_frames: 'end_stream' });
    const { client, statuses } = connect(address, null);
    await until('three connections', async () => (await counters()).stream_opens >= 3, 8_000);
    client.stop();
    const ends = statuses.filter((entry) => entry.status.state === 'disconnected' && entry.status.retryAt !== null);
    const waits = ends.map((entry) => (entry.status.state === 'disconnected' ? entry.status.retryAt! - entry.at : 0));
    assert.ok(ends.every((entry) => entry.status.state === 'disconnected' && entry.status.lastError === null));
    assert.ok(waits[0]! >= 800 && waits[0]! <= 1_200, `first wait ${waits[0]} ms`);
    assert.ok(waits[1]! >= 1_600 && waits[1]! <= 2_400, `second wait ${waits[1]} ms`);
    // The waits were kept: each new connection started when it was announced, not sooner.
    const dials = statuses.filter((entry) => entry.status.state === 'connecting');
    assert.ok(dials[1]!.at - ends[0]!.at >= waits[0]! - 20);
    assert.ok(dials[2]!.at - ends[1]!.at >= waits[1]! - 20);
  });

  test('after a connection that lasted a second the waits start again at about 1 s', async () => {
    // 30 frames, 50 ms apart: each connection lasts about 1.5 s.
    const address = await blackbox.startFakeGame({
      frames: 'sdk_sample',
      sample_count: 30,
      interval_ms: 50,
      after_frames: 'end_stream',
    });
    const { client, statuses } = connect(address, null);
    await until('three connections', async () => (await counters()).stream_opens >= 3, 10_000);
    client.stop();
    const waits = statuses
      .filter((entry) => entry.status.state === 'disconnected' && entry.status.retryAt !== null)
      .map((entry) => (entry.status.state === 'disconnected' ? entry.status.retryAt! - entry.at : 0));
    assert.ok(waits.length >= 2);
    for (const wait of waits) {
      assert.ok(wait >= 800 && wait <= 1_200, `wait ${wait} ms`);
    }
  });

  test('reconnectNow skips the wait', async () => {
    const address = await blackbox.startFakeGame({ frames: 'sdk_sample', sample_count: 1, after_frames: 'end_stream' });
    const { client, statuses } = connect(address, null);
    await until('the end of the first stream', () => client.status.state === 'disconnected');
    const ended = Date.now();
    client.reconnectNow();
    await until('the second connection', () => statuses.filter((entry) => entry.status.state === 'connected').length >= 2);
    assert.ok(Date.now() - ended < 500, `connected again after ${Date.now() - ended} ms`);
    client.stop();
  });

  test('a frame that cannot be decoded drops the stream, and it connects again', async () => {
    const address = await blackbox.startFakeGame({ corrupt_frames: [3] });
    const { client, statuses, frames } = connect(address, null);
    await until('the broken stream', () => client.status.state === 'disconnected');
    const status = client.status;
    assert.ok(status.state === 'disconnected' && status.lastError?.kind === 'malformed_frame');
    assert.equal(frames.length, 3, 'the three frames before the corrupt one arrived');
    await until('the next connection', () => statuses.filter((entry) => entry.status.state === 'connected').length >= 2);
    client.stop();
  });

  test('a stream that ends with an error reports the gRPC status', async () => {
    const address = await blackbox.startFakeGame({
      frames: 'sdk_sample',
      sample_count: 2,
      after_frames: 'abort',
      abort_code: 'UNAVAILABLE',
      abort_message: 'the fake game went away',
    });
    const { client } = connect(address, null);
    await until('the error', () => client.status.state === 'disconnected');
    assert.deepEqual(client.status.state === 'disconnected' ? client.status.lastError : null, {
      kind: 'rpc',
      code: 'UNAVAILABLE',
      message: 'the fake game went away',
    });
    client.stop();
  });

  test('a failing first call is an error of the call, not a refused passphrase', async () => {
    const address = await blackbox.startFakeGame({
      list_actions: 'fail',
      list_actions_code: 'UNAVAILABLE',
      list_actions_message: 'no passphrase yet',
    });
    const { client, statuses } = connect(address, null);
    await until('the error', () => client.status.state === 'disconnected');
    const error = client.status.state === 'disconnected' ? client.status.lastError : null;
    assert.deepEqual(error, { kind: 'rpc', code: 'UNAVAILABLE', message: 'no passphrase yet' });
    assert.equal(statuses.some((entry) => entry.status.state === 'connected'), false);
    client.stop();
  });

  test('a call that gets no answer is given up after 5 s', async () => {
    const address = await blackbox.startFakeGame({ list_actions: 'hang' });
    const started = Date.now();
    const { client } = connect(address, null);
    await until('the time-out', () => client.status.state === 'disconnected', RPC_TIMEOUT_MS + 2_000);
    const took = Date.now() - started;
    assert.ok(took >= RPC_TIMEOUT_MS - 100 && took < RPC_TIMEOUT_MS + 1_000, `gave up after ${took} ms`);
    const error = client.status.state === 'disconnected' ? client.status.lastError : null;
    assert.ok(error?.kind === 'rpc' && error.code === 'DEADLINE_EXCEEDED');
    client.stop();
  });

  test('when nothing listens it says so at once and keeps to the schedule', async () => {
    const address = await blackbox.startFakeGame();
    await blackbox.stopFakeGame();
    const started = Date.now();
    const { client, statuses } = connect(address, null);
    await until('the failure', () => client.status.state === 'disconnected');
    assert.ok(Date.now() - started < 1_000, 'a refused connection does not wait for the 5 s time-out');
    const error = client.status.state === 'disconnected' ? client.status.lastError : null;
    assert.ok(error?.kind === 'connect' && error.message.includes(address));
    await until('the second failure', () => statuses.filter((entry) => entry.status.state === 'disconnected').length >= 2);
    const [first, second] = statuses.filter((entry) => entry.status.state === 'disconnected');
    const waited = second!.at - first!.at;
    assert.ok(waited >= 800 && waited <= 1_300, `second try after ${waited} ms`);
    const secondWait = second!.status.state === 'disconnected' ? second!.status.retryAt! - second!.at : 0;
    assert.ok(secondWait >= 1_600 && secondWait <= 2_400, `then a wait of ${secondWait} ms`);
    client.stop();
  });

  test('the contract keeps its details through the frames that carry only the revision', async () => {
    const address = await blackbox.startFakeGame({ frames: 'flight', loops: 1 });
    const contracts: (TrackedContract | null)[] = [];
    const client = new TelemetryClient({
      address,
      passphrase: null,
      handlers: { onContract: (contract) => contracts.push(contract) },
    });
    clients.push(client);
    client.start();
    // The made-up flight sends details in frame 40 (revision 1) and in frame 52 (revision 2).
    await until('frame 1058', () => Number(client.frame?.header?.sequence ?? 0) >= 1058, 6_000);
    assert.equal(client.frame?.actor?.state?.tracked_contract?.details, undefined, 'this frame has only the revision');
    assert.equal(client.contract?.revision, 2);
    assert.equal(client.contract?.details?.title, 'Mock Delivery');
    assert.equal(client.contract?.details?.objectives_completed, 1);
    assert.deepEqual(
      contracts.map((contract) => contract?.details?.current_objective?.text),
      ['Collect 0/3 boxes at Mock Depot', 'Deliver 3/3 boxes to Mock Outpost'],
    );
    client.stop();
  });

  test('the program prints values and actions, and never the passphrase', async () => {
    const address = await blackbox.startFakeGame({ passphrase: MADE_UP });
    const output = await run(['--mock', address, '--passphrase', MADE_UP, '--seconds', '2.5']);
    assert.equal(output.code, 0, output.text);
    assert.match(output.text, /^status: connected$/m);
    assert.match(output.text, /^actions: 194 can be triggered, 7 of them can be held \(.*\bv_invoke_ping\b.*\)$/m);
    assert.match(output.text, /^frame \d+ \| speed [\d.]+ km\/h \| altitude (\d+ m|no data) \| hydrogen fuel \d+ % \| /m);
    assert.match(output.text, /^event: GAME_EVENT_TYPE_ACTOR_ENTER_SEAT \(frame 1002\)$/m);
    assert.match(output.text, /^Received \d+ frames\.$/m);
    assert.ok(!output.text.includes(MADE_UP), 'the passphrase is not in the output');
  });

  test('the program says what to do when the passphrase is refused', async () => {
    const address = await blackbox.startFakeGame({ passphrase: MADE_UP });
    const output = await run(['--mock', address, '--passphrase', 'not-the-passphrase', '--seconds', '5']);
    assert.equal(output.code, 1);
    assert.match(output.text, /the fake game refused the passphrase/);
    assert.match(output.text, /--passphrase TEXT/);
    assert.ok(!output.text.includes('not-the-passphrase'));
  });

  test('with --mock the program does not read the real passphrase from the environment', async () => {
    const address = await blackbox.startFakeGame({ passphrase: MADE_UP });
    // The fake game demands MADE_UP. If the program sent the variable's value, it would be let in.
    const output = await run(['--mock', address, '--seconds', '5'], { SC_BLACKBOX_TELEMETRY_PASSPHRASE: MADE_UP });
    assert.equal(output.code, 1, output.text);
    assert.match(output.text, /refused the passphrase/);
  });
});

/** Runs the example program and returns what it printed. */
function run(args: string[], env: Record<string, string> = {}): Promise<{ code: number | null; text: string }> {
  return new Promise((resolve) => {
    const child = spawn(process.execPath, [`${EXAMPLE}src/main.ts`, ...args], {
      env: { ...process.env, SC_BLACKBOX_TELEMETRY_PASSPHRASE: '', ...env },
    });
    let text = '';
    child.stdout.on('data', (chunk: Buffer) => (text += chunk.toString()));
    child.stderr.on('data', (chunk: Buffer) => (text += chunk.toString()));
    child.on('close', (code) => resolve({ code, text }));
  });
}
