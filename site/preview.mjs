#!/usr/bin/env node
// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

// Shows the built site on this computer, answered the way site/serving.md asks of the
// real web server: the same kinds of file, the same headers.
//
//   node site/preview.mjs          serves site/dist at http://127.0.0.1:8480
//   node site/preview.mjs 9000     the same on another port
//
// It is for looking at the pages and for trying what serving.md says. It listens on
// this computer only and is not the server of the live site: that one is in another
// project. Build the site first: node site/build.mjs. Ctrl-C stops it.

import { createHash } from 'node:crypto';
import { existsSync, readFileSync, statSync } from 'node:fs';
import { createServer } from 'node:http';
import path from 'node:path';
import process from 'node:process';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const dist = path.join(here, 'dist');
const skill = path.join(here, '..', 'skills', 'sc-blackbox');
const port = Number(process.argv[2] ?? 8480);

if (!Number.isInteger(port) || port < 1 || port > 65535) {
  console.error(`"${process.argv[2]}" is not a port. Give a number from 1 to 65535, or nothing for 8480.`);
  process.exit(2);
}
if (!existsSync(path.join(dist, 'index.html'))) {
  console.error('There is no site/dist/index.html yet. Build the site first: node site/build.mjs');
  process.exit(2);
}

/** The headers every answer carries. Strict-Transport-Security is left out: this is plain http. */
const ALWAYS = {
  'Content-Security-Policy': "default-src 'none'; style-src 'self'; script-src 'self'; img-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'",
  'X-Content-Type-Options': 'nosniff',
  'X-Frame-Options': 'DENY',
  'Referrer-Policy': 'strict-origin-when-cross-origin',
  'Permissions-Policy': 'camera=(), geolocation=(), microphone=()',
  'Cross-Origin-Opener-Policy': 'same-origin',
};
/** A copy may be kept, but only used after asking whether it is still the newest. */
const KEEP = 'no-cache';

const KINDS = {
  '.html': 'text/html; charset=utf-8',
  '.md': 'text/markdown; charset=utf-8',
  '.txt': 'text/plain; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.xml': 'application/xml; charset=utf-8',
  '.png': 'image/png',
};

/** What kind a file is sent as. Under /skill/ only the lists are pages; the skill's own files are text. */
function kindOf(inside) {
  const ending = path.extname(inside);
  if (inside === 'llms.txt') {
    return KINDS['.md'];
  }
  if (inside.startsWith('skill/')) {
    if (ending === '.md' || ending === '.png') {
      return KINDS[ending];
    }
    const own = existsSync(path.join(skill, ...inside.slice('skill/'.length).split('/')));
    return ending === '.html' && !own ? KINDS['.html'] : KINDS['.txt'];
  }
  return KINDS[ending] ?? 'application/octet-stream';
}

function answer(response, status, headers, body, head) {
  response.writeHead(status, { ...ALWAYS, ...headers, 'Content-Length': Buffer.byteLength(body) });
  response.end(head ? undefined : body);
}

/** Sends a file, or only "you have the newest" when the asker names the copy it holds. */
function send(request, response, file, headers, head) {
  const body = readFileSync(file);
  const mark = `"${createHash('sha256').update(body).digest('hex').slice(0, 16)}"`;
  if (request.headers['if-none-match'] === mark) {
    response.writeHead(304, { ...ALWAYS, 'Cache-Control': KEEP, ETag: mark });
    response.end();
    return;
  }
  answer(response, 200, { ...headers, 'Cache-Control': KEEP, ETag: mark }, body, head);
}

const server = createServer((request, response) => {
  const head = request.method === 'HEAD';
  const text = { 'Content-Type': KINDS['.txt'], 'Cache-Control': 'no-store' };
  if (request.method !== 'GET' && !head) {
    answer(response, 405, { ...text, Allow: 'GET, HEAD' }, 'This site can only be read.\n', false);
    return;
  }
  let asked;
  try {
    asked = decodeURIComponent(new URL(request.url, 'http://127.0.0.1').pathname);
  } catch {
    asked = '/\0';
  }
  const parts = asked.split('/').filter((part) => part !== '');
  const inside = parts.join('/');
  const file = path.join(dist, ...parts);
  const safe = !parts.some((part) => part === '..' || part.startsWith('.') || part.includes('\0') || part.includes('\\'));
  const found = safe && existsSync(file) ? statSync(file) : null;

  if (found !== null && found.isDirectory()) {
    if (!asked.endsWith('/')) {
      answer(response, 301, { ...text, Location: `${asked}/` }, `This is a folder. Its address is ${asked}/\n`, head);
      return;
    }
    const list = inside === '' ? 'index.html' : `${inside}/index.html`;
    // A folder is answered with the page the build wrote for it, never with a file of the skill.
    if (existsSync(path.join(dist, ...list.split('/'))) && kindOf(list) === KINDS['.html']) {
      send(request, response, path.join(dist, ...list.split('/')), { 'Content-Type': KINDS['.html'] }, head);
      return;
    }
  } else if (found !== null && !asked.endsWith('/')) {
    const kind = kindOf(inside);
    const open = /^text\/(markdown|plain)/.test(kind) ? { 'Access-Control-Allow-Origin': '*' } : {};
    send(request, response, file, { 'Content-Type': kind, ...open }, head);
    return;
  }
  answer(response, 404, text, `There is nothing at ${asked} on this site.\n`, head);
});

server.on('error', (error) => {
  if (error.code === 'EADDRINUSE') {
    console.error(`Port ${port} is in use. Name another one: node site/preview.mjs ${port + 1}`);
  } else {
    console.error(`The preview could not start: ${error.message}`);
  }
  process.exit(1);
});

server.listen(port, '127.0.0.1', () => {
  console.log(`Serving site/dist at http://127.0.0.1:${port}`);
  console.log('  Answered as site/serving.md asks of the real web server. Only this computer can reach it.');
  console.log('  Press Ctrl-C to stop.');
});
