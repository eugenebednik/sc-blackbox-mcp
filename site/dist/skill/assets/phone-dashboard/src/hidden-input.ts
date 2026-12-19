// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

/**
 * Asks for a line in the terminal without showing what is typed or pasted.
 * Used for the game's passphrase, so that it never appears on the screen or in a log.
 */

/** Whether a person can type here: standard input and output are both a terminal. */
export function canAsk(): boolean {
  return process.stdin.isTTY === true && process.stdout.isTTY === true;
}

/**
 * Prints `prompt`, reads one line with the echo off, and returns it.
 * Rejects when there is no terminal, and when the person presses Ctrl-C.
 */
export function askHidden(prompt: string): Promise<string> {
  return new Promise((resolve, reject) => {
    if (!canAsk()) {
      reject(new Error('there is no terminal to ask in'));
      return;
    }
    const input = process.stdin;
    let text = '';

    const finish = (): void => {
      input.off('data', onData);
      input.setRawMode(false);
      input.pause();
      process.stdout.write('\n');
    };

    const onData = (chunk: Buffer): void => {
      for (const character of chunk.toString('utf8')) {
        if (character === '\r' || character === '\n') {
          finish();
          resolve(text);
          return;
        }
        if (character === '\u0003') {
          // Ctrl-C
          finish();
          reject(new Error('cancelled'));
          return;
        }
        if (character === '\u007f' || character === '\b') {
          text = text.slice(0, -1);
        } else if (character >= ' ') {
          text += character;
        }
      }
    };

    process.stdout.write(prompt);
    // Raw mode: the terminal sends each key to this program and shows nothing itself.
    input.setRawMode(true);
    input.resume();
    input.on('data', onData);
  });
}
