// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

// Reads the Markdown that this repository's documents are written in, and writes HTML.
//
// It knows what those documents use and nothing more: headings with "#", paragraphs,
// lists, fenced code, tables, block quotes, `code`, **bold**, [links](address) and
// <https://address>. On anything else it stops and names the file and the line, so
// that a page is never made from something it read wrongly. To use a new kind of
// Markdown in a document that the site shows, teach it here first.

export class MarkdownError extends Error {}

const FENCE = /^(`{3,})([A-Za-z0-9_+-]*)\s*$/;
const HEADING = /^(#{1,6}) +(.+?)\s*$/;
const ITEM = /^(?:([-*])|(\d{1,9})\.)( +)(\S.*)$/;
const TABLE_RULE = /^\|(\s*:?-+:?\s*\|)+\s*$/;

/** The name a heading gets in a link: the same rule GitHub uses. */
export function slug(text) {
  return text
    .trim()
    .toLowerCase()
    .replace(/[^\p{L}\p{M}\p{N}\p{Pc} -]/gu, '')
    .replace(/ /g, '-');
}

/** The words of a run of text, without its marks. */
export function plain(inline) {
  return inline.map((node) => (node.children ? plain(node.children) : node.text)).join('');
}

/** Reads a document. `where` names it in a message. */
export function parse(text, where) {
  const lines = text.split('\n').map((line, index) => ({ text: line, number: index + 1 }));
  return blocksOf(lines, where);
}

function indentOf(text) {
  return text.length - text.trimStart().length;
}

/** True for a line that ends the paragraph before it without a blank line between. */
function interrupts(text) {
  if (FENCE.test(text) || HEADING.test(text) || text.startsWith('>')) {
    return true;
  }
  const item = ITEM.exec(text);
  return item !== null && (item[1] !== undefined || item[2] === '1');
}

function blocksOf(lines, where) {
  const fail = (line, message) => {
    throw new MarkdownError(`${where}:${line.number}: ${message}`);
  };
  const blank = (index) => lines[index].text.trim() === '';
  const blocks = [];
  let at = 0;

  while (at < lines.length) {
    const line = lines[at];
    const text = line.text;
    if (blank(at)) {
      at += 1;
      continue;
    }
    if (text.includes('\t')) {
      fail(line, 'a tab. Write spaces.');
    }
    if (/^\s/.test(text)) {
      fail(line, 'this line is indented, but it is under no list item.');
    }

    const fence = FENCE.exec(text);
    if (fence !== null) {
      const body = [];
      at += 1;
      while (at < lines.length && !(lines[at].text.startsWith(fence[1]) && /^`+\s*$/.test(lines[at].text))) {
        body.push(lines[at].text);
        at += 1;
      }
      if (at === lines.length) {
        fail(line, 'this code block is never closed.');
      }
      at += 1;
      blocks.push({ type: 'code', language: fence[2], text: body.join('\n') });
      continue;
    }

    const heading = HEADING.exec(text);
    if (heading !== null) {
      blocks.push({ type: 'heading', level: heading[1].length, inline: inlineOf(heading[2], (m) => fail(line, m)) });
      at += 1;
      continue;
    }

    if (text.startsWith('>')) {
      const quoted = [];
      while (at < lines.length && lines[at].text.startsWith('>')) {
        quoted.push({ text: lines[at].text.replace(/^> ?/, ''), number: lines[at].number });
        at += 1;
      }
      blocks.push({ type: 'quote', blocks: blocksOf(quoted, where) });
      continue;
    }

    if (text.startsWith('|')) {
      if (at + 1 >= lines.length || !TABLE_RULE.test(lines[at + 1].text)) {
        fail(line, 'a line that starts with "|" but is not the first line of a table.');
      }
      const head = cellsOf(line, fail);
      const rows = [];
      at += 2;
      while (at < lines.length && lines[at].text.startsWith('|')) {
        const cells = cellsOf(lines[at], fail);
        if (cells.length !== head.length) {
          fail(lines[at], `this row has ${cells.length} cells, the table's first line has ${head.length}.`);
        }
        rows.push(cells);
        at += 1;
      }
      blocks.push({ type: 'table', head, rows });
      continue;
    }

    const first = ITEM.exec(text);
    if (first !== null) {
      const ordered = first[2] !== undefined;
      const items = [];
      for (;;) {
        const item = ITEM.exec(lines[at].text);
        const indent = (item[1] ?? `${item[2]}.`).length + item[3].length;
        const inside = [{ text: item[4], number: lines[at].number }];
        at += 1;
        while (at < lines.length) {
          if (blank(at)) {
            // Blank lines stay in the item only when what follows is indented under it.
            let next = at;
            while (next < lines.length && blank(next)) {
              next += 1;
            }
            if (next < lines.length && indentOf(lines[next].text) >= indent) {
              for (; at < next; at += 1) {
                inside.push({ text: '', number: lines[at].number });
              }
              continue;
            }
            break;
          }
          if (indentOf(lines[at].text) >= indent) {
            inside.push({ text: lines[at].text.slice(indent), number: lines[at].number });
            at += 1;
            continue;
          }
          if (ITEM.test(lines[at].text)) {
            break;
          }
          fail(lines[at], 'this line goes on with a list item but is not indented under it.');
        }
        items.push(blocksOf(inside, where));
        let next = at;
        while (next < lines.length && blank(next)) {
          next += 1;
        }
        const more = next < lines.length ? ITEM.exec(lines[next].text) : null;
        if (more === null || (more[2] !== undefined) !== ordered) {
          break;
        }
        at = next;
      }
      blocks.push({ type: 'list', ordered, start: ordered ? Number(first[2]) : null, items });
      continue;
    }

    if (text.startsWith('<') && !/^<https?:\/\//.test(text)) {
      fail(line, 'HTML in a document is not read.');
    }

    const paragraph = [text];
    at += 1;
    while (at < lines.length && !blank(at) && !interrupts(lines[at].text)) {
      if (lines[at].text.startsWith('|')) {
        fail(lines[at], 'a table straight after a paragraph. Put an empty line before it.');
      }
      paragraph.push(lines[at].text.trimStart());
      at += 1;
    }
    if (paragraph.some((one) => / {2,}$/.test(one))) {
      fail(line, 'two spaces at the end of a line, which would break the line. Take them away.');
    }
    blocks.push({ type: 'paragraph', inline: inlineOf(paragraph.join('\n'), (m) => fail(line, m)) });
  }
  return blocks;
}

/** The cells of one line of a table. A "|" inside `code` does not end a cell. */
function cellsOf(line, fail) {
  const text = line.text.trim();
  if (!text.endsWith('|')) {
    fail(line, 'a line of a table must end with "|".');
  }
  const cells = [];
  let cell = '';
  let code = false;
  for (const letter of text.slice(1)) {
    if (letter === '`') {
      code = !code;
    }
    if (letter === '|' && !code) {
      cells.push(cell.trim());
      cell = '';
    } else {
      cell += letter;
    }
  }
  if (cell.trim() !== '') {
    fail(line, 'a "`" in this line of a table is never closed.');
  }
  return cells.map((one) => inlineOf(one, (m) => fail(line, m)));
}

/** Reads the marks inside a line of text. */
function inlineOf(text, fail) {
  const nodes = [];
  let words = '';
  const flush = () => {
    if (words !== '') {
      nodes.push({ type: 'text', text: words });
      words = '';
    }
  };
  /** Where `mark` stands next, from `from` on, outside `code`. -1 when it does not. */
  const find = (mark, from) => {
    for (let index = from; index < text.length; index += 1) {
      if (text[index] === '`') {
        const end = text.indexOf('`', index + 1);
        if (end === -1) {
          return -1;
        }
        index = end;
      } else if (text.startsWith(mark, index)) {
        return index;
      }
    }
    return -1;
  };

  let at = 0;
  while (at < text.length) {
    const letter = text[at];
    const rest = text.slice(at);

    if (letter === '`') {
      const end = text.indexOf('`', at + 1);
      if (text[at + 1] === '`' || end === -1) {
        fail('code between "`" must open and close with one "`" each.');
      }
      const code = text.slice(at + 1, end);
      if (code.includes('\n')) {
        fail(`the code \`${code.split('\n')[0]}...\` runs over the end of a line. Keep it on one line.`);
      }
      flush();
      nodes.push({ type: 'code', text: code });
      at = end + 1;
      continue;
    }

    if (letter === '*') {
      const end = rest.startsWith('**') ? find('**', at + 2) : -1;
      if (end === -1) {
        fail('a "*" that is not part of **bold**. Other emphasis is not read.');
      }
      flush();
      nodes.push({ type: 'strong', children: inlineOf(text.slice(at + 2, end), fail) });
      at = end + 2;
      continue;
    }

    if (letter === '[') {
      const close = find(']', at + 1);
      if (close !== -1 && text[close + 1] === '(') {
        const end = text.indexOf(')', close + 2);
        const address = end === -1 ? '' : text.slice(close + 2, end);
        if (end === -1 || address === '' || /[\s()<>"]/.test(address)) {
          fail(`the link "${text.slice(at, close + 1)}" has an address that cannot be read.`);
        }
        flush();
        nodes.push({ type: 'link', address, children: inlineOf(text.slice(at + 1, close), fail) });
        at = end + 1;
        continue;
      }
      if (close !== -1 && text[close + 1] === '[') {
        fail('a link by a name defined elsewhere ("[text][name]") is not read.');
      }
    }

    if (letter === '<') {
      const address = /^<(https?:\/\/[^\s<>"]+)>/.exec(rest);
      if (address !== null) {
        flush();
        nodes.push({ type: 'link', address: address[1], children: [{ type: 'text', text: address[1] }] });
        at += address[0].length;
        continue;
      }
      if (/^<[A-Za-z/!]/.test(rest)) {
        fail('HTML in a document is not read. Put it between "`" if it is meant as text.');
      }
    }

    if (letter === '\\') {
      fail('a "\\" outside code. Put it between "`".');
    }
    if (rest.startsWith('![')) {
      fail('pictures are not read.');
    }
    words += letter;
    at += 1;
  }
  flush();
  return nodes;
}

/** Text for between two tags. */
export function escapeHtml(text) {
  return text.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
}

/** Text for inside an attribute's quotes. */
export function escapeAttribute(text) {
  return escapeHtml(text).replace(/"/g, '&quot;');
}

function inlineHtml(inline) {
  return inline
    .map((node) => {
      switch (node.type) {
        case 'text':
          return escapeHtml(node.text);
        case 'code':
          return `<code>${escapeHtml(node.text)}</code>`;
        case 'strong':
          return `<strong>${inlineHtml(node.children)}</strong>`;
        case 'link':
          return `<a href="${escapeAttribute(node.address)}">${inlineHtml(node.children)}</a>`;
        default:
          throw new MarkdownError(`a part of a text of the kind "${node.type}" cannot be written.`);
      }
    })
    .join('');
}

/**
 * Writes blocks as HTML.
 *
 * `attributes(block)` is asked for every heading, paragraph and block quote. It answers
 * with the attributes to write into the tag, such as ` id="the-rules"`, or with "".
 */
export function toHtml(blocks, attributes = () => '') {
  const write = (list) => list.map(one).join('\n');
  const one = (block) => {
    switch (block.type) {
      case 'heading':
        return `<h${block.level}${attributes(block)}>${inlineHtml(block.inline)}</h${block.level}>`;
      case 'paragraph':
        return `<p${attributes(block)}>${inlineHtml(block.inline)}</p>`;
      case 'code': {
        const language = block.language === '' ? '' : ` class="language-${escapeAttribute(block.language)}"`;
        return `<pre><code${language}>${escapeHtml(block.text)}\n</code></pre>`;
      }
      case 'quote':
        return `<blockquote${attributes(block)}>\n${write(block.blocks)}\n</blockquote>`;
      case 'list': {
        const tag = block.ordered ? 'ol' : 'ul';
        const start = block.ordered && block.start !== 1 ? ` start="${block.start}"` : '';
        const items = block.items.map((item) =>
          item.length === 1 && item[0].type === 'paragraph'
            ? `<li>${inlineHtml(item[0].inline)}</li>`
            : `<li>\n${write(item)}\n</li>`,
        );
        return `<${tag}${start}>\n${items.join('\n')}\n</${tag}>`;
      }
      case 'table': {
        const row = (cells, tag) => `<tr>${cells.map((cell) => `<${tag}>${inlineHtml(cell)}</${tag}>`).join('')}</tr>`;
        return (
          '<div class="table"><table>\n' +
          `<thead>${row(block.head, 'th')}</thead>\n` +
          `<tbody>\n${block.rows.map((cells) => row(cells, 'td')).join('\n')}\n</tbody>\n` +
          '</table></div>'
        );
      }
      default:
        throw new MarkdownError(`a block of the kind "${block.type}" cannot be written.`);
    }
  };
  return write(blocks);
}

/** Every letter of the blocks in reading order, without space. The build compares it with the page. */
export function lettersOf(blocks) {
  const of = (block) => {
    switch (block.type) {
      case 'heading':
      case 'paragraph':
        return plain(block.inline);
      case 'code':
        return block.text;
      case 'quote':
        return block.blocks.map(of).join('');
      case 'list':
        return block.items.map((item) => item.map(of).join('')).join('');
      case 'table':
        return [block.head, ...block.rows].map((cells) => cells.map(plain).join('')).join('');
      default:
        return '';
    }
  };
  return blocks.map(of).join('').replace(/\s+/g, '');
}

/** Every heading of the blocks, at any depth, in reading order. */
export function headingsOf(blocks) {
  const found = [];
  const walk = (list) => {
    for (const block of list) {
      if (block.type === 'heading') {
        found.push(block);
      } else if (block.type === 'quote') {
        walk(block.blocks);
      } else if (block.type === 'list') {
        block.items.forEach(walk);
      }
    }
  };
  walk(blocks);
  return found;
}
