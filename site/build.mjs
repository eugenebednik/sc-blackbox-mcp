#!/usr/bin/env node
// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

// Builds the site, site/dist, from the repository's own documents.
//
//   node site/build.mjs
//
// The site is the page an agent is sent to with "Install SC Blackbox for me. Follow the
// instructions at <address>". Nothing on it is written twice: the build takes the
// install steps from docs/install-for-agents.md, the page for each agent from
// docs/agents/, the skill from skills/sc-blackbox/, and two paragraphs from README.md.
// So the site cannot say something other than the documents.
//
// The front page holds the rules and the steps, and links the page for each agent: an
// agent's tool to read a page cuts a long one or sums it up, so the front page stays short
// enough to be read whole (FRONT_PAGE_LIMIT below), and an agent reads only its own page. site/dist is committed;
// scripts/ci/check-site.mjs runs this build and fails when site/dist was not what it makes.
//
// What it reads:
//   site/settings.mjs   the address and the other settings
//   site/page.md        the front page: its own words, and lines that take a part of a document
//   site/skill.md       the words above the list of the skill's files
//   site/foot.md        the words at the foot of every page
//   site/look/          the stylesheet and the one script
//   site/serving.md     only to see that it names every fact of the front page
//
// What it writes into site/dist:
//   index.html          the page
//   install.md          the same text as Markdown
//   agents/NAME.md      the page for each agent alone
//   llms.txt            the repository's llms.txt, with the addresses of this site
//   skill/              the skill's files as they are, and a list of them in each folder
//   robots.txt, sitemap.xml, and the files of site/look/
//
// A line of an outline (page.md, skill.md) that stands alone and starts with "{{" is an
// order to the build:
//   {{title WORDS}}, {{description WORDS}}     for the page's head
//   {{include FILE paragraph "FIRST WORDS"}}   the paragraph that starts with these words
//   {{include FILE section "HEADING"}}         that heading and what stands under it
//   {{include FILE from "HEADING"}}            from that heading to the end of the file
//   {{include FILE whole}}                     the whole file
//       after any of them: level N             the first heading taken becomes one of level N
//                          without "FIRST WORDS"   leaves out the paragraph that starts so
//   {{agents level N}}                         every page of docs/agents/, in the order of step 1
//   {{files}}                                  the list of the skill's files
// Inside a line, {{address}}, {{repository}}, {{home}}, {{publisher}}, {{sentence}},
// {{unofficial}} and {{last-part}} stand for the settings of those names, and {{author}}
// for a link to the author's profile, named by AUTHOR.
//
// Under the sentence to say, the front page has a small block of facts about the project
// (FACTS in site/settings.mjs): a link for each, and an empty element for its value,
// <span data-fact="NAME"></span>. The server that hosts the site fills the values in when
// it deploys it; site/serving.md is the contract. Unfilled, the block is a row of links.
//
// Links are made to work where the text ends up. A link to a document that is on the
// page becomes a link to its part of the page. A link to a file that the site carries,
// in agents/ or as a copy inside skill/, becomes that file's address on the site. A link
// to any other file of the repository becomes its address on GitHub.
//
// The build stops, and says why, when a document no longer has what the page takes
// from it, when it meets Markdown it cannot read, and when a built page breaks one of
// the rules at the end of this file. It needs Node 22.18 or newer and no package.

import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import process from 'node:process';
import { fileURLToPath } from 'node:url';

import { escapeAttribute, escapeHtml, headingsOf, lettersOf, MarkdownError, parse, plain, slug, toHtml } from './markdown.mjs';
import { ADDRESS, AUTHOR, BRANCH, COMMUNITY_LOGO, FACTS, HOME, LEGAL, LOGO, LOOK, NOTICES, PUBLISHER, RAW, REPOSITORY, SENTENCE, SHARE_PICTURE, UNOFFICIAL } from './settings.mjs';

const posix = path.posix;
const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');

const INSTALL = 'docs/install-for-agents.md';
/** The most characters the text of the front page may have, so that an agent's tool reads it whole. */
const FRONT_PAGE_LIMIT = 30000;
const AGENTS = 'docs/agents';
const SKILL = 'skills/sc-blackbox';
const INDEX = 'llms.txt';
const README = 'README.md';
const PAGE = 'site/page.md';
const SKILL_WORDS = 'site/skill.md';
const FOOT = 'site/foot.md';
const SERVING = 'site/serving.md';
const LOOK_FOLDER = 'site/look';
const DIST = 'site/dist';

class Stop extends Error {}
function stop(message) {
  throw new Stop(message);
}

// ---------------------------------------------------------------- the repository's files

const at = (file) => path.join(root, ...file.split('/'));
const exists = (file) => existsSync(at(file));
const isFolder = (file) => exists(file) && statSync(at(file)).isDirectory();

const texts = new Map();
/** The text of a file of the repository, with "\n" at the end of each line. */
function read(file) {
  if (!texts.has(file)) {
    if (!exists(file) || isFolder(file)) {
      stop(`The site is built from ${file}, and that file is not there.`);
    }
    texts.set(file, readFileSync(at(file), 'utf8').replace(/\r\n/g, '\n'));
  }
  return texts.get(file);
}

/**
 * Every file below a folder, by its path inside it, sorted. Left out: names that start
 * with ".", and node_modules, which appears when somebody tries the example in place.
 */
function filesBelow(folder) {
  const found = [];
  const walk = (inside) => {
    for (const entry of readdirSync(at(posix.join(folder, inside)), { withFileTypes: true })) {
      if (entry.name.startsWith('.') || entry.name === 'node_modules') {
        continue;
      }
      const name = inside === '' ? entry.name : `${inside}/${entry.name}`;
      if (entry.isDirectory()) {
        walk(name);
      } else {
        found.push(name);
      }
    }
  };
  walk('');
  return found.sort();
}

const sha256 = (bytes) => createHash('sha256').update(bytes).digest('hex');

/** The lines of a document. `code` is true for the lines of a fenced code block. */
function linesOf(file) {
  let fence = null;
  return read(file)
    .replace(/\n$/, '')
    .split('\n')
    .map((text) => {
      const mark = /^\s*(`{3,})/.exec(text);
      if (fence !== null) {
        if (mark !== null && mark[1].length >= fence.length && /^\s*`+\s*$/.test(text)) {
          fence = null;
        }
        return { text, code: true };
      }
      if (mark !== null) {
        fence = mark[1];
        return { text, code: true };
      }
      return { text, code: false };
    });
}

const headingOf = (line) => (line.code ? null : /^(#{1,6}) +(.+?)\s*$/.exec(line.text));

// ---------------------------------------------------------------- what the site carries

const skillFiles = filesBelow(SKILL);
const skillFolders = [...new Set(skillFiles.flatMap((file) => file.split('/').slice(0, -1).map((_, index, parts) => parts.slice(0, index + 1).join('/'))))].sort();
const skillByHash = new Map(skillFiles.map((file) => [sha256(readFileSync(at(`${SKILL}/${file}`))), file]));

/** The pages for the agents, in the order in which step 1 of the install steps names them. */
const agents = (() => {
  const named = [];
  for (const line of linesOf(INSTALL)) {
    if (line.code) {
      continue;
    }
    for (const match of line.text.matchAll(/\]\(agents\/([a-z0-9-]+)\.md\)/g)) {
      if (!named.includes(match[1])) {
        named.push(match[1]);
      }
    }
  }
  const there = readdirSync(at(AGENTS)).filter((name) => name.endsWith('.md')).map((name) => name.slice(0, -3)).sort();
  const missing = there.filter((name) => !named.includes(name));
  const gone = named.filter((name) => !there.includes(name));
  if (missing.length > 0 || gone.length > 0) {
    stop(
      `Step 1 of ${INSTALL} and the folder ${AGENTS}/ do not name the same agents.` +
        (missing.length > 0 ? ` Not in the table of step 1: ${missing.join(', ')}.` : '') +
        (gone.length > 0 ? ` No page in ${AGENTS}/: ${gone.join(', ')}.` : '') +
        ' The site shows one part for each agent, in the order of that table.',
    );
  }
  return named.map((name) => {
    const file = `${AGENTS}/${name}.md`;
    const first = linesOf(file).map(headingOf).find((heading) => heading !== null);
    if (first === undefined || first[1] !== '#') {
      stop(`${file} must start with a heading of the first level: the site names the agent's part by it.`);
    }
    return { name, file, anchor: `#${slug(first[2])}` };
  });
})();
const agentFiles = new Map(agents.map((agent) => [agent.file, agent]));

/** Where a file of the repository is on the site, as a path from its top, or null. */
function onSite(file) {
  if (file === INSTALL) {
    return 'install.md';
  }
  if (file === INDEX) {
    return 'llms.txt';
  }
  if (agentFiles.has(file)) {
    return `agents/${agentFiles.get(file).name}.md`;
  }
  if (file === SKILL || file.startsWith(`${SKILL}/`)) {
    const inside = posix.join('skill', file.slice(SKILL.length + 1));
    return isFolder(file) ? `${inside}/` : inside;
  }
  if (exists(file) && !isFolder(file)) {
    const copy = skillByHash.get(sha256(readFileSync(at(file))));
    if (copy !== undefined) {
      return `skill/${copy}`;
    }
  }
  return null;
}

// ---------------------------------------------------------------- links

/** The addresses of the site that a built text names. Each must be a file the build writes. */
const named = new Set();

function siteAddress(inside) {
  named.add(inside);
  return `${ADDRESS}/${inside}`;
}

/** The file of the repository that a full address on GitHub names, or null. */
function fileOfAddress(address) {
  for (const start of [`${RAW}/${BRANCH}/`, `${REPOSITORY}/blob/${BRANCH}/`, `${REPOSITORY}/tree/${BRANCH}/`]) {
    if (address.startsWith(start)) {
      return address.slice(start.length).replace(/\/+$/, '');
    }
  }
  return null;
}

/**
 * The address a link gets in a built text.
 *
 * `source` is the document the link stands in. `onPage` maps the documents that are parts
 * of the page being built to their place on it; it is empty for a text that stands alone.
 */
function resolve(address, source, onPage) {
  if (address.startsWith('#')) {
    return address;
  }
  const hash = address.indexOf('#');
  const part = hash === -1 ? '' : address.slice(hash);
  const before = hash === -1 ? address : address.slice(0, hash);
  const full = /^[a-z][a-z0-9+.-]*:/i.test(before);
  let file;
  if (full) {
    file = fileOfAddress(before);
    if (file === null) {
      return address;
    }
  } else {
    file = posix.normalize(posix.join(posix.dirname(source), before)).replace(/\/+$/, '');
    if (file === '..' || file.startsWith('../')) {
      stop(`${source} has the link "${address}", which leads out of the repository.`);
    }
  }
  if (file === DIST || file.startsWith(`${DIST}/`)) {
    // A link to a built file is a link to its address on the site. Whether the build
    // really writes that file is looked at when everything is built.
    const inside = file.slice(DIST.length + 1);
    return siteAddress(inside !== '' && before.endsWith('/') ? `${inside}/` : inside) + part;
  }
  if (!exists(file)) {
    stop(`${source} has the link "${address}", but there is no ${file} in the repository.`);
  }
  if (onPage.has(file)) {
    if (part !== '') {
      stop(`${source} has the link "${address}" to a heading inside a document that is a part of the page. The build cannot follow that yet.`);
    }
    return onPage.get(file);
  }
  const inside = onSite(file);
  if (inside !== null) {
    return siteAddress(inside) + part;
  }
  if (full) {
    return address;
  }
  return `${REPOSITORY}/${isFolder(file) ? 'tree' : 'blob'}/${BRANCH}/${file}${part}`;
}

/** Applies `change` to the parts of a line that are not `code`. */
function outsideCode(text, change) {
  if ((text.match(/`/g) ?? []).length % 2 === 1) {
    return null;
  }
  return text
    .split(/(`[^`]*`)/)
    .map((piece, index) => (index % 2 === 1 ? piece : change(piece)))
    .join('');
}

/** One line of a document, with its links made to work in the built text. */
function relink(text, source, onPage) {
  const changed = outsideCode(text, (piece) =>
    piece
      .replace(/\]\(([^()\s]+)\)/g, (all, address) => `](${resolve(address, source, onPage)})`)
      .replace(/<(https?:\/\/[^\s<>"]+)>/g, (all, address) => `<${resolve(address, source, onPage)}>`),
  );
  if (changed === null) {
    stop(`${source} has a line where code between "\`" runs over the end of the line:\n  ${text}\nKeep it on one line, so that the build can tell code from a link.`);
  }
  return changed;
}

/**
 * In a table taken from the skill, a path in `code` that names a file or a folder of the
 * skill becomes a link to it on the site. So the skill's own list of its files, which
 * says when to read which, gives each file's address. Other lines stay as they are.
 */
function linkSkillPaths(text) {
  if (!text.startsWith('|')) {
    return text;
  }
  return text.replace(/(^|[^[`])`((?:references|assets)\/[^`\s]*)`/g, (all, before, name) => {
    const file = `${SKILL}/${name.replace(/\/+$/, '')}`;
    return exists(file) ? `${before}[\`${name}\`](${siteAddress(onSite(file))})` : all;
  });
}

// ---------------------------------------------------------------- taking parts of documents

function paragraphsOf(lines) {
  const found = [];
  let current = null;
  lines.forEach((line, index) => {
    if (line.code || line.text.trim() === '') {
      current = null;
      return;
    }
    if (current === null) {
      current = { from: index, to: index, text: line.text.trim() };
      found.push(current);
    } else {
      current.to = index;
      current.text += ` ${line.text.trim()}`;
    }
  });
  return found;
}

function oneParagraph(lines, start, file, why) {
  const found = paragraphsOf(lines).filter((paragraph) => paragraph.text.startsWith(start));
  if (found.length !== 1) {
    stop(
      `${why} takes from ${file} the paragraph that starts with "${start}". ` +
        (found.length === 0 ? 'No paragraph starts so any more.' : `${found.length} paragraphs start so.`) +
        ` Change the words in ${why} to the paragraph's new first words, or put the paragraph back.`,
    );
  }
  return found[0];
}

function oneHeading(lines, words, file, why) {
  const found = lines.flatMap((line, index) => {
    const heading = headingOf(line);
    return heading !== null && heading[2] === words ? [{ index, level: heading[1].length }] : [];
  });
  if (found.length !== 1) {
    stop(
      `${why} takes from ${file} the part under the heading "${words}". ` +
        (found.length === 0 ? 'No heading reads so any more.' : `${found.length} headings read so.`) +
        ` Change the words in ${why} to the heading's new words, or put the heading back.`,
    );
  }
  return found[0];
}

/** The part of a document that an {{include}} line asks for, as lines. */
function take(order, why) {
  const { file, how, words, level, without } = order;
  let lines = linesOf(file);
  if (how === 'paragraph') {
    const paragraph = oneParagraph(lines, words, file, why);
    lines = lines.slice(paragraph.from, paragraph.to + 1);
  } else if (how === 'section') {
    const heading = oneHeading(lines, words, file, why);
    let end = heading.index + 1;
    while (end < lines.length && !(headingOf(lines[end]) !== null && headingOf(lines[end])[1].length <= heading.level)) {
      end += 1;
    }
    lines = lines.slice(heading.index, end);
  } else if (how === 'from') {
    lines = lines.slice(oneHeading(lines, words, file, why).index);
  }
  if (without !== null) {
    const paragraph = oneParagraph(lines, without, file, why);
    const after = paragraph.to + 1 < lines.length && lines[paragraph.to + 1].text.trim() === '' ? 1 : 0;
    lines = [...lines.slice(0, paragraph.from), ...lines.slice(paragraph.to + 1 + after)];
  }
  if (level !== null) {
    const first = lines.map(headingOf).find((heading) => heading !== null);
    const shift = first === undefined ? 0 : level - first[1].length;
    lines = lines.map((line) => {
      const heading = headingOf(line);
      if (heading === null) {
        return line;
      }
      const to = heading[1].length + shift;
      if (to < 1 || to > 6) {
        stop(`${why} moves the heading "${heading[2]}" of ${file} to level ${to}. Headings have the levels 1 to 6.`);
      }
      return { text: `${'#'.repeat(to)} ${heading[2]}`, code: false };
    });
  }
  while (lines.length > 0 && lines[lines.length - 1].text.trim() === '') {
    lines = lines.slice(0, -1);
  }
  return lines;
}

/** Reads the words after "include" or "agents" in an order. */
function orderOf(words, why) {
  const parts = [...words.matchAll(/"((?:[^"\\]|\\.)*)"|(\S+)/g)].map((match) => (match[1] !== undefined ? { quoted: match[1].replace(/\\(.)/g, '$1') } : { word: match[2] }));
  const order = { file: null, how: 'whole', words: null, level: null, without: null };
  const next = () => parts.shift();
  const wrong = () => stop(`${why}: the line "{{${words.trim()}}}" cannot be read. The first lines of site/build.mjs say how such a line is written.`);
  while (parts.length > 0) {
    const part = next();
    if (part.word === 'level') {
      order.level = Number(next()?.word);
      if (!Number.isInteger(order.level)) {
        wrong();
      }
    } else if (part.word === 'without') {
      order.without = next()?.quoted ?? wrong();
    } else if (['paragraph', 'section', 'from'].includes(part.word)) {
      order.how = part.word;
      order.words = next()?.quoted ?? wrong();
    } else if (part.word === 'whole') {
      order.how = 'whole';
    } else if (part.word !== undefined && order.file === null) {
      order.file = part.word;
    } else {
      wrong();
    }
  }
  return order;
}

/** The size of a file in words a person reads: 630 B, 4.7 kB, 13 kB. */
function sizeOf(bytes) {
  if (bytes < 1000) {
    return `${bytes} B`;
  }
  const kilo = bytes / 1000;
  return `${kilo < 10 ? kilo.toFixed(1) : Math.round(kilo)} kB`;
}

/**
 * Builds a text from an outline: the outline's own lines, and the parts of documents
 * that its orders name. Answers with the Markdown and with what the head of a page needs.
 */
function compose(outline, { onPage = new Map(), folder = null, text = null } = {}) {
  const head = { title: null, description: null };
  const lines = text === null ? linesOf(outline) : text.split('\n').map((line) => ({ text: line, code: false }));
  const lastPart = lines.map(headingOf).filter((heading) => heading !== null && heading[1] === '##').pop()?.[2] ?? '';
  const fill = (line) =>
    line.replace(/\{\{([a-z-]+)\}\}/g, (all, name) => {
      const values = { address: ADDRESS, repository: REPOSITORY, home: HOME, publisher: PUBLISHER, sentence: SENTENCE, unofficial: UNOFFICIAL, 'last-part': lastPart, author: `[${AUTHOR.name}](${AUTHOR.address})` };
      return values[name] ?? stop(`${outline} has "${all}", which stands for nothing. The first lines of site/build.mjs list what may stand between "{{" and "}}".`);
    });
  const out = [];
  const include = (order, why) => {
    const fromSkill = order.file.startsWith(`${SKILL}/`);
    for (const line of take(order, why)) {
      if (line.code) {
        out.push(line.text);
      } else {
        const linked = relink(line.text, order.file, onPage);
        out.push(fromSkill ? linkSkillPaths(linked) : linked);
      }
    }
  };
  for (const line of lines) {
    const order = line.code ? null : /^\{\{(title|description|include|agents|files)\b(.*)\}\}$/.exec(line.text);
    if (order === null) {
      out.push(line.code ? line.text : relink(fill(line.text), outline, onPage));
    } else if (order[1] === 'title' || order[1] === 'description') {
      head[order[1]] = fill(order[2].trim());
      // The empty line after it goes too.
      out.push(null);
    } else if (order[1] === 'include') {
      const what = orderOf(order[2], outline);
      if (what.file === null) {
        stop(`${outline}: the line "${line.text}" names no file.`);
      }
      include(what, outline);
    } else if (order[1] === 'agents') {
      const what = orderOf(order[2], outline);
      agents.forEach((agent, index) => {
        if (index > 0) {
          out.push('');
        }
        include({ ...what, file: agent.file, how: 'whole' }, outline);
      });
    } else {
      const inside = folder === null ? '' : `${folder}/`;
      out.push('| File | Size |', '|---|---|');
      for (const file of skillFiles.filter((name) => name.startsWith(inside))) {
        out.push(`| [${file}](${siteAddress(`skill/${file}`)}) | ${sizeOf(statSync(at(`${SKILL}/${file}`)).size)} |`);
      }
    }
  }
  // An order for the head leaves no empty line behind, and no text has two empty lines in a row.
  const tidy = [];
  for (let index = 0; index < out.length; index += 1) {
    if (out[index] === null) {
      if (out[index + 1] === '') {
        index += 1;
      }
      continue;
    }
    if (out[index] === '' && (tidy.length === 0 || tidy[tidy.length - 1] === '')) {
      continue;
    }
    tidy.push(out[index]);
  }
  while (tidy.length > 0 && tidy[tidy.length - 1] === '') {
    tidy.pop();
  }
  return { markdown: `${tidy.join('\n')}\n`, ...head };
}

// ---------------------------------------------------------------- pages

/**
 * An id for every heading: its words, as GitHub names a heading. A heading whose words
 * stand more than once on the page gets the id of the heading above it in front.
 */
function idsOf(blocks, taken) {
  const headings = headingsOf(blocks);
  const count = new Map();
  for (const heading of headings) {
    const name = slug(plain(heading.inline));
    count.set(name, (count.get(name) ?? 0) + 1);
  }
  const ids = new Map();
  const above = [];
  for (const heading of headings) {
    while (above.length > 0 && above[above.length - 1].level >= heading.level) {
      above.pop();
    }
    const name = slug(plain(heading.inline));
    const parent = above.length > 0 && above[above.length - 1].level >= 2 ? ids.get(above[above.length - 1]) : null;
    const id = count.get(name) > 1 && parent !== null ? `${parent}-${name}` : name;
    if (id === '' || taken.has(id)) {
      stop(`Two headings of the page would get the same name in a link, "${id}": "${plain(heading.inline)}" is one of them. Give one of them other words.`);
    }
    taken.add(id);
    ids.set(heading, id);
    above.push(heading);
  }
  return ids;
}

const CONTENTS = 'on-this-page';
const SAY = 'say';

/** The element that a fact's value goes into, exactly as the server looks for it. */
const factMarker = (name) => `<span data-fact="${escapeAttribute(name)}"></span>`;

/** The block of facts about the project, with every value empty. */
const factsHtml = () =>
  '<aside class="facts" aria-label="The project at a glance">\n<ul>\n' +
  FACTS.map((fact) => `<li><a href="${escapeAttribute(fact.address)}">${escapeHtml(fact.label)}</a> ${factMarker(fact.name)}</li>`).join('\n') +
  '\n</ul>\n</aside>';

/** The Fankit's logo, as the server of development.sc serves it: never changed, only made smaller. */
const logoHtml = () =>
  '<picture class="foot__mark">\n' +
  COMMUNITY_LOGO.sources.map(([file, type]) => `      <source srcset="${escapeAttribute(file)}" type="${escapeAttribute(type)}">\n`).join('') +
  `      <img src="${escapeAttribute(COMMUNITY_LOGO.fallback)}" width="${COMMUNITY_LOGO.size}" height="${COMMUNITY_LOGO.size}" alt="${escapeAttribute(COMMUNITY_LOGO.alt)}" loading="lazy" decoding="async">\n` +
  '    </picture>';

const footHtml = () => {
  const { markdown } = compose(FOOT);
  const notices = NOTICES.map((notice) => `<p class="notice">${escapeHtml(notice)}</p>`).join('\n    ');
  return `<footer class="foot">\n    ${toHtml(parse(markdown, FOOT))}\n    <div class="foot__fan">\n    ${logoHtml()}\n    ${notices}\n    </div>\n  </footer>`;
};

/** What search engines read about the project, on the front page only. */
const structuredData = () =>
  JSON.stringify({
    '@context': 'https://schema.org',
    '@type': 'SoftwareApplication',
    name: 'SC Blackbox',
    alternateName: 'sc-blackbox-mcp',
    description: 'An unofficial MCP server and skill that let an AI coding agent build apps for Star Citizen.',
    url: `${ADDRESS}/`,
    image: SHARE_PICTURE.address,
    author: { '@type': 'Person', name: AUTHOR.name, url: AUTHOR.address },
    applicationCategory: 'DeveloperApplication',
    operatingSystem: 'Windows, macOS, Linux',
    isAccessibleForFree: true,
    offers: { '@type': 'Offer', price: '0', priceCurrency: 'USD' },
    license: `${REPOSITORY}/blob/${BRANCH}/LICENSING.md`,
    downloadUrl: `${REPOSITORY}/releases`,
    sameAs: [REPOSITORY],
    inLanguage: 'en',
  }).replace(/</g, '\\u003c');

/** A whole page of the site. `inside` is its address from the top of the site. */
function pageOf({ inside, title, description, main, markdown = null }) {
  const address = `${ADDRESS}/${inside}`;
  const host = new URL(HOME).host;
  const head = [
    '<meta charset="utf-8">',
    '<meta name="viewport" content="width=device-width, initial-scale=1">',
    `<title>${escapeHtml(title)}</title>`,
    `<meta name="description" content="${escapeAttribute(description)}">`,
    `<link rel="canonical" href="${escapeAttribute(address)}">`,
    ...(markdown === null ? [] : [`<link rel="alternate" type="text/markdown" href="${escapeAttribute(markdown)}" title="This page as Markdown">`]),
    '<meta property="og:type" content="website">',
    `<meta property="og:site_name" content="${escapeAttribute(host)}">`,
    `<meta property="og:url" content="${escapeAttribute(address)}">`,
    `<meta property="og:title" content="${escapeAttribute(title)}">`,
    `<meta property="og:description" content="${escapeAttribute(description)}">`,
    `<meta property="og:image" content="${escapeAttribute(SHARE_PICTURE.address)}">`,
    `<meta property="og:image:type" content="${escapeAttribute(SHARE_PICTURE.type)}">`,
    `<meta property="og:image:width" content="${SHARE_PICTURE.width}">`,
    `<meta property="og:image:height" content="${SHARE_PICTURE.height}">`,
    `<meta property="og:image:alt" content="${escapeAttribute(SHARE_PICTURE.alt)}">`,
    '<meta name="twitter:card" content="summary_large_image">',
    `<meta name="twitter:image:alt" content="${escapeAttribute(SHARE_PICTURE.alt)}">`,
    '<meta name="color-scheme" content="dark">',
    '<meta name="theme-color" content="#05070a">',
    '<link rel="icon" href="/favicon.ico" sizes="32x32">',
    '<link rel="icon" href="/favicon.svg" type="image/svg+xml">',
    '<link rel="apple-touch-icon" href="/apple-touch-icon.png">',
    ...LOOK.stylesheets.map((file) => `<link rel="stylesheet" href="${escapeAttribute(file)}">`),
    ...LOOK.scripts.map((file) => `<script src="${escapeAttribute(file)}" defer></script>`),
    ...(inside === '' ? [`<script type="application/ld+json">${structuredData()}</script>`] : []),
  ];
  return (
    '<!doctype html>\n<html lang="en">\n<head>\n' +
    head.map((line) => `  ${line}\n`).join('') +
    '</head>\n<body>\n' +
    `  <div class="${escapeAttribute(LOOK.background)}" aria-hidden="true"></div>\n\n` +
    `  ${main}\n\n` +
    `  ${footHtml()}\n` +
    '</body>\n</html>\n'
  );
}

function needHead(composed, outline) {
  for (const name of ['title', 'description']) {
    if (composed[name] === null || composed[name] === '') {
      stop(`${outline} needs a line "{{${name} ...}}" for the page's head.`);
    }
  }
}

/**
 * The logo as the front page draws it: the SVG file that settings.mjs names, inside the page,
 * so that it costs no request. Beside the title, which names the project, it says nothing
 * more: a screen reader passes over it. Its width and height stay for a look without the
 * stylesheet; site.css sets its size.
 */
function ownLogoHtml() {
  if (!exists(LOGO)) {
    stop(`${LOGO} is missing: the front page draws the logo from it.`);
  }
  // The drawing, from its <svg> to its </svg>: the licence lines above it stay in the file.
  const file = readFileSync(at(LOGO), 'utf8');
  const start = file.indexOf('<svg');
  const end = file.lastIndexOf('</svg>');
  if (start === -1 || end < start) {
    stop(`${LOGO} must hold one SVG drawing, from <svg to </svg>.`);
  }
  let svg = file.slice(start, end + '</svg>'.length);
  if (/<(?:script|foreignObject|image|style)\b|\son\w+=/i.test(svg)) {
    stop(`${LOGO} must be a drawing only, with no script, style, picture or event in it.`);
  }
  // Its title names it for someone who opens the file. On the page the heading does that.
  const title = /<title\b[^>]*>[^<]*<\/title>\s*/.exec(svg);
  if (title !== null) {
    svg = svg.slice(0, title.index) + svg.slice(title.index + title[0].length);
  }
  return svg.replace(/^<svg\b[^>]*>/, (tag) =>
    tag.replace(/\s(?:role|aria-labelledby|xmlns)="[^"]*"/g, '').replace(/^<svg/, '<svg class="logo" aria-hidden="true" focusable="false"'),
  );
}

/** The front page: the outline's first lines and the sentence at the top, a list of its parts, then the parts. */
function frontPage(composed) {
  needHead(composed, PAGE);
  const blocks = parse(composed.markdown, 'the text of the front page (site/dist/install.md)');
  const ids = idsOf(blocks, new Set([CONTENTS, SAY]));
  const isSentence = (block) => block.type === 'quote' && lettersOf(block.blocks) === SENTENCE.replace(/\s+/g, '');
  let lead = true;
  const attributes = (block) => {
    if (block.type === 'heading') {
      return (block.level === 1 ? ' class="title"' : '') + ` id="${escapeAttribute(ids.get(block))}"`;
    }
    if (block.type === 'quote') {
      return isSentence(block) ? ` id="${SAY}"` : '';
    }
    if (lead && blocks.indexOf(block) !== -1) {
      lead = false;
      return ' class="lead"';
    }
    return '';
  };

  const groups = [{ heading: null, blocks: [] }];
  for (const block of blocks) {
    if (block.type === 'heading' && block.level === 2) {
      groups.push({ heading: block, blocks: [] });
    }
    groups[groups.length - 1].blocks.push(block);
  }
  const [first, ...parts] = groups;
  if (parts.filter((part) => part.blocks.some(isSentence)).length !== 1 || !parts[0].blocks.some(isSentence)) {
    stop(`The first part of ${PAGE} after its opening must hold the sentence to say, as a quote: a line "> {{sentence}}". It is the first thing a person does.`);
  }
  const section = (part, kind) =>
    `<section${kind} aria-labelledby="${escapeAttribute(ids.get(part.heading))}">\n${toHtml(part.blocks, attributes)}\n</section>`;
  const top = `${toHtml(first.blocks, attributes)}\n${section(parts[0], ' class="say"')}`;
  const rest = parts.slice(1).map((part) => section(part, '')).join('\n');
  const contents =
    `<nav class="contents" aria-labelledby="${CONTENTS}">\n<h2 id="${CONTENTS}">On this page</h2>\n<ol>\n` +
    parts.map((part) => `<li><a href="#${escapeAttribute(ids.get(part.heading))}">${escapeHtml(plain(part.heading.inline))}</a></li>`).join('\n') +
    '\n</ol>\n</nav>';

  const html = pageOf({
    inside: '',
    title: composed.title,
    description: composed.description,
    markdown: siteAddress('install.md'),
    main: `<main>\n<div class="top">\n${ownLogoHtml()}\n${top}\n${factsHtml()}\n</div>\n${contents}\n<div class="body">\n${rest}\n</div>\n</main>`,
  });
  return { html, blocks, written: `${top}\n${rest}`, ids: new Set(ids.values()) };
}

/** A page with the list of the skill's files in one of its folders. */
function listPage(folder) {
  const inside = folder === null ? 'skill/' : `skill/${folder}/`;
  const composed =
    folder === null
      ? compose(SKILL_WORDS)
      : compose(SKILL_WORDS, {
          folder,
          text:
            `{{title SC Blackbox: the skill's folder ${folder}}}\n` +
            `{{description The files in the folder ${folder} of the SC Blackbox skill, each with its address on this site.}}\n` +
            `# The SC Blackbox skill: ${folder}/\n\n` +
            `These are the files in the folder \`${folder}/\` of the SC Blackbox skill. ` +
            '[The skill, file by file](dist/skill/) says what the skill is and which licence covers which file.\n\n' +
            '{{unofficial}}\n\n' +
            '{{files}}',
        });
  needHead(composed, SKILL_WORDS);
  const blocks = parse(composed.markdown, `the list of the skill's files (${inside})`);
  const written = toHtml(blocks);
  return {
    blocks,
    written,
    html: pageOf({ inside, title: composed.title, description: composed.description, main: `<main class="list">\n${written}\n</main>` }),
  };
}

// ---------------------------------------------------------------- the build

/** Every file of the site, by its path from the top of the site. */
const out = new Map();

function build() {
  // What the page takes for granted about the documents.
  const flat = (text) => text.replace(/\s+/g, ' ');
  if (!read(README).includes(`> ${SENTENCE}\n`)) {
    stop(
      `${README} does not say the sentence that the site's button copies:\n  ${SENTENCE}\n` +
        `Either the address in site/settings.mjs or the sentence in ${README} has changed. Make them the same again; ` +
        'docs/install.md, docs/agents-snippet.md and llms.txt name the address too.',
    );
  }
  for (const file of [README, INSTALL, `${SKILL}/SKILL.md`]) {
    if (!flat(read(file)).includes(UNOFFICIAL)) {
      stop(`${file} no longer has the line that says the project is unofficial, word for word:\n  ${UNOFFICIAL}\nThe site takes it as given that every document for agents carries it.`);
    }
  }

  // The front page, as Markdown and as HTML. The pages of the agents are not on it: it links them.
  const onPage = new Map();
  const composed = compose(PAGE, { onPage });
  const front = frontPage(composed);
  out.set('install.md', composed.markdown);
  out.set('index.html', front.html);

  // The page for each agent alone.
  for (const agent of agents) {
    const lines = linesOf(agent.file).map((line) => (line.code ? line.text : relink(line.text, agent.file, new Map())));
    out.set(`agents/${agent.name}.md`, `${lines.join('\n')}\n`);
  }

  // The repository's list of documents, with this site's addresses where the site has the document.
  out.set('llms.txt', `${linesOf(INDEX).map((line) => (line.code ? line.text : relink(line.text, INDEX, new Map()))).join('\n')}\n`);

  // The skill as it is, and a list in each folder.
  for (const file of skillFiles) {
    out.set(`skill/${file}`, readFileSync(at(`${SKILL}/${file}`)));
  }
  const lists = [];
  for (const folder of [null, ...skillFolders]) {
    const list = `skill/${folder === null ? '' : `${folder}/`}index.html`;
    if (out.has(list)) {
      if (folder === null) {
        stop(`The skill has a file index.html at its top. The site puts its list of the skill's files there.`);
      }
      continue; // the folder has a page of its own: it keeps it, and the lists above it name its files
    }
    const page = listPage(folder);
    lists.push({ name: list, ...page });
    out.set(list, page.html);
  }

  // For robots and search engines.
  out.set('robots.txt', `User-agent: *\nAllow: /\n\nSitemap: ${ADDRESS}/sitemap.xml\n`);
  out.set(
    'sitemap.xml',
    `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n  <url><loc>${ADDRESS}/</loc></url>\n</urlset>\n`,
  );

  // The look: the files of site/look/ that the settings name.
  for (const file of [...LOOK.stylesheets, ...LOOK.scripts]) {
    const own = `${LOOK_FOLDER}${file}`;
    if (exists(own)) {
      out.set(file.slice(1), readFileSync(at(own)));
    }
  }

  examine(front, lists);
  return { front, lists };
}

// ---------------------------------------------------------------- the rules a built site keeps

/** The text of a piece of HTML as a reader gets it: without tags, with one space between words. */
function textOf(html) {
  return html
    .replace(/<[^>]*>/g, ' ')
    .replace(/&lt;/g, '<')
    .replace(/&gt;/g, '>')
    .replace(/&quot;/g, '"')
    .replace(/&amp;/g, '&')
    .replace(/\s+/g, ' ')
    .trim();
}

function examine(front, lists) {
  const pages = [{ name: 'index.html', ...front }, ...lists];

  for (const page of pages) {
    const { name, html } = page;
    // Nothing is lost between the Markdown and the page.
    if (textOf(page.written).replace(/\s+/g, '') !== lettersOf(page.blocks)) {
      stop(`${name}: the page does not hold the same letters as its Markdown. site/markdown.mjs wrote something wrongly.`);
    }
    // One main heading, and the line that says the project is unofficial.
    if ((html.match(/<h1\b/g) ?? []).length !== 1) {
      stop(`${name} must have exactly one heading of the first level.`);
    }
    if (!html.includes(`<p>${escapeHtml(UNOFFICIAL)}</p>`)) {
      stop(`${name} does not carry the line that says the project is unofficial, word for word and in a paragraph of its own.`);
    }
    if (!html.includes(`<a href="${LEGAL}">`)) {
      stop(`${name} has no link to the legal page, ${LEGAL}, at its foot (site/foot.md).`);
    }
    for (const notice of NOTICES) {
      if (!html.includes(`<p class="notice">${escapeHtml(notice)}</p>`)) {
        stop(`${name} does not carry the notice "${notice.slice(0, 40)}..." at its foot.`);
      }
    }
    // Nothing that a strict Content-Security-Policy would stop, nothing hidden, nothing from another server.
    // Text on a page has no "<" of its own, so everything between "<" and ">" is a tag.
    const tags = (html.match(/<[^>]*>/g) ?? []).join('\n');
    const forbidden = [
      [/<style\b/, 'a <style> block: styles belong in the stylesheet'],
      [/\sstyle\s*=/, 'a style="..." on an element'],
      [/\son[a-z]+\s*=/, 'an onclick="..." or the like'],
      [/<script\b(?![^>]*\s(?:src=|type="application\/ld\+json"))/, 'a script written into the page'],
      [/<(iframe|object|embed|form|input|video|audio|base)\b/i, 'a frame, a form or the like'],
      [/\shidden\b/, 'something hidden'],
      [/<!--/, 'a comment: everything on a page must be there to be read'],
    ];
    for (const [pattern, what] of forbidden) {
      if (pattern.test(tags)) {
        stop(`${name} has ${what}. The pages of this site carry text, links, one stylesheet and one script, and nothing else.`);
      }
    }
    // The one picture is the Fankit's logo at the foot; the one data block is on the front page.
    for (const match of html.matchAll(/<img\b[^>]*>/gi)) {
      if (!match[0].includes(`src="${COMMUNITY_LOGO.fallback}"`)) {
        stop(`${name} has a picture other than the Fankit's logo at its foot: ${match[0]}`);
      }
    }
    const data = (html.match(/<script type="application\/ld\+json">/gi) ?? []).length;
    if (data > (name === 'index.html' ? 1 : 0)) {
      stop(`${name} has ${data} blocks of structured data. Only the front page has one.`);
    }
    // Tag and attribute names in any case: HTML does not tell <SCRIPT> from <script>.
    for (const match of html.matchAll(/<(script|link)\b[^>]*>/gi)) {
      const tag = match[0];
      if (/type="application\/ld\+json"/i.test(tag) || /rel="(?:icon|apple-touch-icon)"/i.test(tag)) {
        continue;
      }
      const loaded = /\s(?:src|href)="([^"]*)"/i.exec(tag)?.[1] ?? '';
      if (match[1].toLowerCase() === 'script' || /rel="stylesheet"/i.test(tag)) {
        if (!loaded.startsWith('/') || loaded.startsWith('//')) {
          stop(`${name} loads "${loaded}". A page of this site loads only files of this site, named from its top with "/".`);
        }
      }
    }
    for (const match of html.matchAll(/<a\b[^>]*\shref="([^"]*)"/g)) {
      const address = match[1];
      if (address.startsWith('#')) {
        if (!(page.ids ?? new Set()).has(address.slice(1))) {
          stop(`${name} has a link to "${address}", and no part of the page has that name.`);
        }
      } else if (!address.startsWith('https://')) {
        stop(`${name} has the link "${address}". A link leads to a part of the page ("#...") or to a full address with https.`);
      }
    }
  }

  // The front page says the sentence, once, where the script finds it.
  const say = new RegExp(`<blockquote id="${SAY}">\\s*<p>${escapeHtml(SENTENCE).replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}</p>\\s*</blockquote>`);
  if (!say.test(front.html)) {
    stop('index.html does not hold the sentence to say in the quote that the copy button reads.');
  }
  const markdown = out.get('install.md');
  if (!markdown.includes(`\n${UNOFFICIAL}\n`) || !markdown.includes(`\n> ${SENTENCE}\n`)) {
    stop('install.md must hold the line that says the project is unofficial and the sentence to say, each on one line.');
  }
  for (const agent of agents) {
    if (!front.html.includes(`href="${ADDRESS}/agents/${agent.name}.md"`)) {
      stop(`index.html has no link to the page for the agent of ${agent.file}: step 1 of ${INSTALL} must link it.`);
    }
  }
  // A tool that reads a page for an agent may stop at about 40,000 characters, or sum up what
  // is longer (seen on 2026-12-18). So the text of the front page stays well under that.
  if (markdown.length > FRONT_PAGE_LIMIT) {
    stop(`install.md, the text of the front page, has ${markdown.length} characters, more than ${FRONT_PAGE_LIMIT}. Agents may get only part of it: move a part to a page of its own and link it.`);
  }

  // The server finds each fact by its marker, so each stands once, empty, and the contract names it.
  const serving = read(SERVING);
  for (const fact of FACTS) {
    if (!/^[a-z][a-z-]*$/.test(fact.name)) {
      stop(`The fact "${fact.name}" in site/settings.mjs needs a name of small letters and hyphens: the server looks for it in the page.`);
    }
    if (front.html.split(factMarker(fact.name)).length !== 2) {
      stop(`index.html must hold ${factMarker(fact.name)} exactly once: the server fills the fact's value in there.`);
    }
    if (!serving.includes(`| \`${fact.name}\` |`)) {
      stop(`${SERVING} does not name the fact "${fact.name}" in its table of facts. It is the contract with the server that fills the values in: add a row for it.`);
    }
  }

  // Every address of the site that a text names is a file of the site.
  for (const inside of named) {
    const file = inside === '' || inside.endsWith('/') ? `${inside}index.html` : inside;
    if (!out.has(file)) {
      stop(`A text of the site names ${ADDRESS}/${inside}, and the build writes no such file.`);
    }
  }

  // development.sc shows no e-mail address. The same kinds of file are looked at as its own check looks at.
  for (const [name, content] of out) {
    if (/\.(html|css|js|txt|svg|json|xml)$/.test(name)) {
      const found = /[A-Za-z0-9._%+-]+@[A-Za-z0-9-]+(\.[A-Za-z0-9-]+)+/.exec(content.toString());
      if (found !== null) {
        stop(`${name} holds the e-mail address "${found[0]}". No page under development.sc shows an e-mail address: take it out of the file's source.`);
      }
    }
  }
}

// ---------------------------------------------------------------- writing site/dist

function write() {
  const before = exists(DIST) ? filesBelow(DIST) : [];
  let changed = 0;
  for (const [name, content] of out) {
    const bytes = Buffer.from(content);
    const file = at(`${DIST}/${name}`);
    if (!existsSync(file) || !readFileSync(file).equals(bytes)) {
      mkdirSync(path.dirname(file), { recursive: true });
      writeFileSync(file, bytes);
      changed += 1;
    }
  }
  const gone = before.filter((name) => !out.has(name));
  for (const name of gone) {
    rmSync(at(`${DIST}/${name}`));
  }
  // Folders that are empty now go too, deepest first.
  if (exists(DIST)) {
    const folders = [];
    const walk = (folder) => {
      for (const entry of readdirSync(folder, { withFileTypes: true })) {
        if (entry.isDirectory()) {
          walk(path.join(folder, entry.name));
          folders.push(path.join(folder, entry.name));
        }
      }
    };
    walk(at(DIST));
    for (const folder of folders) {
      if (readdirSync(folder).length === 0) {
        rmSync(folder, { recursive: true });
      }
    }
  }
  return { changed, gone: gone.length };
}

try {
  const { front, lists } = build();
  const { changed, gone } = write();
  const bytes = (name) => Buffer.byteLength(out.get(name));
  const total = [...out.values()].reduce((sum, content) => sum + Buffer.byteLength(content), 0);
  console.log(`Built ${DIST}: ${out.size} files, ${sizeOf(total)}. ${changed === 0 && gone === 0 ? 'Nothing had changed.' : `Written anew: ${changed}. Removed: ${gone}.`}`);
  console.log(`  index.html  ${sizeOf(bytes('index.html'))}. Read as text it has ${textOf(front.html).length.toLocaleString('en-US')} characters.`);
  console.log(`  install.md  ${sizeOf(bytes('install.md'))}, the same text as Markdown.`);
  console.log(`  agents/     ${agents.length} pages, one for each agent.`);
  console.log(`  skill/      the ${skillFiles.length} files of the skill as they are, and ${lists.length} lists of them.`);
} catch (error) {
  if (error instanceof Stop || error instanceof MarkdownError) {
    console.error(`site/build.mjs: ${error.message}`);
    console.error('Nothing was written.');
    process.exit(1);
  }
  throw error;
}
