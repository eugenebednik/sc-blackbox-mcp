// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

/*
 * The page of the ship dashboard.
 *
 * It shows what the program on the PC sends, and sends nothing back but the pairing code.
 * It has no button that does anything in the game.
 *
 * The program sends one small object, the "model": a text for each value under the id that
 * value has in the SDK's field catalog (speed, h2_fuel, qt_state, ...), and a notice when
 * there is something to say. A value with no entry was not sent by the game: it shows as
 * "—", never as zero.
 */

'use strict';

const NO_DATA = '—';
/** The program sends a short message every 10 seconds. This long without one, and the connection counts as lost. */
const SILENCE_MS = 25000;
const TRY_AGAIN_MS = 2000;

const byId = (id) => document.getElementById(id);
const SCREENS = ['starting', 'pairing', 'notice', 'instruments', 'program-lost', 'too-many'];

function show(screen) {
  for (const id of SCREENS) {
    byId(id).hidden = id !== screen;
  }
  document.body.dataset.screen = screen;
}

function setText(element, text) {
  if (element.textContent !== text) {
    element.textContent = text;
  }
}

// ---------------------------------------------------------------------------------------
// Plain words for the game's states
// ---------------------------------------------------------------------------------------

const GEAR = { RETRACTED: 'Up', DEPLOYED: 'Down', DEPLOYING: 'Lowering', RETRACTING: 'Raising' };
const DRIVE = { OFF: 'Off', IDLE: 'Ready', ALIGNING: 'Aligning', TRAVELING: 'Traveling', COOLDOWN: 'Cooling down' };
const MODE = { NAVIGATION: 'Navigation', SCM: 'SCM', STEALTH: 'Stealth', SMP: 'SMP' };
const LEVEL = { warning: ', low', danger: ', very low' };
const POWER = [
  ['pwr_plants', 'power plants'],
  ['pwr_engines', 'engines'],
  ['pwr_weapons', 'weapons'],
  ['pwr_coolers', 'coolers'],
  ['pwr_life_support', 'life support'],
  ['pwr_gravity_gen', 'gravity'],
  ['pwr_sensors', 'sensors'],
  ['pwr_shields', 'shield generators'],
  ['pwr_shield_emitters', 'shield emitters'],
];
const WARNING_LIGHTS = [
  ['ann_pwr', 'Power'],
  ['ann_wpn', 'Weapons'],
  ['ann_thr', 'Thrusters'],
  ['ann_shld', 'Shields'],
  ['ann_cool', 'Cooling'],
  ['ann_qdrv', 'Quantum drive'],
  ['ann_radr', 'Radar'],
  ['ann_prox', 'Proximity'],
  ['ann_hit', 'Hit'],
  ['ann_misl', 'Missile'],
];

// ---------------------------------------------------------------------------------------
// The instruments
// ---------------------------------------------------------------------------------------

function renderGauge(model, id) {
  const gauge = document.querySelector(`[data-gauge="${id}"]`);
  const text = model.fields[id];
  const known = text !== undefined;
  gauge.classList.toggle('no-data', !known);
  setText(gauge.querySelector('.reading'), known ? text : NO_DATA);
  gauge.querySelector('.fill').style.setProperty('--part', String(known ? model.ratios[id] ?? 0 : 0));
  const level = model.levels[id];
  if (level === undefined) {
    delete gauge.dataset.level;
  } else {
    gauge.dataset.level = level;
  }
  const word = gauge.querySelector('.level');
  if (word !== null) {
    setText(word, LEVEL[level] ?? '');
  }
}

function renderShieldFaces(model) {
  let shown = 0;
  for (const face of document.querySelectorAll('[data-face]')) {
    const text = model.fields[face.dataset.face];
    face.hidden = text === undefined;
    if (text !== undefined) {
      shown += 1;
      setText(face.querySelector('dd'), text);
    }
  }
  // A ship with one shield all round has one face: the same as the bar above.
  byId('shield-faces').hidden = shown < 2;
}

function renderDrive(model) {
  const state = model.fields.qt_state;
  const drive = byId('drive');
  const aligning = state === 'ALIGNING';
  const traveling = state === 'TRAVELING';
  drive.classList.toggle('at-work', aligning || traveling);
  setText(byId('drive-state'), state === undefined ? 'None' : DRIVE[state] ?? NO_DATA);

  const destination = model.fields.qt_dest;
  const named = (aligning || traveling) && destination !== undefined && destination !== '---';
  byId('drive-destination').hidden = !named;
  setText(byId('drive-destination'), named ? `to ${destination}` : '');

  byId('drive-travel').hidden = !traveling;
  setText(byId('drive-eta'), model.fields.qt_eta ?? NO_DATA);
  setText(byId('drive-distance'), model.fields.qt_dist ?? NO_DATA);

  byId('drive-align').hidden = !aligning;
  renderGauge(model, 'qt_spool');
  renderGauge(model, 'qt_calib');
}

function renderPower(model) {
  const power = byId('power');
  if (model.on.pwr_all === undefined) {
    setText(power, NO_DATA);
    power.className = 'state';
    return;
  }
  const off = POWER.filter(([id]) => model.on[id] === false).map(([, word]) => word);
  power.className = off.length === 0 ? 'state' : 'state minor';
  if (off.length === 0) {
    setText(power, 'All on');
  } else if (off.length === POWER.length) {
    setText(power, 'All off');
  } else {
    setText(power, `Off: ${off.join(', ')}`);
  }
}

let warningsShown = '';

function renderWarnings(model) {
  const lit = [];
  let any = false;
  for (const [id, word] of WARNING_LIGHTS) {
    const state = model.fields[id];
    if (state === undefined) {
      continue;
    }
    any = true;
    if (state.startsWith('MINOR') || state.startsWith('MAJOR')) {
      lit.push({ word, major: state.startsWith('MAJOR'), flashing: state.endsWith('FLASHING') });
    }
  }
  const signature = JSON.stringify([any, lit]);
  if (signature === warningsShown) {
    return;
  }
  warningsShown = signature;
  const warnings = byId('warnings');
  warnings.replaceChildren();
  if (lit.length === 0) {
    warnings.textContent = any ? 'None' : NO_DATA;
    return;
  }
  lit.forEach((light, index) => {
    const item = document.createElement('span');
    item.className = `state ${light.major ? 'major' : 'minor'}${light.flashing ? ' flashing' : ''}`;
    item.textContent = light.word;
    warnings.append(item);
    if (index < lit.length - 1) {
      warnings.append(', ');
    }
  });
}

function placeLines(model) {
  const { location, location_system: system, jurisdiction } = model.fields;
  const region = [system, jurisdiction].filter((name) => name !== undefined && name !== location);
  return { location, region: region.join(', ') };
}

function renderInstruments(model) {
  const { fields } = model;
  setText(byId('ship-name'), fields.veh_name === undefined || fields.veh_name === '---' ? 'Your ship' : fields.veh_name);
  const mode = fields.master_mode === undefined ? '' : MODE[fields.master_mode] ?? fields.master_mode;
  setText(byId('master-mode'), mode === '' ? '' : `${mode} mode${model.on.master_spooled === false ? ', spooling' : ''}`);

  const speed = model.compact.speed ?? NO_DATA;
  setText(byId('speed'), speed);
  byId('speed').classList.toggle('long', speed.length >= 4);
  // The catalog writes 12,500 m as "12.5k".
  const altitude = fields.alt ?? NO_DATA;
  setText(byId('altitude'), altitude.endsWith('k') ? `${altitude.slice(0, -1)} km` : altitude);
  setText(byId('gear'), fields.gear === undefined ? NO_DATA : GEAR[fields.gear] ?? NO_DATA);
  setText(byId('landed'), model.on.is_landed === undefined ? NO_DATA : model.on.is_landed ? 'Landed' : 'Flying');

  for (const id of ['h2_fuel', 'qt_fuel', 'shields', 'hull']) {
    renderGauge(model, id);
  }
  renderShieldFaces(model);
  renderDrive(model);
  renderPower(model);
  renderWarnings(model);

  const place = placeLines(model);
  setText(byId('location'), place.location ?? NO_DATA);
  setText(byId('region'), place.region);
  setText(byId('armistice'), model.on.armistice_zone === true ? 'Armistice zone' : '');

  const old = model.notice !== null && model.notice.kind === 'old_data';
  byId('instruments').classList.toggle('is-old', old);
  byId('old-data').hidden = !old;
  setText(byId('old-data'), old ? `${model.notice.headline}. ${model.notice.detail}` : '');
}

// ---------------------------------------------------------------------------------------
// Notices: everything that is not the instruments
// ---------------------------------------------------------------------------------------

/** When the program tries the game again, on this device's clock. */
let retryAt = null;
/** The PC's clock minus this device's clock, in milliseconds. */
let clockOffset = 0;

function renderRetry() {
  if (retryAt === null) {
    setText(byId('notice-retry'), '');
    return;
  }
  const seconds = Math.ceil((retryAt - (Date.now() + clockOffset)) / 1000);
  setText(byId('notice-retry'), seconds > 0 ? `Trying again in ${seconds} s.` : 'Trying again now.');
}

function renderNotice(model) {
  const notice = model.notice;
  setText(byId('notice-headline'), notice.headline);
  setText(byId('notice-detail'), notice.detail);
  setText(byId('notice-next'), notice.next);
  retryAt = notice.retryAt;
  renderRetry();
  const place = placeLines(model);
  const where = place.location === undefined ? '' : `You are at ${[place.location, place.region].filter(Boolean).join(', ')}.`;
  setText(byId('notice-place'), where);
  byId('notice').dataset.kind = notice.kind;
}

function render(model) {
  if (model.view === 'instruments') {
    renderInstruments(model);
    show('instruments');
  } else {
    renderNotice(model);
    show('notice');
  }
}

setInterval(renderRetry, 250);

// ---------------------------------------------------------------------------------------
// The connection to the program on the PC
// ---------------------------------------------------------------------------------------

let source = null;
let lastHeard = 0;
let checking = false;

function stopListening() {
  if (source !== null) {
    source.close();
    source = null;
  }
}

function listen() {
  stopListening();
  lastHeard = Date.now();
  let heard = false;
  source = new EventSource('/events');
  source.addEventListener('model', (event) => {
    heard = true;
    lastHeard = Date.now();
    const message = JSON.parse(event.data);
    clockOffset = message.now - Date.now();
    render(message.model);
  });
  source.addEventListener('beat', () => {
    lastHeard = Date.now();
  });
  source.onerror = () => {
    stopListening();
    if (heard) {
      check();
    } else {
      setTimeout(check, TRY_AGAIN_MS); // refused at once: do not ask again and again
    }
  };
}

/** Asks the program whether this device is paired, and goes to the right screen. */
async function check() {
  // Nothing to ask when an earlier check has opened the stream already: this page would
  // then count itself among the pages that are open.
  if (checking || source !== null) {
    return;
  }
  checking = true;
  let paired = null;
  let full = false;
  try {
    const response = await fetch('/session', { cache: 'no-store' });
    if (response.ok) {
      const session = await response.json();
      paired = session.paired === true;
      full = session.full === true;
    }
  } catch {
    paired = null;
  }
  checking = false;
  if (paired === null) {
    show('program-lost');
    setTimeout(check, TRY_AGAIN_MS);
  } else if (paired && full) {
    show('too-many');
    setTimeout(check, TRY_AGAIN_MS);
  } else if (paired) {
    listen();
  } else {
    show('pairing');
    byId('code').focus();
  }
}

setInterval(() => {
  if (source !== null && Date.now() - lastHeard > SILENCE_MS) {
    stopListening();
    check();
  }
}, TRY_AGAIN_MS);

// A phone that was asleep finds out at once whether the program is still there.
document.addEventListener('visibilitychange', () => {
  if (document.visibilityState === 'visible' && (source === null || Date.now() - lastHeard > SILENCE_MS)) {
    stopListening();
    check();
  }
});

// ---------------------------------------------------------------------------------------
// Pairing
// ---------------------------------------------------------------------------------------

/** A wait in words: "30 seconds", "2 minutes". */
function waitWords(seconds) {
  if (seconds < 90) {
    return seconds === 1 ? '1 second' : `${seconds} seconds`;
  }
  return `${Math.ceil(seconds / 60)} minutes`;
}

function pairingProblem(text) {
  const problem = byId('pair-problem');
  problem.hidden = text === '';
  problem.textContent = text;
}

/** Sends the code. Returns whether this device is paired now. */
async function pair(code, fromLink) {
  const button = byId('pair-button');
  button.disabled = true;
  let answer = null;
  try {
    const response = await fetch('/pair', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ code }),
    });
    answer = await response.json();
  } catch {
    answer = null;
  }
  button.disabled = false;
  if (answer !== null && answer.paired === true) {
    pairingProblem('');
    byId('code').value = '';
    listen();
    return true;
  }
  show('pairing');
  if (answer === null) {
    pairingProblem('The program on your PC does not answer. See that it is still running, then type the code again.');
  } else if (answer.reason === 'locked') {
    pairingProblem(
      `Too many wrong codes from this device. Wait ${waitWords(answer.wait_seconds)}, then type the code that the program on your PC shows.`,
    );
  } else if (fromLink) {
    pairingProblem('The code in the link is not the right one any more. Type the code that the program on your PC shows now.');
  } else if (answer.reason === 'expired') {
    pairingProblem('That code has expired. The program on your PC shows a new code now: type that one.');
  } else {
    pairingProblem('That is not the code. Look at the dashboard program on your PC and type the code it shows.');
  }
  byId('code').select();
  return false;
}

byId('code').addEventListener('input', () => {
  const input = byId('code');
  const digits = input.value.replace(/\D/g, '').slice(0, 6);
  input.value = digits.length > 3 ? `${digits.slice(0, 3)} ${digits.slice(3)}` : digits;
  pairingProblem('');
  // Six digits are the whole code: no need to press the button.
  if (digits.length === 6) {
    pair(digits, false);
  }
});

byId('pair-form').addEventListener('submit', (event) => {
  event.preventDefault();
  const digits = byId('code').value.replace(/\D/g, '');
  if (digits.length === 6) {
    pair(digits, false);
  } else {
    pairingProblem('The code has six digits. Type all six.');
  }
});

// ---------------------------------------------------------------------------------------
// Start
// ---------------------------------------------------------------------------------------

async function start() {
  // The code from the picture the program shows arrives after the "#". It is taken out of
  // the address at once, so that it is not kept in the history or in a bookmark.
  const fromLink = location.hash.replace(/\D/g, '');
  if (location.hash !== '') {
    history.replaceState(null, '', location.pathname);
  }
  if (fromLink.length === 6) {
    let paired = false;
    try {
      const response = await fetch('/session', { cache: 'no-store' });
      paired = response.ok && (await response.json()).paired === true;
    } catch {
      paired = false;
    }
    if (!paired && (await pair(fromLink, true))) {
      return;
    }
    if (!paired) {
      return;
    }
  }
  check();
}

start();
