// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

/**
 * The small web server that shows the page to the player's own devices.
 *
 * What it offers, and nothing more:
 *
 *   GET  /            the page (it holds no telemetry)
 *   GET  /session     whether this device is paired
 *   POST /pair        the pairing code, typed on the device
 *   GET  /events      the values the page shows, as they change (paired devices only)
 *
 * There is no address here that triggers anything in the game. The server only sends.
 *
 * It listens on one address of this PC. It answers only requests that come from the home
 * network or from this PC, and only when they were sent to that very address.
 */

import { readFileSync } from 'node:fs';
import { createServer } from 'node:http';
import type { IncomingMessage, Server, ServerResponse } from 'node:http';
import { join } from 'node:path';

import type { Model } from './dashboard-model.ts';
import { isHomeAddress, isThisPc, plainAddress } from './home-network.ts';
import type { Pairing } from './pairing.ts';

/** The cookie that holds a paired device's key. */
const COOKIE = 'dashboard_key';
/** A paired device stays paired for a year, or until --forget-devices. */
const COOKIE_SECONDS = 365 * 24 * 60 * 60;
/** A short message is sent this often, so that a device notices when the connection is lost. */
const HEARTBEAT_MS = 10_000;
/** More open pages than this at once are refused. */
export const MAX_LISTENERS = 16;

/** The files of the page. Nothing else on the disk can be asked for. */
const FILES: Record<string, { file: string; type: string }> = {
  '/': { file: 'index.html', type: 'text/html; charset=utf-8' },
  '/app.css': { file: 'app.css', type: 'text/css; charset=utf-8' },
  '/app.js': { file: 'app.js', type: 'text/javascript; charset=utf-8' },
  '/manifest.webmanifest': { file: 'manifest.webmanifest', type: 'application/manifest+json' },
  '/icon.svg': { file: 'icon.svg', type: 'image/svg+xml' },
  '/icon-180.png': { file: 'icon-180.png', type: 'image/png' },
  '/icon-512.png': { file: 'icon-512.png', type: 'image/png' },
};

/**
 * What every answer carries. The page may load only its own files and talk only to this
 * server: nothing from the internet, and nothing to it.
 */
const HEADERS = {
  'Content-Security-Policy':
    "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self'; connect-src 'self'; " +
    "manifest-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'",
  'X-Content-Type-Options': 'nosniff',
  'Referrer-Policy': 'no-referrer',
  'Cache-Control': 'no-store',
};

export type WebServerOptions = {
  host: string;
  port: number;
  pairing: Pairing;
  /** The folder with the files of the page. */
  publicDir: string;
  /** Called when a device was paired, with the address it came from. Its code is used up then. */
  onPaired?: (from: string) => void;
};

/**
 * What a browser puts into its Host and Origin headers for a page at this address. It leaves
 * the port out when it is 80, the one that http stands for.
 */
export function addressInHeaders(host: string, port: number): { host: string; origin: string } {
  const address = new URL(`http://${host}:${port}/`);
  return { host: address.host, origin: address.origin };
}

export class WebServer {
  private readonly server: Server;
  private readonly options: WebServerOptions;
  private readonly files = new Map<string, { body: Buffer; type: string }>();
  private readonly listeners = new Set<ServerResponse>();
  private readonly expected: { host: string; origin: string };
  private readonly heartbeat: NodeJS.Timeout;
  private modelJson: string | null = null;

  constructor(options: WebServerOptions) {
    this.options = options;
    this.expected = addressInHeaders(options.host, options.port);
    for (const [path, { file, type }] of Object.entries(FILES)) {
      this.files.set(path, { body: readFileSync(join(options.publicDir, file)), type });
    }
    this.server = createServer((request, response) => {
      try {
        this.answer(request, response);
      } catch {
        this.text(response, 500, 'The dashboard program failed to answer.');
      }
    });
    this.heartbeat = setInterval(() => {
      for (const listener of this.listeners) {
        if (!listener.writableNeedDrain) {
          listener.write('event: beat\ndata: 1\n\n');
        }
      }
    }, HEARTBEAT_MS);
    this.heartbeat.unref();
  }

  /** The address of the page. */
  get url(): string {
    return `http://${this.options.host}:${this.options.port}`;
  }

  /** How many devices are showing the instruments now. */
  get listenerCount(): number {
    return this.listeners.size;
  }

  /** Starts listening, on the one address and no other. */
  listen(): Promise<void> {
    return new Promise((resolve, reject) => {
      this.server.once('error', reject);
      this.server.listen(this.options.port, this.options.host, () => {
        this.server.off('error', reject);
        resolve();
      });
    });
  }

  /** Gives every paired device the new state, if it differs from the last one sent. */
  publish(model: Model): void {
    const json = JSON.stringify(model);
    if (json === this.modelJson) {
      return;
    }
    this.modelJson = json;
    for (const listener of this.listeners) {
      this.send(listener);
    }
  }

  close(): Promise<void> {
    clearInterval(this.heartbeat);
    for (const listener of this.listeners) {
      listener.end();
    }
    this.listeners.clear();
    return new Promise((resolve) => {
      this.server.close(() => resolve());
      this.server.closeAllConnections();
    });
  }

  private send(listener: ServerResponse): void {
    // A device that does not read, such as a phone that sleeps, gets nothing more until it
    // has read what is on its way. Then it gets the newest state: see events().
    if (this.modelJson !== null && !listener.writableNeedDrain) {
      // `now` is this PC's clock, so that the device can count down to `retryAt` with its own.
      listener.write(`event: model\ndata: {"now":${Date.now()},"model":${this.modelJson}}\n\n`);
    }
  }

  private answer(request: IncomingMessage, response: ServerResponse): void {
    const from = plainAddress(request.socket.remoteAddress);
    if (!isHomeAddress(from) && !isThisPc(from)) {
      this.text(response, 403, 'This page is only for devices on the home network.');
      return;
    }
    // A request that names another host was not meant for this page.
    if (request.headers.host !== this.expected.host) {
      this.text(response, 421, `Open the page at ${this.url}`);
      return;
    }
    const path = (request.url ?? '/').split('?')[0] ?? '/';

    if (request.method === 'POST' && path === '/pair') {
      this.pair(request, response, from);
      return;
    }
    if (request.method !== 'GET') {
      this.text(response, 405, 'This page only shows values.');
      return;
    }
    if (path === '/session') {
      this.json(response, 200, { paired: this.paired(request), full: this.listeners.size >= MAX_LISTENERS });
      return;
    }
    if (path === '/events') {
      this.events(request, response);
      return;
    }
    const file = this.files.get(path);
    if (file === undefined) {
      this.text(response, 404, 'There is nothing at this address.');
      return;
    }
    response.writeHead(200, { ...HEADERS, 'Content-Type': file.type, 'Content-Length': file.body.length });
    response.end(file.body);
  }

  private paired(request: IncomingMessage): boolean {
    for (const part of (request.headers.cookie ?? '').split(';')) {
      const [name, value] = part.trim().split('=');
      if (name === COOKIE) {
        return this.options.pairing.isPaired(value);
      }
    }
    return false;
  }

  private pair(request: IncomingMessage, response: ServerResponse, from: string): void {
    // Only the page itself may send the code: not a page of another site open on the device.
    if (request.headers.origin !== this.expected.origin) {
      this.text(response, 403, 'The code must be typed into the page itself.');
      return;
    }
    let body = '';
    let tooLong = false;
    request.setEncoding('utf8');
    request.on('data', (chunk: string) => {
      body += chunk;
      if (body.length > 256) {
        tooLong = true;
        body = '';
      }
    });
    request.on('end', () => {
      let code = '';
      try {
        const sent = JSON.parse(tooLong ? '{}' : body) as { code?: unknown };
        code = typeof sent.code === 'string' ? sent.code : '';
      } catch {
        code = '';
      }
      const result = this.options.pairing.tryCode(code, from);
      if (result.ok) {
        response.setHeader(
          'Set-Cookie',
          `${COOKIE}=${result.key}; Max-Age=${COOKIE_SECONDS}; Path=/; HttpOnly; SameSite=Strict`,
        );
        this.json(response, 200, { paired: true });
        this.options.onPaired?.(from);
      } else if (result.reason === 'wrong') {
        this.json(response, 403, { paired: false, reason: 'wrong', tries_left: result.triesLeft });
      } else if (result.reason === 'expired') {
        this.json(response, 403, { paired: false, reason: 'expired' });
      } else {
        this.json(response, 429, { paired: false, reason: 'locked', wait_seconds: Math.ceil(result.waitMs / 1000) });
      }
    });
  }

  private events(request: IncomingMessage, response: ServerResponse): void {
    if (!this.paired(request)) {
      this.text(response, 401, 'This device is not paired.');
      return;
    }
    if (this.listeners.size >= MAX_LISTENERS) {
      this.text(response, 503, 'Too many devices are showing the dashboard.');
      return;
    }
    response.writeHead(200, { ...HEADERS, 'Content-Type': 'text/event-stream; charset=utf-8', Connection: 'keep-alive' });
    response.write('retry: 2000\n\n');
    this.listeners.add(response);
    this.send(response);
    response.on('drain', () => this.send(response));
    response.on('close', () => this.listeners.delete(response));
  }

  private json(response: ServerResponse, status: number, body: unknown): void {
    response.writeHead(status, { ...HEADERS, 'Content-Type': 'application/json; charset=utf-8' });
    response.end(JSON.stringify(body));
  }

  private text(response: ServerResponse, status: number, body: string): void {
    response.writeHead(status, { ...HEADERS, 'Content-Type': 'text/plain; charset=utf-8' });
    response.end(`${body}\n`);
  }
}
