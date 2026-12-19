// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

/**
 * Draws the two PNG icons from public/icon.svg, with headless Chrome.
 * Run it again after changing the SVG: node test/make-icons.ts
 *
 * A phone wants a PNG for the icon on its home screen; the SVG is the drawing they come from.
 */

import { fileURLToPath, pathToFileURL } from 'node:url';

import { Chrome, findChrome } from './chrome.ts';

const program = findChrome();
if (program === null) {
  throw new Error('Chrome was not found. Set the environment variable CHROME to the path of its program.');
}
const drawing = fileURLToPath(new URL('../public/icon.svg', import.meta.url));
const chrome = await Chrome.start(program);
try {
  for (const size of [180, 512]) {
    const page = await chrome.open(pathToFileURL(drawing).href, { width: size, height: size });
    await page.resize(size, size, 1);
    await new Promise((resolve) => setTimeout(resolve, 400));
    const file = fileURLToPath(new URL(`../public/icon-${size}.png`, import.meta.url));
    await page.picture(file);
    console.log(`Wrote ${file}`);
    await page.close();
  }
} finally {
  await chrome.close();
}
