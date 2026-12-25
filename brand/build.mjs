// Draws every Neatfall logo file and app icon. Run: node brand/build.mjs
// Uses the installed Edge or Chrome to turn the vector art into PNGs.
import { execFileSync } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const INK = '#141B17', SAGE = '#9FB6A8', RED = '#C8103E', WHITE = '#FFFFFF';

// Outlines of Archivo Condensed Black (SIL Open Font License), y pointing up.
const { letters } = JSON.parse(readFileSync(join(here, 'letters.json')));

// Every letter is a "sort", a block of metal type. The notch in its foot is
// the nick: printers line the nicks up to see that a row is set correctly.
const TALL = 1000, BASELINE = 812, SIDE = 46, GAP = 26;
const widthOf = (c) => letters[c].bounds[2] - letters[c].bounds[0] + SIDE * 2;
const body = (w, h, nick, deep) =>
  `M0 0H${w}V${h}H${(w + nick) / 2}V${h - deep}H${(w - nick) / 2}V${h}H0Z`;

/** A block with its letter cut out, or filled when `face` is a colour. */
function sort(c, x, color, face, move = '') {
  const w = widthOf(c);
  const glyph = (extra) =>
    `<path ${extra} transform="translate(${SIDE - letters[c].bounds[0]} ${BASELINE}) scale(1 -1)" d="${letters[c].path}"/>`;
  const block = `<path fill="${color}" d="${body(w, TALL, 110, 74)}"/>`;
  const at = `transform="translate(${x} 0)${move}"`;
  if (face) return `<g ${at}>${block}${glyph(`fill="${face}"`)}</g>`;
  // One path, with the letter flipped into place, keeps the hole a real hole.
  return `<path ${at} fill="${color}" fill-rule="evenodd" d="${body(w, TALL, 110, 74)}${flip(c)}"/>`;
}
/** The letter's outline in block coordinates. */
function flip(c) {
  const dx = SIDE - letters[c].bounds[0];
  let x = 0, y = 0;
  return letters[c].path.replace(/([MLHVQCZ])([^MLHVQCZ]*)/g, (_, op, rest) => {
    const n = (rest.match(/-?[\d.]+/g) ?? []).map(Number);
    if (op === 'H') return `H${n[0] + dx}`;
    if (op === 'V') return `V${BASELINE - n[0]}`;
    return op + n.map((v, i) => (i % 2 ? BASELINE - v : v + dx)).join(' ');
  });
}

/** The name. The "f" is still on its way down. */
function word(color, falling, face) {
  let x = 0, out = '';
  [...'neatfall'].forEach((c, i) => {
    if (i === 4) {
      x += LEAN;
      out += '\n  ' + sort(c, x, falling, face, ` translate(0 -${LIFT}) rotate(-7 ${widthOf(c) / 2} ${TALL / 2})`);
      x += widthOf(c) + GAP + LEAN;
    } else {
      out += '\n  ' + sort(c, x, color);
      x += widthOf(c) + GAP;
    }
  });
  return { art: out, width: x - GAP };
}
const LIFT = 250, LEAN = 34;

const svg = (box, art, label = 'Neatfall') =>
  `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${box}" role="img" aria-label="${label}">${art}\n</svg>\n`;
const logo = (color, falling, face) => {
  const { art, width } = word(color, falling, face);
  return svg(`0 -300 ${width} 1300`, art);
};
/** All blocks landed, for tight places. */
const level = (color) => {
  let x = 0;
  const art = [...'neatfall'].map((c) => { const s = sort(c, x, color); x += widthOf(c) + GAP; return '\n  ' + s; });
  return svg(`0 0 ${x - GAP} ${TALL}`, art.join(''));
};

// The app icon is one sort. Below 40 px it is redrawn on a 16 px grid.
const n = letters.n.bounds, N = 0.7;
const icon = svg('0 0 512 512', `
  <path fill="${RED}" d="${body(512, 512, 92, 46)}"/>
  <path fill="${WHITE}" transform="translate(${256 - ((n[0] + n[2]) / 2) * N} 412) scale(${N} -${N})" d="${letters.n.path}"/>`);
const small = 'M4 3H10A2 2 0 0 1 12 5V12H9V6H7V12H4Z';
const smallIcon = svg('0 0 16 16', `
  <path fill="${RED}" d="${body(16, 16, 4, 2)}"/><path fill="${WHITE}" d="${small}"/>`);
const tray = (color) => svg('0 0 16 16', `
  <path fill="${color}" fill-rule="evenodd" d="${body(16, 16, 4, 2)}${small}"/>`);

const files = {
  'logo/logo.svg': logo(INK, RED, WHITE),
  'logo/logo-light.svg': logo(SAGE, RED, WHITE),
  'logo/logo-one-colour.svg': logo(INK, INK),
  'logo/logo-level.svg': level(INK),
  'logo/logo-level-light.svg': level(SAGE),
  'logo/icon.svg': icon,
  'logo/icon-small.svg': smallIcon,
  'logo/tray-for-dark-taskbar.svg': tray(WHITE),
  'logo/tray-for-light-taskbar.svg': tray(INK),
};
for (const [name, text] of Object.entries(files)) writeFileSync(join(here, name), text);

const jobs = [];
for (const s of [16, 20, 24, 32]) jobs.push([`icon-${s}`, smallIcon, s]);
for (const s of [40, 48, 64, 128, 256, 512, 1024]) jobs.push([`icon-${s}`, icon, s]);
for (const s of [16, 20, 24, 32]) {
  jobs.push([`tray-white-${s}`, tray(WHITE), s]);
  jobs.push([`tray-ink-${s}`, tray(INK), s]);
}

const browser = [
  'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',
  'C:/Program Files/Google/Chrome/Application/chrome.exe',
].find(existsSync);
if (!browser) throw new Error('Edge or Chrome is needed to draw the PNG files');

const work = mkdtempSync(join(tmpdir(), 'neatfall-'));
try {
  writeFileSync(join(work, 'draw.html'), `<body><script>
    const jobs = ${JSON.stringify(jobs)};
    Promise.all(jobs.map(async ([name, svg, size]) => {
      const img = new Image(size, size);
      img.src = 'data:image/svg+xml,' + encodeURIComponent(svg.replace('<svg ', '<svg width="' + size + '" height="' + size + '" '));
      await img.decode();
      const c = Object.assign(document.createElement('canvas'), { width: size, height: size });
      c.getContext('2d').drawImage(img, 0, 0, size, size);
      return '@' + name + '=' + c.toDataURL().split(',')[1] + '@';
    })).then(r => { document.body.textContent = r.join('\\n') + '#done#'; });
  </script>`);
  const dom = execFileSync(browser, ['--headless=new', '--disable-gpu', '--no-first-run',
    `--user-data-dir=${join(work, 'profile')}`, '--virtual-time-budget=10000', '--dump-dom',
    pathToFileURL(join(work, 'draw.html')).href],
    { encoding: 'utf8', maxBuffer: 1 << 27, stdio: ['ignore', 'pipe', 'ignore'], timeout: 60000 });
  if (!dom.includes('#done#')) throw new Error('the browser did not finish drawing');
  const png = {};
  for (const [, name, data] of dom.matchAll(/@([\w-]+)=([^@]+)@/g)) {
    png[name] = Buffer.from(data, 'base64');
    writeFileSync(join(here, 'icons', `${name}.png`), png[name]);
  }
  if (Object.keys(png).length !== jobs.length) throw new Error('some icons are missing');

  // A Windows .ico is a small table of contents followed by the PNGs.
  const sizes = [16, 20, 24, 32, 40, 48, 64, 128, 256];
  const head = Buffer.alloc(6 + 16 * sizes.length);
  head.writeUInt16LE(1, 2);
  head.writeUInt16LE(sizes.length, 4);
  let offset = head.length;
  sizes.forEach((s, i) => {
    const at = 6 + 16 * i, data = png[`icon-${s}`];
    head.writeUInt8(s % 256, at);
    head.writeUInt8(s % 256, at + 1);
    head.writeUInt16LE(1, at + 4);
    head.writeUInt16LE(32, at + 6);
    head.writeUInt32LE(data.length, at + 8);
    head.writeUInt32LE(offset, at + 12);
    offset += data.length;
  });
  writeFileSync(join(here, 'icons/neatfall.ico'), Buffer.concat([head, ...sizes.map((s) => png[`icon-${s}`])]));
  console.log(`${Object.keys(files).length} logo files, ${jobs.length} PNGs, 1 .ico`);
} finally {
  // The browser can hold its profile open for a moment after exiting.
  try { rmSync(work, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 }); } catch {}
}
