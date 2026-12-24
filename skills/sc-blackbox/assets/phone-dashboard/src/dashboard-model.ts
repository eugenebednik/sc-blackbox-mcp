// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

/**
 * Turns the state of the connection and the newest frame into what the page shows.
 *
 * The page gets this small object and nothing else: not the frame, not the passphrase.
 * Every text of a value is made here, by the display rules of the SDK's field catalog, and
 * is kept under the catalog's id for that value (`speed`, `h2_fuel`, `qt_state`, ...). The
 * tests compare each of them with what the SDK's own formatter shows for the same frame.
 *
 * A value the game did not send has no entry. The page shows "—" for it, never zero.
 *
 * Three readings mean something else than their name says, as a real game showed (the guide
 * `real-game` of sc-blackbox-mcp). Here the page does not follow the catalog:
 *
 * - `speed` keeps an old value during quantum travel. {@link QuantumSpeed} measures it instead.
 * - `hydrogen_fuel` is 0 while the engines are off. That is no empty tank: no value, no warning.
 * - The thrusters' warning light is lit during a normal quantum travel: it is left out there.
 */

import {
  NO_NAME,
  altitude,
  distance,
  duration,
  enumWord,
  lowLevel,
  nameWord,
  percent,
  speed,
  speedCompact,
} from './format.ts';
import type { ClientError, ConnectionStatus, Frame } from './telemetry-client.ts';

/** Frames that stopped changing for this long are shown as old. The same 5 s as in CIG's Stream Deck plugin (stale.rs:13, STALE_AFTER). */
export const STALE_AFTER_MS = 5_000;

/** Where the passphrase in use came from. Never the passphrase itself. */
export type PassphraseSource = 'game_profile' | 'environment' | 'typed' | 'fake_game';

export type NoticeKind =
  | 'connecting'
  | 'game_not_running'
  | 'connection_lost'
  | 'passphrase_refused'
  | 'waiting_for_data'
  | 'main_menu'
  | 'loading'
  | 'not_in_a_vehicle'
  | 'old_data';

/** A plain message for the person: what is going on, and what to do. */
export type Notice = {
  kind: NoticeKind;
  headline: string;
  detail: string;
  /** What the person should do, or an empty text when there is nothing to do. */
  next: string;
  /** When the program tries again (milliseconds since the Unix epoch), if it will. */
  retryAt: number | null;
};

export type Model = {
  /** `instruments`: the ship's values are shown. `notice`: only the notice is shown. */
  view: 'instruments' | 'notice';
  notice: Notice | null;
  /** Texts by catalog id. No entry means no data. */
  fields: Record<string, string>;
  /** The compact text of a value, for the large number. */
  compact: Record<string, string>;
  /** Fractions from 0 to 1 by catalog id, for bars. */
  ratios: Record<string, number>;
  /** Readings at or below one of the catalog's limits, by catalog id. */
  levels: Record<string, 'warning' | 'danger'>;
  /** On-or-off values by catalog id. */
  on: Record<string, boolean>;
};

export type ModelInput = {
  status: ConnectionStatus;
  frame: Frame | null;
  /** The speed that {@link QuantumSpeed} measured, in metres per second. Null when there is none yet. */
  quantumSpeed: number | null;
  /** How long the frames have not changed while the game is in play, in milliseconds. */
  unchangedForMs: number;
  /** Whether the last connection had reached "connected" before it ended. */
  wasConnected: boolean;
  target: 'game' | 'fake_game';
  address: string;
  passphraseSource: PassphraseSource;
  /** Whether the program can ask for a new passphrase in its own terminal. */
  canAsk: boolean;
};

/** The speed is measured over about this much of the game's time. */
const MEASURED_OVER_MS = 1_000;
/** Less than this gives no speed yet: the first number would jump about. */
const MEASURED_AT_LEAST_MS = 500;

/**
 * The ship's speed during quantum travel. The game's `speed` keeps the last value from before
 * the travel, so this measures how fast the distance left falls. Give it every frame.
 */
export class QuantumSpeed {
  #samples: { at: number; left: number }[] = [];

  add(frame: Frame): void {
    const travel = frame.vehicle?.state?.quantum_travel;
    const at = Number(frame.header?.game_time_unix_ms ?? Number.NaN);
    const left = travel?.remaining_distance_m;
    if (travel?.state !== 'QUANTUM_TRAVEL_STATE_TRAVELING' || left == null || !Number.isFinite(at)) {
      this.#samples = [];
      return;
    }
    const last = this.#samples.at(-1);
    if (last !== undefined && at === last.at) {
      return; // the same frame again
    }
    if (last !== undefined && (at < last.at || left > last.left)) {
      this.#samples = []; // another travel, or the game was started again
    }
    this.#samples.push({ at, left });
    // The first sample stays as long as the second is not old enough to take its place.
    while (this.#samples.length > 2 && at - (this.#samples[1]?.at ?? at) >= MEASURED_OVER_MS) {
      this.#samples.shift();
    }
  }

  /** In metres per second, or null while there is too little to measure. */
  get value(): number | null {
    const first = this.#samples[0];
    const last = this.#samples.at(-1);
    if (first === undefined || last === undefined || last.at - first.at < MEASURED_AT_LEAST_MS) {
      return null;
    }
    return ((first.left - last.left) / (last.at - first.at)) * 1_000;
  }
}

const WHERE_IN_OPTIONS = 'Options > Comms, FOIP, VR & Head Tracking';

/** The catalog's limits for the two fuels, in percent (fields.toml: `low = { warning = 50, danger = 20 }`). */
const FUEL_LIMITS = { warning: 50, danger: 20 };

/** The ten warning lights, in the order of the schema (VehicleAnnunciator). */
export const ANNUNCIATORS = ['pwr', 'wpn', 'thr', 'shld', 'cool', 'qdrv', 'radr', 'prox', 'hit', 'misl'] as const;

/** The nine power groups: the schema's field name and the catalog's id (VehiclePowerState). */
export const POWER_GROUPS: readonly (readonly [string, string])[] = [
  ['powerplants', 'pwr_plants'],
  ['engines', 'pwr_engines'],
  ['weapons', 'pwr_weapons'],
  ['coolers', 'pwr_coolers'],
  ['life_support', 'pwr_life_support'],
  ['gravity_generators', 'pwr_gravity_gen'],
  ['sensors', 'pwr_sensors'],
  ['shield_generators', 'pwr_shields'],
  ['shield_emitters', 'pwr_shield_emitters'],
];

const SHIELD_FACES = ['shield_front', 'shield_back', 'shield_left', 'shield_right'] as const;

function emptyModel(notice: Notice): Model {
  return { view: 'notice', notice, fields: {}, compact: {}, ratios: {}, levels: {}, on: {} };
}

export function buildModel(input: ModelInput): Model {
  const { status, frame } = input;
  if (status.state !== 'connected') {
    return emptyModel(linkNotice(input));
  }
  if (frame === null) {
    return emptyModel({
      kind: 'waiting_for_data',
      headline: 'Connected. Waiting for data',
      detail: 'The game has sent nothing yet. In its main menu it may send nothing.',
      next: '',
      retryAt: null,
    });
  }

  const model: Model = { view: 'notice', notice: null, fields: {}, compact: {}, ratios: {}, levels: {}, on: {} };
  readPlace(frame, model);

  const gameState = frame.game?.state;
  if (gameState === 'GAME_STATE_FRONT_END') {
    model.notice = {
      kind: 'main_menu',
      headline: 'The game is in its main menu',
      detail: '',
      next: 'The instruments show once you are in the game.',
      retryAt: null,
    };
    return model;
  }
  if (gameState === 'GAME_STATE_LOADING') {
    model.notice = { kind: 'loading', headline: 'The game is loading', detail: '', next: '', retryAt: null };
    return model;
  }

  const vehicle = frame.vehicle?.state;
  if (vehicle == null) {
    model.notice = {
      kind: 'not_in_a_vehicle',
      headline: 'You are not in a vehicle',
      detail: '',
      next: 'The instruments show when you take a seat in one.',
      retryAt: null,
    };
    return model;
  }

  model.view = 'instruments';
  readVehicle(vehicle, model, input.quantumSpeed);
  if (input.unchangedForMs >= STALE_AFTER_MS) {
    model.notice = {
      kind: 'old_data',
      headline: `No new data for ${Math.floor(input.unchangedForMs / 1000)} s`,
      detail: 'These are the last values the game sent.',
      next: '',
      retryAt: null,
    };
  }
  return model;
}

/** Whether a still frame is something to tell the person about: only in the game itself, with no menu open. */
export function inPlay(frame: Frame): boolean {
  return frame.game == null || (!frame.game.menu_open && frame.game.state === 'GAME_STATE_IN_GAME');
}

function readPlace(frame: Frame, model: Model): void {
  const location = frame.actor?.state?.location;
  if (location == null) {
    return;
  }
  const local = location.hierarchy.at(-1);
  const system = location.hierarchy[0];
  // The catalog reads an empty name as no data (extract.rs:98-101).
  if (local !== undefined && local.display_name.trim() !== '') {
    model.fields.location = nameWord(local.display_name);
  }
  if (system !== undefined && system.display_name.trim() !== '') {
    model.fields.location_system = nameWord(system.display_name);
  }
  if (location.jurisdiction != null && location.jurisdiction.display_name.trim() !== '') {
    model.fields.jurisdiction = nameWord(location.jurisdiction.display_name);
  }
  model.on.armistice_zone = location.armistice_zone;
  model.fields.armistice_zone = location.armistice_zone ? 'ARMISTICE' : 'OPEN';
}

function readVehicle(
  vehicle: NonNullable<NonNullable<Frame['vehicle']>['state']>,
  model: Model,
  quantumSpeed: number | null,
): void {
  const { fields, compact, ratios, levels, on } = model;
  const ratio = (id: string, value: number | null | undefined): void => {
    if (value != null) {
      fields[id] = percent(value);
      ratios[id] = Math.min(Math.max(value, 0), 1);
    }
  };

  fields.veh_name = nameWord(vehicle.name);
  const travelState = vehicle.quantum_travel?.state;
  const traveling = travelState === 'QUANTUM_TRAVEL_STATE_TRAVELING';

  const instruments = vehicle.flight?.instruments;
  if (instruments != null) {
    const shownSpeed = traveling ? quantumSpeed : instruments.speed;
    if (shownSpeed !== null) {
      fields.speed = speed(shownSpeed);
      compact.speed = speedCompact(shownSpeed);
    }
    // Zero with the engines off is no reading of the tank.
    if (instruments.hydrogen_fuel !== 0 || vehicle.power?.engines !== false) {
      ratio('h2_fuel', instruments.hydrogen_fuel);
    }
    // Absent when the vehicle has no quantum fuel: no entry, so the page shows no data.
    ratio('qt_fuel', instruments.quantum_fuel);
    for (const id of ['h2_fuel', 'qt_fuel']) {
      const shown = ratios[id];
      const level = shown === undefined ? 'ok' : lowLevel(shown * 100, FUEL_LIMITS);
      if (level !== 'ok') {
        levels[id] = level;
      }
    }
    if (instruments.altitude != null) {
      fields.alt = altitude(instruments.altitude);
    }
  }

  const flight = vehicle.flight?.state;
  if (flight != null) {
    on.is_landed = flight.is_landed;
    fields.is_landed = flight.is_landed ? 'LND' : 'AIR';
    if (flight.gear != null) {
      fields.gear = enumWord(flight.gear, 'VEHICLE_COMPONENT_DEPLOYMENT_STATE_');
    }
  }

  ratio('hull', vehicle.health);
  if (vehicle.shields != null) {
    ratio('shields', vehicle.shields.level);
    // One, two or four faces, in the order front, back, left, right.
    vehicle.shields.faces.forEach((level, index) => {
      const id = SHIELD_FACES[index];
      if (id !== undefined) {
        ratio(id, level);
      }
    });
  }

  if (vehicle.master_mode != null) {
    // A ship in a present section with the zero value is in "SMP" (fields.toml, id "master_mode").
    fields.master_mode = enumWord(vehicle.master_mode.mode, 'VEHICLE_MASTER_MODE_', 'SMP');
    on.master_spooled = vehicle.master_mode.spooled;
    fields.master_spooled = vehicle.master_mode.spooled ? 'READY' : 'SPOOLING';
  }

  const quantum = vehicle.quantum_travel;
  if (quantum != null) {
    fields.qt_state = enumWord(quantum.state, 'QUANTUM_TRAVEL_STATE_', NO_NAME);
    ratio('qt_spool', quantum.spool_ratio);
    ratio('qt_calib', quantum.calibration_ratio);
    if (quantum.destination != null) {
      fields.qt_dest = nameWord(quantum.destination.display_name);
    }
    if (quantum.eta_seconds != null) {
      fields.qt_eta = duration(quantum.eta_seconds);
    }
    if (quantum.remaining_distance_m != null) {
      fields.qt_dist = distance(quantum.remaining_distance_m);
    }
  }

  if (vehicle.power != null) {
    let all = true;
    for (const [name, id] of POWER_GROUPS) {
      const isOn = vehicle.power[name] === true;
      on[id] = isOn;
      fields[id] = isOn ? 'ON' : 'OFF';
      all &&= isOn;
    }
    on.pwr_all = all;
    fields.pwr_all = all ? 'ON' : 'OFF';
  }

  if (vehicle.annunciators != null) {
    const underWay = traveling || travelState === 'QUANTUM_TRAVEL_STATE_ALIGNING';
    for (const name of ANNUNCIATORS) {
      const state = vehicle.annunciators[name];
      if (state !== undefined && !(name === 'thr' && underWay)) {
        fields[`ann_${name}`] = enumWord(state, 'ANNUNCIATOR_STATE_');
      }
    }
  }
}

function linkNotice(input: ModelInput): Notice {
  const { status, target, address } = input;
  const fake = target === 'fake_game';

  if (status.state === 'unauthenticated') {
    return {
      kind: 'passphrase_refused',
      headline: fake ? 'The fake game refused the passphrase' : 'The game refused the passphrase',
      detail: 'Nothing is read until the program on your PC has the right passphrase.',
      next: refusedNext(input),
      retryAt: null,
    };
  }

  if (status.state === 'disconnected' && status.retryAt !== null) {
    const error = status.lastError;
    if (error !== null && error.kind === 'connect') {
      return {
        kind: 'game_not_running',
        headline: fake ? 'The fake game is not running' : 'The game is not running, or its telemetry is off',
        detail: `Nothing answers at ${address} on your PC.`,
        next: fake
          ? 'Start the fake game again on your PC, and start the dashboard program with its new address.'
          : `Start the game. Then open ${WHERE_IN_OPTIONS} and set Game Telemetry to Yes.`,
        retryAt: status.retryAt,
      };
    }
    return {
      kind: 'connection_lost',
      headline: fake ? 'Lost the connection to the fake game' : 'Lost the connection to the game',
      detail: lostDetail(error, input.wasConnected, fake ? 'The fake game' : 'The game'),
      next: '',
      retryAt: status.retryAt,
    };
  }

  return {
    kind: 'connecting',
    headline: fake ? 'Connecting to the fake game' : 'Connecting to the game',
    detail: '',
    next: '',
    retryAt: null,
  };
}

function refusedNext(input: ModelInput): string {
  switch (input.passphraseSource) {
    case 'fake_game':
      return 'On your PC, start the dashboard program again with the passphrase you gave the fake game: --passphrase TEXT';
    case 'game_profile':
      return (
        "The program reads the passphrase from the game's own files. If you clicked Regenerate in the game, " +
        'wait a moment: it picks up the new one by itself. If this message stays, look at the program on your PC.'
      );
    case 'environment':
    case 'typed':
      return input.canAsk
        ? 'Look at the dashboard program on your PC: it is asking for the new passphrase.'
        : 'On your PC, stop the dashboard program, set SC_BLACKBOX_TELEMETRY_PASSPHRASE to the new passphrase, and start it again.';
  }
}

/** Why the connection ended, in plain words. `game` is "The game" or "The fake game". */
function lostDetail(error: ClientError | null, wasConnected: boolean, game: string): string {
  if (error === null) {
    return `${game} closed the stream.`;
  }
  if (error.kind === 'malformed_frame') {
    return `${game} sent data this program could not read. It may be newer than the schema files of this program.`;
  }
  if (error.kind === 'rpc') {
    switch (error.code) {
      case 'UNAVAILABLE':
        // docs/telemetry-service.md, "Passphrase": UNAVAILABLE means the game has no passphrase yet.
        return wasConnected
          ? `${game} stopped answering.`
          : `${game} answers, but its telemetry is not ready: it may have no passphrase yet. Open ${WHERE_IN_OPTIONS} and set Game Telemetry to Yes.`;
      case 'RESOURCE_EXHAUSTED':
        // The same document: after a burst of wrong passphrases every call fails for up to one second.
        return `${game} refuses every call for a moment, as it does after wrong passphrases.`;
      case 'DEADLINE_EXCEEDED':
        return `${game} did not answer in time.`;
      default:
        return `${game} ended the call with the status ${error.code}.`;
    }
  }
  return error.message;
}
