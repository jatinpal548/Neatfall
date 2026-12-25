// Puts the website together in website/dist. Run: npm run site
import { createHash } from 'node:crypto';
import { cpSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
const out = 'website/dist';
// The website's GoatCounter code: the first part of its goatcounter.com address.
const counter = 'jatin-pal';
rmSync(out, { recursive: true, force: true });
mkdirSync(out, { recursive: true });
const copy = (from, to) => cpSync(from, `${out}/${to}`, { recursive: true });
copy('website/style.css', 'style.css'); copy('website/main.js', 'main.js'); copy('website/motion.js', 'motion.js');
copy('website/images', 'images'); copy('website/admin', 'admin');
copy('website/goatcounter.js', 'vendor/goatcounter.js');
copy('brand/tokens.css', 'tokens.css'); copy('brand/logo/icon.svg', 'images/icon.svg');
for (const f of ['archivo-latin-wdth-normal.woff2', 'anek-devanagari-devanagari-wght-normal.woff2', 'LICENSE.txt']) copy(`app/ui/fonts/${f}`, `fonts/${f}`);
for (const f of ['gsap.min.js', 'ScrollTrigger.min.js']) copy(`node_modules/gsap/dist/${f}`, `vendor/${f}`);

// The installer for the current version, so the page can never offer an old one.
// Visitors get it from GitHub Releases; it's read here only for its size and SHA-256.
const { version } = JSON.parse(readFileSync('app/tauri.conf.json'));
const name = `Neatfall_${version}_x64-setup.exe`;
const installer = readFileSync(`target/release/bundle/nsis/${name}`);

// The app's own list of file types.
const source = readFileSync('engine/src/config.rs', 'utf8');
const list = source.slice(source.indexOf('const DEFAULTS'), source.indexOf('];', source.indexOf('const DEFAULTS')));
const types = [...list.matchAll(/\(\s*"([^"]+)",\s*"([^"]+)",?\s*\)/g)].map(([, folder, endings]) => [folder, endings.split(' ')]);
if (types.length < 5) throw new Error('could not read the file types from config.rs');
writeFileSync(`${out}/types.js`, `window.NEATFALL_TYPES = ${JSON.stringify(types)};\n`);

// Letters: the same outlines as the logo.
const { letters } = JSON.parse(readFileSync('brand/letters.json'));
const falls = [[0, -14, 3], [170, 11, -3], [60, -8, 2], [260, 17, -4], [620, -12, 0], [330, 9, -2], [120, -16, 4], [430, 13, -3]];
const word = [...'neatfall'].map((c, i) => {
  const [x0, , x1] = letters[c].bounds, w = x1 - x0 + 92, a = (w - 110) / 2;
  const [d, r, s] = falls[i];
  return `<span class="${c}" style="--w:${w};--d:${d}ms;--r:${r}deg;--s:${s}deg"><svg viewBox="0 0 ${w} 1000" aria-hidden="true"><path class="body" d="M0 0H${w}V1000H${a + 110}V926H${a}V1000H0Z"/><path class="cut" transform="translate(${46 - x0} 812) scale(1 -1)" d="${letters[c].path}"/></svg></span>`;
}).join('');

const rows = [
  [['Documents', 'pdf docx pdf xlsx pdf csv *pptx *pdf *txt', 1.5], ['Images', 'png jpg heic jpg webp *png *jpg *gif *svg', 1.4], ['Videos', 'mp4 mov *mkv mp4', 1], ['Installers', 'exe msi exe *apk', 1]],
  [['Audio', 'mp3 wav *m4a', 1], ['Archives', 'zip rar *zip zip', 1.1], ['Code', 'py html json *css *js', 1.3], ['Other', 'torrent file', 1.05]],
];
const box = (few) => ([folder, endings, share]) => `<div class="box" data-folder="${folder}" style="--share:${share}"><span class="plate"></span><span class="label">${folder}</span><span class="set">${
  endings.split(' ').slice(0, few ? 1 : 99).map((e) => `<i${e[0] === '*' ? ' class="extra"' : ''}>${e.replace('*', '')}</i>`).join('')}</span></div>`;
const draw = (each, few) => {
  const all = rows.flat(), lines = [];
  for (let i = 0; i < all.length; i += each) lines.push(`<div class="row">${all.slice(i, i + each).map(box(few)).join('')}</div>`);
  return lines.join('');
};
const fill = {
  WORD: word, CASE: draw(4), TRY: draw(2, true), VERSION: version, FILE: `https://github.com/jatinpal548/Neatfall/releases/download/v${version}/${name}`, COUNTER: counter,
  SIZE: (installer.length / 1e6).toFixed(1), SHA: createHash('sha256').update(installer).digest('hex'),
};
for (const page of ['index.html', 'admin/index.html']) writeFileSync(`${out}/${page}`, readFileSync(`website/${page}`, 'utf8').replace(/\{\{(\w+)\}\}/g, (_, key) => {
  if (!(key in fill)) throw new Error(`nothing to put in {{${key}}}`);
  return fill[key];
}).replace(/(src|href)="([\w./]+\.(?:js|css))"/g, (_, name, file) => {
  // A changed file gets a new address, so browsers never mix an old one with a new page.
  const folder = page.includes('/') ? 'admin/' : '';
  return `${name}="${file}?v=${createHash('sha256').update(readFileSync(`${out}/${folder}${file}`)).digest('hex').slice(0, 8)}"`;
}));
console.log(`website/dist: ${readdirSync(out).length} items, installer ${version}`);
