// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

/**
 * The tests of the phone dashboard. Run them with: node test/run.ts
 *
 * The first group needs nothing but Node. The second starts sc-blackbox-mcp, drives its
 * fake game through its tools, starts the dashboard program and opens the page in a
 * headless Chrome at the size of a phone (390 by 844, upright and on its side) and of a
 * monitor (1920 by 1080). It makes the fake game fail and checks that the page says so.
 * It saves a picture of each state in the folder `screenshots`, when there is one.
 *
 * Nothing here touches a real game, its files or its passphrase: every passphrase is made
 * up, and the "game folder" is a temporary folder the test writes itself.
 */

import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import type { ChildProcessWithoutNullStreams } from 'node:child_process';
import { createHash } from 'node:crypto';
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, utimesSync, writeFileSync } from 'node:fs';
import { request } from 'node:http';
import { connect, createServer } from 'node:net';
import type { Server, Socket } from 'node:net';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { after, before, describe, test } from 'node:test';
import { fileURLToPath } from 'node:url';

import { QuantumSpeed, buildModel } from '../src/dashboard-model.ts';
import type { Model, ModelInput } from '../src/dashboard-model.ts';
import { altitude, distance, duration, enumWord, fixed, percent, speed, speedCompact } from '../src/format.ts';
import { chooseHost, homeAddresses, isHomeAddress } from '../src/home-network.ts';
import { CODE_LIFETIME_MS, LOCK_MS, LONGEST_LOCK_MS, Pairing, WRONG_CODES_ALLOWED } from '../src/pairing.ts';
import { lookUpIn, passphraseInProfile } from '../src/passphrase.ts';
import type { Frame } from '../src/telemetry-client.ts';
import { MAX_LISTENERS, WebServer, addressInHeaders } from '../src/web-server.ts';
import { Blackbox, sleep, until } from './blackbox.ts';
import { Chrome, findChrome } from './chrome.ts';
import type { Page } from './chrome.ts';

const HERE = fileURLToPath(new URL('..', import.meta.url));
/**
 * Where the pictures for the README go. A copy of the example without this folder, such as
 * an app made from the one in the skill, draws none.
 */
const PICTURES = join(HERE, 'screenshots');
const DRAWS_PICTURES = existsSync(PICTURES);
/** A made-up passphrase for the fake game. It may be seen. */
const MADE_UP = 'test-passphrase';
const UPRIGHT = { width: 390, height: 844 };
const ON_ITS_SIDE = { width: 844, height: 390 };
/** The points of UPRIGHT that a phone leaves to a page started from its home screen. */
const PHONE_ROOM = 763;
/** A second monitor beside the game. Its pictures have one pixel for each point. */
const MONITOR = { width: 1920, height: 1080, scale: 1 };

// ---------------------------------------------------------------------------------------
// Made-up frames
// ---------------------------------------------------------------------------------------

const NOMINAL = 'ANNUNCIATOR_STATE_NOMINAL';
const PLACE = {
  hierarchy: [
    { id: 'mock_system', display_name: 'Mock System' },
    { id: 'mock_planet', display_name: 'Mock Planet' },
    { id: 'mock_spaceport', display_name: 'Mock Spaceport' },
  ],
  jurisdiction: { id: 'mock_law', display_name: 'Mock Jurisdiction' },
  armistice_zone: false,
};

type Json = Record<string, unknown>;

/** A ship in level flight with everything in order. `changes` replace whole parts of it. */
function ship(changes: Json = {}): Json {
  return {
    name: 'Mock Runner',
    class_name: 'MOCK_Runner',
    annunciators: {
      pwr: NOMINAL, wpn: NOMINAL, thr: NOMINAL, shld: NOMINAL, cool: NOMINAL,
      qdrv: NOMINAL, radr: NOMINAL, prox: NOMINAL, hit: NOMINAL, misl: NOMINAL,
    },
    flight: {
      state: { is_landed: false, gear: 'VEHICLE_COMPONENT_DEPLOYMENT_STATE_RETRACTED' },
      instruments: { speed: 212.4, hydrogen_fuel: 0.82, quantum_fuel: 0.64, altitude: 1840 },
    },
    power: {
      powerplants: true, engines: true, weapons: true, coolers: true, life_support: true,
      gravity_generators: true, sensors: true, shield_generators: true, shield_emitters: true,
    },
    shields: { level: 0.92, faces: [1, 0.84, 0.9, 0.95] },
    health: 0.97,
    master_mode: { mode: 'VEHICLE_MASTER_MODE_NAVIGATION', spooled: true },
    quantum_travel: { state: 'QUANTUM_TRAVEL_STATE_IDLE', spool_ratio: 0, calibration_ratio: 0 },
    ...changes,
  };
}

const CRUISE = ship();

/**
 * On the way in quantum travel, as a real game sends it: `speed` still holds the value from
 * before the travel, and the thrusters' warning light is lit.
 */
const QUANTUM = ship({
  annunciators: {
    pwr: NOMINAL, wpn: NOMINAL, thr: 'ANNUNCIATOR_STATE_MAJOR_ON', shld: NOMINAL, cool: NOMINAL,
    qdrv: NOMINAL, radr: NOMINAL, prox: NOMINAL, hit: NOMINAL, misl: NOMINAL,
  },
  flight: {
    state: { is_landed: false, gear: 'VEHICLE_COMPONENT_DEPLOYMENT_STATE_RETRACTED' },
    instruments: { speed: 212.4, hydrogen_fuel: 0.79, quantum_fuel: 0.58 },
  },
  quantum_travel: {
    state: 'QUANTUM_TRAVEL_STATE_TRAVELING',
    spool_ratio: 1,
    calibration_ratio: 1,
    destination: { id: 'mock_outpost', display_name: 'Mock Outpost' },
    eta_seconds: 94.55,
    remaining_distance_m: 41_800_000_000,
  },
});

const ALIGNING = ship({
  quantum_travel: {
    state: 'QUANTUM_TRAVEL_STATE_ALIGNING',
    spool_ratio: 0.64,
    calibration_ratio: 0.3,
    destination: { id: 'mock_outpost', display_name: 'Mock Outpost' },
  },
});

const TROUBLE = ship({
  annunciators: {
    pwr: NOMINAL, wpn: 'ANNUNCIATOR_STATE_OFF', thr: NOMINAL, shld: 'ANNUNCIATOR_STATE_MAJOR_FLASHING',
    cool: 'ANNUNCIATOR_STATE_MINOR_ON', qdrv: NOMINAL, radr: NOMINAL, prox: NOMINAL, hit: NOMINAL, misl: NOMINAL,
  },
  flight: {
    state: { is_landed: false, gear: 'VEHICLE_COMPONENT_DEPLOYMENT_STATE_DEPLOYED' },
    instruments: { speed: 96, hydrogen_fuel: 0.34, quantum_fuel: 0.12, altitude: 190 },
  },
  power: {
    powerplants: true, engines: true, weapons: false, coolers: true, life_support: true,
    gravity_generators: true, sensors: true, shield_generators: true, shield_emitters: true,
  },
  shields: { level: 0.28, faces: [0.05, 0.61, 0.3, 0.16] },
  health: 0.63,
  master_mode: { mode: 'VEHICLE_MASTER_MODE_SCM', spooled: false },
});

/** A small craft on the pad: two shield faces, no quantum drive, and the game sends no hull health for it. */
const ON_THE_PAD: Json = {
  name: 'Mock Hopper',
  class_name: 'MOCK_Hopper',
  flight: {
    state: { is_landed: true, gear: 'VEHICLE_COMPONENT_DEPLOYMENT_STATE_DEPLOYED' },
    instruments: { speed: 0, hydrogen_fuel: 0.125, altitude: 22.5 },
  },
  power: {
    powerplants: false, engines: false, weapons: false, coolers: false, life_support: false,
    gravity_generators: false, sensors: false, shield_generators: false, shield_emitters: false,
  },
  shields: { level: 0.625, faces: [0.5, 0.75] },
};

/** `count` frames that differ only in their number, so that a steady picture is not "old data". */
function frames(vehicle: Json | null, count: number, changes: Json = {}): string {
  const list = [];
  for (let sequence = 1; sequence <= count; sequence += 1) {
    list.push({
      header: { sequence, game_time_unix_ms: 1_700_000_000_000 + sequence * 100 },
      game: { state: 'GAME_STATE_IN_GAME', menu_open: false, game_mode: 'SC_Default' },
      actor: { state: { location: PLACE } },
      ...(vehicle === null ? {} : { vehicle: { state: vehicle } }),
      ...changes,
    });
  }
  return JSON.stringify(list);
}

/** A fake game that sends this ship for a minute, a new frame every 100 ms. */
function steady(vehicle: Json | null, changes: Json = {}): Json {
  return { frames: 'json', frames_json: frames(vehicle, 600, changes), interval_ms: 100, passphrase: MADE_UP };
}

/** `count` frames of a quantum travel at 61,100 km/s, one for each tenth of a second. */
function travelFrames(count: number): Json[] {
  const list = JSON.parse(frames(QUANTUM, count)) as { vehicle: { state: { quantum_travel: Json } } }[];
  list.forEach((frame, index) => {
    frame.vehicle.state.quantum_travel = {
      ...(QUANTUM.quantum_travel as Json),
      remaining_distance_m: 41_800_000_000 - index * 6_110_000,
    };
  });
  return list;
}

/** A fake game that sends a minute of that travel. */
function travelling(): Json {
  return { frames: 'json', frames_json: JSON.stringify(travelFrames(600)), interval_ms: 100, passphrase: MADE_UP };
}

/** A fake game that sends one frame again and again. */
function still(vehicle: Json | null): Json {
  return { frames: 'json', frames_json: frames(vehicle, 1), interval_ms: 50, after_frames: 'freeze', passphrase: MADE_UP };
}

/** The catalog ids of everything the dashboard shows. */
const SHOWN = [
  'speed', 'alt', 'h2_fuel', 'qt_fuel', 'is_landed', 'gear', 'hull', 'shields', 'shield_front', 'shield_back',
  'shield_left', 'shield_right', 'master_mode', 'master_spooled', 'qt_state', 'qt_spool', 'qt_calib', 'qt_dest',
  'qt_eta', 'qt_dist', 'veh_name', 'pwr_all', 'pwr_plants', 'pwr_engines', 'pwr_weapons', 'pwr_coolers',
  'pwr_life_support', 'pwr_gravity_gen', 'pwr_sensors', 'pwr_shields', 'pwr_shield_emitters', 'ann_pwr', 'ann_wpn',
  'ann_thr', 'ann_shld', 'ann_cool', 'ann_qdrv', 'ann_radr', 'ann_prox', 'ann_hit', 'ann_misl', 'location',
  'location_system', 'jurisdiction', 'armistice_zone',
];

// ---------------------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------------------

function freePort(): Promise<number> {
  return new Promise((resolve, reject) => {
    const probe = createServer();
    probe.once('error', reject);
    probe.listen(0, '127.0.0.1', () => {
      const address = probe.address();
      probe.close(() => resolve(typeof address === 'object' && address !== null ? address.port : 0));
    });
  });
}

/**
 * Stands where the game stands: one fixed address on this computer that passes everything
 * on to the fake game of the moment. With it "the game" can go away and come back at the
 * same address, as a real game does. The fake game itself gets a new port at every start.
 */
class Forwarder {
  port = 0;
  private server: Server | null = null;
  private target: { host: string; port: number } | null = null;
  private readonly sockets = new Set<Socket>();

  get address(): string {
    return `127.0.0.1:${this.port}`;
  }

  /** Starts listening. The first time it takes a free port; after that the same one again. */
  up(): Promise<void> {
    return new Promise((resolve, reject) => {
      const server = createServer((client) => this.pass(client));
      server.once('error', reject);
      server.listen(this.port, '127.0.0.1', () => {
        const address = server.address();
        this.port = typeof address === 'object' && address !== null ? address.port : 0;
        this.server = server;
        resolve();
      });
    });
  }

  /** Stops listening and cuts every connection: nothing answers at the address. */
  down(): Promise<void> {
    this.cut();
    return new Promise((resolve) => {
      if (this.server === null) {
        resolve();
        return;
      }
      this.server.close(() => resolve());
      this.server = null;
    });
  }

  pointTo(address: string): void {
    const [host = '127.0.0.1', port = '0'] = address.split(':');
    this.target = { host, port: Number(port) };
    this.cut();
  }

  private cut(): void {
    for (const socket of this.sockets) {
      socket.destroy();
    }
    this.sockets.clear();
  }

  private pass(client: Socket): void {
    if (this.target === null) {
      client.destroy();
      return;
    }
    const game = connect(this.target.port, this.target.host);
    for (const [one, other] of [[client, game], [game, client]] as const) {
      this.sockets.add(one);
      one.on('error', () => other.destroy());
      one.on('close', () => {
        this.sockets.delete(one);
        other.destroy();
      });
    }
    client.pipe(game);
    game.pipe(client);
  }
}

/** One running dashboard program. */
class Program {
  /** Every program the tests started, so that none is left running at the end. */
  static readonly started: Program[] = [];
  /** Everything it printed, to its output and to its error output. */
  said = '';
  exitCode: number | null = null;
  private readonly child: ChildProcessWithoutNullStreams;

  private constructor(child: ChildProcessWithoutNullStreams) {
    this.child = child;
    child.stdout.on('data', (chunk: Buffer) => { this.said += chunk.toString(); });
    child.stderr.on('data', (chunk: Buffer) => { this.said += chunk.toString(); });
    child.on('exit', (code) => { this.exitCode = code ?? -1; });
    Program.started.push(this);
  }

  /** Starts it with these arguments. `environment` is added to the test's own; the real passphrase variable is always taken out. */
  static run(args: string[], environment: Record<string, string> = {}): Program {
    const env: Record<string, string | undefined> = { ...process.env, ...environment };
    if (!('SC_BLACKBOX_TELEMETRY_PASSPHRASE' in environment)) {
      delete env.SC_BLACKBOX_TELEMETRY_PASSPHRASE;
    }
    return new Program(spawn(process.execPath, ['src/server.ts', ...args], { cwd: HERE, env }));
  }

  /** Starts it and waits until it serves the page. */
  static async serving(args: string[], environment: Record<string, string> = {}): Promise<Program> {
    const program = Program.run([...args, '--yes'], environment);
    await until('the program to serve the page', () => {
      if (program.exitCode !== null) {
        throw new Error(`The program ended at once:\n${program.said}`);
      }
      return program.said.includes('Press Ctrl-C to stop.');
    }, 15_000);
    return program;
  }

  /** The pairing codes it printed, oldest first. */
  private get codes(): string[] {
    return [...this.said.matchAll(/type this code: (\d{3}) (\d{3})/g)].map((found) => `${found[1]}${found[2]}`);
  }

  /** How many of those the tests took to pair a device. */
  private codesTaken = 0;

  /** The pairing code it shows now: the last one it printed. */
  get code(): string {
    const last = this.codes.at(-1);
    assert.ok(last, `the program printed no pairing code:\n${this.said}`);
    return last;
  }

  /**
   * The code to pair a device with. A code pairs one device: after that the program shows
   * a new one, and the next call waits for it.
   */
  async takeCode(): Promise<string> {
    const code = await until('a pairing code that no device used yet', () => {
      const codes = this.codes;
      return codes.length > this.codesTaken ? codes.at(-1) ?? null : null;
    });
    this.codesTaken = this.codes.length;
    return code;
  }

  async ended(): Promise<number> {
    return until('the program to end', () => this.exitCode, 10_000);
  }

  /** Stops it as Ctrl-C does. */
  async stop(): Promise<void> {
    if (this.exitCode === null) {
      this.child.kill('SIGINT');
      await this.ended();
    }
  }

  /** Ends it at once, without waiting. */
  end(): void {
    this.child.kill();
  }
}

// No dashboard program is left running, also when the tests end early.
process.once('exit', () => {
  for (const one of Program.started) {
    one.end();
  }
});

type Answer = { status: number; headers: Record<string, string | string[] | undefined>; body: string };

/**
 * One request to the page's server, with full say over its headers. An answer that never
 * ends (the stream of values) is cut off after its first part.
 */
function ask(url: string, method: string, path: string, headers: Record<string, string> = {}, body?: string): Promise<Answer> {
  return new Promise((resolve, reject) => {
    const sent = request(`${url}${path}`, { method, headers }, (response) => {
      let text = '';
      const done = (): void => resolve({ status: response.statusCode ?? 0, headers: response.headers, body: text });
      response.setEncoding('utf8');
      response.on('data', (chunk: string) => {
        text += chunk;
        if (String(response.headers['content-type']).startsWith('text/event-stream')) {
          sent.destroy();
          done();
        }
      });
      response.on('end', done);
    });
    sent.setTimeout(5_000, () => sent.destroy(new Error(`no answer from ${path} within 5 s`)));
    sent.on('error', reject);
    sent.end(body);
  });
}

/** Pairs as the page does, and returns the cookie the device got. */
async function pairOverHttp(url: string, code: string): Promise<string> {
  const answer = await ask(url, 'POST', '/pair', { 'content-type': 'application/json', origin: url }, JSON.stringify({ code }));
  assert.equal(answer.status, 200, answer.body);
  const cookie = ([] as string[]).concat(answer.headers['set-cookie'] ?? [])[0] ?? '';
  return cookie.split(';')[0] ?? '';
}

/** Reads what the program sends to a paired device until a state arrives that `wanted` accepts. */
function modelFrom(url: string, cookie: string, wanted: (model: Model) => boolean, timeoutMs = 10_000): Promise<Model> {
  return new Promise((resolve, reject) => {
    let text = '';
    const sent = request(`${url}/events`, { headers: { cookie } }, (response) => {
      if (response.statusCode !== 200) {
        reject(new Error(`/events answered ${response.statusCode}`));
        sent.destroy();
        return;
      }
      response.setEncoding('utf8');
      response.on('data', (chunk: string) => {
        text += chunk;
        for (let end = text.indexOf('\n\n'); end >= 0; end = text.indexOf('\n\n')) {
          const message = text.slice(0, end);
          text = text.slice(end + 2);
          const data = /^data: (.*)$/m.exec(message)?.[1];
          if (message.startsWith('event: model') && data !== undefined) {
            const { model } = JSON.parse(data) as { model: Model };
            if (wanted(model)) {
              clearTimeout(timer);
              sent.destroy();
              resolve(model);
              return;
            }
          }
        }
      });
    });
    const timer = setTimeout(() => {
      sent.destroy();
      reject(new Error('the wanted state never arrived'));
    }, timeoutMs);
    sent.on('error', (error) => {
      if (!sent.destroyed) {
        reject(error);
      }
    });
    sent.end();
  });
}

function sha256(file: string): string {
  return createHash('sha256').update(readFileSync(file)).digest('hex');
}

function input(changes: Partial<ModelInput>): ModelInput {
  return {
    status: { state: 'connected' },
    frame: null,
    quantumSpeed: null,
    unchangedForMs: 0,
    wasConnected: false,
    target: 'game',
    address: '127.0.0.1:2942',
    passphraseSource: 'game_profile',
    canAsk: true,
    ...changes,
  };
}

// ---------------------------------------------------------------------------------------
// Without a game
// ---------------------------------------------------------------------------------------

describe('the parts, without a game', () => {
  test('numbers are written as the SDK field catalog writes them', () => {
    // Rust rounds an exact tie to the even digit; JavaScript's toFixed rounds it up.
    assert.equal(fixed(12.5, 0), '12');
    assert.equal(fixed(13.5, 0), '14');
    assert.equal(fixed(0.125, 2), '0.12');
    assert.equal(fixed(2.675, 2), '2.67', 'not a tie: the nearest number that can be stored lies below');
    assert.equal(fixed(-0.04, 1), '0.0', 'no minus sign on zero');
    assert.equal(percent(0.125), '12%');
    assert.equal(percent(0.97), '97%');
    assert.equal(speed(66), '237.6 km/h');
    assert.equal(speed(0), '0.0 km/h');
    assert.equal(speedCompact(66), '238');
    assert.equal(speedCompact(1050), '3.78k');
    assert.equal(speedCompact(277.75), '1000', '999.9 km/h: below a thousand there is no letter');
    assert.equal(speedCompact(278), '1.00k');
    assert.equal(speedCompact(61_100_000), '220M');
    assert.equal(altitude(190.4), '190 m');
    assert.equal(altitude(22_262), '22.3k');
    assert.equal(altitude(1_000_000), '—', 'a million metres and more means "in space"');
    assert.equal(duration(94.55), '1:35');
    assert.equal(duration(3725), '1:02:05');
    assert.equal(duration(0), '0:00');
    assert.equal(distance(950), '950 m');
    assert.equal(distance(12_340), '12.3 km');
    assert.equal(distance(4_200_000), '4.20 Mm');
    assert.equal(distance(41_800_000_000), '41.80 Gm');
    assert.equal(enumWord('QUANTUM_TRAVEL_STATE_COOLDOWN', 'QUANTUM_TRAVEL_STATE_'), 'COOLDOWN');
    assert.equal(enumWord('ANNUNCIATOR_STATE_MAJOR_FLASHING', 'ANNUNCIATOR_STATE_'), 'MAJOR FLASHING');
    assert.equal(enumWord('VEHICLE_MASTER_MODE_UNSPECIFIED', 'VEHICLE_MASTER_MODE_', 'SMP'), 'SMP');
  });

  test('a value the game did not send has no entry, and never shows as zero', () => {
    const frame = {
      game: { state: 'GAME_STATE_IN_GAME', menu_open: false, game_mode: '' },
      vehicle: { state: { name: '', class_name: '', flight: { instruments: { speed: 0, hydrogen_fuel: 0 } } } },
    } as Frame;
    const model = buildModel(input({ frame }));
    assert.equal(model.view, 'instruments');
    assert.equal(model.fields.speed, '0.0 km/h', 'a speed of zero is a value');
    assert.equal(model.fields.h2_fuel, '0%');
    assert.equal(model.levels.h2_fuel, 'danger');
    for (const absent of ['qt_fuel', 'alt', 'hull', 'shields', 'qt_state', 'master_mode', 'pwr_all', 'location']) {
      assert.equal(model.fields[absent], undefined, `${absent} was not sent`);
    }
    assert.equal(model.ratios.qt_fuel, undefined);
    assert.equal(model.fields.veh_name, '---');
  });

  test('the two fuels turn low at 50% and very low at 20%, as the catalog sets it', () => {
    const level = (hydrogen: number): string | undefined => {
      const frame = { vehicle: { state: { name: 'x', class_name: 'x', flight: { instruments: { speed: 1, hydrogen_fuel: hydrogen } } } } } as Frame;
      return buildModel(input({ frame })).levels.h2_fuel;
    };
    assert.equal(level(0.51), undefined);
    assert.equal(level(0.5), 'warning');
    assert.equal(level(0.21), 'warning');
    assert.equal(level(0.2), 'danger');
  });

  test('in quantum travel the speed is measured from the distance left, not taken from the game', () => {
    const measure = new QuantumSpeed();
    const sent = travelFrames(30) as unknown as Frame[];
    const shown = sent.map((frame) => {
      measure.add(frame);
      measure.add(frame); // the same frame twice changes nothing
      return measure.value;
    });
    assert.deepEqual(shown.slice(0, 5), [null, null, null, null, null], 'under half a second there is no speed');
    for (const value of shown.slice(5)) {
      assert.ok(value !== null && Math.abs(value - 61_100_000) < 1, `${value} m/s`);
    }
    const frame = sent.at(-1) as Frame;
    const under = buildModel(input({ frame, quantumSpeed: measure.value }));
    assert.equal(under.compact.speed, '220M');
    const tooEarly = buildModel(input({ frame }));
    assert.equal(tooEarly.fields.speed, undefined, 'nothing measured: a dash, not the old speed');
    assert.equal(tooEarly.compact.speed, undefined);

    // Back at the start of the way: another travel, so what was measured counts no more.
    measure.add({ ...sent[0], header: { sequence: '99', game_time_unix_ms: '1700000009000' } } as Frame);
    assert.equal(measure.value, null, 'another travel starts anew');
    for (const one of sent) {
      measure.add(one);
    }
    assert.notEqual(measure.value, null);
    measure.add(JSON.parse(frames(CRUISE, 1))[0] as Frame);
    assert.equal(measure.value, null, 'no travel, nothing measured');
    const cruise = buildModel(input({ frame: JSON.parse(frames(CRUISE, 1))[0] as Frame, quantumSpeed: 5 }));
    assert.equal(cruise.fields.speed, '764.6 km/h', 'outside quantum travel the speed is what the game sends');
  });

  test('the speed follows a ship that slows down, over the last second', () => {
    const measure = new QuantumSpeed();
    const sent = travelFrames(40) as unknown as Frame[];
    let left = 41_800_000_000;
    sent.forEach((frame, index) => {
      left -= index < 20 ? 6_110_000 : 1_000_000;
      const travel = frame.vehicle?.state?.quantum_travel;
      assert.ok(travel);
      travel.remaining_distance_m = left;
      measure.add(frame);
    });
    assert.ok(measure.value !== null && Math.abs(measure.value - 10_000_000) < 1, `${measure.value} m/s`);
  });

  test('no hydrogen with the engines off is no empty tank', () => {
    const fuel = (hydrogen: number, engines: boolean): Model => {
      const power = { powerplants: true, engines };
      const state = { name: 'x', class_name: 'x', power, flight: { instruments: { speed: 0, hydrogen_fuel: hydrogen } } };
      return buildModel(input({ frame: { vehicle: { state } } as unknown as Frame }));
    };
    assert.equal(fuel(0, false).fields.h2_fuel, undefined);
    assert.equal(fuel(0, false).levels.h2_fuel, undefined, 'and no warning');
    assert.equal(fuel(0, true).levels.h2_fuel, 'danger', 'with the engines on, zero is zero');
    assert.equal(fuel(0.12, false).levels.h2_fuel, 'danger', 'a reading that was sent counts, engines or not');
  });

  test("the thrusters' warning light is left out while the ship aligns or travels", () => {
    const light = (state: string): string | undefined => {
      const vehicle = { ...QUANTUM, quantum_travel: { state, spool_ratio: 1, calibration_ratio: 1 } };
      return buildModel(input({ frame: JSON.parse(frames(vehicle, 1))[0] as Frame })).fields.ann_thr;
    };
    assert.equal(light('QUANTUM_TRAVEL_STATE_ALIGNING'), undefined);
    assert.equal(light('QUANTUM_TRAVEL_STATE_TRAVELING'), undefined);
    assert.equal(light('QUANTUM_TRAVEL_STATE_IDLE'), 'MAJOR ON');
  });

  test('every state of the connection has its own words and says what to do', () => {
    const notice = (changes: Partial<ModelInput>): NonNullable<Model['notice']> => {
      const model = buildModel(input(changes));
      assert.equal(model.view, 'notice');
      assert.ok(model.notice);
      return model.notice;
    };
    const retryAt = Date.now() + 2_000;

    const notRunning = notice({ status: { state: 'disconnected', lastError: { kind: 'connect', message: 'x' }, retryAt } });
    assert.equal(notRunning.kind, 'game_not_running');
    assert.match(notRunning.next, /Start the game.*Options > Comms, FOIP, VR & Head Tracking.*Game Telemetry to Yes/);
    assert.equal(notRunning.retryAt, retryAt);

    const lost = notice({
      status: { state: 'disconnected', lastError: { kind: 'rpc', code: 'UNAVAILABLE', message: 'x' }, retryAt },
      wasConnected: true,
    });
    assert.equal(lost.kind, 'connection_lost');
    assert.equal(lost.detail, 'The game stopped answering.');

    const notReady = notice({
      status: { state: 'disconnected', lastError: { kind: 'rpc', code: 'UNAVAILABLE', message: 'x' }, retryAt },
      wasConnected: false,
    });
    assert.match(notReady.detail, /no passphrase yet.*Game Telemetry to Yes/);

    const ended = notice({ status: { state: 'disconnected', lastError: null, retryAt }, target: 'fake_game' });
    assert.equal(ended.headline, 'Lost the connection to the fake game');
    assert.equal(ended.detail, 'The fake game closed the stream.');

    const refused = notice({ status: { state: 'unauthenticated' } });
    assert.equal(refused.kind, 'passphrase_refused');
    assert.match(refused.next, /Regenerate.*picks up the new one by itself/);
    assert.equal(refused.retryAt, null, 'a refused passphrase is not tried again');
    assert.match(notice({ status: { state: 'unauthenticated' }, passphraseSource: 'typed', canAsk: true }).next, /asking for the new passphrase/);
    assert.match(notice({ status: { state: 'unauthenticated' }, passphraseSource: 'environment', canAsk: false }).next, /SC_BLACKBOX_TELEMETRY_PASSPHRASE/);
    assert.match(notice({ status: { state: 'unauthenticated' }, passphraseSource: 'fake_game', target: 'fake_game' }).next, /--passphrase TEXT/);

    assert.equal(notice({ status: { state: 'connecting' } }).kind, 'connecting');
    assert.equal(notice({ frame: null }).kind, 'waiting_for_data');
    const game = (state: string): Frame => ({ game: { state, menu_open: false, game_mode: '' } }) as Frame;
    assert.equal(notice({ frame: game('GAME_STATE_FRONT_END') }).kind, 'main_menu');
    assert.equal(notice({ frame: game('GAME_STATE_LOADING') }).kind, 'loading');
    assert.equal(notice({ frame: game('GAME_STATE_IN_GAME') }).kind, 'not_in_a_vehicle');
  });

  test("the passphrase is read from the game's profile file as CIG's plugin reads it", () => {
    const row = (value: string): string => `<Attributes Version="1">\n <Attr name="Other" value="1"/>\n <Attr name="GameTelemetryPassphrase" value="${value}"/>\n</Attributes>`;
    assert.deepEqual(passphraseInProfile(row('made-up-one')), { kind: 'found', passphrase: 'made-up-one' });
    assert.deepEqual(passphraseInProfile(row('a&amp;b&lt;c&#x21;')), { kind: 'found', passphrase: 'a&b<c!' });
    assert.deepEqual(passphraseInProfile(row('')), { kind: 'missing' });
    assert.deepEqual(passphraseInProfile('<Attributes><Attr name="Other" value="1"/></Attributes>'), { kind: 'missing' });
    assert.deepEqual(passphraseInProfile('not a profile file'), { kind: 'missing' });
    assert.deepEqual(passphraseInProfile(row('caf\u00e9')), { kind: 'invalid' }, 'the game accepts only printable ASCII');
    assert.deepEqual(passphraseInProfile(row('x'.repeat(129))), { kind: 'invalid' }, 'and at most 128 characters');

    const folder = mkdtempSync(join(tmpdir(), 'dashboard-test-game-'));
    try {
      const live = join(folder, 'LIVE');
      assert.deepEqual(lookUpIn([]), { found: false, miss: 'no_game' });
      mkdirSync(live);
      assert.deepEqual(lookUpIn([live]), { found: false, miss: 'no_profile' });
      // The folder names are found whatever their upper and lower case.
      const profile = (client: string): string => {
        const path = join(live, 'user', 'Client', client, 'profiles', 'default');
        mkdirSync(path, { recursive: true });
        return join(path, 'attributes.xml');
      };
      writeFileSync(profile('0'), '<Attributes><Attr name="Other" value="1"/></Attributes>');
      assert.deepEqual(lookUpIn([live]), { found: false, miss: 'no_passphrase' });
      writeFileSync(profile('0'), row('older-made-up'));
      writeFileSync(profile('1'), row('newer-made-up'));
      utimesSync(profile('0'), new Date(1_700_000_000_000), new Date(1_700_000_000_000));
      const found = lookUpIn([live]);
      assert.ok(found.found);
      assert.equal(found.passphrase, 'newer-made-up', 'the profile that changed last wins');
      assert.equal(found.channel, 'LIVE');
    } finally {
      rmSync(folder, { recursive: true, force: true });
    }
  });

  test('the page is served only on a home-network address', () => {
    for (const home of ['192.168.1.20', '10.0.0.5', '172.16.0.1', '172.31.255.254']) {
      assert.equal(isHomeAddress(home), true, home);
    }
    for (const other of ['8.8.8.8', '172.32.0.1', '100.64.0.1', '169.254.1.1', '127.0.0.1', '0.0.0.0', '::1', 'example.org']) {
      assert.equal(isHomeAddress(other), false, other);
    }
    const adapters = homeAddresses({
      'vEthernet (WSL)': [{ address: '172.20.0.1', family: 'IPv4', internal: false }],
      Ethernet: [{ address: '10.0.0.5', family: 'IPv4', internal: false }],
      'Wi-Fi': [
        { address: 'fe80::1', family: 'IPv6', internal: false },
        { address: '192.168.1.20', family: 'IPv4', internal: false },
      ],
      Public: [{ address: '203.0.113.7', family: 'IPv4', internal: false }],
      Loopback: [{ address: '127.0.0.1', family: 'IPv4', internal: true }],
    });
    assert.deepEqual(adapters.map((adapter) => adapter.address), ['192.168.1.20', '10.0.0.5', '172.20.0.1']);

    const chosen = chooseHost(null, adapters);
    assert.ok(chosen.ok);
    assert.equal(chosen.host, '192.168.1.20');
    assert.equal(chosen.others.length, 2);
    const named = chooseHost('10.0.0.5', adapters);
    assert.ok(named.ok && named.host === '10.0.0.5');
    const thisPc = chooseHost('127.0.0.1', adapters);
    assert.ok(thisPc.ok && thisPc.onlyThisPc);

    const publicOne = chooseHost('203.0.113.7', adapters);
    assert.ok(!publicOne.ok);
    assert.match(publicOne.message, /not a home-network address/);
    const everywhere = chooseHost('0.0.0.0', adapters);
    assert.ok(!everywhere.ok, 'it never listens on every address');
    const notMine = chooseHost('192.168.1.99', adapters);
    assert.ok(!notMine.ok);
    assert.match(notMine.message, /not an address of this PC/);
    const none = chooseHost(null, []);
    assert.ok(!none.ok);
    assert.match(none.message, /no home-network address/);
  });

  test('pairing: a code pairs one device within five minutes, and wrong codes lock out only the device that typed them', () => {
    const folder = mkdtempSync(join(tmpdir(), 'dashboard-test-state-'));
    try {
      const file = join(folder, 'state.json');
      const start = 1_000_000;
      const pairing = new Pairing(file, () => {}, start);
      const first = pairing.code;
      assert.match(first, /^\d{6}$/);
      const wrong = (): string => (pairing.code === '000000' ? '000001' : '000000');
      const guesser = '192.168.1.50';
      const phone = '192.168.1.30';

      for (let tries = 1; tries < WRONG_CODES_ALLOWED; tries += 1) {
        assert.deepEqual(pairing.tryCode(wrong(), guesser, start), { ok: false, reason: 'wrong', triesLeft: WRONG_CODES_ALLOWED - tries });
      }
      assert.deepEqual(pairing.tryCode(wrong(), guesser, start), { ok: false, reason: 'locked', waitMs: LOCK_MS });
      const locked = pairing.tryCode(first, guesser, start + LOCK_MS - 1);
      assert.ok(!locked.ok && locked.reason === 'locked', 'while it waits, even the right code is refused from that device');
      assert.equal(pairing.code, first, 'the code stays, so the player need not look for a new one');

      const paired = pairing.tryCode(`${first.slice(0, 3)} ${first.slice(3)}`, phone, start + 1);
      assert.ok(paired.ok, "the player's phone pairs while the other device waits, and the code may be typed with its space");
      assert.equal(pairing.isPaired(paired.key), true);
      assert.equal(pairing.isPaired('not-a-key'), false);
      assert.equal(pairing.isPaired(undefined), false);

      assert.notEqual(pairing.code, first, 'a code that paired a device is used up');
      assert.deepEqual(pairing.tryCode(first, '192.168.1.31', start + 2), { ok: false, reason: 'wrong', triesLeft: WRONG_CODES_ALLOWED - 1 });

      // The device that guessed waits longer each time it runs out of tries again, at most an hour.
      /** Types wrong codes from that device at `at` until it must wait, and returns the wait. */
      const waitAfterGuessing = (at: number): number => {
        for (let typed = 0; typed <= WRONG_CODES_ALLOWED; typed += 1) {
          const result = pairing.tryCode(wrong(), guesser, at);
          assert.ok(!result.ok, 'a wrong code pairs nothing');
          if (result.reason === 'locked') {
            return result.waitMs;
          }
        }
        return assert.fail(`the device could type ${WRONG_CODES_ALLOWED + 1} codes in a row`);
      };
      let at = start + LOCK_MS;
      for (const times of [2, 4, 8, 16, 32, 64]) {
        assert.equal(waitAfterGuessing(at), times * LOCK_MS);
        at += times * LOCK_MS;
      }
      assert.equal(waitAfterGuessing(at), LONGEST_LOCK_MS);
      at += LONGEST_LOCK_MS;
      assert.equal(waitAfterGuessing(at), LONGEST_LOCK_MS);

      // A code is taken for five minutes. After that a new one is made and shown.
      const madeAt = at;
      const newCodes: string[] = [];
      const fresh = new Pairing(null, (code) => newCodes.push(code), madeAt);
      const old = fresh.code;
      assert.deepEqual(fresh.tryCode(old, phone, madeAt + CODE_LIFETIME_MS), { ok: false, reason: 'expired' });
      assert.equal(newCodes.length, 1, 'the program is told the new code');
      assert.equal(fresh.code, newCodes[0]);
      assert.ok(fresh.tryCode(fresh.code, phone, madeAt + CODE_LIFETIME_MS + 1).ok, 'the new code pairs');
      const inTime = new Pairing(null, () => {}, madeAt);
      assert.ok(inTime.tryCode(inTime.code, phone, madeAt + CODE_LIFETIME_MS - 1).ok, 'a code is taken until its five minutes are over');

      const saved = readFileSync(file, 'utf8');
      assert.ok(!saved.includes(paired.key), 'the file holds a checksum of the key, not the key');
      const again = new Pairing(file);
      assert.equal(again.isPaired(paired.key), true, 'the device is still paired after a restart');
      assert.notEqual(again.code, '', 'and there is a code for the next device');
      again.forgetAll();
      assert.equal(new Pairing(file).isPaired(paired.key), false, 'until every device is unpaired');
    } finally {
      rmSync(folder, { recursive: true, force: true });
    }
  });

  test('the page is answered at port 80 too, where a browser leaves the port out', () => {
    assert.deepEqual(addressInHeaders('192.168.1.20', 80), { host: '192.168.1.20', origin: 'http://192.168.1.20' });
    assert.deepEqual(addressInHeaders('192.168.1.20', 8095), { host: '192.168.1.20:8095', origin: 'http://192.168.1.20:8095' });
  });

  test('a device that does not read gets the newest state when it reads again, not all the old ones', async () => {
    const pairing = new Pairing(null, () => {});
    const paired = pairing.tryCode(pairing.code, '127.0.0.1');
    assert.ok(paired.ok);
    const port = await freePort();
    const web = new WebServer({ host: '127.0.0.1', port, pairing, publicDir: join(HERE, 'public') });
    await web.listen();
    const device = connect(port, '127.0.0.1');
    try {
      device.write(`GET /events HTTP/1.1\r\nHost: 127.0.0.1:${port}\r\nCookie: dashboard_key=${paired.key}\r\n\r\n`);
      await until('the device to listen', () => web.listenerCount === 1);
      device.pause();
      const states = 20_000;
      const state = (number: number): Model => ({ number, filler: 'x'.repeat(2_000) }) as unknown as Model;
      for (let number = 1; number <= states; number += 1) {
        web.publish(state(number));
        if (number % 500 === 0) {
          await sleep(1); // lets the server write
        }
      }
      let text = '';
      device.setEncoding('utf8');
      device.on('data', (chunk: string) => { text += chunk; });
      device.resume();
      await until('the newest state', () => text.includes(`"number":${states},`), 10_000);
      const got = text.split('event: model').length - 1;
      assert.ok(got < states / 4, `${got} of ${states} states were kept for a device that did not read`);
    } finally {
      device.destroy();
      await web.close();
    }
  });

  test("CIG's schema files are unchanged copies, and the shared files equal those of the TypeScript example", () => {
    const sdk = join(HERE, 'sdk', 'sc-5.0.4');
    const rows = [...readFileSync(join(sdk, 'PROVENANCE.md'), 'utf8').matchAll(/^\| `([^`]+)` \| `([0-9a-f]{64})` \|$/gm)];
    assert.equal(rows.length, 4);
    for (const [, file = '', hash = ''] of rows) {
      assert.equal(sha256(join(sdk, file)), hash, `${file} differs from the release`);
    }
    const other = join(HERE, '..', 'typescript');
    if (!existsSync(other)) {
      return;
    }
    const shared = ['src/telemetry-client.ts', 'src/hidden-input.ts', 'test/blackbox.ts', ...rows.map(([, file = '']) => `sdk/sc-5.0.4/${file}`)];
    for (const file of shared) {
      assert.equal(sha256(join(HERE, file)), sha256(join(other, file)), `${file} differs between the two examples`);
    }
  });

  test('the page loads nothing from elsewhere, and no file of the program can trigger an action', () => {
    for (const file of readdirSync(join(HERE, 'public'))) {
      if (file.endsWith('.png')) {
        continue;
      }
      const text = readFileSync(join(HERE, 'public', file), 'utf8').replace('xmlns="http://www.w3.org/2000/svg"', '');
      assert.doesNotMatch(text, /https?:\/\/|\/\/[a-z0-9-]+\.[a-z]/i, `${file} names an address outside the program`);
    }
    for (const file of readdirSync(join(HERE, 'src'))) {
      assert.doesNotMatch(readFileSync(join(HERE, 'src', file), 'utf8'), /TriggerGameAction/, `${file} calls the trigger`);
    }
  });
});

// ---------------------------------------------------------------------------------------
// Against the fake game
// ---------------------------------------------------------------------------------------

describe('the program and the page, against the fake game of sc-blackbox-mcp', () => {
  const chromeProgram = findChrome();
  const noChrome = chromeProgram === null
    ? 'Chrome was not found: the page was not opened. Set the environment variable CHROME to the path of its program.'
    : false;

  let blackbox: Blackbox;
  let forwarder: Forwarder;
  let program: Program;
  let url = '';
  let stateFile = '';
  let scratch = '';
  let chrome: Chrome | null = null;
  let phone: Page | null = null;
  /** What the fake games counted, added up over all of them. */
  const seen = { stream_opens: 0, list_actions_calls: 0, trigger_calls: 0 };

  /** Adds up the counters of the fake game that runs, if one does. */
  async function count(): Promise<void> {
    const status = await blackbox.call<{ running: boolean; counters?: typeof seen }>('telemetry_mock_status');
    if (status.running && status.counters !== undefined) {
      seen.stream_opens += status.counters.stream_opens;
      seen.list_actions_calls += status.counters.list_actions_calls;
      seen.trigger_calls += status.counters.trigger_calls;
    }
  }

  /**
   * Replaces the fake game by one with these settings, at the same address as before, and
   * waits until the program has connected to it. After a lost connection the program waits
   * before it tries again, longer each time, so this can take a while.
   */
  async function game(settings: Json): Promise<void> {
    await count();
    const running = program !== undefined && program.exitCode === null;
    const connections = (): number => program.said.split('Connected to the fake game.').length;
    const before = running ? connections() : 0;
    forwarder.pointTo(await blackbox.startFakeGame(settings));
    if (running) {
      await until('the program to connect to the new fake game', () => connections() > before, 45_000);
    }
  }

  function page(): Page {
    assert.ok(phone, 'the page is open: call pairedPhone() first in the test');
    return phone;
  }

  /**
   * Opens the page on the phone and pairs it with the link from the picture, unless a test
   * before did. Each test that looks at the phone calls it first, so one test can also run
   * alone: node --test-name-pattern=aligning test/run.ts
   */
  async function pairedPhone(): Promise<void> {
    if (phone !== null) {
      return;
    }
    assert.ok(chrome);
    const opened = await chrome.open(`${url}/#${await program.takeCode()}`, UPRIGHT);
    await until('the page to pair', async () => !['', 'starting', 'pairing'].includes(await opened.screen()), 8_000);
    phone = opened;
  }

  /** Saves a picture of the page for the documents, if this copy keeps them. */
  async function picture(of: Page, name: string): Promise<void> {
    await sleep(250);
    if (DRAWS_PICTURES) {
      await of.picture(join(PICTURES, name));
    }
  }

  /**
   * Checks that the instruments fit on a phone held upright, and says by how much they do
   * not. A phone of 390 by 844 that shows the page from its home screen keeps 47 points at
   * the top and 34 at the bottom for itself: 763 are left.
   */
  async function fitsOnAPhone(what: string): Promise<void> {
    const height = await page().evaluate<number>(
      `Math.max(...[...document.querySelectorAll('#instruments header, #instruments section')].map((part) => part.getBoundingClientRect().bottom)) - 18`,
    );
    assert.ok(
      height <= PHONE_ROOM,
      `${what}: the instruments are ${Math.ceil(height)} points tall, and a phone has ${PHONE_ROOM}. Take ${Math.ceil(height - PHONE_ROOM)} away.`,
    );
  }

  /** Opens the page on its side, on the same device, takes a picture and closes it. */
  async function pictureOnItsSide(expected: string | RegExp, name: string): Promise<void> {
    assert.ok(chrome);
    const wide = await chrome.open(`${url}/`, ON_ITS_SIDE, page());
    try {
      await wide.sees(expected);
      await picture(wide, name);
      const fits = await wide.evaluate<boolean>('document.documentElement.scrollWidth <= innerWidth && document.documentElement.scrollHeight <= innerHeight');
      assert.ok(fits, `${name}: everything fits on a screen of 844 by 390`);
      assert.deepEqual(wide.problems, []);
    } finally {
      await wide.close();
    }
  }

  before(async () => {
    scratch = mkdtempSync(join(tmpdir(), 'dashboard-test-'));
    stateFile = join(scratch, 'state.json');
    blackbox = await Blackbox.start();
    forwarder = new Forwarder();
    await forwarder.up();
    await game(steady(CRUISE));
    url = `http://127.0.0.1:${await freePort()}`;
    program = await Program.serving([
      '--mock', forwarder.address, '--passphrase', MADE_UP, '--host', '127.0.0.1', '--port', url.split(':')[2] ?? '', '--state-file', stateFile,
    ]);
    if (chromeProgram !== null) {
      chrome = await Chrome.start(chromeProgram);
    }
  });

  after(async () => {
    await chrome?.close();
    for (const one of Program.started) {
      await one.stop();
    }
    await forwarder?.down();
    await blackbox?.stopFakeGame();
    blackbox?.close();
    rmSync(scratch, { recursive: true, force: true });
  });

  test('before it serves anything it says what is sent where, and it waits for the person', async () => {
    const said = program.said;
    const explained = said.indexOf('What this program does once you start it');
    const serving = said.indexOf('Serving the page at');
    assert.ok(explained >= 0 && explained < serving, 'the explanation comes before the page is served');
    assert.match(said, /It never sends the passphrase/);
    // Served to this PC only, nothing crosses a network: the lines about one are left out.
    assert.match(said, /Nothing leaves this PC: the page is served to this PC only\./);
    assert.doesNotMatch(said, /not encrypted|Others on the same|phone on your home network/);

    // Without --yes and without a terminal it cannot wait for Enter, so it serves nothing.
    const port = await freePort();
    const waiting = Program.run(['--mock', forwarder.address, '--host', '127.0.0.1', '--port', String(port), '--state-file', join(scratch, 'other.json')]);
    assert.equal(await waiting.ended(), 2);
    assert.match(waiting.said, /What this program does once you start it/);
    assert.match(waiting.said, /waits for Enter before it serves anything/);
    assert.doesNotMatch(waiting.said, /Serving the page/);
  });

  test('for the home network it says what crosses the network, and the question CIG leaves open', {
    skip: homeAddresses().length === 0 ? 'This computer has no home-network address.' : false,
  }, async () => {
    // Without --yes and without a terminal it explains, then stops: nothing is served.
    const waiting = Program.run(['--mock', forwarder.address, '--port', String(await freePort()), '--state-file', join(scratch, 'other.json')]);
    assert.equal(await waiting.ended(), 2);
    assert.match(waiting.said, /on your home network only\./);
    assert.match(waiting.said, /The page is not encrypted/);
    assert.match(waiting.said, /Nothing is sent to the internet/);
    assert.match(waiting.said, /No CIG document says whether a phone on your home network counts as\s+one/);
    assert.doesNotMatch(waiting.said, /Nothing leaves this PC|Serving the page/);
  });

  test('it refuses to serve on an address that is not on a home network', async () => {
    for (const host of ['0.0.0.0', '203.0.113.7']) {
      const refused = Program.run(['--mock', forwarder.address, '--host', host, '--yes', '--state-file', join(scratch, 'other.json')]);
      assert.equal(await refused.ended(), 2, host);
      assert.match(refused.said, /not a home-network address/);
      assert.doesNotMatch(refused.said, /Serving the page/);
    }
  });

  test("it refuses the real game's passphrase on the command line", async () => {
    const refused = Program.run(['--passphrase', MADE_UP, '--yes']);
    assert.equal(await refused.ended(), 2);
    assert.match(refused.said, /--passphrase is only for the fake game/);
  });

  test("it takes --mock only on this PC, and never at the game's own port", async () => {
    const elsewhere = Program.run(['--mock', '192.168.1.50:54638', '--passphrase', MADE_UP, '--yes']);
    assert.equal(await elsewhere.ended(), 2);
    assert.match(elsewhere.said, /^--mock: 192\.168\.1\.50:54638 is not this computer\./m);
    const gamePort = Program.run(['--mock', '127.0.0.1:2942', '--passphrase', MADE_UP, '--yes']);
    assert.equal(await gamePort.ended(), 2);
    assert.match(gamePort.said, /^--mock: 2942 is the game's own port\. --mock is only for the fake game/m);
    assert.match(gamePort.said, /^For your own game, start this program without --mock: it finds the passphrase itself\.$/m);
    for (const refused of [elsewhere, gamePort]) {
      assert.doesNotMatch(refused.said, /What this program does/, 'it is refused before anything else');
    }
  });

  test('a device that is not paired gets no values', async () => {
    assert.equal((await ask(url, 'GET', '/events')).status, 401);
    assert.equal((await ask(url, 'GET', '/events', { cookie: 'dashboard_key=made-up' })).status, 401);
    assert.deepEqual(JSON.parse((await ask(url, 'GET', '/session')).body), { paired: false, full: false });

    const front = await ask(url, 'GET', '/');
    assert.equal(front.status, 200);
    assert.match(String(front.headers['content-security-policy']), /default-src 'none'/);
    assert.doesNotMatch(front.body, /Mock|765|82%/, 'the page itself holds no values');

    assert.equal((await ask(url, 'GET', '/', { host: 'example.org' })).status, 421, 'a request sent to another name is not answered');
    assert.equal((await ask(url, 'GET', '/../package.json')).status, 404);
    assert.equal((await ask(url, 'GET', '/state.json')).status, 404);
    assert.equal((await ask(url, 'DELETE', '/')).status, 405);

    const body = JSON.stringify({ code: program.code });
    const json = { 'content-type': 'application/json' };
    assert.equal((await ask(url, 'POST', '/pair', json, body)).status, 403, 'the code must come from the page itself');
    assert.equal((await ask(url, 'POST', '/pair', { ...json, origin: 'http://example.org' }, body)).status, 403);
  });

  test('a code pairs one device, and the program then shows a new one', async () => {
    const used = await program.takeCode();
    await pairOverHttp(url, used);
    const json = { 'content-type': 'application/json', origin: url };
    const again = await ask(url, 'POST', '/pair', json, JSON.stringify({ code: used }));
    assert.equal(again.status, 403, 'the code does not pair a second device');
    assert.equal(JSON.parse(again.body).reason, 'wrong');
    await until('a new code in the window of the program', () => program.code !== used);
    assert.match(program.said, /Paired a device at 127\.0\.0\.1\. Devices paired: \d+\.\n {11}That code is used up\. For one more device, use the new one:/);
  });

  test('a paired device gets the values, and each text equals what the SDK field catalog shows for the same frame', async () => {
    const cookie = await pairOverHttp(url, await program.takeCode());
    assert.match(cookie, /^dashboard_key=[\w-]{43}$/);
    assert.deepEqual(JSON.parse((await ask(url, 'GET', '/session', { cookie })).body), { paired: true, full: false });

    type Texts = Record<string, string | undefined>;
    type Fields = { fields: Record<string, { text: string; no_data?: boolean }> };
    /** What sc-blackbox-mcp shows for the frame it has: the SDK's own formatter. */
    const catalogTexts = async (surface?: string): Promise<Texts> => {
      const read = await blackbox.call<Fields>('telemetry_fields', { ids: SHOWN, ...(surface === undefined ? {} : { surface }) });
      return Object.fromEntries(Object.entries(read.fields).map(([id, field]) => [id, field.no_data === true ? undefined : field.text]));
    };
    /** Starts a fake game that ends on one frame, and compares the two readings of that frame. `isIt` knows the frame. */
    const compare = async (settings: Json, isIt: (texts: Texts) => boolean, apart: string[] = []): Promise<Model> => {
      await game(settings);
      // sc-blackbox-mcp keeps one connection of its own; the one to the last fake game goes first.
      await blackbox.call('telemetry_disconnect', {}).catch(() => undefined);
      await blackbox.call('telemetry_connect', {});
      // Each reader has its own stream, so each is asked twice until it stays on the frame.
      let lastCatalog = '';
      const catalog = await until('the frame at sc-blackbox-mcp', async () => {
        const texts = await catalogTexts();
        const same = JSON.stringify(texts) === lastCatalog;
        lastCatalog = JSON.stringify(texts);
        await sleep(300);
        return isIt(texts) && same ? texts : null;
      }, 15_000);
      let lastModel = '';
      const model = await until('the frame at the dashboard', async () => {
        const candidate = await modelFrom(url, cookie, (one) => one.view === 'instruments' && isIt(one.fields), 15_000);
        const same = JSON.stringify(candidate.fields) === lastModel;
        lastModel = JSON.stringify(candidate.fields);
        await sleep(300);
        return same ? candidate : null;
      }, 20_000);
      for (const id of SHOWN) {
        assert.ok(id in catalog, `the catalog knows ${id}`);
        if (!apart.includes(id)) {
          assert.equal(model.fields[id], catalog[id], id);
        }
      }
      if (!apart.includes('speed')) {
        assert.equal(model.compact.speed, (await catalogTexts('key')).speed, 'the large speed number');
      }
      return model;
    };

    // The made-up flight of the fake game, stopped at its last frame: in quantum travel.
    const flight = await compare(
      { frames: 'flight', loops: 1, interval_ms: 5, passphrase: MADE_UP },
      (texts) => texts.qt_state === 'TRAVELING',
      // The two readings that the page does not take from the catalog during quantum travel.
      ['speed', 'ann_thr'],
    );
    assert.equal(flight.fields.speed, undefined, 'under half a second of travel: no speed yet');
    assert.equal(flight.fields.qt_eta, '1:35');
    assert.equal(flight.fields.alt, undefined, 'no altitude away from a planet');

    const trouble = await compare(still(TROUBLE), (texts) => texts.veh_name === 'Mock Runner' && texts.gear === 'DEPLOYED');
    assert.equal(trouble.fields.h2_fuel, '34%');
    assert.deepEqual(trouble.levels, { h2_fuel: 'warning', qt_fuel: 'danger' });
    assert.equal(trouble.fields.ann_shld, 'MAJOR FLASHING');

    const pad = await compare(still(ON_THE_PAD), (texts) => texts.veh_name === 'Mock Hopper');
    assert.equal(pad.fields.h2_fuel, '12%', '12.5% rounds to the even digit, as the catalog rounds');
    assert.equal(pad.fields.qt_fuel, undefined);
    assert.equal(pad.fields.hull, undefined);
    assert.equal(pad.fields.shield_left, undefined, 'a ship with two shield faces has no left one');
  });

  test('after five wrong codes the device must wait, and the code stays for the other devices', async () => {
    const port = await freePort();
    const other = await Program.serving([
      '--mock', forwarder.address, '--passphrase', MADE_UP, '--host', '127.0.0.1', '--port', String(port), '--state-file', join(scratch, 'lock.json'),
    ]);
    const at = `http://127.0.0.1:${port}`;
    const code = other.code;
    const wrong = JSON.stringify({ code: code === '000000' ? '000001' : '000000' });
    const headers = { 'content-type': 'application/json', origin: at };
    for (let left = 4; left >= 1; left -= 1) {
      const answer = await ask(at, 'POST', '/pair', headers, wrong);
      assert.equal(answer.status, 403);
      assert.deepEqual(JSON.parse(answer.body), { paired: false, reason: 'wrong', tries_left: left });
    }
    const locked = await ask(at, 'POST', '/pair', headers, wrong);
    assert.equal(locked.status, 429);
    assert.deepEqual(JSON.parse(locked.body), { paired: false, reason: 'locked', wait_seconds: 30 });
    const right = await ask(at, 'POST', '/pair', headers, JSON.stringify({ code }));
    assert.equal(right.status, 429, 'not even the right code, from the device that guessed');
    assert.equal(other.code, code, 'the program still shows the same code: another device can pair with it');
    await other.stop();
  });

  test('the page asks for the code, says when it is wrong, and moves on by itself when it is right', { skip: noChrome }, async () => {
    assert.ok(chrome);
    await game(steady(CRUISE));
    phone = await chrome.open(`${url}/`, UPRIGHT);
    await page().sees('Pair this device');
    await picture(page(), '01-pair.png');

    const right = await program.takeCode();
    await page().type('code', right.slice(0, 5) + (right[5] === '0' ? '1' : '0'));
    await page().sees('That is not the code. Look at the dashboard program on your PC and type the code it shows.');
    await picture(page(), '02-pair-wrong-code.png');

    await page().evaluate("document.getElementById('code').value = ''");
    await page().type('code', right);
    const text = await page().sees('Mock Runner');
    assert.equal(await page().screen(), 'instruments', 'no button had to be pressed');
    assert.match(text, /765\s+km\/h/);
    await until('the program to say so', () => /Paired a device at 127\.0\.0\.1/.test(program.said));
  });

  test('when too many pages are open the next one says so, does not hurry, and opens when there is room', { skip: noChrome }, async () => {
    assert.ok(chrome);
    const own = await Program.serving([
      '--mock', forwarder.address, '--passphrase', MADE_UP, '--host', '127.0.0.1', '--port', String(await freePort()), '--state-file', join(scratch, 'full.json'),
    ]);
    const at = /Serving the page at (\S+)/.exec(own.said)?.[1] ?? '';
    const cookie = await pairOverHttp(at, await own.takeCode());
    const open: ReturnType<typeof request>[] = [];
    try {
      for (let count = 0; count < MAX_LISTENERS; count += 1) {
        const one = request(`${at}/events`, { headers: { cookie } });
        one.on('error', () => {});
        one.end();
        open.push(one);
        await new Promise((resolve) => one.once('response', (response) => { response.resume(); resolve(null); }));
      }
      const late = await chrome.open(`${at}/#${await own.takeCode()}`, UPRIGHT);
      const text = await late.sees('Too many pages are open');
      assert.match(text, new RegExp(`shows the dashboard on ${MAX_LISTENERS} pages at once`));
      await sleep(3_000);
      const asked = await late.evaluate<number>("performance.getEntriesByType('resource').filter((one) => /session|events/.test(one.name)).length");
      assert.ok(asked <= 6, `it asked ${asked} times in 3 seconds`);
      // A phone that sleeps and wakes on this page asks at once, beside the next check that
      // is planned already. Neither may take the page itself for one page too many.
      await late.evaluate("document.dispatchEvent(new Event('visibilitychange'))");
      open.pop()?.destroy();
      await late.sees('Mock Runner');
      await sleep(3_000);
      assert.equal(await late.screen(), 'instruments');
      await late.close();
    } finally {
      open.forEach((one) => one.destroy());
      await own.stop();
    }
  });

  test('it does not say that the devices are unpaired when their file could not be written', {
    skip: process.getuid?.() === 0 ? 'This user may write every file.' : false,
  }, async () => {
    const file = join(scratch, 'locked.json');
    const kept = JSON.stringify({ version: 1, devices: [{ key_sha256: 'a'.repeat(64), paired_at: '2026-01-01T00:00:00.000Z' }] });
    writeFileSync(file, kept);
    chmodSync(file, 0o444);
    const refused = Program.run([
      '--mock', forwarder.address, '--passphrase', MADE_UP, '--host', '127.0.0.1', '--port', String(await freePort()), '--state-file', file, '--forget-devices', '--yes',
    ]);
    assert.equal(await refused.ended(), 2);
    assert.match(refused.said, /The devices could not be unpaired/);
    assert.match(refused.said, /Delete that file, then start this program again\./);
    assert.doesNotMatch(refused.said, /Every device was unpaired|Serving the page/);
    assert.equal(readFileSync(file, 'utf8'), kept);
    chmodSync(file, 0o644);
  });

  test('it goes to the game itself, never through a proxy that the environment names', async () => {
    const seenByProxy: string[] = [];
    const proxy = createServer((socket) => socket.once('data', (data) => { seenByProxy.push(String(data)); socket.destroy(); }));
    await new Promise((resolve) => proxy.listen(0, '127.0.0.1', () => resolve(null)));
    const place = `http://127.0.0.1:${(proxy.address() as { port: number }).port}`;
    const own = await Program.serving(
      ['--mock', forwarder.address, '--passphrase', MADE_UP, '--host', '127.0.0.1', '--port', String(await freePort()), '--state-file', join(scratch, 'proxy.json')],
      { http_proxy: place, https_proxy: place, grpc_proxy: place, no_proxy: '', no_grpc_proxy: '' },
    );
    try {
      await until('the connection', () => /Connected to the fake game\./.test(own.said), 10_000);
      assert.deepEqual(seenByProxy, []);
    } finally {
      await own.stop();
      proxy.close();
    }
  });

  test('the link from the picture pairs a device by itself and takes the code out of the address', { skip: noChrome }, async () => {
    assert.ok(chrome);
    const other = await chrome.open(`${url}/#${await program.takeCode()}`, UPRIGHT);
    await other.sees('Mock Runner');
    assert.equal(await other.evaluate<string>('location.href'), `${url}/`);
    await other.close();

    const stale = await chrome.open(`${url}/#${program.code === '111111' ? '222222' : '111111'}`, UPRIGHT);
    await stale.sees('The code in the link is not the right one any more. Type the code that the program on your PC shows now.');
    await stale.close();
  });

  test('in flight: the instruments, upright and on its side', { skip: noChrome }, async () => {
    await pairedPhone();
    await game(steady(CRUISE));
    const text = await page().sees('765');
    for (const expected of ['Mock Runner', 'Navigation mode', 'km/h', '1840 m', 'Up', 'Flying', '82%', '64%', '92%', '84%', '97%', 'Ready', 'All on', 'None', 'Mock Spaceport', 'Mock System, Mock Jurisdiction']) {
      assert.ok(text.includes(expected), `the page shows ${expected}:\n${text}`);
    }
    await picture(page(), '03-flight.png');
    const fits = await page().evaluate<boolean>('document.documentElement.scrollWidth <= innerWidth && document.documentElement.scrollHeight <= innerHeight');
    assert.ok(fits, 'everything fits on a screen of 390 by 844');
    await fitsOnAPhone('in flight');
    await pictureOnItsSide('765', '04-flight-on-its-side.png');
  });

  test('on a monitor beside the game: three columns in the middle of the screen, drawn larger', { skip: noChrome }, async () => {
    assert.ok(chrome);
    await pairedPhone();
    await game(steady(CRUISE));
    const monitor = await chrome.open(`${url}/`, MONITOR, page());
    try {
      await monitor.sees('765');
      const boxes = await monitor.evaluate<{ left: number; top: number; bottom: number }[]>(
        `[...document.querySelectorAll('#instruments .column')].map((column) => column.getBoundingClientRect()).map(({ left, top, bottom }) => ({ left, top, bottom }))`,
      );
      assert.equal(boxes.length, 3);
      const lefts = boxes.map((box) => box.left);
      assert.deepEqual(lefts, [...lefts].sort((a, b) => a - b), 'the columns stand side by side');
      assert.equal(new Set(lefts).size, 3);
      const top = Math.min(...boxes.map((box) => box.top));
      const bottom = Math.max(...boxes.map((box) => box.bottom));
      assert.ok(Math.abs(top - (MONITOR.height - bottom)) < 40, `in the middle: ${Math.round(top)} points above, ${Math.round(MONITOR.height - bottom)} below`);
      const speed = await monitor.evaluate<number>(`document.getElementById('speed').getBoundingClientRect().height`);
      assert.ok(speed >= 140, `the speed is ${Math.round(speed)} points tall, at least 140 on a monitor`);
      const fits = await monitor.evaluate<boolean>('document.documentElement.scrollWidth <= innerWidth && document.documentElement.scrollHeight <= innerHeight');
      assert.ok(fits, 'everything fits on a screen of 1920 by 1080');
      await picture(monitor, '20-second-monitor.png');
      assert.deepEqual(monitor.problems, []);
    } finally {
      await monitor.close();
    }
  });

  test('the quantum drive: aligning, then travelling', { skip: noChrome }, async () => {
    await pairedPhone();
    await game(steady(ALIGNING));
    const aligning = await page().sees('Aligning');
    assert.match(aligning, /to Mock Outpost/);
    assert.match(aligning, /Spooling\s+64%/);
    assert.match(aligning, /Calibrating\s+30%/);
    await fitsOnAPhone('aligning');
    await picture(page(), '05-quantum-aligning.png');

    await game(travelling());
    const onTheWay = await page().sees('220M');
    assert.match(onTheWay, /Traveling/);
    assert.match(onTheWay, /220M\s+km\/h/);
    assert.match(onTheWay, /until arrival\s+1:35/);
    assert.match(onTheWay, /to go\s+41\.\d\d Gm/);
    assert.match(onTheWay, /Altitude\s+—/, 'no altitude away from a planet: a dash, not zero');
    assert.match(onTheWay, /Warnings\s+None/, "the thrusters' light is no warning here");
    await fitsOnAPhone('travelling');
    await picture(page(), '06-quantum-travelling.png');
    await pictureOnItsSide('Traveling', '07-quantum-travelling-on-its-side.png');
  });

  test('low fuel, weak shields, power off and warnings stand out, each with a word', { skip: noChrome }, async () => {
    await pairedPhone();
    await game(steady(TROUBLE, { actor: { state: { location: { ...PLACE, armistice_zone: true } } } }));
    const text = await page().sees('Hydrogen fuel, low');
    assert.match(text, /Quantum fuel, very low\s+12%/);
    assert.match(text, /Power\s+Off: weapons/);
    assert.match(text, /Warnings\s+Shields, Cooling/);
    assert.match(text, /SCM mode, spooling/);
    assert.match(text, /Armistice zone/);
    assert.match(text, /Gear\s+Down/);
    const colours = await page().evaluate<string[]>(
      `['h2_fuel', 'qt_fuel', 'hull'].map((id) => getComputedStyle(document.querySelector('[data-gauge="' + id + '"] .reading')).color)`,
    );
    assert.equal(new Set(colours).size, 3, 'low, very low and normal each have their own colour');
    await picture(page(), '08-warnings.png');
    await pictureOnItsSide('Hydrogen fuel, low', '09-warnings-on-its-side.png');
  });

  test('a small craft: what it does not have shows as a dash or as "None", never as zero', { skip: noChrome }, async () => {
    await pairedPhone();
    await game(steady(ON_THE_PAD));
    const text = await page().sees('Mock Hopper');
    assert.match(text, /Quantum fuel\s+—/);
    assert.match(text, /Hull\s+—/);
    assert.match(text, /Quantum drive\s+None/);
    assert.match(text, /Power\s+All off/);
    assert.match(text, /Ship\s+Landed/);
    assert.match(text, /Front\s+50%\s+Back\s+75%/);
    assert.doesNotMatch(text, /Left|Right/);
    await picture(page(), '10-small-craft-landed.png');
  });

  test('on foot it says that you are not in a vehicle', { skip: noChrome }, async () => {
    await pairedPhone();
    await game({ frames: 'on_foot', passphrase: MADE_UP });
    const text = await page().sees('You are not in a vehicle');
    assert.match(text, /The instruments show when you take a seat in one\./);
    assert.equal(await page().screen(), 'notice');
    await picture(page(), '11-not-in-a-vehicle.png');
  });

  test('connected but without data it says so', { skip: noChrome }, async () => {
    await pairedPhone();
    // The stream stays open and nothing comes, as a game in its main menu may do.
    await game({ frames: 'none', after_frames: 'hang', passphrase: MADE_UP });
    const text = await page().sees('Connected. Waiting for data');
    assert.doesNotMatch(text, /km\/h/, 'no instruments without data');
    await picture(page(), '12-waiting-for-data.png');
  });

  test('when the frames stop changing it says how old the values are', { skip: noChrome }, async () => {
    await pairedPhone();
    await game(still(CRUISE));
    await page().sees('765');
    const text = await page().sees(/No new data for \d+ s\. These are the last values the game sent\./, 12_000);
    assert.match(text, /765\s+km\/h/, 'the last values stay on the page');
    await picture(page(), '13-old-data.png');
  });

  test('when the stream ends it says that the connection is lost and when it tries again', { skip: noChrome }, async () => {
    await pairedPhone();
    // One second of frames, then the fake game ends the stream, as a game does when it shuts down in good order.
    await game({ frames: 'json', frames_json: frames(CRUISE, 20), interval_ms: 50, after_frames: 'end_stream', passphrase: MADE_UP });
    await page().sees(/Lost the connection to the fake game\s+The fake game closed the stream\.\s+Trying again in \d+ s\./);
    await picture(page(), '14-connection-lost.png');
  });

  test('when the game breaks off in the middle it says that it stopped answering', { skip: noChrome }, async () => {
    await pairedPhone();
    await game({
      frames: 'json', frames_json: frames(CRUISE, 30), interval_ms: 50, after_frames: 'abort', abort_code: 'UNAVAILABLE', passphrase: MADE_UP,
    });
    await page().sees('765');
    await page().sees(/Lost the connection to the fake game\s+The fake game stopped answering\.\s+Trying again/);
  });

  test('when nothing listens it says that the game is not running, and it comes back by itself', { skip: noChrome }, async () => {
    await pairedPhone();
    await game(steady(CRUISE));
    await page().sees('765');
    await forwarder.down();
    const text = await page().sees(/The fake game is not running[\s\S]*Trying again in \d+ s\./, 15_000);
    assert.ok(text.includes(`Nothing answers at ${forwarder.address} on your PC.`));
    assert.match(text, /Start the fake game again on your PC/);
    await picture(page(), '15-game-not-running.png');

    await forwarder.up();
    await page().sees('765', 20_000);
    assert.equal(await page().screen(), 'instruments', 'the same address, and nobody touched the phone');
  });

  test('when the passphrase is regenerated in the game it says that the passphrase was refused', { skip: noChrome }, async () => {
    await pairedPhone();
    await page().sees('765');
    await blackbox.call('telemetry_mock_reconfigure', { passphrase: 'another-made-up-passphrase' });
    const text = await page().sees('The fake game refused the passphrase');
    assert.match(text, /start the dashboard program again with the passphrase you gave the fake game: --passphrase TEXT/);
    assert.doesNotMatch(text, /Trying again/, 'a refused passphrase is not tried again');
    await picture(page(), '16-passphrase-refused.png');
    await until('the program to say so in its window', () => /The fake game refused the passphrase/.test(program.said));
    const rejected = async (): Promise<number> =>
      (await blackbox.call<{ counters: { rejected_calls: number } }>('telemetry_mock_status')).counters.rejected_calls;
    const before = await rejected();
    await sleep(2_500);
    assert.equal(await rejected(), before, 'and the program made no further call');
  });

  test('when the program on the PC stops the page says so, and it comes back by itself, still paired', { skip: noChrome }, async () => {
    await pairedPhone();
    await program.stop();
    assert.match(program.said, /Stopped\. Nothing is served any more\./);
    const text = await page().sees('This device lost the dashboard program', 15_000);
    assert.match(text, /see that the dashboard program is still running/);
    await picture(page(), '17-program-stopped.png');

    await game(steady(CRUISE));
    program = await Program.serving([
      '--mock', forwarder.address, '--passphrase', MADE_UP, '--host', '127.0.0.1', '--port', url.split(':')[2] ?? '', '--state-file', stateFile,
    ]);
    assert.match(program.said, /Devices paired earlier: \d+\. They can open the page without a code\./);
    await page().sees('765', 15_000);
    assert.equal(await page().screen(), 'instruments', 'no code was asked for again');
  });

  test("with the real game's settings: the passphrase comes from the profile file, and a new one is picked up", { skip: noChrome }, async () => {
    assert.ok(chrome);
    // A made-up game folder with a made-up passphrase. No real game file is read.
    const profile = join(scratch, 'LIVE', 'USER', 'Client', '0', 'Profiles', 'default');
    mkdirSync(profile, { recursive: true });
    const write = (passphrase: string): void =>
      writeFileSync(join(profile, 'attributes.xml'), `<Attributes Version="1">\n <Attr name="GameTelemetryPassphrase" value="${passphrase}"/>\n</Attributes>\n`);
    write('made-up-profile-passphrase');

    const own = new Forwarder();
    await own.up();
    await count();
    own.pointTo(await blackbox.startFakeGame({ ...steady(CRUISE), passphrase: 'made-up-profile-passphrase' }));
    const port = await freePort();
    const real = await Program.serving([
      '--game-port', String(own.port), '--game-folder', join(scratch, 'LIVE'), '--host', '127.0.0.1', '--port', String(port), '--state-file', join(scratch, 'real.json'),
    ]);
    try {
      assert.match(real.said, /It reads the game's telemetry on this PC, at 127\.0\.0\.1:\d+\./);
      assert.match(real.said, /Passphrase: read from the game's own profile file \(LIVE\)\./);
      const device = await chrome.open(`http://127.0.0.1:${port}/#${real.code}`, UPRIGHT);
      await device.sees('765', 15_000);

      // The player clicks Regenerate: the game refuses the old passphrase.
      await blackbox.call('telemetry_mock_reconfigure', { passphrase: 'made-up-regenerated-passphrase' });
      const refused = await device.sees('The game refused the passphrase');
      assert.match(refused, /it picks up the new one by itself/);
      await picture(device, '18-passphrase-refused-real-game.png');
      // The game saves the new passphrase in its profile; the program finds it there.
      write('made-up-regenerated-passphrase');
      await device.sees('765', 15_000);
      assert.match(real.said, /A new passphrase was read from the game's profile file\./);

      // The player clicks Regenerate twice: the first new passphrase the file yields is
      // refused too. The program goes on watching the file for the next one.
      await blackbox.call('telemetry_mock_reconfigure', { passphrase: 'made-up-last-passphrase' });
      await device.sees('The game refused the passphrase');
      write('made-up-stale-passphrase');
      await until('the stale passphrase to be refused', () => real.said.split('The game refused the passphrase').length - 1 >= 3, 15_000);
      write('made-up-last-passphrase');
      await device.sees('765', 15_000);

      await own.down();
      const gone = await device.sees(/The game is not running, or its telemetry is off[\s\S]*Trying again in \d+ s\./, 15_000);
      assert.match(gone, /Start the game\. Then open Options > Comms, FOIP, VR & Head Tracking and set Game Telemetry to Yes\./);
      await picture(device, '19-game-not-running-real-game.png');
      await device.close();
      for (const secret of ['made-up-profile-passphrase', 'made-up-regenerated-passphrase', 'made-up-stale-passphrase', 'made-up-last-passphrase']) {
        assert.ok(!real.said.includes(secret), 'the program never prints the passphrase');
      }
    } finally {
      await real.stop();
      await own.down();
    }
  });

  test('with the real game\'s settings and no profile, the passphrase comes from the environment variable', async () => {
    const own = new Forwarder();
    await own.up();
    await count();
    own.pointTo(await blackbox.startFakeGame({ ...steady(CRUISE), passphrase: 'made-up-environment-passphrase' }));
    const port = await freePort();
    const empty = join(scratch, 'EMPTY');
    mkdirSync(empty, { recursive: true });
    const real = await Program.serving(
      ['--game-port', String(own.port), '--game-folder', empty, '--host', '127.0.0.1', '--port', String(port), '--state-file', join(scratch, 'env.json')],
      { SC_BLACKBOX_TELEMETRY_PASSPHRASE: 'made-up-environment-passphrase' },
    );
    try {
      await until('the connection', () => /Connected to the game\./.test(real.said), 10_000);
      assert.match(real.said, /Passphrase: not in the game's files: the game's folder has no profile file yet\./);
      assert.match(real.said, /Passphrase: taken from SC_BLACKBOX_TELEMETRY_PASSPHRASE\./);
      assert.ok(!real.said.includes('made-up-environment-passphrase'));
    } finally {
      await real.stop();
      await own.down();
    }
  });

  test('with the fake game it never reads the real passphrase from the environment variable', async () => {
    // The fake game wants exactly what the variable holds. A program that read the variable would get in.
    const own = new Forwarder();
    await own.up();
    await count();
    own.pointTo(await blackbox.startFakeGame({ ...steady(CRUISE), passphrase: 'made-up-environment-passphrase' }));
    const other = await Program.serving(
      ['--mock', own.address, '--host', '127.0.0.1', '--port', String(await freePort()), '--state-file', join(scratch, 'mock-env.json')],
      { SC_BLACKBOX_TELEMETRY_PASSPHRASE: 'made-up-environment-passphrase' },
    );
    try {
      await until('the refusal', () => /The fake game refused the passphrase/.test(other.said), 10_000);
      assert.doesNotMatch(other.said, /Connected to the fake game/);
    } finally {
      await other.stop();
      await own.down();
    }
  });

  test('nothing was triggered, the passphrase reached no page, and the page had no errors', async () => {
    await count();
    assert.ok(seen.stream_opens > 5, 'the program read the fake games');
    assert.ok(seen.list_actions_calls > 5);
    assert.equal(seen.trigger_calls, 0, 'the dashboard triggers nothing');

    for (const one of Program.started) {
      assert.ok(!one.said.includes(MADE_UP), 'the program never prints the passphrase');
    }
    const cookie = await pairOverHttp(url, await program.takeCode());
    const model = await modelFrom(url, cookie, () => true);
    assert.ok(!JSON.stringify(model).includes(MADE_UP));
    for (const path of ['/', '/app.js', '/app.css', '/manifest.webmanifest', '/session']) {
      assert.ok(!(await ask(url, 'GET', path, { cookie })).body.includes(MADE_UP), path);
    }
    if (phone !== null) {
      // A failed load is what the page sees while the program is stopped. Anything else is a fault.
      assert.deepEqual(phone.problems.filter((problem) => !problem.startsWith('Failed to load resource')), []);
    }
  });
});
