// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

/**
 * Ship dashboard: your ship's instruments on your phone, over your home network.
 *
 * This program runs on the PC the game runs on. It reads the game's telemetry there and
 * serves one page to the devices you pair. It only reads: it contains no code that
 * triggers an action in the game.
 *
 * Unofficial; for Star Citizen.
 */

import { existsSync } from 'node:fs';
import { createInterface } from 'node:readline/promises';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

import qrcode from 'qrcode-terminal';

import { QuantumSpeed, buildModel, inPlay } from './dashboard-model.ts';
import type { Model, PassphraseSource } from './dashboard-model.ts';
import { askHidden, canAsk } from './hidden-input.ts';
import { chooseHost } from './home-network.ts';
import {
  PASSPHRASE_ENV,
  PROFILE_POLL_MS,
  WHERE_IN_GAME,
  gameFolders,
  lookUpIn,
  missInWords,
} from './passphrase.ts';
import { CODE_LIFETIME_MS, Pairing, spaced } from './pairing.ts';
import { DEFAULT_GAME_ADDRESS, TelemetryClient, parseFakeGameAddress, parsePassphrase } from './telemetry-client.ts';
import type { ConnectionStatus, Frame } from './telemetry-client.ts';
import { WebServer } from './web-server.ts';

/** The port the page is served on, unless --port names another. */
const DEFAULT_PORT = 8472;
/** How often the page gets new values at most: five times a second is plenty to read. */
const PUBLISH_EVERY_MS = 200;

const USAGE = `Ship dashboard: your ship's instruments on your phone. Unofficial; for Star Citizen.

With your own game on this PC (Game Telemetry must be set to Yes in the game):
  node src/server.ts

With the fake game (start it first with: sc-blackbox-mcp mock --passphrase test-passphrase):
  node src/server.ts --mock HOST:PORT --passphrase test-passphrase

  --mock HOST:PORT     Read the fake game at the address it printed, not the game. It
                       must be on this PC: 127.0.0.1, localhost or [::1].
  --passphrase TEXT    With --mock only: the made-up passphrase you gave the fake game.
                       Never the real game's.
  --game-port N        The game's port, if you changed it in the game. Default 2942.
  --game-folder PATH   The game's folder, such as "D:\\Games\\StarCitizen\\LIVE", if the
                       program does not find it. The passphrase is read from its files.
  --ask-passphrase     Do not look for the passphrase: ask for it, with hidden input.
  --host ADDRESS       The home-network address of this PC to serve the page on, if it
                       has more than one. 127.0.0.1 serves to this PC only.
  --port N             The port of the page. Default ${DEFAULT_PORT}.
  --yes                Start serving without waiting for Enter.
  --forget-devices     Unpair every device, then start.
  --state-file PATH    Where the paired devices are remembered. Default: state.json here.
  --help               Show this text.`;

type Options = {
  mock: string | null;
  passphrase: string | null;
  gamePort: number;
  gameFolder: string | null;
  askPassphrase: boolean;
  host: string | null;
  port: number;
  yes: boolean;
  forgetDevices: boolean;
  stateFile: string;
};

class Refusal extends Error {}

function say(text = ''): void {
  process.stdout.write(`${text}\n`);
}

function clock(): string {
  return new Date().toLocaleTimeString('en-GB', { hour12: false });
}

function portNumber(text: string, option: string): number {
  const port = Number(text);
  if (!/^\d{1,5}$/.test(text) || port < 1 || port > 65_535) {
    throw new Refusal(`${option} needs a port from 1 to 65535, not "${text}".`);
  }
  return port;
}

function readOptions(argv: string[]): Options | 'help' {
  let values;
  try {
    ({ values } = parseArgs({
      args: argv,
      strict: true,
      allowPositionals: false,
      options: {
        mock: { type: 'string' },
        passphrase: { type: 'string' },
        'game-port': { type: 'string' },
        'game-folder': { type: 'string' },
        'ask-passphrase': { type: 'boolean' },
        host: { type: 'string' },
        port: { type: 'string' },
        yes: { type: 'boolean' },
        'forget-devices': { type: 'boolean' },
        'state-file': { type: 'string' },
        help: { type: 'boolean' },
      },
    }));
  } catch (error) {
    throw new Refusal(`${error instanceof Error ? error.message : String(error)}\nType "node src/server.ts --help" to see what it takes.`);
  }
  if (values.help === true) {
    return 'help';
  }
  const mock = values.mock ?? null;
  if (mock === null && values.passphrase !== undefined) {
    throw new Refusal(
      '--passphrase is only for the fake game, together with --mock.\n' +
        "The real game's passphrase does not belong on a command line, where it can be seen and is kept in the history.\n" +
        'Start the program without it: it finds the passphrase itself, or asks for it with hidden input.',
    );
  }
  if (mock !== null && (values['game-folder'] !== undefined || values['ask-passphrase'] === true || values['game-port'] !== undefined)) {
    throw new Refusal('--game-port, --game-folder and --ask-passphrase are for the real game. Leave them out with --mock.');
  }
  return {
    mock,
    passphrase: values.passphrase ?? null,
    gamePort: values['game-port'] === undefined ? 2942 : portNumber(values['game-port'], '--game-port'),
    gameFolder: values['game-folder'] ?? null,
    askPassphrase: values['ask-passphrase'] === true,
    host: values.host ?? null,
    port: values.port === undefined ? DEFAULT_PORT : portNumber(values.port, '--port'),
    yes: values.yes === true,
    forgetDevices: values['forget-devices'] === true,
    stateFile: values['state-file'] ?? fileURLToPath(new URL('../state.json', import.meta.url)),
  };
}

// ---------------------------------------------------------------------------------------
// The passphrase
// ---------------------------------------------------------------------------------------

type Found = { passphrase: string | null; source: PassphraseSource; folders: string[] };

async function askForPassphrase(firstLine: string): Promise<string> {
  say(firstLine);
  for (;;) {
    const typed = await askHidden('Paste it here and press Enter (it is not shown): ');
    const checked = parsePassphrase(typed);
    if (!checked.ok) {
      say(`That cannot be the passphrase: ${checked.message}. Copy it again in the game.`);
    } else if (checked.passphrase === null) {
      say('Nothing was pasted.');
    } else {
      return checked.passphrase;
    }
  }
}

/**
 * Finds the real game's passphrase: the game's own profile file, else the environment
 * variable, else a question with hidden input. Says where it came from, never what it is.
 */
async function findPassphrase(options: Options): Promise<Found> {
  const folders = options.askPassphrase ? [] : await gameFolders(options.gameFolder);
  if (!options.askPassphrase) {
    const lookup = lookUpIn(folders);
    if (lookup.found) {
      say(`Passphrase: read from the game's own profile file${lookup.channel === '' ? '' : ` (${lookup.channel})`}.`);
      return { passphrase: lookup.passphrase, source: 'game_profile', folders };
    }
    say(`Passphrase: not in the game's files: ${missInWords(lookup.miss)}.`);
    const fromEnvironment = process.env[PASSPHRASE_ENV];
    if (fromEnvironment !== undefined && fromEnvironment.trim() !== '') {
      const checked = parsePassphrase(fromEnvironment);
      if (!checked.ok || checked.passphrase === null) {
        throw new Refusal(`${PASSPHRASE_ENV} does not hold a passphrase the game accepts: ${checked.ok ? 'it is empty' : checked.message}.`);
      }
      say(`Passphrase: taken from ${PASSPHRASE_ENV}.`);
      return { passphrase: checked.passphrase, source: 'environment', folders };
    }
  }
  if (!canAsk()) {
    throw new Refusal(
      `No passphrase. Set ${PASSPHRASE_ENV}, or start this program in a terminal so that it can ask.`,
    );
  }
  const passphrase = await askFirst(
    `\nThe game's passphrase is needed. In the game, open ${WHERE_IN_GAME}, set Game Telemetry to Yes,\nand click the Game Telemetry Passphrase button: that copies it.`,
  );
  say('Passphrase: the one you pasted.');
  return { passphrase, source: 'typed', folders };
}

/** The question before anything is served. Ctrl-C there is the person's stop, not a fault. */
async function askFirst(text: string): Promise<string> {
  try {
    return await askForPassphrase(text);
  } catch {
    return stoppedBeforeServing();
  }
}

function stoppedBeforeServing(): never {
  say('\nStopped. Nothing was served.');
  process.exit(0);
}

// ---------------------------------------------------------------------------------------
// What is said before anything is served
// ---------------------------------------------------------------------------------------

function explain(options: Options, gameAddress: string, url: string, onlyThisPc: boolean): void {
  const reads = options.mock === null
    ? `It reads the game's telemetry on this PC, at ${gameAddress}. The game's own setting\n     "Local Services Access" stays on "Local Only".`
    : `It reads the fake game at ${gameAddress}. Every name and number it shows is made up.`;
  const serves = onlyThisPc
    ? `It serves one page at ${url}, to this PC only. A phone cannot open it.`
    : `It serves one page at ${url}, on your home network only.`;
  // What crosses the network, and the question CIG's documents leave open, apply only when
  // the page leaves this PC.
  const know = onlyThisPc
    ? `  - Nothing leaves this PC: the page is served to this PC only. There is no account and
    nobody's server.
  - The page only shows values. It cannot do anything in the game.`
    : `  - The page is not encrypted, like the game's own telemetry. Others on the same
    network could read it. Use this only on a network that you trust, such as your own
    at home.
  - Nothing is sent to the internet. There is no account and nobody's server.
  - The page only shows values. It cannot do anything in the game.
  - CIG's licence asks to keep telemetry on the player's device and connected local
    peripherals. No CIG document says whether a phone on your home network counts as
    one. You decide whether to switch this on.`;
  say(`Ship dashboard: your ship's instruments on your phone. Unofficial; for Star Citizen.

What this program does once you start it
  1. ${reads}
  2. ${serves}
     A device sees the instruments only after the pairing code from this window was
     typed into it.
  3. To each paired device it sends the values the page shows: speed, altitude, landing
     gear, fuel, shields, hull, the flight mode, power, warnings, the quantum drive, and
     the names of your ship and of the place you are in. It never sends the passphrase.

What you should know
${know}
`);
}

async function waitForEnter(): Promise<void> {
  const lines = createInterface({ input: process.stdin, output: process.stdout });
  // Ctrl-C, and Ctrl-D or the end of the input, which close the question unanswered.
  lines.on('SIGINT', stoppedBeforeServing);
  lines.on('close', stoppedBeforeServing);
  await lines.question('Press Enter to start, or Ctrl-C to stop. ');
  lines.off('close', stoppedBeforeServing);
  lines.close();
}

function showPairing(url: string, code: string, onlyThisPc: boolean): void {
  if (onlyThisPc) {
    say(`\nOpen ${url} in a browser on this PC and type this code: ${spaced(code)}\n`);
    return;
  }
  say('\nOn your phone, on the same Wi-Fi as this PC: point the camera at this picture and open the link.');
  qrcode.generate(`${url}/#${code}`, { small: true }, (picture) => say(picture));
  say(`No camera? Open ${url} in the phone's browser and type this code: ${spaced(code)}\n`);
}

// ---------------------------------------------------------------------------------------
// The program
// ---------------------------------------------------------------------------------------

async function run(options: Options): Promise<void> {
  const fake = options.mock !== null;
  let gameAddress = DEFAULT_GAME_ADDRESS.replace(/:\d+$/, `:${options.gamePort}`);
  if (options.mock !== null) {
    const parsed = parseFakeGameAddress(options.mock);
    if (!parsed.ok) {
      throw new Refusal(
        `--mock: ${parsed.message}.` +
          (parsed.reason === 'game_port' ? '\nFor your own game, start this program without --mock: it finds the passphrase itself.' : ''),
      );
    }
    gameAddress = parsed.address;
  }

  const choice = chooseHost(options.host);
  if (!choice.ok) {
    throw new Refusal(choice.message);
  }
  const url = `http://${choice.host}:${options.port}`;

  explain(options, gameAddress, url, choice.onlyThisPc);
  if (choice.others.length > 0) {
    const others = choice.others.map((adapter) => adapter.address).join(', ');
    say(`This PC has more than one home-network address. The page will be at ${choice.host}.`);
    say(`If your phone cannot open it, start again with --host and one of: ${others}\n`);
  }
  if (!options.yes) {
    if (!canAsk()) {
      throw new Refusal('This program waits for Enter before it serves anything. Start it in a terminal, or add --yes.');
    }
    await waitForEnter();
  }

  // The passphrase. With the fake game, the real one is never looked for.
  let found: Found;
  if (fake) {
    const checked = parsePassphrase(options.passphrase ?? '');
    if (!checked.ok) {
      throw new Refusal(`--passphrase: ${checked.message}.`);
    }
    found = { passphrase: checked.passphrase, source: 'fake_game', folders: [] };
  } else {
    found = await findPassphrase(options);
  }
  let { passphrase, source } = found;

  // The page.
  const pairing = new Pairing(options.stateFile, (code) => {
    say(`\n[${clock()}] A device typed a code that had expired: a code works for ${CODE_LIFETIME_MS / 60_000} minutes. There is a new code now.`);
    showPairing(url, code, choice.onlyThisPc);
  });
  if (options.forgetDevices) {
    pairing.forgetAll();
    if (pairing.saveProblem !== null && existsSync(options.stateFile)) {
      throw new Refusal(
        `The devices could not be unpaired: ${options.stateFile} could not be written (${pairing.saveProblem}). ` +
          'It still holds their keys. Delete that file, then start this program again.',
      );
    }
    say('Every device was unpaired.');
  }
  const web = new WebServer({
    host: choice.host,
    port: options.port,
    pairing,
    publicDir: fileURLToPath(new URL('../public', import.meta.url)),
    onPaired: (from) => {
      say(`[${clock()}] Paired a device at ${from}. Devices paired: ${pairing.deviceCount}.`);
      if (pairing.saveProblem !== null) {
        say(`           It could not be remembered for next time (${pairing.saveProblem}).`);
      }
      say('           That code is used up. For one more device, use the new one:');
      showPairing(url, pairing.code, choice.onlyThisPc);
    },
  });
  try {
    await web.listen();
  } catch (error) {
    const code = (error as NodeJS.ErrnoException).code;
    if (code === 'EADDRINUSE') {
      throw new Refusal(
        `Port ${options.port} is in use on this PC. Is this program running already? ` +
          `If not, start it with another port, for example --port ${options.port + 1}.`,
      );
    }
    throw new Refusal(`The page could not be served at ${url}: ${error instanceof Error ? error.message : String(error)}.`);
  }
  say(`\nServing the page at ${url}`);
  if (pairing.deviceCount > 0) {
    say(`Devices paired earlier: ${pairing.deviceCount}. They can open the page without a code.`);
  }
  showPairing(url, pairing.code, choice.onlyThisPc);
  say('Leave this window open while you play. Press Ctrl-C to stop.\n');

  // The game.
  let lastSequence: string | null = null;
  let lastChangeAt = Date.now();
  const quantumSpeed = new QuantumSpeed();
  let sessionConnected = false;
  let wasConnected = false;
  let lastSaid = '';
  let asking = false;
  let stopping = false;
  let profilePoll: NodeJS.Timeout | null = null;

  const client = new TelemetryClient({
    address: gameAddress,
    passphrase,
    handlers: {
      onStatus: (status) => onStatus(status),
      onFrame: (frame: Frame) => {
        const sequence = frame.header?.sequence ?? null;
        // A frame that is new, or that comes while a menu is open, is not "old data".
        if (sequence !== lastSequence || !inPlay(frame)) {
          lastChangeAt = Date.now();
        }
        lastSequence = sequence;
        quantumSpeed.add(frame);
      },
    },
  });

  const model = (): Model =>
    buildModel({
      status: client.status,
      frame: client.frame,
      quantumSpeed: quantumSpeed.value,
      unchangedForMs: Date.now() - lastChangeAt,
      wasConnected,
      target: fake ? 'fake_game' : 'game',
      address: gameAddress,
      passphraseSource: source,
      canAsk: canAsk(),
    });

  function stopProfilePoll(): void {
    if (profilePoll !== null) {
      clearInterval(profilePoll);
      profilePoll = null;
    }
  }

  /** After a refusal: looks at the game's profile file until it holds another passphrase. */
  function watchProfile(): void {
    if (profilePoll !== null) {
      return;
    }
    profilePoll = setInterval(() => {
      const lookup = lookUpIn(found.folders);
      if (lookup.found && lookup.passphrase !== passphrase) {
        stopProfilePoll();
        passphrase = lookup.passphrase;
        say(`[${clock()}] A new passphrase was read from the game's profile file.`);
        lastSaid = ''; // if the game refuses this one too, that is news
        client.setPassphrase(passphrase);
      }
    }, PROFILE_POLL_MS);
  }

  async function askAgain(): Promise<void> {
    if (asking) {
      return;
    }
    asking = true;
    try {
      passphrase = await askForPassphrase(
        `If you clicked Regenerate in the game: open ${WHERE_IN_GAME} there and click the\nGame Telemetry Passphrase button, which copies the new passphrase.`,
      );
      source = 'typed';
      lastSaid = ''; // if the game refuses this one too, that is news
      client.setPassphrase(passphrase);
    } catch {
      // Ctrl-C at the question: stop the program.
      await stop();
    } finally {
      asking = false;
    }
  }

  function onStatus(status: ConnectionStatus): void {
    if (stopping) {
      return;
    }
    if (status.state === 'connecting') {
      sessionConnected = false;
      return;
    }
    if (status.state === 'connected') {
      sessionConnected = true;
      lastSequence = null;
      lastChangeAt = Date.now();
    }
    if (status.state === 'disconnected') {
      wasConnected = sessionConnected;
    }
    if (status.state !== 'unauthenticated') {
      stopProfilePoll();
    }
    // Say it once, not at every try.
    const notice = status.state === 'connected' ? null : model().notice;
    const kind = notice === null ? 'connected' : notice.kind;
    if (kind === lastSaid) {
      return;
    }
    lastSaid = kind;
    if (notice === null) {
      say(`[${clock()}] Connected to ${fake ? 'the fake game' : 'the game'}.`);
      return;
    }
    say(`[${clock()}] ${notice.headline}.${notice.detail === '' ? '' : ` ${notice.detail}`}`);
    if (status.state !== 'unauthenticated') {
      if (notice.next !== '') {
        say(`           ${notice.next}`);
      }
      if (notice.retryAt !== null) {
        say('           This program keeps trying.');
      }
      return;
    }
    if (source === 'fake_game') {
      say('           Start this program again with the passphrase you gave the fake game: --passphrase TEXT');
    } else if (source === 'game_profile') {
      say("           This program now watches the game's profile file and uses a new passphrase as soon as the game saves one.");
      say('           Still refused after a while? Stop this program with Ctrl-C and start it with --ask-passphrase.');
      watchProfile();
    } else if (canAsk()) {
      void askAgain();
    } else {
      say(`           Stop this program, set ${PASSPHRASE_ENV} to the new passphrase and start it again.`);
    }
  }

  const publisher = setInterval(() => web.publish(model()), PUBLISH_EVERY_MS);
  web.publish(model());
  client.start();

  async function stop(): Promise<void> {
    if (stopping) {
      return;
    }
    stopping = true;
    clearInterval(publisher);
    stopProfilePoll();
    client.stop();
    await web.close();
    say('\nStopped. Nothing is served any more.');
    process.exit(0);
  }
  process.on('SIGINT', () => void stop());
  process.on('SIGTERM', () => void stop());
}

async function main(): Promise<void> {
  process.stdout.on('error', () => process.exit(0));
  try {
    const options = readOptions(process.argv.slice(2));
    if (options === 'help') {
      say(USAGE);
      return;
    }
    await run(options);
  } catch (error) {
    if (error instanceof Refusal) {
      process.stderr.write(`${error.message}\n`);
      process.exit(2);
    }
    throw error;
  }
}

await main();
