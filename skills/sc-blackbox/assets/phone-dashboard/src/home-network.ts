// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

/**
 * Which address of this PC the page is served on, and who may ask for it.
 *
 * The page is for the player's own devices on the home network. So the program listens on
 * one address only, and that address must be a home-network address: one of the ranges set
 * aside for private networks (10.x.x.x, 172.16.x.x to 172.31.x.x, 192.168.x.x). An address
 * of that kind cannot be reached from the internet directly.
 */

import { networkInterfaces } from 'node:os';

function octets(address: string): number[] | null {
  const match = /^(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3})$/.exec(address);
  if (match === null) {
    return null;
  }
  const parts = match.slice(1).map(Number);
  return parts.every((part) => part <= 255) ? parts : null;
}

/** Whether this is an IPv4 address of a private network (RFC 1918). */
export function isHomeAddress(address: string): boolean {
  const parts = octets(address);
  if (parts === null) {
    return false;
  }
  const [a = 0, b = 0] = parts;
  return a === 10 || (a === 172 && b >= 16 && b <= 31) || (a === 192 && b === 168);
}

/** Whether this is an address of this PC itself (127.x.x.x). */
export function isThisPc(address: string): boolean {
  const parts = octets(address);
  return parts !== null && parts[0] === 127;
}

/** The IPv4 form of the address a request came from: Node writes some as `::ffff:192.168.1.5`. */
export function plainAddress(remote: string | undefined): string {
  return (remote ?? '').replace(/^::ffff:/i, '');
}

/** Network adapters that are not the home network: virtual machines, containers and tunnels. */
const NOT_THE_HOME_NETWORK = /vethernet|wsl|hyper-v|virtualbox|vmware|vmnet|docker|bridge|utun|tun\d|tap\d|tailscale|zerotier|wireguard|loopback/i;

export type Adapter = { name: string; address: string };

/** The home-network addresses of this PC, the most likely one first. */
export function homeAddresses(interfaces: NodeJS.Dict<{ address: string; family: string | number; internal: boolean }[]> = networkInterfaces()): Adapter[] {
  const found: Adapter[] = [];
  for (const [name, entries] of Object.entries(interfaces)) {
    for (const entry of entries ?? []) {
      const ipv4 = entry.family === 'IPv4' || entry.family === 4;
      if (ipv4 && !entry.internal && isHomeAddress(entry.address)) {
        found.push({ name, address: entry.address });
      }
    }
  }
  // Most home routers give out 192.168.x.x. Adapters of virtual machines go last.
  const rank = (adapter: Adapter): number => {
    const range = adapter.address.startsWith('192.168.') ? 0 : adapter.address.startsWith('10.') ? 1 : 2;
    return (NOT_THE_HOME_NETWORK.test(adapter.name) ? 10 : 0) + range;
  };
  return found.sort((a, b) => rank(a) - rank(b));
}

export type HostChoice =
  | { ok: true; host: string; others: Adapter[]; onlyThisPc: boolean }
  | { ok: false; message: string };

/**
 * The address to listen on. `asked` is what the person named with --host, or `null`.
 * A named address must be a home-network address of this PC, or 127.0.0.1 to try the page
 * on the PC itself.
 */
export function chooseHost(asked: string | null, adapters: Adapter[] = homeAddresses()): HostChoice {
  if (asked !== null) {
    if (isThisPc(asked)) {
      return { ok: true, host: asked, others: [], onlyThisPc: true };
    }
    if (!isHomeAddress(asked)) {
      return {
        ok: false,
        message:
          `${asked} is not a home-network address. This program serves the page only on a home network: ` +
          'an address that starts with 192.168., 10. or 172.16. to 172.31.',
      };
    }
    if (!adapters.some((adapter) => adapter.address === asked)) {
      const have = adapters.map((adapter) => adapter.address).join(', ');
      return {
        ok: false,
        message:
          `${asked} is not an address of this PC.` +
          (have === '' ? ' This PC has no home-network address now.' : ` Its home-network addresses: ${have}.`),
      };
    }
    return { ok: true, host: asked, others: adapters.filter((adapter) => adapter.address !== asked), onlyThisPc: false };
  }
  const [first, ...others] = adapters;
  if (first === undefined) {
    return {
      ok: false,
      message:
        'This PC has no home-network address now. Connect it to your home network (Wi-Fi or cable) and start again. ' +
        'To try the page on this PC only, start with --host 127.0.0.1.',
    };
  }
  return { ok: true, host: first.address, others, onlyThisPc: false };
}
