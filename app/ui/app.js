// The Neatfall window. File names are untrusted, so text is only ever set
// with textContent, never as HTML.
const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const $ = (id) => document.getElementById(id);

function make(tag, props = {}, ...children) {
  const el = Object.assign(document.createElement(tag), props);
  el.append(...children);
  return el;
}

/** "Photo.JPG" becomes a block that says jpg. */
function block(name) {
  const ending = /[^.]\.([\p{L}\p{N}_-]{1,8})$/u.exec(name)?.[1].toLowerCase();
  return make('span', { className: 'block', textContent: ending ?? 'file' });
}
const files = (n) => (n === 1 ? '1 file' : `${n} files`);
let state;
let screen;
let knownMoves; // Ids already on screen, so only new arrivals animate.
let drawn = {}; // What the case and the list last showed.
let firstSort = false; // The first sort drops every block into the case.

function go(name) {
  if (screen === name) return;
  screen = name;
  $('message').hidden = true;
  for (const id of ['welcome', 'home', 'settings']) $(id).hidden = id !== name;
  document.querySelector(`#${name} h1`).focus();
}

let messageTimer;
function say(text) {
  $('message').textContent = text;
  $('message').hidden = false;
  clearTimeout(messageTimer);
  messageTimer = setTimeout(() => { $('message').hidden = true; }, 6000);
}

/** Runs a command with its button disabled, and shows any error in words. */
async function run(button, action) {
  button.disabled = true;
  try {
    return await action();
  } catch (error) {
    say(String(error));
  } finally {
    button.disabled = false;
  }
}

async function refresh() {
  state = await invoke('view');
  if (screen === 'settings') return;
  if (state.started) {
    showHome();
  } else if (screen !== 'welcome') {
    await showWelcome();
  }
}

// ---------- Welcome ----------

const TURNS = [-11, 7, -4, 16, -19, 3, 10, -7, 22, -14, 5];

async function showWelcome() {
  let choices = [];
  let blocked = state.blocked;
  if (!blocked) {
    try {
      choices = await invoke('preview');
    } catch (error) {
      blocked = String(error);
    }
  }
  $('choices').replaceChildren(...choices.map((c) => {
    const box = make('input', { type: 'checkbox', checked: true, value: c.path });
    const name = make('span', { className: 'name', title: c.name, textContent: c.name });
    const to = make('span', { className: 'to quiet', textContent: c.folder });
    return make('li', {}, make('label', {}, box, block(c.name), name, to));
  }));
  $('pile').replaceChildren(...choices.slice(0, 60).map((c, i) => {
    const spilled = block(c.name);
    spilled.style.setProperty('--turn', `${TURNS[i % TURNS.length]}deg`);
    spilled.style.setProperty('--y', `${(i * 7) % 9 - 4}px`);
    return spilled;
  }));
  $('welcome').dataset.blocked = blocked ? 'yes' : '';
  countChoices(blocked);
  go('welcome');
}

function countChoices(blocked) {
  const boxes = [...$('choices').querySelectorAll('input')];
  const n = boxes.filter((b) => b.checked).length;
  [...$('pile').children].forEach((b, i) => b.classList.toggle('out', !boxes[i].checked));
  const where = state.folder_name;
  if (blocked) {
    $('welcome-title').textContent = 'Neatfall can’t start yet';
    $('welcome-text').textContent = blocked;
    $('begin').textContent = 'Open settings';
  } else if (!boxes.length) {
    $('welcome-title').textContent = `${where} is ready`;
    $('welcome-text').textContent = 'There’s nothing to tidy right now. New downloads will be sorted into folders as they finish. You can undo any move.';
    $('begin').textContent = 'Start sorting';
  } else {
    $('welcome-title').textContent = n ? `${files(n)} will move` : 'No files will move';
    $('welcome-text').textContent = `These go into folders inside ${where}. Untick any you want to leave alone. Nothing is deleted, and you can undo any move.`;
    $('begin').textContent = n ? `Move ${files(n)} and start` : 'Start with new downloads';
  }
}
$('choices').addEventListener('change', () => countChoices());

$('begin').addEventListener('click', () => run($('begin'), async () => {
  if ($('welcome').dataset.blocked) return openSettings();
  const boxes = [...$('choices').querySelectorAll('input')];
  const paths = (checked) => boxes.filter((b) => b.checked === checked).map((b) => b.value);
  firstSort = true;
  await invoke('begin', { sort: paths(true), keep: paths(false) });
  await refresh();
  await invoke('set_autostart', { on: $('welcome-autostart').checked });
}));

// ---------- Home ----------

const WAITS = [[1, 'Don’t wait'], [10, '10 seconds'], [60, '1 minute'], [300, '5 minutes'], [1800, '30 minutes']];
const waitText = (s) => WAITS.find(([n]) => n === s)?.[1] ?? `${s} seconds`;

function dayName(date) {
  const day = (d) => new Date(d.getFullYear(), d.getMonth(), d.getDate());
  const ago = Math.round((day(new Date()) - day(date)) / 864e5);
  if (ago === 0) return 'Today';
  if (ago === 1) return 'Yesterday';
  return date.toLocaleDateString(undefined, { weekday: 'long', day: 'numeric', month: 'long' });
}

function showHome() {
  const { blocked, paused, problems, moves, folder_name: where } = state;
  const seconds = state.config.settle_seconds;
  const when = seconds <= 1 ? 'as soon as they finish' : `${waitText(seconds)} after they finish`;
  $('home-title').textContent = blocked ? 'Sorting has stopped' : paused ? 'Paused' : `Watching ${where}`;
  $('home-text').textContent = blocked ?? (paused
    ? 'New downloads stay where they are until you resume.'
    : `Downloads are sorted ${when}. Closing this window keeps Neatfall in the tray.`);
  $('pause').textContent = paused ? 'Resume' : 'Pause';
  $('problems').hidden = !problems.length;
  $('problems').replaceChildren(...problems.map((p) => make('li', { textContent: p })));

  // Redrawing would cut a falling block short, so only do it for real changes.
  const list = JSON.stringify([dayName(new Date()), moves]);
  const changed = drawn.list !== list;
  drawn.list = list;
  const fresh = knownMoves ? moves.filter((m) => !knownMoves.has(m.id)) : [];
  drawCase(fresh);
  go('home');
  if (!changed) return;

  // Keep keyboard focus in place when the list is redrawn.
  const focused = document.activeElement?.closest?.('.move')?.dataset.id;
  const wasUndo = document.activeElement?.classList.contains('undo');
  const parts = [];
  let day, rows;
  for (const m of moves) {
    const date = new Date(m.time * 1000);
    if (dayName(date) !== day) {
      day = dayName(date);
      rows = make('ul', { className: 'rows' });
      parts.push(make('h2', { textContent: day }), rows);
    }
    rows.append(moveRow(m, date, fresh.includes(m)));
  }
  if (!moves.length) {
    parts.push(make('div', { className: 'empty' },
      make('h2', { textContent: 'Nothing moved yet' }),
      make('p', { className: 'quiet', textContent: 'Download something. When it finishes, it goes to its folder and shows up here, with a button to undo.' })));
  }
  $('moves').replaceChildren(...parts);
  knownMoves = new Set(moves.map((m) => m.id));
  if (focused) {
    const row = document.querySelector(`.move[data-id="${CSS.escape(focused)}"]`);
    row?.querySelector(wasUndo ? '.undo' : '.name')?.focus();
  }
}

/** One box per folder, holding a block for each of its newest files. */
function drawCase(fresh) {
  const narrow = matchMedia('(max-width: 600px)').matches;
  const now = JSON.stringify([narrow, state.folders]);
  if (drawn.case === now) return;
  drawn.case = now;
  const focused = document.activeElement?.closest?.('.box')?.dataset.folder;
  let folders = state.folders;
  if (folders.length > 12) folders = folders.filter((f) => f.count);
  const most = narrow ? 2 : folders.length > 9 ? 4 : 3;
  const lines = Math.ceil(folders.length / most);
  const rows = [];
  let late = 0;
  for (let i = 0, at = 0; i < lines; i++) {
    const take = Math.ceil((folders.length - at) / (lines - i));
    rows.push(make('div', {}, ...folders.slice(at, at + take).map((f) => {
      const blocks = f.newest.map(block);
      for (const m of fresh.filter((m) => m.folder === f.name && m.present)) {
        const landed = block(m.name);
        const same = blocks.findIndex((b) => b.textContent === landed.textContent && !b.className.includes('landing'));
        if (same >= 0) blocks.splice(same, 1);
        landed.classList.add('landing');
        blocks.unshift(landed);
      }
      if (firstSort) {
        for (const b of blocks) {
          b.classList.add('landing');
          b.style.setProperty('--late', `${Math.min(late++ * 35, 900)}ms`);
        }
      }
      const box = make('button', { className: 'box', disabled: !f.exists, title: f.exists ? `Open ${f.name}` : '' },
        make('span', {}, make('span', { className: 'name', textContent: f.name }), make('span', { className: 'count', textContent: f.count })),
        make('span', { className: 'set' }, ...blocks));
      box.setAttribute('aria-label', `${f.name}, ${files(f.count)}`);
      box.dataset.folder = f.name;
      box.style.setProperty('--share', 1 + Math.log10(1 + f.count) * 0.6);
      box.addEventListener('click', () => run(box, () => invoke('open_sorted', { folder: f.name })));
      return box;
    })));
    at += take;
  }
  firstSort = false;
  $('case').replaceChildren(...rows);
  $('case').hidden = !rows.length;
  // Blocks that wrapped out of sight must not fly past.
  for (const b of document.querySelectorAll('.set .landing')) {
    if (b.offsetTop > b.parentElement.firstChild.offsetTop) b.classList.remove('landing');
  }
  if (focused) document.querySelector(`.box[data-folder="${CSS.escape(focused)}"]`)?.focus();
}
matchMedia('(max-width: 600px)').addEventListener('change', () => { if (screen === 'home') drawCase([]); });

function moveRow(m, date, isNew) {
  const name = make('button', {
    className: 'name', textContent: m.name, disabled: !m.present,
    title: m.present ? `Show ${m.name} in its folder` : 'This file has since been moved or deleted',
  });
  name.addEventListener('click', () => run(name, () => invoke('show_file', { id: m.id })));
  const time = make('time', {
    dateTime: date.toISOString(),
    textContent: date.toLocaleTimeString(undefined, { hour: 'numeric', minute: '2-digit' }),
  });
  const undo = make('button', { className: 'undo link', textContent: 'Undo', disabled: !m.present });
  undo.setAttribute('aria-label', `Undo moving ${m.name}`);
  undo.addEventListener('click', () => run(undo, async () => {
    await invoke('undo', { id: m.id });
    say(`Put ${m.name} back in ${state.folder_name}. It will stay there.`);
    await refresh();
  }));
  const row = make('li', { className: isNew ? 'move fresh' : 'move' },
    block(m.name), name, make('span', { className: 'name-to quiet', textContent: m.folder }), time, undo);
  row.dataset.id = m.id;
  return row;
}

$('pause').addEventListener('click', () => run($('pause'), async () => {
  await invoke('set_paused', { paused: !state.paused });
  await refresh();
}));
$('open-folder').addEventListener('click', () => run($('open-folder'), () => invoke('open_folder')));

// ---------- Settings ----------

let originalCategories;

function pairRow(folder, words, wordsLabel) {
  const text = (value, label, className) => {
    const input = make('input', { type: 'text', value, className, spellcheck: false, autocomplete: 'off' });
    input.setAttribute('aria-label', label);
    return input;
  };
  const remove = make('button', { type: 'button', className: 'link', textContent: 'Remove' });
  remove.setAttribute('aria-label', `Remove ${folder || 'this row'}`);
  const row = make('div', { className: 'pair' },
    text(folder, 'Folder', 'to'), text(words, wordsLabel, 'words'), remove);
  remove.addEventListener('click', () => {
    const next = row.nextElementSibling ?? row.previousElementSibling;
    row.remove();
    (next?.querySelector('input') ?? $('save')).focus();
  });
  return row;
}
const typeRow = (c) => pairRow(c.folder, c.extensions.join(' '), 'File endings');
const wordRow = (r) => pairRow(r.folder, r.words.join(', '), 'Words');

async function openSettings() {
  const { config } = state;
  $('folder').textContent = state.folder;
  const waits = WAITS.some(([n]) => n === config.settle_seconds)
    ? WAITS : [...WAITS, [config.settle_seconds, waitText(config.settle_seconds)]];
  $('settle').replaceChildren(...waits.map(([value, textContent]) => make('option', { value, textContent })));
  $('settle').value = config.settle_seconds;
  $('categories').replaceChildren(...config.categories.map(typeRow));
  $('rules').replaceChildren(...config.name_rules.map(wordRow));
  $('fallback').value = config.fallback_folder;
  $('form-error').textContent = '';
  $('autostart').checked = await invoke('autostart');
  go('settings');
  $('form').scrollTop = 0;
}

function readForm() {
  $('form').querySelectorAll('[aria-invalid]').forEach((i) => i.removeAttribute('aria-invalid'));
  const fail = (input, message) => {
    input.setAttribute('aria-invalid', 'true');
    input.focus();
    throw message;
  };
  const folderName = (input) => {
    const value = input.value.trim();
    if (!value) fail(input, 'Give this folder a name.');
    if (/[<>:"/\\|?*]/.test(value) || value.endsWith('.')) {
      fail(input, 'Folder names can’t end with a dot or use < > : " / \\ | ? *');
    }
    return value;
  };
  const rows = (id, split) => [...$(id).children].map((row) => {
    const [to, words] = row.querySelectorAll('input');
    const list = words.value.split(split).map((w) => w.trim()).filter(Boolean);
    if (!list.length) fail(words, 'Fill this in, or remove the row.');
    return [folderName(to), list];
  });
  return {
    settle_seconds: Number($('settle').value),
    categories: rows('categories', /[\s,;]+/).map(([folder, list]) => (
      { folder, extensions: list.map((e) => e.replace(/^[*.]+/, '').toLowerCase()).filter(Boolean) })),
    name_rules: rows('rules', ',').map(([folder, words]) => ({ folder, words })),
    fallback_folder: folderName($('fallback')),
  };
}

async function leaveSettings() {
  screen = undefined;
  $('settings').hidden = true;
  await refresh();
}

$('open-settings').addEventListener('click', () => run($('open-settings'), openSettings));
$('close-settings').addEventListener('click', leaveSettings);
$('form').addEventListener('submit', (e) => { e.preventDefault(); $('save').click(); });
$('add-category').addEventListener('click', () => addRow('categories', typeRow({ folder: '', extensions: [] })));
$('add-rule').addEventListener('click', () => addRow('rules', wordRow({ folder: '', words: [] })));
function addRow(id, row) {
  $(id).append(row);
  row.querySelector('input').focus();
}
$('defaults').addEventListener('click', () => run($('defaults'), async () => {
  originalCategories ??= (await invoke('default_config')).categories;
  $('categories').replaceChildren(...originalCategories.map(typeRow));
}));
$('save').addEventListener('click', () => run($('save'), async () => {
  $('form-error').textContent = '';
  try {
    const config = readForm();
    await invoke('save_config', { config });
    await invoke('set_autostart', { on: $('autostart').checked });
  } catch (error) {
    $('form-error').textContent = String(error);
    return;
  }
  await leaveSettings();
  say('Settings saved.');
}));
$('change-folder').addEventListener('click', () => run($('change-folder'), async () => {
  if (await invoke('choose_folder')) await leaveSettings();
}));
document.addEventListener('keydown', (e) => {
  if (e.key === 'Escape' && screen === 'settings') leaveSettings();
});

$('case').addEventListener('animationend', (e) => e.target.classList.remove('landing'));

// ---------- Start ----------

listen('changed', refresh);
listen('problem', (event) => say(event.payload));
refresh().catch((error) => say(String(error)));
