// The numbers page. login.json holds the GoatCounter key, locked with an ID and password.
// Signing in unlocks it in the browser; the ID, password and key are never sent to this website.
const $ = (id) => document.getElementById(id);
const REPO = 'jatinpal548/Neatfall', SAVED = 'neatfall-numbers';
const num = (n) => n.toLocaleString('en');
const many = (n, one, more = `${one}s`) => `${num(n)} ${n === 1 ? one : more}`;
const iso = (d) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
const nice = (day, long) => new Date(`${day}T12:00`).toLocaleDateString('en', { day: 'numeric', month: long ? 'long' : 'short', ...(long && { weekday: 'long' }) });
const add = (parent, tag, text, cls) => { const e = document.createElement(tag); if (text !== undefined) e.textContent = text; if (cls) e.className = cls; parent.append(e); return e; };
const wait = (ms) => new Promise((done) => setTimeout(done, ms));
const saved = () => { try { return JSON.parse(sessionStorage.getItem(SAVED) ?? localStorage.getItem(SAVED)); } catch { return null; } };
const forget = () => { sessionStorage.removeItem(SAVED); localStorage.removeItem(SAVED); };
let link = saved(), locked = null, setup = location.search === '?setup', example = location.search === '?example', days = 30, run = 0;

// The lock: PBKDF2 makes each guess slow, AES-GCM refuses a wrong ID or password.
const ROUNDS = 1_000_000;
const pack = (bytes) => btoa(String.fromCharCode(...bytes)), unpack = (text) => Uint8Array.from(atob(text), (c) => c.charCodeAt(0));
async function lockKey(id, pass, salt, rounds, use) {
  const words = new TextEncoder().encode(JSON.stringify([id.trim().toLowerCase(), pass.normalize('NFC')]));
  const base = await crypto.subtle.importKey('raw', words, 'PBKDF2', false, ['deriveKey']);
  return crypto.subtle.deriveKey({ name: 'PBKDF2', hash: 'SHA-256', salt, iterations: rounds }, base, { name: 'AES-GCM', length: 256 }, false, [use]);
}
async function lock(id, pass, secret) {
  const salt = crypto.getRandomValues(new Uint8Array(16)), iv = crypto.getRandomValues(new Uint8Array(12));
  const data = await crypto.subtle.encrypt({ name: 'AES-GCM', iv }, await lockKey(id, pass, salt, ROUNDS, 'encrypt'), new TextEncoder().encode(JSON.stringify(secret)));
  return { rounds: ROUNDS, salt: pack(salt), iv: pack(iv), data: pack(new Uint8Array(data)) };
}
async function unlock(id, pass, box) {
  const key = await lockKey(id, pass, unpack(box.salt), box.rounds, 'decrypt');
  try { return JSON.parse(new TextDecoder().decode(await crypto.subtle.decrypt({ name: 'AES-GCM', iv: unpack(box.iv) }, key, unpack(box.data)))); }
  catch { return null; }
}

class Problem extends Error {}
async function ask({ code, key }, what, query = {}, again = 2) {
  let answer;
  try {
    answer = await fetch(`https://${code}.goatcounter.com/api/v0/stats/${what}?${new URLSearchParams(query)}`, { headers: { Authorization: `Bearer ${key}`, 'Content-Type': 'application/json' } });
  } catch { throw new Problem(`Couldn’t reach GoatCounter. If you use Brave or an ad blocker, turn it off for this page. Otherwise, check your internet connection.`); }
  if (answer.status === 429 && again) { await wait(1100); return ask({ code, key }, what, query, again - 1); }
  if (answer.status === 401) throw new Problem('GoatCounter didn’t accept that key. It may have been deleted or not fully copied.');
  if (answer.status === 403) throw new Problem('That key isn’t allowed to read the numbers. In GoatCounter, give it “Read statistics”.');
  if (answer.status === 404 || answer.status === 400) throw new Problem(`GoatCounter has no counter called “${code}”, or it couldn’t answer.`);
  if (!answer.ok) throw new Problem(`GoatCounter had a problem (${answer.status}). Try again in a minute.`);
  return answer.json();
}

// `count` days ending `back` days ago. GoatCounter wants times on the hour.
function period(count, back = 0) {
  const end = new Date(), list = [];
  end.setDate(end.getDate() - back);
  for (let i = count - 1; i >= 0; i--) { const d = new Date(end); d.setDate(d.getDate() - i); list.push(iso(d)); }
  const from = new Date(`${list[0]}T00:00`), to = new Date(`${list.at(-1)}T23:00`);
  for (const d of [from, to]) d.setMinutes(0, 0, 0);
  const text = (d) => `${d.toISOString().slice(0, 13)}:00:00Z`;
  return { list, query: { start: text(from), end: text(to) } };
}
function tally(hits, list) {
  const perDay = Object.fromEntries(list.map((day) => [day, { day, visits: 0, clicks: 0 }]));
  for (const hit of hits) {
    if (hit.event && !hit.path.startsWith('download')) continue;
    for (const s of hit.stats ?? []) if (perDay[s.day]) perDay[s.day][hit.event ? 'clicks' : 'visits'] += s.daily;
  }
  const all = Object.values(perDay), sum = (k) => all.reduce((n, d) => n + d[k], 0);
  return { days: all, visits: sum('visits'), clicks: sum('clicks') };
}

async function read(count) {
  const now = period(count), before = period(count, count);
  const { hits } = await ask(link, 'hits', { ...now.query, limit: 100 });
  const old = await ask(link, 'hits', { ...before.query, limit: 100 });
  const result = { ...tally(hits, now.list), before: tally(old.hits, before.list), sources: [], places: [], systems: [] };
  const page = hits.find((h) => !h.event);
  if (!page) return result;
  // One at a time: GoatCounter answers four questions a second.
  for (const [name, what] of [['sources', 'toprefs'], ['places', 'locations'], ['systems', 'systems']]) {
    await wait(260);
    result[name] = (await ask(link, what, { ...now.query, limit: 100, include_paths: page.path_id })).stats.map((s) => [s.name, s.count]);
  }
  return result;
}
async function github() {
  const [releases, repo] = await Promise.all([`/releases?per_page=100`, ''].map(async (path) => {
    const answer = await fetch(`https://api.github.com/repos/${REPO}${path}`);
    if (!answer.ok) throw new Error(answer.status);
    return answer.json();
  }));
  return { versions: releases.map((r) => [`Version ${r.tag_name.replace(/^v/, '')}`, r.assets.reduce((n, a) => n + a.download_count, 0)]), stars: repo.stargazers_count };
}

// Made-up numbers that add up, for the example.
function pretend(count) {
  const wave = [9, 12, 8, 14, 11, 21, 18, 10, 13, 9, 16, 12, 24, 19];
  const make = (list, lift) => {
    const all = list.map((day, i) => { const visits = Math.round((wave[i % 14] * lift * (i + 20)) / (count + 10)); return { day, visits, clicks: Math.round(visits * [.12, .2, .16, .09][i % 4]) }; });
    const sum = (k) => all.reduce((n, d) => n + d[k], 0);
    return { days: all, visits: sum('visits'), clicks: sum('clicks') };
  };
  const now = make(period(count).list, 1.3), before = make(period(count, count).list, .8);
  const share = (parts) => { let left = now.visits; return parts.map(([name, p], i) => { const n = i === parts.length - 1 ? left : Math.round(now.visits * p); left -= n; return [name, n]; }); };
  return { ...now, before,
    sources: share([['www.instagram.com', .38], ['', .27], ['www.youtube.com', .16], ['Google', .11], ['github.com', .08]]),
    places: share([['India', .52], ['United States', .17], ['United Arab Emirates', .13], ['United Kingdom', .1], ['Germany', .08]]),
    systems: share([['Windows', .46], ['Android', .33], ['iOS', .15], ['macOS', .06]]) };
}

function rows(id, items, names = (n) => n, empty = 'Nothing yet.') {
  const list = $(id); list.replaceChildren();
  const all = items.filter(([, n]) => n > 0).sort((a, b) => b[1] - a[1]);
  if (!all.length) { add(list, 'li', empty, 'none'); return; }
  const shown = all.length > 6 ? [...all.slice(0, 5), [`${all.length - 5} more`, all.slice(5).reduce((n, [, c]) => n + c, 0)]] : all;
  const total = all.reduce((n, [, c]) => n + c, 0);
  for (const [name, n] of shown) {
    const row = add(list, 'li'); row.style.setProperty('--w', `${(n / total) * 100}%`);
    add(row, 'span', names(name)).title = names(name); add(row, 'b', num(n));
  }
}
const source = (n) => ({ '': 'Opened directly, or not known', '(unknown)': 'Opened directly, or not known' })[n] ?? n.replace(/^https?:\/\//, '').replace(/^(www|l|lm|m|out)\./, '').replace(/\/$/, '');

function chart(all) {
  const box = $('chart'); box.replaceChildren();
  const most = Math.max(...all.map((d) => Math.max(d.visits, d.clicks)));
  const step = 10 ** Math.floor(Math.log10(Math.max(most, 1))), top = Math.max([1, 2, 4, 5, 10].map((m) => m * step).find((t) => t >= most), 4);
  for (const [part, cls] of [[1, 'scale max'], [.5, 'scale'], [0, 'scale']]) add(box, 'div', num(top * part), cls).style.setProperty('--at', part);
  const every = Math.ceil(all.length / (innerWidth < 760 ? 4 : 7));
  const summary = () => { $('read').textContent = 'Each column is one day’s visits. The red part clicked Download.'; };
  const show = (bar, d) => { box.querySelector('.on')?.classList.remove('on'); bar.classList.add('on'); $('read').textContent = `${nice(d.day, true)}: ${many(d.visits, 'visit')}, ${many(d.clicks, 'download click')}`; };
  all.forEach((d, i) => {
    const bar = add(box, 'div', undefined, 'day');
    const red = Math.min(d.clicks, Math.max(d.visits, d.clicks)), ink = Math.max(d.visits - d.clicks, 0);
    for (const n of [ink, red]) add(bar, 'i').style.setProperty('--h', `${(n / top) * 100}%`);
    if (i % every === 0 && all.length - i > every / 2) add(bar, 'span', nice(d.day));
    bar.addEventListener('pointerenter', () => show(bar, d)); bar.addEventListener('click', () => show(bar, d));
  });
  box.onpointerleave = (e) => { if (e.pointerType === 'mouse') { box.querySelector('.on')?.classList.remove('on'); summary(); } };
  summary();
  $('table').replaceChildren(...all.map((d) => { const tr = document.createElement('tr'); add(tr, 'td', nice(d.day, true)); add(tr, 'td', d.visits); add(tr, 'td', d.clicks); return tr; }));
}

function draw(data) {
  const { visits, clicks, before } = data;
  $('visits').textContent = num(visits); $('clicks').textContent = num(clicks);
  const odds = clicks ? Math.round(visits / clicks) : 0;
  $('finding').textContent = !visits ? 'No visits yet' : !clicks ? 'Nobody has clicked Download yet' : odds <= 1 ? 'Almost everyone clicked Download' : `About 1 in ${odds} visits led to a download click`;
  const change = visits - before.visits;
  $('compare').textContent = !visits ? 'New visits appear here within a minute or so.' : !before.visits ? `There were no visits in the ${days} days before.`
    : change ? `${num(Math.abs(change))} ${change > 0 ? 'more' : 'fewer'} ${Math.abs(change) === 1 ? 'visit' : 'visits'} than in the ${days} days before.` : `The same number of visits as in the ${days} days before.`;
  chart(data.days);
  rows('sources', data.sources, source);
  rows('places', data.places, (n) => n || 'Not known');
  rows('systems', data.systems, (n) => n || 'Not known');
  const total = data.systems.reduce((n, [, c]) => n + c, 0), pc = data.systems.reduce((n, [name, c]) => n + (/windows/i.test(name) ? c : 0), 0);
  $('systems-note').textContent = total ? `${Math.round((pc / total) * 100)}% were on Windows, where Neatfall can be installed.` : '';
  $('when').textContent = example ? '' : `Updated ${new Date().toLocaleTimeString('en', { hour: 'numeric', minute: '2-digit' })}.`;
}
function drawGithub({ versions, stars }) {
  rows('github', versions, undefined, 'No downloads yet.');
  $('github-note').textContent = `${many(stars, 'star')}. These are all-time downloads, from the website and GitHub together. They include one each time the website is updated. Website downloads before 26 December 2026 aren’t included.`;
}

function view() {
  const making = !example && (setup || (!link && !locked)), on = !making && (!!link || example);
  $('setup').hidden = !making; $('login').hidden = making || on; $('numbers').hidden = !on; $('tools').hidden = !on;
  $('example').hidden = !example; $('refresh').hidden = $('leave').hidden = example;
}
async function load() {
  const mine = ++run; view(); $('error').textContent = '';
  if (example) { draw(pretend(days)); drawGithub({ versions: [['Version 0.2.0', 27]], stars: 6 }); return true; }
  $('numbers').classList.add('busy'); $('refresh').disabled = true;
  github().then((g) => mine === run && drawGithub(g), () => { if (mine === run) { rows('github', []); $('github-note').textContent = 'GitHub didn’t answer. Try again later.'; } });
  try { const data = await read(days); if (mine === run) draw(data); return true; }
  catch (e) {
    if (mine !== run) return false;
    if (!(e instanceof Problem)) console.error(e);
    $('error').textContent = e instanceof Problem ? e.message : 'The numbers couldn’t be read. Try again.';
    $('finding').textContent = 'Numbers not loaded'; $('compare').textContent = ''; $('visits').textContent = $('clicks').textContent = '–';
    for (const id of ['chart', 'table', 'sources', 'places', 'systems']) $(id).replaceChildren();
    $('read').textContent = $('systems-note').textContent = '';
    return false;
  } finally { if (mine === run) { $('numbers').classList.remove('busy'); $('refresh').disabled = false; } }
}

$('login-form').addEventListener('submit', async (e) => {
  e.preventDefault();
  $('login-go').disabled = true; $('login-error').textContent = '';
  try {
    const found = await unlock($('id').value, $('pass').value, locked);
    if (!found) { $('login-error').textContent = 'Wrong ID or password.'; $('pass').select(); return; }
    forget(); ($('stay').checked ? localStorage : sessionStorage).setItem(SAVED, JSON.stringify(found));
    link = found; $('login-form').reset(); load();
  } catch (error) { console.error(error); $('login-error').textContent = 'Signing in didn’t work. Reload the page and try again.'; }
  finally { $('login-go').disabled = false; }
});
$('setup-form').addEventListener('submit', async (e) => {
  e.preventDefault();
  const id = $('new-id').value.trim(), pass = $('new-pass').value, key = $('key').value.trim(), code = $('setup').dataset.code;
  const stop = (text, field) => { $('setup-error').textContent = text; $(field).focus(); };
  $('made').hidden = true; $('setup-error').textContent = '';
  if (!id) return stop('Choose an ID.', 'new-id');
  if (pass.length < 14 || new Set(pass).size < 6) return stop('That password is too easy to guess. Use at least 14 characters, such as four or five unrelated words.', 'new-pass');
  if (pass.toLowerCase().includes(id.toLowerCase())) return stop('Don’t put your ID in your password.', 'new-pass');
  if (pass !== $('again').value) return stop('The two passwords aren’t the same.', 'again');
  $('setup-go').disabled = true;
  try {
    await ask({ code, key }, 'total', period(1).query);
    $('locked').value = JSON.stringify(await lock(id, pass, { code, key }));
    for (const field of ['new-pass', 'again', 'key']) $(field).value = '';
    $('made').hidden = false; $('locked').focus(); $('locked').select();
  } catch (error) { if (!(error instanceof Problem)) console.error(error); $('setup-error').textContent = error instanceof Problem ? error.message : 'That didn’t work. Try again.'; }
  finally { $('setup-go').disabled = false; }
});
$('copy').addEventListener('click', async () => {
  try { await navigator.clipboard.writeText($('locked').value); $('copy').textContent = 'Copied'; setTimeout(() => { $('copy').textContent = 'Copy'; }, 2000); }
  catch { $('locked').focus(); $('locked').select(); }
});
$('sample').addEventListener('click', () => { example = true; load(); });
$('real').addEventListener('click', () => { example = false; run++; if (link && !setup) load(); else view(); });
$('refresh').addEventListener('click', load);
$('leave').addEventListener('click', () => { link = null; run++; forget(); view(); $('id').focus(); });
for (const b of document.querySelectorAll('[data-days]')) b.addEventListener('click', () => {
  days = +b.dataset.days;
  for (const other of document.querySelectorAll('[data-days]')) other.setAttribute('aria-pressed', other === b);
  load();
});
// Someone already signed in, or looking at the example, doesn't wait for this.
if (example || (link && !setup)) load();
fetch('login.json', { cache: 'no-cache' }).then((answer) => answer.json()).then((box) => { locked = box; }, () => {}).then(() => { if (!(example || (link && !setup))) view(); });
