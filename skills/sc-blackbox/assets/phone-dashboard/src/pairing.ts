// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

/**
 * Pairing: how a phone proves that it is the player's.
 *
 * The program shows a code of six digits in its own terminal. Only somebody who can see
 * that terminal can type it into the page. A phone that typed it gets a long random key in
 * a cookie, and the program remembers a checksum of that key, never the key itself, so the
 * phone stays paired the next time the program starts.
 *
 * A code pairs one device, and only within five minutes. A device that types five wrong
 * codes must wait before it may try again, longer each time. Only that device waits: the
 * player's own phone can still pair with the code the terminal shows.
 *
 * Pairing keeps other devices on the same network from opening the page. It does not hide
 * what travels over the network: that is not encrypted.
 */

import { createHash, randomBytes, randomInt, timingSafeEqual } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';

export const CODE_DIGITS = 6;
/** A code is good for one pairing, and for this long after it was made. */
export const CODE_LIFETIME_MS = 5 * 60_000;
/** After this many wrong codes in a row, a device must wait before it may try again. */
export const WRONG_CODES_ALLOWED = 5;
/** The first wait. Each time the same device runs out of tries again, the wait doubles. */
export const LOCK_MS = 30_000;
/** The longest wait. */
export const LONGEST_LOCK_MS = 60 * 60_000;
/** The newest devices are kept; an older one has to pair again. */
export const MAX_DEVICES = 8;

export type PairResult =
  | { ok: true; key: string }
  | { ok: false; reason: 'wrong'; triesLeft: number }
  | { ok: false; reason: 'expired' }
  | { ok: false; reason: 'locked'; waitMs: number };

/** The wrong codes of one device: how many in a row, how often it had to wait, and until when. */
type Tries = { wrong: number; locks: number; lockedUntil: number };

type Stored = { version: 1; devices: { key_sha256: string; paired_at: string }[] };

function checksum(key: string): string {
  return createHash('sha256').update(key).digest('hex');
}

function newCode(): string {
  return String(randomInt(0, 10 ** CODE_DIGITS)).padStart(CODE_DIGITS, '0');
}

/** The code as it is shown: "418 205". */
export function spaced(code: string): string {
  return `${code.slice(0, 3)} ${code.slice(3)}`;
}

export class Pairing {
  private currentCode = newCode();
  private codeMadeAt: number;
  /** The wrong codes of each device, by its address. */
  private readonly tries = new Map<string, Tries>();
  private devices: Stored['devices'] = [];
  /** Why the paired devices could not be saved, or `null` when they were. */
  saveProblem: string | null = null;

  private readonly stateFile: string | null;
  private readonly onNewCode: (code: string) => void;

  /**
   * `stateFile` is where the paired devices are remembered, or `null` to remember them
   * only while the program runs. `onNewCode` is called when a code had expired and was
   * replaced. `now` is milliseconds since the Unix epoch.
   */
  constructor(stateFile: string | null, onNewCode: (code: string) => void = () => {}, now: number = Date.now()) {
    this.stateFile = stateFile;
    this.onNewCode = onNewCode;
    this.codeMadeAt = now;
    if (stateFile === null) {
      return;
    }
    try {
      const stored = JSON.parse(readFileSync(stateFile, 'utf8')) as Partial<Stored>;
      if (stored.version === 1 && Array.isArray(stored.devices)) {
        this.devices = stored.devices.filter(
          (device) => typeof device.key_sha256 === 'string' && /^[0-9a-f]{64}$/.test(device.key_sha256),
        );
      }
    } catch {
      // No file yet, or one that cannot be read: nothing is paired.
    }
  }

  get code(): string {
    return this.currentCode;
  }

  get deviceCount(): number {
    return this.devices.length;
  }

  /**
   * Checks a code that a device typed. `device` is its address on the network, `now` is
   * milliseconds since the Unix epoch. A right code pairs the device and is used up:
   * `code` is a new one afterwards.
   */
  tryCode(typed: string, device: string, now: number = Date.now()): PairResult {
    const tries = this.tries.get(device) ?? { wrong: 0, locks: 0, lockedUntil: 0 };
    if (now < tries.lockedUntil) {
      return { ok: false, reason: 'locked', waitMs: tries.lockedUntil - now };
    }
    if (now - this.codeMadeAt >= CODE_LIFETIME_MS) {
      this.replaceCode(now);
      this.onNewCode(this.currentCode);
      return { ok: false, reason: 'expired' };
    }
    const digits = typed.replace(/\D/g, '');
    const right =
      digits.length === CODE_DIGITS && timingSafeEqual(Buffer.from(digits), Buffer.from(this.currentCode));
    if (!right) {
      tries.wrong += 1;
      this.tries.set(device, tries);
      if (tries.wrong < WRONG_CODES_ALLOWED) {
        return { ok: false, reason: 'wrong', triesLeft: WRONG_CODES_ALLOWED - tries.wrong };
      }
      const waitMs = Math.min(LOCK_MS * 2 ** tries.locks, LONGEST_LOCK_MS);
      tries.wrong = 0;
      tries.locks += 1;
      tries.lockedUntil = now + waitMs;
      return { ok: false, reason: 'locked', waitMs };
    }
    this.tries.delete(device);
    this.replaceCode(now);
    const key = randomBytes(32).toString('base64url');
    this.devices.push({ key_sha256: checksum(key), paired_at: new Date(now).toISOString() });
    this.devices = this.devices.slice(-MAX_DEVICES);
    this.save();
    return { ok: true, key };
  }

  /** Whether this key belongs to a paired device. */
  isPaired(key: string | undefined): boolean {
    if (key === undefined || key === '') {
      return false;
    }
    const sum = Buffer.from(checksum(key));
    return this.devices.some((device) => timingSafeEqual(sum, Buffer.from(device.key_sha256)));
  }

  /** Unpairs every device. */
  forgetAll(): void {
    this.devices = [];
    this.save();
  }

  private replaceCode(now: number): void {
    this.currentCode = newCode();
    this.codeMadeAt = now;
  }

  private save(): void {
    if (this.stateFile === null) {
      return;
    }
    const stored: Stored = { version: 1, devices: this.devices };
    try {
      writeFileSync(this.stateFile, `${JSON.stringify(stored, null, 2)}\n`, { mode: 0o600 });
      this.saveProblem = null;
    } catch (error) {
      this.saveProblem = error instanceof Error ? error.message : String(error);
    }
  }
}
