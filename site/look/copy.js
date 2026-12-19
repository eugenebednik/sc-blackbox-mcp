// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

// The one script of the site: a button that copies the sentence to say to an agent.
//
// The page works without it. The sentence stands in the page as text, and one click or
// tap on it selects all of it. The script adds a button below the sentence and says
// what happened when it was pressed. It reads nothing else, stores nothing and sends
// nothing.

(() => {
  const sentence = document.getElementById('say');
  if (sentence === null) {
    return;
  }
  const words = sentence.textContent.replace(/\s+/g, ' ').trim();

  const button = document.createElement('button');
  button.type = 'button';
  button.className = 'copy';
  button.textContent = 'Copy the sentence';

  // A screen reader says the status when its words change.
  const status = document.createElement('span');
  status.className = 'copy__status';
  status.setAttribute('role', 'status');

  const line = document.createElement('p');
  line.className = 'copy-line';
  line.append(button, status);
  sentence.after(line);

  let clear = 0;
  const say = (message) => {
    status.textContent = message;
    window.clearTimeout(clear);
    clear = window.setTimeout(() => {
      status.textContent = '';
    }, 6000);
  };

  const select = () => {
    const range = document.createRange();
    range.selectNodeContents(sentence);
    const selection = window.getSelection();
    selection.removeAllRanges();
    selection.addRange(range);
  };

  button.addEventListener('click', async () => {
    try {
      await navigator.clipboard.writeText(words);
      say('Copied. Paste it into your agent.');
    } catch {
      // No access to the clipboard, as on a page without https: leave the sentence selected.
      select();
      say('Not copied. The sentence is selected: copy it with Ctrl+C, or Cmd+C on a Mac.');
    }
  });
})();
