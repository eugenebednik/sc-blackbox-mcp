// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

/**
 * A small telemetry client: connects, lists the actions the service allows, and prints a
 * few values from the stream once a second.
 *
 *   node src/main.ts --mock 127.0.0.1:54638 --passphrase test-passphrase
 *   node src/main.ts --game
 *
 * The first form is for the fake game of `sc-blackbox-mcp mock`. The second is for your own
 * game on this computer. See README.md.
 */

import { askHidden, canAsk } from './hidden-input.ts';
import {
  DEFAULT_GAME_ADDRESS,
  SDK_RELEASE,
  TelemetryClient,
  parseFakeGameAddress,
  parsePassphrase,
} from './telemetry-client.ts';
import type { ConnectionStatus, Frame } from './telemetry-client.ts';

/** The environment variable that holds the real game's passphrase, the same one sc-blackbox-mcp reads. */
const PASSPHRASE_ENV = 'SC_BLACKBOX_TELEMETRY_PASSPHRASE';

const WHERE_IN_GAME = 'Options > Comms, FOIP, VR & Head Tracking > Game Telemetry Passphrase';

const USAGE = `A small telemetry client for Node. Unofficial; for Star Citizen.

Against the fake game (start it first with: sc-blackbox-mcp mock --passphrase test-passphrase):
  node src/main.ts --mock HOST:PORT [--passphrase TEXT] [--seconds N]

Against your own game on this computer (Game Telemetry must be set to Yes in the game):
  node src/main.ts --game [--port N] [--seconds N]

  --mock HOST:PORT    The address the fake game printed. It must be on this computer:
                      127.0.0.1, localhost or [::1].
  --passphrase TEXT   The made-up passphrase you gave the fake game. Never the real game's.
  --game              Connect to the game at ${DEFAULT_GAME_ADDRESS}. The passphrase is read from
                      ${PASSPHRASE_ENV}, or asked for with hidden input.
  --port N            With --game: the port, if you changed it in the game.
  --seconds N         How long to run. Default 10. 0 runs until Ctrl-C.
`;

type Arguments = {
  mock: string | null;
  mockPassphrase: string | null;
  game: boolean;
  port: number | null;
  seconds: number;
};

function fail(message: string): never {
  process.stderr.write(`${message}\n`);
  process.exit(2);
}

function parseArguments(argv: string[]): Arguments {
  const parsed: Arguments = { mock: null, mockPassphrase: null, game: false, port: null, seconds: 10 };
  const valueOf = (index: number, name: string): string => {
    const value = argv[index];
    if (value === undefined) {
      fail(`${name} needs a value. Run with --help to see the options.`);
    }
    return value;
  };
  for (let index = 0; index < argv.length; index += 1) {
    const name = argv[index];
    if (name === '--help' || name === '-h') {
      process.stdout.write(USAGE);
      process.exit(0);
    } else if (name === '--mock') {
      parsed.mock = valueOf((index += 1), '--mock');
    } else if (name === '--passphrase') {
      parsed.mockPassphrase = valueOf((index += 1), '--passphrase');
    } else if (name === '--game') {
      parsed.game = true;
    } else if (name === '--port') {
      parsed.port = Number(valueOf((index += 1), '--port'));
    } else if (name === '--seconds') {
      parsed.seconds = Number(valueOf((index += 1), '--seconds'));
    } else {
      fail(`Unknown option ${name}. Run with --help to see the options.`);
    }
  }
  if (parsed.mock === null && !parsed.game) {
    process.stdout.write(USAGE);
    process.exit(2);
  }
  if (parsed.mock !== null && parsed.game) {
    fail('Give --mock or --game, not both.');
  }
  if (parsed.game && parsed.mockPassphrase !== null) {
    fail(
      `--passphrase is only for the fake game. For your own game, set ${PASSPHRASE_ENV} or let this program ask for it.`,
    );
  }
  if (parsed.mock !== null && parsed.port !== null) {
    fail('--port is only for --game. The fake game prints its whole address: give that to --mock.');
  }
  if (parsed.port !== null && !(Number.isInteger(parsed.port) && parsed.port >= 1024 && parsed.port <= 65_535)) {
    fail('--port must be a whole number from 1024 to 65535.');
  }
  if (!(Number.isFinite(parsed.seconds) && parsed.seconds >= 0)) {
    fail('--seconds must be 0 or more.');
  }
  return parsed;
}

/** The real game's passphrase: from the environment, else asked for with hidden input. */
async function gamePassphrase(): Promise<string> {
  let source = `the environment variable ${PASSPHRASE_ENV}`;
  let text = process.env[PASSPHRASE_ENV] ?? '';
  if (text.trim() === '') {
    if (!canAsk()) {
      fail(`No passphrase. Set ${PASSPHRASE_ENV}, or start this program in a terminal so that it can ask.`);
    }
    process.stdout.write(`In the game, open ${WHERE_IN_GAME} and click the button to copy it.\n`);
    source = 'what you pasted';
    try {
      text = await askHidden('Paste the passphrase here (it is not shown) and press Enter: ');
    } catch {
      fail('No passphrase was entered.');
    }
  }
  const checked = parsePassphrase(text);
  if (!checked.ok) {
    fail(`The passphrase from ${source} cannot be used: ${checked.message}.`);
  }
  if (checked.passphrase === null) {
    fail('The passphrase is empty.');
  }
  return checked.passphrase;
}

/** A number with its unit, or "no data" when the game sent none. No data is not zero. */
function show(value: number | null | undefined, digits: number, unit: string): string {
  return value == null ? 'no data' : `${value.toFixed(digits)}${unit}`;
}

function frameLine(frame: Frame): string {
  const vehicle = frame.vehicle?.state;
  const instruments = vehicle?.flight?.instruments;
  const place = frame.actor?.state?.location?.hierarchy.at(-1)?.display_name;
  // In quantum travel a real game keeps sending the last speed from before it, so there is no
  // speed to show. The example phone-dashboard measures it from the distance left.
  const traveling = vehicle?.quantum_travel?.state === 'QUANTUM_TRAVEL_STATE_TRAVELING';
  const parts = [
    `frame ${frame.header?.sequence ?? 'no data'}`,
    // The schema carries metres per second; the game's own HUD shows km/h.
    `speed ${show(instruments == null || traveling ? null : instruments.speed * 3.6, 1, ' km/h')}`,
    `altitude ${show(instruments?.altitude, 0, ' m')}`,
    `hydrogen fuel ${show(instruments == null ? null : instruments.hydrogen_fuel * 100, 0, ' %')}`,
    `quantum drive ${vehicle?.quantum_travel?.state ?? 'no data'}`,
    `at ${place ?? 'no data'}`,
  ];
  return parts.join(' | ');
}

function statusLine(status: ConnectionStatus, fake: boolean): string {
  const what = fake ? 'the fake game' : 'the game';
  switch (status.state) {
    case 'connecting':
      return `status: connecting to ${what}`;
    case 'connected':
      return 'status: connected';
    case 'unauthenticated':
      return `status: ${what} refused the passphrase`;
    case 'disconnected': {
      if (status.retryAt === null) {
        return 'status: stopped';
      }
      const wait = `next try in ${((status.retryAt - Date.now()) / 1000).toFixed(1)} s`;
      if (status.lastError === null) {
        return `status: ${what} ended the stream; ${wait}`;
      }
      const error = status.lastError;
      const detail = error.kind === 'rpc' ? `${error.code}: ${error.message}` : error.message;
      return `status: disconnected (${detail}); ${wait}`;
    }
  }
}

async function main(): Promise<void> {
  // When the output is piped into a program that stops reading, end quietly.
  process.stdout.on('error', () => process.exit(0));
  const args = parseArguments(process.argv.slice(2));
  const fake = args.mock !== null;

  let address: string;
  let passphrase: string | null;
  if (args.mock !== null) {
    const checked = parseFakeGameAddress(args.mock);
    if (!checked.ok) {
      fail(
        `--mock: ${checked.message}.` +
          (checked.reason === 'game_port'
            ? `\nFor your own game, use --game instead: the passphrase then comes from ${PASSPHRASE_ENV} or a question with hidden input.`
            : ''),
      );
    }
    address = checked.address;
    // The real game's passphrase is never read here: a fake game gets only a made-up one.
    const made = parsePassphrase(args.mockPassphrase ?? '');
    if (!made.ok) {
      fail(`--passphrase: ${made.message}.`);
    }
    passphrase = made.passphrase;
  } else {
    address = args.port === null ? DEFAULT_GAME_ADDRESS : `127.0.0.1:${args.port}`;
    passphrase = await gamePassphrase();
  }

  process.stdout.write(`Schemas: CIG's SDK release ${SDK_RELEASE}, loaded from sdk/${SDK_RELEASE}/\n`);

  let frames = 0;
  const client = new TelemetryClient({
    address,
    passphrase,
    handlers: {
      onStatus: (status) => {
        process.stdout.write(`${statusLine(status, fake)}\n`);
        if (status.state === 'unauthenticated') {
          // The client makes no further call. Say what to do, and stop.
          process.stdout.write(
            fake
              ? 'Give this program the passphrase you gave the fake game: --passphrase TEXT\n'
              : `Copy the passphrase again in the game: ${WHERE_IN_GAME}. Then start this program again.\n`,
          );
          process.exit(1);
        }
      },
      onActions: (actions) => {
        const holdable = actions.filter((action) => action.holdable).map((action) => action.action_name);
        process.stdout.write(
          `actions: ${actions.length} can be triggered, ${holdable.length} of them can be held` +
            `${holdable.length > 0 ? ` (${holdable.join(', ')})` : ''}\n`,
        );
        for (const action of actions.slice(0, 5)) {
          process.stdout.write(`  ${action.action_name}  [${action.category}]\n`);
        }
        if (actions.length > 5) {
          process.stdout.write(`  ... and ${actions.length - 5} more\n`);
        }
      },
      onFrame: (frame) => {
        frames += 1;
        // An event is in exactly one frame, so it is read here, from every frame.
        for (const event of frame.events?.events ?? []) {
          process.stdout.write(`event: ${event.type} (frame ${frame.header?.sequence ?? 'no data'})\n`);
        }
      },
      onContract: (contract) => {
        if (contract === null) {
          process.stdout.write('contract: none tracked\n');
        } else if (contract.details === null) {
          process.stdout.write(`contract: revision ${contract.revision}, details not sent yet\n`);
        } else {
          const details = contract.details;
          process.stdout.write(
            `contract: "${details.title}", ${details.current_objective?.text ?? 'no objective shown'} ` +
              `(${details.objectives_completed} of ${details.objectives_total} done)\n`,
          );
        }
      },
    },
  });

  const everySecond = setInterval(() => {
    if (client.status.state !== 'connected') {
      return;
    }
    // Connected does not mean that a frame came: a game in its main menu may send none.
    process.stdout.write(`${client.frame === null ? 'no frame yet' : frameLine(client.frame)}\n`);
  }, 1000);

  const finish = (): void => {
    clearInterval(everySecond);
    client.stop();
    process.stdout.write(`Received ${frames} frames.\n`);
    process.exit(0);
  };
  process.on('SIGINT', finish);
  if (args.seconds > 0) {
    setTimeout(finish, args.seconds * 1000);
  }

  client.start();
}

await main();
