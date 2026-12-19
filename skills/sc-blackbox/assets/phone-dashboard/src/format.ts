// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

/**
 * How numbers become text, by the display rules of the SDK's field catalog.
 *
 * CIG's SDK has a field catalog for Rust (`sc-field-catalog`): one entry per value, with
 * its unit, precision and limits, so that every tool shows the same text as CIG's own
 * tools. There is no catalog for other languages, so this file repeats the few rules the
 * dashboard needs. They were read with sc-blackbox-mcp (`telemetry_field_catalog`), and
 * the tests compare each text with what the SDK's own formatter gives for the same frame
 * (`telemetry_fields`).
 *
 * Source: crates/sc-field-catalog/src/format.rs and fields.toml in the SDK release sc-5.0.4.
 */

/** What the catalog shows when a number cannot be shown. format.rs:12 (NO_DATA). */
export const NO_DATA = '—';

/** What the catalog shows for an empty name or an unknown state on most text fields (`zero_sentinel`). */
export const NO_NAME = '---';

/**
 * A number with `digits` decimals, rounded the way Rust rounds: an exact tie goes to the
 * even digit (12.5 gives "12"), where JavaScript's `toFixed` rounds it up. A value that
 * rounds to zero has no minus sign. format.rs:287-291 (fixed).
 */
export function fixed(value: number, digits: number): string {
  let text = isTie(Math.abs(value), digits) ? tieToEven(value, digits) : value.toFixed(digits);
  if (text.startsWith('-') && /^-[0.]*$/.test(text)) {
    text = text.slice(1);
  }
  return text;
}

/** Whether `value` lies exactly half-way between two numbers with `digits` decimals. format.rs:239-252 (is_tie). */
function isTie(value: number, digits: number): boolean {
  if (!(value > 0) || !Number.isFinite(value)) {
    return false;
  }
  const view = new DataView(new ArrayBuffer(8));
  view.setFloat64(0, value);
  const bits = view.getBigUint64(0);
  const biased = Number((bits >> 52n) & 0x7ffn);
  const fraction = bits & ((1n << 52n) - 1n);
  const mantissa = biased === 0 ? fraction : fraction | (1n << 52n);
  const exponent = biased === 0 ? -1074 : biased - 1075;
  let trailingZeros = 0;
  for (let rest = mantissa; rest !== 0n && (rest & 1n) === 0n; rest >>= 1n) {
    trailingZeros += 1;
  }
  return exponent + trailingZeros + 1 + digits === 0;
}

function tieToEven(value: number, digits: number): string {
  const scale = 10 ** digits;
  const below = Math.floor(Math.abs(value) * scale);
  const even = below % 2 === 0 ? below : below + 1;
  return ((Math.sign(value) * even) / scale).toFixed(digits);
}

/** A fraction from 0 to 1 as a percentage: `0.97` gives "97%". fields.toml: kind Ratio01, multiply 100, precision 0, unit "%". */
export function percent(ratio: number): string {
  return Number.isFinite(ratio) ? `${fixed(ratio * 100, 0)}%` : NO_DATA;
}

/**
 * Speed. The schema carries metres per second; the catalog shows km/h, as the game's own
 * HUD does (fields.toml, id "speed": multiply 3.6, precision 1). "152.4 km/h".
 */
export function speed(metresPerSecond: number): string {
  return Number.isFinite(metresPerSecond) ? `${fixed(metresPerSecond * 3.6, 1)} km/h` : NO_DATA;
}

/**
 * Speed in the catalog's compact form, without the unit: three significant digits with k,
 * M, B or T from 1000 up. "152", "3.78k", "275M". Quantum travel reaches hundreds of
 * millions of km/h, which no large number on a phone can hold in full.
 * fields.toml, id "speed": compact style SiSuffix; format.rs:315-347 (si_suffix).
 */
export function speedCompact(metresPerSecond: number): string {
  return Number.isFinite(metresPerSecond) ? siSuffix(metresPerSecond * 3.6) : NO_DATA;
}

function siSuffix(value: number): string {
  const suffixes = ['', 'k', 'M', 'B', 'T'];
  const sign = value < 0 ? '-' : '';
  let magnitude = Math.abs(value);
  let step = 0;
  while (magnitude >= 1000 && step + 1 < suffixes.length) {
    magnitude /= 1000;
    step += 1;
  }
  if (step === 0) {
    return fixed(value, 0);
  }
  const digitsBeforePoint = (n: number): number => (n >= 100 ? 3 : n >= 10 ? 2 : 1);
  const roundTo = (n: number, precision: number): number => Math.round(n * 10 ** precision) / 10 ** precision;
  let precision = 3 - digitsBeforePoint(magnitude);
  let rounded = roundTo(magnitude, precision);
  // After rounding, 9.999 becomes 10.0 and 999.9 moves on to the next letter.
  if (rounded >= 1000 && step + 1 < suffixes.length) {
    magnitude /= 1000;
    step += 1;
    precision = 3 - digitsBeforePoint(magnitude);
    rounded = roundTo(magnitude, precision);
  } else if (rounded >= 10 ** digitsBeforePoint(magnitude)) {
    precision = 3 - digitsBeforePoint(rounded);
  }
  return `${sign}${fixed(rounded, precision)}${suffixes[step]}`;
}

/**
 * Altitude above sea level in metres: "190 m", from 10 km "22.3k". A value of a million or
 * more means "in space" in older game builds and shows as no data.
 * fields.toml, id "alt": sentinel abs_ge 1,000,000; summarize from 10,000 by 1000 with "k"; precision 0.
 */
export function altitude(metres: number): string {
  if (!Number.isFinite(metres) || Math.abs(metres) >= 1_000_000) {
    return NO_DATA;
  }
  return Math.abs(metres) >= 10_000 ? `${fixed(metres / 1000, 1)}k` : `${fixed(metres, 0)} m`;
}

/** Seconds as "m:ss", or "h:mm:ss" from an hour, rounded up. format.rs:201-210 (duration). */
export function duration(seconds: number): string {
  if (!Number.isFinite(seconds)) {
    return NO_DATA;
  }
  const total = Math.max(0, Math.ceil(seconds));
  const hours = Math.floor(total / 3600);
  const minutes = Math.floor((total % 3600) / 60);
  const rest = String(total % 60).padStart(2, '0');
  return hours > 0 ? `${hours}:${String(minutes).padStart(2, '0')}:${rest}` : `${minutes}:${rest}`;
}

/**
 * Metres in the units of the game's HUD: "950 m", "12.3 km", "4.20 Mm", "41.80 Gm".
 * The unit is picked on the unrounded value. This one rule rounds as JavaScript's
 * `toFixed` does. format.rs:213-236 (distance, to_fixed).
 */
export function distance(metres: number): string {
  if (!Number.isFinite(metres)) {
    return NO_DATA;
  }
  const value = metres > 0 ? metres : 0;
  if (value >= 1e9) {
    return `${(value / 1e9).toFixed(2)} Gm`;
  }
  if (value >= 1e6) {
    return `${(value / 1e6).toFixed(2)} Mm`;
  }
  if (value >= 1e3) {
    return `${(value / 1e3).toFixed(1)} km`;
  }
  return `${value.toFixed(0)} m`;
}

/**
 * The name of an enum value as the catalog shows it: the schema's name without the
 * enum's prefix, with spaces for underscores. `VEHICLE_MASTER_MODE_NAVIGATION` with the
 * prefix `VEHICLE_MASTER_MODE_` gives "NAVIGATION". `unspecified` is the text for the
 * zero value: "UNKNOWN" unless the catalog entry names another. format.rs:93-107.
 */
export function enumWord(name: string, prefix: string, unspecified = 'UNKNOWN'): string {
  const short = name.startsWith(prefix) ? name.slice(prefix.length) : name;
  return short === 'UNSPECIFIED' ? unspecified : short.replaceAll('_', ' ');
}

/** A name as the catalog shows it: trimmed, and `NO_NAME` when empty. format.rs:85-92. */
export function nameWord(text: string): string {
  const trimmed = text.trim();
  return trimmed === '' ? NO_NAME : trimmed;
}

/**
 * Where a reading stands against the catalog's low limits (`low = { warning, danger }`,
 * in the units shown): at or below a limit, the reading has that level.
 */
export function lowLevel(shown: number, limits: { warning: number; danger: number }): 'ok' | 'warning' | 'danger' {
  if (shown <= limits.danger) {
    return 'danger';
  }
  return shown <= limits.warning ? 'warning' : 'ok';
}
