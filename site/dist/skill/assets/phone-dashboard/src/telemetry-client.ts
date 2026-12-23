// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

/**
 * A client for the game's telemetry service, for Node.
 *
 * CIG's SDK is for Rust. Its documents say what a client in another language must do
 * (docs/telemetry-service.md, "Write your own client"), and its Rust client shows how CIG
 * does it. This file does the same things with the two gRPC packages for Node:
 *
 * - it loads CIG's two schema files as they are, with no generated code;
 * - it sends the passphrase with every call;
 * - it gives up a connection attempt and a call after the SDK's time-outs;
 * - after a lost connection it waits and tries again on the SDK's schedule;
 * - after a refused passphrase it stops, until it is given a new one, and then waits one
 *   second before its first call.
 *
 * Every number below names the file and line of the SDK release sc-5.0.4 it was taken from.
 * `crates/...` paths are in https://github.com/cig-oss/starcitizen-sdk at the tag sc-5.0.4.
 *
 * This file only reads telemetry. It has no code that triggers a game action.
 */

import { fileURLToPath } from 'node:url';

import grpc from '@grpc/grpc-js';
import protoLoader from '@grpc/proto-loader';

// ---------------------------------------------------------------------------------------
// The SDK's numbers
// ---------------------------------------------------------------------------------------

/** The SDK release the schema files in `sdk/` were copied from. */
export const SDK_RELEASE = 'sc-5.0.4';

/** Where the game listens unless the player changed the port (docs/telemetry-service.md, `grpc.client.server.port`). */
export const DEFAULT_GAME_ADDRESS = '127.0.0.1:2942';

/** How long to wait for the connection to open. crates/sc-telemetry-client/src/conn.rs:14 (CONNECT_TIMEOUT). */
export const CONNECT_TIMEOUT_MS = 5_000;

/** How long to wait for the answer to a single call. crates/sc-telemetry-client/src/rpc.rs:20 (RPC_TIMEOUT). The stream has no time-out. */
export const RPC_TIMEOUT_MS = 5_000;

/** The largest message accepted from the game. crates/sc-telemetry-client/src/rpc.rs:17 (MAX_MESSAGE_BYTES). */
export const MAX_MESSAGE_BYTES = 1024 * 1024;

/** The longest passphrase, in bytes. crates/sc-telemetry-client/src/auth.rs:17 (PASSPHRASE_MAX). */
export const PASSPHRASE_MAX = 128;

/** The wait before the first try again; each later try doubles it. crates/sc-telemetry-client/src/backoff.rs:12 (BACKOFF_MIN). */
export const BACKOFF_MIN_MS = 1_000;

/** The longest wait before jitter. crates/sc-telemetry-client/src/backoff.rs:15 (BACKOFF_MAX). */
export const BACKOFF_MAX_MS = 30_000;

/** Each wait is made up to this fraction shorter or longer, at random. crates/sc-telemetry-client/src/backoff.rs:18 (BACKOFF_JITTER). */
export const BACKOFF_JITTER = 0.2;

/** The longest wait while the game is starting. crates/sc-telemetry-client/src/backoff.rs:36 (LAUNCH_RETRY_CAP). */
export const LAUNCH_RETRY_CAP_MS = 2_000;

/**
 * The wait before the first call with a new passphrase after the game refused the old one.
 * crates/sc-telemetry-client/src/stream.rs:215 (AUTH_RETRY_GAP); docs/telemetry-service.md,
 * "Passphrase": after a burst of wrong passphrases every call fails for up to one second.
 */
export const AUTH_RETRY_GAP_MS = 1_000;

/**
 * A connection that lasted this long starts the schedule again from the first wait.
 * crates/sc-telemetry-client/src/stream.rs:212 (MIN_SESSION_FOR_BACKOFF_RESET, equal to BACKOFF_MIN).
 */
export const MIN_SESSION_FOR_BACKOFF_RESET_MS = BACKOFF_MIN_MS;

/** The game's own words for a refused passphrase. crates/sc-telemetry-client/src/auth.rs:20 (PASSPHRASE_HINT). */
export const PASSPHRASE_HINT =
  'Wrong or missing passphrase. Copy it from Options > Comms, FOIP, VR & Head Tracking in the game.';

// ---------------------------------------------------------------------------------------
// The schema files
// ---------------------------------------------------------------------------------------

/**
 * The folder that holds CIG's schema files, unchanged, as `sc/game/telemetry/v1/*.proto`.
 * CIG's licence and notice are beside them in `sdk/sc-5.0.4/`.
 */
export const PROTO_ROOT = fileURLToPath(
  new URL('../sdk/sc-5.0.4/crates/sc-telemetry-proto/proto', import.meta.url),
);

/**
 * How a frame becomes a JavaScript object. These options decide how "absent" looks, which
 * matters in telemetry: absent means "no data" and is never the same as zero.
 *
 * - `keepCase`: the schema's own field names (`hydrogen_fuel`, not `hydrogenFuel`).
 * - `enums: String`: the schema's own enum names (`QUANTUM_TRAVEL_STATE_IDLE`).
 * - `longs: String`: 64-bit numbers as text, because a JavaScript number cannot hold them all.
 * - `defaults: true`: a plain number or flag inside a part that is present has its value,
 *   also when that value is 0 or false.
 * - `oneofs: true`: a field the schema marks `optional` is left out when the game did not
 *   send it. So `altitude === undefined` away from a planet, and `speed === 0` on the pad.
 *
 * A whole part that is absent (no `vehicle` while on foot) is `null` or `undefined`.
 * Test for both with `== null`.
 */
const LOAD_OPTIONS: protoLoader.Options = {
  includeDirs: [PROTO_ROOT],
  keepCase: true,
  enums: String,
  longs: String,
  defaults: true,
  oneofs: true,
};

// ---------------------------------------------------------------------------------------
// The parts of a frame that the examples read
// ---------------------------------------------------------------------------------------
//
// These types are written by hand and cover only what the examples read. Every name is the
// schema's own (types.proto and api.proto). A field marked `?` here is `optional` in the
// schema or sits in a part that can be absent.

export type Gauge = { current: number; max: number };
export type LocationName = { id: string; display_name: string };

export type VehicleFlightInstruments = {
  /** Metres per second. The game's own HUD shows km/h. */
  speed: number;
  /** 0 to 1. */
  hydrogen_fuel: number;
  /** 0 to 1. Absent when the vehicle has no quantum fuel. */
  quantum_fuel?: number;
  /** Metres above sea level. Absent away from a planet. */
  altitude?: number;
};

export type VehicleQuantumTravel = {
  state: string;
  spool_ratio: number;
  calibration_ratio: number;
  destination?: LocationName;
  eta_seconds?: number;
  remaining_distance_m?: number;
};

export type VehicleState = {
  name: string;
  class_name: string;
  annunciators?: Record<string, string>;
  flight?: {
    state?: { is_landed: boolean; gear?: string } | null;
    instruments?: VehicleFlightInstruments | null;
  };
  power?: Record<string, boolean>;
  shields?: { level: number; faces: number[] };
  /** 0 to 1. Absent when the game has no health source for the vehicle. */
  health?: number;
  master_mode?: { mode: string; spooled: boolean };
  quantum_travel?: VehicleQuantumTravel;
};

export type ContractDetails = {
  contract_id: string;
  title: string;
  giver_name: string;
  current_objective?: { text: string };
  objectives_completed: number;
  objectives_total: number;
  ends_at_unix_ms?: string;
};

export type ActorState = {
  locomotion: string;
  player_name: string;
  location?: {
    hierarchy: LocationName[];
    jurisdiction?: LocationName;
    armistice_zone: boolean;
  };
  tracked_contract?: { revision: number; details?: ContractDetails };
};

/** One telemetry frame (`TelemetryStreamResponse`). */
export type Frame = {
  header?: { sequence: string; game_time_unix_ms: string } | null;
  game?: { state: string; menu_open: boolean; game_mode: string } | null;
  vehicle?: { state?: VehicleState | null } | null;
  actor?: { vitals?: { health?: Gauge | null } | null; state?: ActorState | null } | null;
  events?: { events: { type: string }[] } | null;
};

/** One entry of `ListTriggerableActionsResponse.actions`. */
export type TriggerableAction = { action_name: string; category: string; holdable: boolean };

// ---------------------------------------------------------------------------------------
// The passphrase and the address
// ---------------------------------------------------------------------------------------

export type PassphraseCheck =
  | { ok: true; passphrase: string | null }
  | { ok: false; error: 'too_long' | 'not_printable_ascii'; message: string };

/**
 * Checks text a player pasted, with the rules of the SDK's `Passphrase::parse`
 * (crates/sc-telemetry-client/src/auth.rs:46-58): the text is trimmed; empty text is no
 * passphrase; only printable ASCII (0x20 to 0x7E); at most PASSPHRASE_MAX bytes.
 */
export function parsePassphrase(pasted: string): PassphraseCheck {
  const trimmed = pasted.trim();
  if (trimmed === '') {
    return { ok: true, passphrase: null };
  }
  for (let index = 0; index < trimmed.length; index += 1) {
    const code = trimmed.charCodeAt(index);
    if (code < 0x20 || code > 0x7e) {
      return {
        ok: false,
        error: 'not_printable_ascii',
        message: 'the passphrase may hold only printable ASCII characters',
      };
    }
  }
  if (trimmed.length > PASSPHRASE_MAX) {
    return {
      ok: false,
      error: 'too_long',
      message: `the passphrase is longer than ${PASSPHRASE_MAX} characters`,
    };
  }
  return { ok: true, passphrase: trimmed };
}

export type AddressCheck = { ok: true; address: string } | { ok: false; message: string };

/**
 * Accepts `host:port`, with or without `http://` in front. Refuses `https://`: the telemetry
 * service does not encrypt the connection (docs/telemetry-service.md, the warning under
 * "Options and console variables").
 */
export function parseAddress(text: string): AddressCheck {
  let rest = text.trim();
  if (/^https:\/\//i.test(rest)) {
    return {
      ok: false,
      message: 'the telemetry service does not encrypt the connection, so an https:// address cannot work',
    };
  }
  rest = rest.replace(/^http:\/\//i, '').replace(/\/$/, '');
  const match = /^(\[[0-9a-fA-F:]+\]|[A-Za-z0-9.-]+):(\d{1,5})$/.exec(rest);
  if (match === null) {
    return { ok: false, message: `"${text}" is not host:port, for example ${DEFAULT_GAME_ADDRESS}` };
  }
  const port = Number(match[2]);
  if (port < 1 || port > 65_535) {
    return { ok: false, message: `port ${match[2]} is not between 1 and 65535` };
  }
  return { ok: true, address: `${match[1]}:${port}` };
}

/** The game's own port, the one in DEFAULT_GAME_ADDRESS. */
export const GAME_PORT = 2942;

/** The names of this computer that a fake game's address may have. */
const THIS_COMPUTER = ['127.0.0.1', 'localhost', '[::1]'];

export type FakeGameAddressCheck =
  | { ok: true; address: string }
  | { ok: false; reason: 'not_an_address' | 'not_this_computer' | 'game_port'; message: string };

/**
 * Checks the address given to an app's switch for the fake game, such as `--mock HOST:PORT`.
 *
 * The fake game of sc-blackbox-mcp runs on this computer, at 127.0.0.1 and a port the
 * system picks, and prints that address when it starts. So this takes only an address on
 * this computer, and never the game's own port. In that mode an app sends the made-up
 * passphrase from its command line and calls every value made up: pointed at the real
 * game, it would do both with the real game.
 */
export function parseFakeGameAddress(text: string): FakeGameAddressCheck {
  const parsed = parseAddress(text);
  if (!parsed.ok) {
    return { ok: false, reason: 'not_an_address', message: parsed.message };
  }
  const colon = parsed.address.lastIndexOf(':');
  const host = parsed.address.slice(0, colon).toLowerCase();
  const port = Number(parsed.address.slice(colon + 1));
  if (!THIS_COMPUTER.includes(host)) {
    return {
      ok: false,
      reason: 'not_this_computer',
      message: `${parsed.address} is not this computer. The fake game runs on this computer: give the address it printed, such as 127.0.0.1:54638`,
    };
  }
  if (port === GAME_PORT) {
    return {
      ok: false,
      reason: 'game_port',
      message: `${GAME_PORT} is the game's own port. --mock is only for the fake game, so that a passphrase from the command line never reaches the real game`,
    };
  }
  return { ok: true, address: `${host}:${port}` };
}

// ---------------------------------------------------------------------------------------
// The schedule for trying again
// ---------------------------------------------------------------------------------------

/**
 * The wait before try number `attempt` (0 is the first), without jitter: BACKOFF_MIN doubled
 * `attempt` times, at most BACKOFF_MAX. 1 s, 2 s, 4 s, 8 s, 16 s, 30 s, 30 s, ...
 * crates/sc-telemetry-client/src/backoff.rs:22-27 (backoff_base).
 */
export function backoffBase(attempt: number): number {
  const doublings = Math.min(Math.max(0, Math.floor(attempt)), 30);
  return Math.min(BACKOFF_MIN_MS * 2 ** doublings, BACKOFF_MAX_MS);
}

/**
 * `backoffBase` made up to BACKOFF_JITTER shorter or longer. `unit` is a number from 0 to 1:
 * 0 gives the shortest wait, 1 the longest.
 * crates/sc-telemetry-client/src/backoff.rs:31-33 and 48-51 (backoff_delay, apply_jitter).
 */
export function backoffDelay(attempt: number, unit: number = Math.random()): number {
  const clamped = Math.min(Math.max(unit, 0), 1);
  const scale = 1 - BACKOFF_JITTER + 2 * BACKOFF_JITTER * clamped;
  return Math.round(backoffBase(attempt) * scale);
}

/**
 * `backoffDelay`, but at most LAUNCH_RETRY_CAP while `now` is before `fastUntil`. Use
 * `fastUntil` while the game is starting. Both times are milliseconds since the Unix epoch.
 * crates/sc-telemetry-client/src/backoff.rs:39-45 (retry_delay).
 */
export function retryDelay(
  attempt: number,
  now: number,
  fastUntil: number | null,
  unit: number = Math.random(),
): number {
  const delay = backoffDelay(attempt, unit);
  return fastUntil !== null && now < fastUntil ? Math.min(delay, LAUNCH_RETRY_CAP_MS) : delay;
}

// ---------------------------------------------------------------------------------------
// The tracked contract
// ---------------------------------------------------------------------------------------

/**
 * The contract the player tracks. The game sends its details once per revision; the frames
 * after that carry only the revision (docs/telemetry-service.md, "Telemetry frames": "Keep
 * the last value that you received").
 */
export type TrackedContract = {
  /** The newest revision seen. Never 0. */
  revision: number;
  /** The newest details received, or `null` until the first arrive. */
  details: ContractDetails | null;
  /** The revision `details` belongs to. When it differs from `revision`, newer details are on their way. */
  detailsRevision: number;
};

/**
 * Folds the tracked contract of one frame into the one kept, and returns what is kept now.
 * A frame without a tracked contract, or with revision 0, gives `null`.
 * The rules are those of the SDK's `ContractLatch::absorb`
 * (crates/sc-telemetry-client/src/contract.rs:46-88).
 */
export function absorbContract(kept: TrackedContract | null, frame: Frame): TrackedContract | null {
  const tracked = frame.actor?.state?.tracked_contract;
  if (tracked == null || tracked.revision === 0) {
    return null;
  }
  const { revision, details } = tracked;
  if (details != null) {
    const same =
      kept !== null &&
      kept.revision === revision &&
      kept.detailsRevision === revision &&
      JSON.stringify(kept.details) === JSON.stringify(details);
    return same ? kept : { revision, details, detailsRevision: revision };
  }
  if (kept !== null) {
    return kept.revision === revision ? kept : { ...kept, revision };
  }
  return { revision, details: null, detailsRevision: 0 };
}

// ---------------------------------------------------------------------------------------
// The status
// ---------------------------------------------------------------------------------------

/** Why the last connection ended, when it did not end by itself. */
export type ClientError =
  /** Nothing answered at the address within CONNECT_TIMEOUT: the game is not running, or its telemetry is off. */
  | { kind: 'connect'; message: string }
  /** A call failed with a gRPC status other than UNAUTHENTICATED. `code` is its name, for example `UNAVAILABLE`. */
  | { kind: 'rpc'; code: string; message: string }
  /** A frame could not be decoded. The stream is dropped and opened again. */
  | { kind: 'malformed_frame'; message: string };

/**
 * The state of the connection. The four states are those of the SDK's `ConnectionStatus`
 * that the SDK sets (crates/sc-telemetry-client/src/stream.rs:24-39).
 */
export type ConnectionStatus =
  /**
   * Nothing is connected. `lastError` is `null` before the first try and after the game
   * ended the stream normally. `retryAt` is when the next try starts (milliseconds since
   * the Unix epoch), or `null` when the client is stopped.
   */
  | { state: 'disconnected'; lastError: ClientError | null; retryAt: number | null }
  /** Dialling, or waiting for the list of actions. */
  | { state: 'connecting' }
  /**
   * The connection is open and the list of actions arrived. Frames can come now. It does
   * not mean that a frame came: a game in its main menu may send none, so never wait for
   * a frame before showing "connected" (crates/sc-telemetry-client/src/conn.rs:23).
   */
  | { state: 'connected' }
  /**
   * The game refused the passphrase. The client makes no further call: trying the same
   * passphrase again can only fail again. Give it a new one with `setPassphrase`.
   */
  | { state: 'unauthenticated' };

export type Handlers = {
  onStatus?: (status: ConnectionStatus) => void;
  /** Called for every frame, in order. Events ride in exactly one frame, so read them here. */
  onFrame?: (frame: Frame) => void;
  onActions?: (actions: TriggerableAction[]) => void;
  /** Called when the tracked contract changes; `null` when no contract is tracked. */
  onContract?: (contract: TrackedContract | null) => void;
};

export type ClientOptions = {
  /** `host:port`, for example DEFAULT_GAME_ADDRESS. */
  address: string;
  /** The passphrase, or `null` to send none (the game then refuses every call). */
  passphrase: string | null;
  handlers?: Handlers;
  /** Until this time (milliseconds since the Unix epoch), failed tries are at most LAUNCH_RETRY_CAP apart. */
  fastUntil?: number | null;
};

// ---------------------------------------------------------------------------------------
// The client
// ---------------------------------------------------------------------------------------

type Outcome = 'ended' | 'unauthenticated' | 'stopped' | ClientError;

interface ServiceClient extends grpc.Client {
  ListTriggerableActions(
    request: Record<string, never>,
    metadata: grpc.Metadata,
    options: grpc.CallOptions,
    callback: (error: grpc.ServiceError | null, response?: { actions: TriggerableAction[] }) => void,
  ): grpc.ClientUnaryCall;
  TelemetryStream(request: Record<string, never>, metadata: grpc.Metadata): grpc.ClientReadableStream<Frame>;
}

type ServiceConstructor = new (
  address: string,
  credentials: grpc.ChannelCredentials,
  options: grpc.ClientOptions,
) => ServiceClient;

let loadedService: ServiceConstructor | null = null;

/** Loads CIG's schema files once and returns the client class for `GameTelemetryService`. */
function service(): ServiceConstructor {
  if (loadedService === null) {
    const definition = protoLoader.loadSync('sc/game/telemetry/v1/api.proto', LOAD_OPTIONS);
    const loaded = grpc.loadPackageDefinition(definition) as unknown as {
      sc: { game: { telemetry: { v1: { GameTelemetryService: ServiceConstructor } } } };
    };
    loadedService = loaded.sc.game.telemetry.v1.GameTelemetryService;
  }
  return loadedService;
}

/**
 * Connects, fetches the list of actions, streams frames, and tries again after a failure.
 * It keeps the last value of everything, as the SDK's client does:
 * `status`, `frame`, `actions` and `contract`.
 */
export class TelemetryClient {
  status: ConnectionStatus = { state: 'disconnected', lastError: null, retryAt: null };
  /** The newest frame, or `null` while there is no connection. */
  frame: Frame | null = null;
  /** The actions the game allows, or `null` while there is no connection. */
  actions: TriggerableAction[] | null = null;
  /** The tracked contract, with its details kept between the frames that carry only the revision. */
  contract: TrackedContract | null = null;

  readonly address: string;
  private passphrase: string | null;
  private readonly handlers: Handlers;
  private readonly fastUntil: number | null;
  /** Each `start` gets a new number; a loop that sees another number than its own stops. */
  private generation = 0;
  private running = false;
  private current: { client: ServiceClient; stream: grpc.ClientReadableStream<Frame> | null } | null = null;
  private sleeping: { skippable: boolean; finish: (how: 'skipped' | 'cancelled') => void } | null = null;

  constructor(options: ClientOptions) {
    this.address = options.address;
    this.passphrase = options.passphrase;
    this.handlers = options.handlers ?? {};
    this.fastUntil = options.fastUntil ?? null;
  }

  /** Starts connecting. Does nothing when already started. */
  start(): void {
    if (this.running) {
      return;
    }
    this.running = true;
    this.generation += 1;
    void this.run(this.generation, false);
  }

  /** Closes the connection and stops trying. */
  stop(): void {
    this.running = false;
    this.generation += 1;
    this.endSession();
    this.sleeping?.finish('cancelled');
    this.setStatus({ state: 'disconnected', lastError: null, retryAt: null });
  }

  /**
   * Skips the current wait and tries now. It does nothing after a refused passphrase: only
   * a new passphrase helps then.
   */
  reconnectNow(): void {
    if (this.sleeping?.skippable) {
      this.sleeping.finish('skipped');
    }
  }

  /**
   * Starts again with another passphrase. When the game refused the last one, the first
   * call waits AUTH_RETRY_GAP, so that it does not run into the game's one-second block
   * after wrong passphrases.
   */
  setPassphrase(passphrase: string | null): void {
    const afterRejection = this.status.state === 'unauthenticated';
    this.passphrase = passphrase;
    this.generation += 1;
    this.endSession();
    this.sleeping?.finish('cancelled');
    this.running = true;
    void this.run(this.generation, afterRejection);
  }

  private async run(generation: number, afterRejection: boolean): Promise<void> {
    let attempt = 0;
    if (afterRejection) {
      this.setStatus({ state: 'connecting' });
      await this.sleep(AUTH_RETRY_GAP_MS, false);
    }
    while (this.generation === generation) {
      this.setStatus({ state: 'connecting' });
      const session = { connectedAt: null as number | null };
      const outcome = await this.session(generation, session);
      if (this.generation !== generation || outcome === 'stopped') {
        return;
      }
      this.forgetSessionData();
      if (outcome === 'unauthenticated') {
        // No further call: the same passphrase can only be refused again.
        this.setStatus({ state: 'unauthenticated' });
        return;
      }
      if (session.connectedAt !== null && Date.now() - session.connectedAt >= MIN_SESSION_FOR_BACKOFF_RESET_MS) {
        attempt = 0;
      }
      const delay = retryDelay(attempt, Date.now(), this.fastUntil);
      attempt += 1;
      this.setStatus({
        state: 'disconnected',
        lastError: outcome === 'ended' ? null : outcome,
        retryAt: Date.now() + delay,
      });
      if ((await this.sleep(delay, true)) === 'skipped') {
        attempt = 0; // reconnectNow() was called
      }
    }
  }

  /** One connection from dial to its end. */
  private async session(generation: number, session: { connectedAt: number | null }): Promise<Outcome> {
    const Service = service();
    const client = new Service(this.address, grpc.credentials.createInsecure(), {
      'grpc.max_receive_message_length': MAX_MESSAGE_BYTES,
      // One try is one call. When to try again is decided here, by the SDK's schedule.
      'grpc.enable_retries': 0,
      // The game is on this PC. A proxy that the environment names (http_proxy and its
      // like) could not reach it, and would be sent the passphrase.
      'grpc.enable_http_proxy': 0,
    });
    this.current = { client, stream: null };

    // "Every call must send the passphrase in this gRPC metadata entry:
    //  authorization: Bearer <passphrase>" (docs/telemetry-service.md, "Passphrase").
    // "Bearer " is case-sensitive. With no passphrase, no entry is sent.
    const metadata = new grpc.Metadata();
    if (this.passphrase !== null) {
      metadata.set('authorization', `Bearer ${this.passphrase}`);
    }

    try {
      await connect(client, CONNECT_TIMEOUT_MS, this.address);
      if (this.generation !== generation) {
        return 'stopped';
      }
      const actions = await listActions(client, metadata);
      if (this.generation !== generation) {
        return 'stopped';
      }
      // The list first, then the status, so that whoever reacts to "connected" finds it.
      this.actions = actions;
      this.handlers.onActions?.(actions);
      session.connectedAt = Date.now();
      this.setStatus({ state: 'connected' });
      return await this.pump(client, metadata);
    } catch (error) {
      return outcomeOf(error);
    } finally {
      if (this.current?.client === client) {
        this.current = null;
      }
      client.close();
    }
  }

  /** Reads the stream until it ends. The stream has no time-out. */
  private pump(client: ServiceClient, metadata: grpc.Metadata): Promise<Outcome> {
    return new Promise((resolve) => {
      const stream = client.TelemetryStream({}, metadata);
      if (this.current !== null) {
        this.current.stream = stream;
      }
      let done = false;
      const finish = (outcome: Outcome): void => {
        if (!done) {
          done = true;
          resolve(outcome);
        }
      };
      stream.on('data', (frame: Frame) => {
        this.frame = frame;
        const contract = absorbContract(this.contract, frame);
        if (contract !== this.contract) {
          this.contract = contract;
          this.handlers.onContract?.(contract);
        }
        this.handlers.onFrame?.(frame);
      });
      stream.on('error', (error: grpc.ServiceError) => finish(outcomeOf(error)));
      stream.on('status', (status: grpc.StatusObject) => {
        finish(status.code === grpc.status.OK ? 'ended' : outcomeOf(status));
      });
      stream.on('end', () => finish('ended'));
    });
  }

  private endSession(): void {
    this.current?.stream?.cancel();
    this.current?.client.close();
    this.current = null;
    this.forgetSessionData();
  }

  /** Without a connection there is no frame, no list of actions and no contract. */
  private forgetSessionData(): void {
    this.frame = null;
    this.actions = null;
    if (this.contract !== null) {
      this.contract = null;
      this.handlers.onContract?.(null);
    }
  }

  private setStatus(status: ConnectionStatus): void {
    this.status = status;
    this.handlers.onStatus?.(status);
  }

  /**
   * Waits. `reconnectNow` ends a skippable wait early; `stop` and `setPassphrase` end any wait.
   */
  private sleep(ms: number, skippable: boolean): Promise<'elapsed' | 'skipped' | 'cancelled'> {
    return new Promise((resolve) => {
      const timer = setTimeout(() => {
        this.sleeping = null;
        resolve('elapsed');
      }, ms);
      this.sleeping = {
        skippable,
        finish: (how) => {
          clearTimeout(timer);
          this.sleeping = null;
          resolve(how);
        },
      };
    });
  }
}

/**
 * Waits until the connection is open. Fails at once when the address refuses the
 * connection, and after `timeoutMs` when nothing answers at all.
 */
function connect(client: ServiceClient, timeoutMs: number, address: string): Promise<void> {
  const channel = client.getChannel();
  const deadline = Date.now() + timeoutMs;
  const failed = (why: string): ClientError => ({
    kind: 'connect',
    message: `could not reach the game at ${address}: ${why}`,
  });
  return new Promise((resolve, reject) => {
    const check = (): void => {
      const state = channel.getConnectivityState(true);
      if (state === grpc.connectivityState.READY) {
        resolve();
      } else if (state === grpc.connectivityState.TRANSIENT_FAILURE || state === grpc.connectivityState.SHUTDOWN) {
        reject(failed('nothing answers there'));
      } else {
        channel.watchConnectivityState(state, deadline, (error) => {
          if (error) {
            reject(failed(`no connection within ${timeoutMs / 1000} s`));
          } else {
            check();
          }
        });
      }
    };
    check();
  });
}

/** `ListTriggerableActions`, given up after RPC_TIMEOUT with the status DEADLINE_EXCEEDED. */
function listActions(client: ServiceClient, metadata: grpc.Metadata): Promise<TriggerableAction[]> {
  return new Promise((resolve, reject) => {
    client.ListTriggerableActions({}, metadata, { deadline: Date.now() + RPC_TIMEOUT_MS }, (error, response) => {
      if (error) {
        reject(error);
      } else {
        resolve(response?.actions ?? []);
      }
    });
  });
}

/** Turns what a call failed with into the outcome of the connection. */
function outcomeOf(error: unknown): Outcome {
  if (isClientError(error)) {
    return error;
  }
  const status = error as Partial<grpc.StatusObject> & { message?: string };
  const code = typeof status.code === 'number' ? status.code : grpc.status.UNKNOWN;
  const message = status.details || status.message || 'no details';
  if (code === grpc.status.UNAUTHENTICATED) {
    return 'unauthenticated';
  }
  if (code === grpc.status.INTERNAL && message.startsWith('Response message parsing error')) {
    return { kind: 'malformed_frame', message };
  }
  return { kind: 'rpc', code: grpc.status[code] ?? String(code), message };
}

function isClientError(value: unknown): value is ClientError {
  const kind = (value as { kind?: unknown } | null)?.kind;
  return kind === 'connect' || kind === 'rpc' || kind === 'malformed_frame';
}
