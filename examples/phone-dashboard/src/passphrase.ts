// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

/**
 * Where the game's passphrase comes from, without anybody typing it where it can be seen.
 *
 * 1. The game's own profile file on this PC. The game saves its passphrase there, and
 *    CIG's Stream Deck plugin reads it from there by default (sc-stardeck-plugin,
 *    crates/sc-streamdeck/src/game_install.rs). This file is only read, never written.
 * 2. The environment variable SC_BLACKBOX_TELEMETRY_PASSPHRASE.
 * 3. A question in this program's own terminal, with hidden input.
 *
 * The passphrase is never printed, never logged and never sent to the phone. What is
 * shown is only where it came from.
 */

import { execFile } from 'node:child_process';
import { readFileSync, readdirSync, statSync } from 'node:fs';
import { dirname, join } from 'node:path';

import { parsePassphrase } from './telemetry-client.ts';

/** The environment variable for the real game's passphrase, the same one sc-blackbox-mcp reads. */
export const PASSPHRASE_ENV = 'SC_BLACKBOX_TELEMETRY_PASSPHRASE';

/** The page of the game's options that holds the telemetry settings (docs/telemetry-service.md, "Turn on the service from the options menu"). */
export const WHERE_IN_GAME = 'Options > Comms, FOIP, VR & Head Tracking';

/** The row of the profile file that holds the passphrase (game_install.rs:21). */
const PASSPHRASE_ATTRIBUTE = 'GameTelemetryPassphrase';

/** The game's programs, to find a running game (sc-stardeck-plugin, game_process.rs:3). */
const GAME_PROGRAMS = ['StarCitizen.exe', 'StarCitizenDev.exe'];

/** The folders of a default install, tried when no game runs (game_install.rs:15-19). */
export const DEFAULT_GAME_FOLDERS = [
  'C:\\Program Files\\Roberts Space Industries\\StarCitizen\\LIVE',
  'C:\\Program Files\\Roberts Space Industries\\StarCitizen\\PTU',
  'C:\\Program Files\\Roberts Space Industries\\StarCitizen\\EPTU',
];

/** How often the profile file is looked at again after a refused passphrase (sc-stardeck-plugin, deck.rs:107, PASSPHRASE_POLL). */
export const PROFILE_POLL_MS = 2_000;

/** What one profile file says about the passphrase. */
export type InFile = { kind: 'found'; passphrase: string } | { kind: 'missing' } | { kind: 'invalid' };

export type ProfileLookup =
  | {
      found: true;
      passphrase: string;
      /** The name of the game folder it came from, such as LIVE. */
      channel: string;
      file: string;
      modifiedMs: number;
    }
  | {
      found: false;
      /**
       * `no_game`: no game folder was found. `no_profile`: a game folder, but no profile
       * file in it. `no_passphrase`: a profile with no passphrase, so Game Telemetry was
       * never switched on. `invalid`: a passphrase the game itself would not accept.
       */
      miss: 'no_game' | 'no_profile' | 'no_passphrase' | 'invalid';
    };

/**
 * Reads the passphrase out of the text of a profile file. The row looks like
 * `<Attr name="GameTelemetryPassphrase" value="..."/>`. Text that is not such a file reads
 * as "missing" (game_install.rs:97-130).
 */
export function passphraseInProfile(xml: string): InFile {
  for (const tag of xml.matchAll(/<Attr\b([^<>]*)>/g)) {
    const attributes = new Map<string, string>();
    for (const [, name, double, single] of (tag[1] ?? '').matchAll(/([\w:.-]+)\s*=\s*(?:"([^"]*)"|'([^']*)')/g)) {
      if (name !== undefined) {
        attributes.set(name, double ?? single ?? '');
      }
    }
    if (attributes.get('name') !== PASSPHRASE_ATTRIBUTE) {
      continue;
    }
    const value = attributes.get('value');
    if (value === undefined) {
      return { kind: 'missing' };
    }
    const checked = parsePassphrase(unescapeXml(value));
    if (!checked.ok) {
      return { kind: 'invalid' };
    }
    return checked.passphrase === null ? { kind: 'missing' } : { kind: 'found', passphrase: checked.passphrase };
  }
  return { kind: 'missing' };
}

function unescapeXml(text: string): string {
  return text.replace(/&(#x[0-9a-fA-F]+|#\d+|amp|lt|gt|quot|apos);/g, (_, entity: string) => {
    if (entity.startsWith('#x')) {
      return String.fromCodePoint(Number.parseInt(entity.slice(2), 16));
    }
    if (entity.startsWith('#')) {
      return String.fromCodePoint(Number.parseInt(entity.slice(1), 10));
    }
    return { amp: '&', lt: '<', gt: '>', quot: '"', apos: "'" }[entity] ?? '';
  });
}

/** The entry of `folder` with this name, whatever its upper and lower case (game_install.rs:84-95). */
function child(folder: string, name: string): string | null {
  try {
    const found = readdirSync(folder).find((entry) => entry.toLowerCase() === name.toLowerCase());
    return found === undefined ? null : join(folder, found);
  } catch {
    return null;
  }
}

function modifiedMs(file: string): number {
  try {
    return statSync(file).mtimeMs;
  } catch {
    return 0;
  }
}

/**
 * Every profile file under a game folder, the most recently changed first:
 * `<game folder>/USER/Client/<n>/Profiles/default/attributes.xml` (game_install.rs:63-82).
 */
export function profileFiles(gameFolder: string): string[] {
  const user = child(gameFolder, 'USER');
  const clients = user === null ? null : child(user, 'Client');
  if (clients === null) {
    return [];
  }
  let entries: string[];
  try {
    entries = readdirSync(clients);
  } catch {
    return [];
  }
  const files: string[] = [];
  for (const entry of entries) {
    const profiles = child(join(clients, entry), 'Profiles');
    const standard = profiles === null ? null : child(profiles, 'default');
    const file = standard === null ? null : child(standard, 'attributes.xml');
    if (file !== null) {
      files.push(file);
    }
  }
  return files.sort((a, b) => modifiedMs(b) - modifiedMs(a) || a.localeCompare(b));
}

/** Looks through the profiles of each game folder in turn. The first passphrase the game would accept wins (game_install.rs:160-188). */
export function lookUpIn(gameFolders: string[]): ProfileLookup {
  if (gameFolders.length === 0) {
    return { found: false, miss: 'no_game' };
  }
  let sawProfile = false;
  let sawInvalid = false;
  for (const folder of gameFolders) {
    for (const file of profileFiles(folder)) {
      let xml: string;
      try {
        xml = readFileSync(file, 'utf8');
      } catch {
        continue;
      }
      sawProfile = true;
      const inFile = passphraseInProfile(xml);
      if (inFile.kind === 'found') {
        const parts = folder.split(/[\\/]/).filter((part) => part !== '');
        return {
          found: true,
          passphrase: inFile.passphrase,
          channel: parts.at(-1) ?? '',
          file,
          modifiedMs: modifiedMs(file),
        };
      }
      if (inFile.kind === 'invalid') {
        sawInvalid = true;
      }
    }
  }
  if (!sawProfile) {
    return { found: false, miss: 'no_profile' };
  }
  return { found: false, miss: sawInvalid ? 'invalid' : 'no_passphrase' };
}

/**
 * The folder of the game that runs now, such as `D:\Games\StarCitizen\LIVE`: two folders
 * above its program (game_install.rs:51-53). Windows only; `null` when no game runs or
 * Windows does not tell.
 *
 * Not yet run on Windows. It asks Windows for the path of the newest game process and
 * reads nothing of the game itself.
 */
export function runningGameFolder(): Promise<string | null> {
  if (process.platform !== 'win32') {
    return Promise.resolve(null);
  }
  // Only single quotation marks, doubled inside the filter as PowerShell wants them: a double
  // one would have to survive the way from Node to PowerShell.
  const names = GAME_PROGRAMS.map((name) => `Name=''${name}''`).join(' OR ');
  const script =
    `Get-CimInstance Win32_Process -Filter '${names}' -ErrorAction SilentlyContinue | ` +
    'Sort-Object CreationDate -Descending | Select-Object -First 1 -ExpandProperty ExecutablePath';
  return new Promise((resolve) => {
    execFile(
      'powershell.exe',
      ['-NoProfile', '-NonInteractive', '-Command', script],
      { timeout: 5_000, windowsHide: true },
      (error, stdout) => {
        const program = error ? '' : stdout.trim().split(/\r?\n/)[0] ?? '';
        resolve(program === '' ? null : dirname(dirname(program)));
      },
    );
  });
}

/**
 * The game folders to look in: the one that was named, else the running game's, else the
 * default installs (game_install.rs:192-201). Folders that do not exist are left out.
 */
export async function gameFolders(named: string | null): Promise<string[]> {
  const candidates = named !== null ? [named] : [(await runningGameFolder()) ?? DEFAULT_GAME_FOLDERS].flat();
  return candidates.filter((folder) => {
    try {
      return statSync(folder).isDirectory();
    } catch {
      return false;
    }
  });
}

/** Why no passphrase was found in the game's files, in plain words. */
export function missInWords(miss: Exclude<ProfileLookup, { found: true }>['miss']): string {
  switch (miss) {
    case 'no_game':
      return 'the game was not found on this PC (it is not running, and it is not in the default folder)';
    case 'no_profile':
      return "the game's folder has no profile file yet";
    case 'no_passphrase':
      return 'the game has no passphrase yet, so Game Telemetry was never set to Yes';
    case 'invalid':
      return "the passphrase in the game's profile is not one the game accepts";
  }
}
