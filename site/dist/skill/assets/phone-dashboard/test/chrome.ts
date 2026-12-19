// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

/**
 * Drives a headless Chrome for the tests: opens the page at the size of a phone, reads
 * what it shows and saves pictures of it.
 *
 * Chrome is spoken to over its own remote debugging protocol, through the WebSocket that
 * Node has built in, so the tests need no package for it. Chrome runs without a window
 * and with a profile folder of its own, apart from the Chrome you use.
 */

import { spawn } from 'node:child_process';
import type { ChildProcess } from 'node:child_process';
import { existsSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const KNOWN_PLACES = [
  '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
  'C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe',
  'C:\\Program Files (x86)\\Google\\Chrome\\Application\\chrome.exe',
  'C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe',
  '/usr/bin/google-chrome',
  '/usr/bin/chromium',
  '/usr/bin/chromium-browser',
];

/** Where Chrome is: the environment variable CHROME, else the usual places. `null` when it is not found. */
export function findChrome(): string | null {
  const named = process.env.CHROME;
  if (named !== undefined && named !== '') {
    return existsSync(named) ? named : null;
  }
  return KNOWN_PLACES.find((place) => existsSync(place)) ?? null;
}

type Waiting = { resolve: (value: Record<string, unknown>) => void; reject: (error: Error) => void };
type Message = {
  id?: number;
  method?: string;
  sessionId?: string;
  params?: Record<string, unknown>;
  result?: Record<string, unknown>;
  error?: { message: string };
};

export class Chrome {
  private nextId = 1;
  private readonly waiting = new Map<number, Waiting>();
  private readonly pages = new Map<string, Page>();
  private readonly child: ChildProcess;
  private readonly socket: WebSocket;
  private readonly profile: string;

  private constructor(child: ChildProcess, socket: WebSocket, profile: string) {
    this.child = child;
    this.socket = socket;
    this.profile = profile;
    // Never left running, also when the tests end early.
    process.once('exit', () => child.kill());
    socket.addEventListener('message', (event) => {
      const message = JSON.parse(String(event.data)) as Message;
      if (message.id !== undefined) {
        const waiting = this.waiting.get(message.id);
        this.waiting.delete(message.id);
        if (message.error !== undefined) {
          waiting?.reject(new Error(message.error.message));
        } else {
          waiting?.resolve(message.result ?? {});
        }
      } else if (message.sessionId !== undefined && message.method !== undefined) {
        this.pages.get(message.sessionId)?.heard(message.method, message.params ?? {});
      }
    });
  }

  static async start(program: string): Promise<Chrome> {
    const profile = mkdtempSync(join(tmpdir(), 'dashboard-test-chrome-'));
    const child = spawn(
      program,
      [
        '--headless=new',
        '--remote-debugging-port=0',
        `--user-data-dir=${profile}`,
        '--no-first-run',
        '--no-default-browser-check',
        '--disable-extensions',
        '--disable-background-networking',
        '--disable-component-update',
        '--disable-sync',
        '--hide-scrollbars',
        '--mute-audio',
        'about:blank',
      ],
      { stdio: ['ignore', 'ignore', 'pipe'] },
    );
    const address = await new Promise<string>((resolve, reject) => {
      let heard = '';
      const timer = setTimeout(() => reject(new Error(`Chrome did not start: ${heard.slice(-400)}`)), 20_000);
      child.stderr?.on('data', (chunk: Buffer) => {
        heard += chunk.toString();
        const found = /DevTools listening on (ws:\/\/\S+)/.exec(heard);
        if (found?.[1] !== undefined) {
          clearTimeout(timer);
          resolve(found[1]);
        }
      });
      child.on('exit', () => reject(new Error(`Chrome ended at once: ${heard.slice(-400)}`)));
    });
    const socket = new WebSocket(address);
    await new Promise<void>((resolve, reject) => {
      socket.addEventListener('open', () => resolve());
      socket.addEventListener('error', () => reject(new Error('Chrome refused the debugging connection')));
    });
    return new Chrome(child, socket, profile);
  }

  send(method: string, params: Record<string, unknown> = {}, sessionId?: string): Promise<Record<string, unknown>> {
    const id = this.nextId;
    this.nextId += 1;
    return new Promise((resolve, reject) => {
      this.waiting.set(id, { resolve, reject });
      this.socket.send(JSON.stringify({ id, method, params, ...(sessionId === undefined ? {} : { sessionId }) }));
    });
  }

  /**
   * Opens a page as a new device would: with no cookies of an earlier page, unless
   * `sameDeviceAs` names a page whose cookies it shares.
   */
  async open(url: string, size: { width: number; height: number; scale?: number }, sameDeviceAs?: Page): Promise<Page> {
    const device =
      sameDeviceAs?.device ?? String((await this.send('Target.createBrowserContext')).browserContextId);
    const { targetId } = await this.send('Target.createTarget', { url: 'about:blank', browserContextId: device });
    const { sessionId } = await this.send('Target.attachToTarget', { targetId, flatten: true });
    const page = new Page(this, String(sessionId), String(targetId), device);
    this.pages.set(String(sessionId), page);
    await page.send('Page.enable');
    await page.send('Runtime.enable');
    await page.send('Log.enable');
    await page.resize(size.width, size.height, size.scale);
    // Still pictures: no blinking, no sliding bars.
    await page.send('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-reduced-motion', value: 'reduce' }] });
    await page.send('Page.navigate', { url });
    return page;
  }

  forget(page: Page): void {
    this.pages.delete(page.sessionId);
  }

  async close(): Promise<void> {
    try {
      await Promise.race([this.send('Browser.close'), new Promise((resolve) => setTimeout(resolve, 2_000))]);
    } catch {
      // It is going away anyway.
    }
    this.socket.close();
    this.child.kill();
    await new Promise((resolve) => setTimeout(resolve, 200));
    rmSync(this.profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
  }
}

export class Page {
  /** What the page wrote to the console as an error, and errors of its script. */
  readonly problems: string[] = [];
  readonly sessionId: string;
  readonly device: string;
  private readonly chrome: Chrome;
  private readonly targetId: string;

  constructor(chrome: Chrome, sessionId: string, targetId: string, device: string) {
    this.chrome = chrome;
    this.sessionId = sessionId;
    this.targetId = targetId;
    this.device = device;
  }

  send(method: string, params: Record<string, unknown> = {}): Promise<Record<string, unknown>> {
    return this.chrome.send(method, params, this.sessionId);
  }

  heard(method: string, params: Record<string, unknown>): void {
    if (method === 'Runtime.exceptionThrown') {
      const details = params.exceptionDetails as { text?: string; exception?: { description?: string } };
      this.problems.push(details.exception?.description ?? details.text ?? 'an error in the script');
    } else if (method === 'Log.entryAdded') {
      const entry = params.entry as { level: string; text: string; url?: string };
      if (entry.level === 'error') {
        this.problems.push(`${entry.text} ${entry.url ?? ''}`.trim());
      }
    }
  }

  /** Sets the size of the screen, in the points a phone reports. A picture has `scale` times as many pixels each way. */
  async resize(width: number, height: number, scale = 2): Promise<void> {
    await this.send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: scale, mobile: true });
    await this.send('Emulation.setTouchEmulationEnabled', { enabled: true });
  }

  /** Runs an expression in the page and returns its value. */
  async evaluate<T>(expression: string): Promise<T> {
    const answer = await this.send('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true });
    if (answer.exceptionDetails !== undefined) {
      throw new Error(`The page could not run: ${expression}`);
    }
    return (answer.result as { value: T }).value;
  }

  /** The text a person sees on the page now: hidden parts are left out. */
  text(): Promise<string> {
    return this.evaluate<string>('document.body === null ? "" : document.body.innerText');
  }

  /** Which screen of the page shows now: starting, pairing, notice, instruments or program-lost. */
  screen(): Promise<string> {
    return this.evaluate<string>('document.body === null ? "" : document.body.dataset.screen ?? ""');
  }

  /** Waits until the text on the page holds `expected`, and returns the whole text. */
  async sees(expected: string | RegExp, timeoutMs = 8_000): Promise<string> {
    const deadline = Date.now() + timeoutMs;
    for (;;) {
      const text = await this.text();
      if (typeof expected === 'string' ? text.includes(expected) : expected.test(text)) {
        return text;
      }
      if (Date.now() > deadline) {
        throw new Error(`The page never showed ${String(expected)}. It shows:\n${text}`);
      }
      await new Promise((resolve) => setTimeout(resolve, 50));
    }
  }

  /** Types into the field with this id, as a person would. */
  async type(id: string, text: string): Promise<void> {
    await this.evaluate(`document.getElementById(${JSON.stringify(id)}).focus()`);
    await this.send('Input.insertText', { text });
  }

  /** Saves a picture of the page. */
  async picture(file: string): Promise<void> {
    const { data } = await this.send('Page.captureScreenshot', { format: 'png' });
    writeFileSync(file, Buffer.from(String(data), 'base64'));
  }

  async close(): Promise<void> {
    this.chrome.forget(this);
    await this.chrome.send('Target.closeTarget', { targetId: this.targetId });
  }
}
