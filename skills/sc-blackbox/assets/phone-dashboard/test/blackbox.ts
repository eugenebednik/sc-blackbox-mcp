// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

/**
 * Starts sc-blackbox-mcp and calls its tools, for the tests.
 *
 * sc-blackbox-mcp is an MCP server: a program that offers tools over standard input and
 * output, one JSON message per line. The tests use its fake game tools
 * (telemetry_mock_start, telemetry_mock_reconfigure, telemetry_mock_status,
 * telemetry_mock_stop) to make the fake game fail in the ways a client must survive.
 */

import { spawn, spawnSync } from 'node:child_process';
import type { ChildProcessWithoutNullStreams } from 'node:child_process';
import { existsSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { createInterface } from 'node:readline';

const PROGRAM = process.platform === 'win32' ? 'sc-blackbox-mcp.exe' : 'sc-blackbox-mcp';

/**
 * Where the sc-blackbox-mcp program is: the environment variable SC_BLACKBOX_MCP, else a
 * build in this repository, else the one on the PATH.
 */
export function findProgram(): string {
  const named = process.env.SC_BLACKBOX_MCP;
  if (named !== undefined && named !== '') {
    if (!existsSync(named)) {
      throw new Error(`SC_BLACKBOX_MCP names ${named}, but there is no such file.`);
    }
    return named;
  }
  for (const build of ['release', 'debug']) {
    const built = fileURLToPath(new URL(`../../../target/${build}/${PROGRAM}`, import.meta.url));
    if (existsSync(built)) {
      return built;
    }
  }
  if (spawnSync(PROGRAM, ['--version'], { stdio: 'ignore' }).status === 0) {
    return PROGRAM;
  }
  throw new Error(
    'The tests need the sc-blackbox-mcp program. Install it, or build it with "cargo build --release" ' +
      'in the repository, or set SC_BLACKBOX_MCP to the path of the program.',
  );
}

type Pending = { resolve: (value: unknown) => void; reject: (error: Error) => void };

/** One running sc-blackbox-mcp, started without --live: it can reach only the fake game. */
export class Blackbox {
  private readonly child: ChildProcessWithoutNullStreams;
  private readonly pending = new Map<number, Pending>();
  private nextId = 1;

  private constructor(child: ChildProcessWithoutNullStreams) {
    this.child = child;
    createInterface({ input: child.stdout }).on('line', (line) => {
      const message = JSON.parse(line) as { id?: number; result?: unknown; error?: { message: string } };
      const waiting = message.id === undefined ? undefined : this.pending.get(message.id);
      if (message.id === undefined || waiting === undefined) {
        return;
      }
      this.pending.delete(message.id);
      if (message.error !== undefined) {
        waiting.reject(new Error(message.error.message));
      } else {
        waiting.resolve(message.result);
      }
    });
    child.on('exit', () => {
      for (const waiting of this.pending.values()) {
        waiting.reject(new Error('sc-blackbox-mcp ended'));
      }
      this.pending.clear();
    });
  }

  static async start(): Promise<Blackbox> {
    // Tests reach no site: the program's daily version check is off.
    const child = spawn(findProgram(), [], {
      stdio: ['pipe', 'pipe', 'pipe'],
      env: { ...process.env, SC_BLACKBOX_VERSION_CHECK: 'off' },
    });
    child.stderr.resume();
    const blackbox = new Blackbox(child);
    await blackbox.request('initialize', {
      protocolVersion: '2025-06-18',
      capabilities: {},
      clientInfo: { name: 'example-tests', version: '0.1.0' },
    });
    blackbox.send({ jsonrpc: '2.0', method: 'notifications/initialized' });
    return blackbox;
  }

  /** Calls a tool and returns its answer as an object. Throws when the tool reports an error. */
  async call<T = Record<string, unknown>>(tool: string, args: Record<string, unknown> = {}): Promise<T> {
    const result = (await this.request('tools/call', { name: tool, arguments: args })) as {
      content: { text: string }[];
      isError?: boolean;
    };
    const text = result.content[0]?.text ?? '';
    if (result.isError === true) {
      throw new Error(`${tool} failed: ${text}`);
    }
    return JSON.parse(text) as T;
  }

  /** Starts a fake game and returns its address. Stops the one that runs, if any: there is one at a time. */
  async startFakeGame(settings: Record<string, unknown> = {}): Promise<string> {
    await this.stopFakeGame();
    const started = await this.call<{ address: string }>('telemetry_mock_start', settings);
    return started.address;
  }

  async stopFakeGame(): Promise<void> {
    const status = await this.call<{ running: boolean }>('telemetry_mock_status');
    if (status.running) {
      await this.call('telemetry_mock_stop');
    }
  }

  close(): void {
    this.child.stdin.end();
    this.child.kill();
  }

  private send(message: Record<string, unknown>): void {
    this.child.stdin.write(`${JSON.stringify(message)}\n`);
  }

  private request(method: string, params: Record<string, unknown>): Promise<unknown> {
    const id = this.nextId;
    this.nextId += 1;
    return new Promise((resolve, reject) => {
      this.pending.set(id, { resolve, reject });
      this.send({ jsonrpc: '2.0', id, method, params });
    });
  }
}

/** Waits until `check` returns something other than `false`, `null` or `undefined`. */
export async function until<T>(
  what: string,
  check: () => T | false | null | undefined | Promise<T | false | null | undefined>,
  timeoutMs = 5_000,
): Promise<T> {
  const deadline = Date.now() + timeoutMs;
  for (;;) {
    const value = await check();
    if (value !== false && value !== null && value !== undefined) {
      return value;
    }
    if (Date.now() > deadline) {
      throw new Error(`Timed out after ${timeoutMs} ms waiting for: ${what}`);
    }
    await sleep(20);
  }
}

export function sleep(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}
