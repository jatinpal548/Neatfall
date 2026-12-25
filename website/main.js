// Neatfall website. The page is complete without this file; this makes it move.
const $ = (q, from = document) => from.querySelector(q);
const $$ = (q, from = document) => [...from.querySelectorAll(q)];

// ---------- Try it: the same rules as the app ----------

const types = window.NEATFALL_TYPES;
function ending(name) {
  const dot = name.lastIndexOf('.');
  return dot > 0 && dot < name.length - 1 ? name.slice(dot + 1).toLowerCase() : '';
}
const folderFor = (name) => types.find(([, list]) => list.includes(ending(name)))?.[0] ?? 'Other';

let settle;
function drop(name) {
  name = name.trim();
  if (!name) {
    $('#answer').textContent = 'Type a file name first, such as photo.jpg.';
    $('#name').focus();
    return;
  }
  const folder = folderFor(name);
  $('#answer').textContent = `${name} goes to ${folder}.`;
  const box = $(`#try-case [data-folder="${folder}"]`);
  const set = $('.set', box);
  const block = document.createElement('i');
  block.textContent = ending(name).slice(0, 8) || 'file';
  set.prepend(block);
  while (set.children.length > 3) set.lastChild.remove();
  $$('#try-case .hit').forEach((b) => b.classList.remove('hit'));
  box.classList.add('hit');
  clearTimeout(settle);
  settle = setTimeout(() => box.classList.remove('hit'), 1600);
  if (!document.documentElement.classList.contains('motion')) return;
  const far = box.getBoundingClientRect().top - $('#try-case').getBoundingClientRect().top + 160;
  if (innerWidth < 900) $('#try-case').scrollIntoView({ block: 'nearest', behavior: 'smooth' });
  block.animate([
    { transform: `translateY(${-far}px) rotate(-22deg)`, background: '#c8103e', color: '#fff', easing: 'cubic-bezier(.5,0,.8,.55)' },
    { transform: 'rotate(-8deg)', offset: .36, easing: 'cubic-bezier(.2,.7,.3,1)' },
    { transform: 'none', offset: .56 },
    { transform: 'none', background: '#c8103e', color: '#fff', offset: .85 },
    { background: '#141b17', color: '#e4ebe4' },
  ], { duration: 1150 });
}
$('#drop').addEventListener('submit', (e) => { e.preventDefault(); drop($('#name').value); });
$('#samples').addEventListener('click', (e) => {
  if (e.target.tagName !== 'BUTTON') return;
  $('#name').value = e.target.textContent;
  drop(e.target.textContent);
});

// ---------- Scroll ----------

const RED = '#c8103e', INK = '#141b17', FACE = '#e4ebe4', SAGE = '#9fb6a8';

/** The same "random" pile on every visit. */
let seed = 11;
const chance = () => (seed = (seed * 16807) % 2147483647) / 2147483647;

function hero() {
  const f = $('.hero .f'), rest = $$('.hero .f ~ span'), others = $$('.hero .word span:not(.f)');
  gsap.timeline({ scrollTrigger: { trigger: '.hero', start: 'top top', end: 'bottom bottom', scrub: .4 } })
    .fromTo(f, { yPercent: -25, rotation: -7, y: 0 }, { yPercent: -31, rotation: -10, duration: .25, ease: 'sine.out' })
    .to(f, { yPercent: 0, rotation: 5, duration: .35, ease: 'power2.in' })
    .to(f, { rotation: 0, duration: .15, ease: 'power2.out' })
    // The row feels it land: neighbours jump most.
    .to(others, { yPercent: (i) => -9 / (1 + Math.abs(i - 3.5)), duration: .09, ease: 'power2.out' }, .6)
    .to(others, { yPercent: 0, duration: .13, ease: 'power2.in' }, .69)
    .to(rest, { x: () => -$('.hero .word').offsetWidth * .01, duration: .15 }, .85);
}

function sorting() {
  const stage = $('.sorting .stage'), blocks = $$('#case i').filter((b) => b.offsetParent);
  const boxes = $$('#case .box'), flood = $('.flood');
  // Position in the finished case. Offsets ignore transforms, so this is safe any time.
  const home = (el) => {
    let x = 0, y = 0;
    for (let e = el; e && e !== stage; e = e.offsetParent) { x += e.offsetLeft; y += e.offsetTop; }
    return { x, y };
  };
  const spots = blocks.map(() => ({ x: chance(), y: chance(), turn: (chance() - .5) * 76, at: chance() }));
  const BIG = 1.7; // Loose blocks are larger; they shrink into the case.
  const spillX = (i, b) => spots[i].x * (stage.clientWidth - b.offsetWidth * BIG - 24) + 12 + b.offsetWidth * (BIG - 1) / 2 - home(b).x;
  const spillY = (i, b) => {
    const top = $('.titles').offsetHeight + 28;
    // Leaning towards the bottom makes it a heap, not confetti.
    return top + (1 - (1 - spots[i].y) ** 2.4 * .8) * (stage.clientHeight - top - b.offsetHeight * 1.5 - 8) - home(b).y;
  };
  // One unit of time is one screen of scrolling.
  const tl = gsap.timeline({
    defaults: { ease: 'none' },
    scrollTrigger: { trigger: '.sorting', start: 'top bottom', end: 'bottom bottom', scrub: .5, invalidateOnRefresh: true },
  });
  gsap.set('.after', { autoAlpha: 0 });
  gsap.set('#case .plate, .frame', { scaleY: 0, transformOrigin: '50% 100%' });
  gsap.set('#case .label', { autoAlpha: 0 });

  blocks.forEach((b, i) => {
    tl.fromTo(b,
      { x: () => spillX(i, b), y: () => spillY(i, b) - stage.clientHeight * 1.15, rotation: spots[i].turn * 3, scale: BIG },
      { x: () => spillX(i, b), y: () => spillY(i, b), rotation: spots[i].turn, duration: .75, ease: 'power1.in' },
      .1 + spots[i].at * .75);
  });

  tl.to('.before', { autoAlpha: 0, yPercent: -40, duration: .2 }, 1.95)
    .fromTo('.after', { yPercent: 40 }, { autoAlpha: 1, yPercent: 0, duration: .25 }, 2.1);
  tl.to('.frame', { scaleY: 1, duration: .35, ease: 'power2.out' }, 1.8);
  boxes.forEach((box, i) => {
    tl.to($('.plate', box), { scaleY: 1, duration: .4, ease: 'power3.out' }, 1.85 + (i % 4) * .07 + (i > 3 ? 0 : .12))
      .to($('.label', box), { autoAlpha: 1, duration: .2 }, 2.15 + (i % 4) * .07);
  });

  const order = blocks.map((b, i) => [b, i]).sort((a, b) => spots[a[1]].at - spots[b[1]].at);
  order.forEach(([b, i], n) => {
    const at = 2.35 + (n / order.length) * 1.9;
    tl.to(b, { backgroundColor: RED, color: '#fff', duration: .04 }, at)
      .to(b, { x: 0, scale: 1, duration: .5, ease: 'power2.inOut' }, at)
      .to(b, { y: () => Math.min(spillY(i, b), 0) - 70, duration: .22, ease: 'power2.out' }, at)
      .to(b, { y: 0, duration: .28, ease: 'power2.in' }, at + .22)
      .to(b, { rotation: -9, duration: .5, ease: 'power1.inOut' }, at)
      .to(b, { rotation: 0, duration: .1, ease: 'power2.out' }, at + .5)
      .to(b, { backgroundColor: INK, color: FACE, duration: .08 }, at + .68);
  });

  // The last block turns red again and becomes the whole screen.
  const last = order.at(-1)[0];
  const middle = () => { const p = home(last); return `${p.x + last.offsetWidth / 2}px ${p.y + last.offsetHeight / 2}px`; };
  tl.to(last, { backgroundColor: RED, color: RED, duration: .12 }, 5.15)
    .set(flood, { visibility: 'visible' }, 5.27)
    .fromTo(flood, { transformOrigin: middle, scaleX: () => last.offsetWidth / stage.clientWidth, scaleY: () => last.offsetHeight / stage.clientHeight },
      { scaleX: 1, scaleY: 1, duration: .5, ease: 'power2.in' }, 5.27)
    .set('.speed', { visibility: 'visible' }, 5.62);
  $$('.big i').forEach((digit, i) => {
    tl.fromTo(digit, { y: () => -stage.clientHeight * 1.1, rotation: [-24, 18, -13][i] }, { y: 0, rotation: [-6, 5, -4][i], duration: .3, ease: 'power2.in' }, 5.62 + i * .11)
      .to(digit, { rotation: 0, duration: .09, ease: 'power2.out' }, 5.92 + i * .11);
  });
  tl.fromTo('.speed p', { y: 40, autoAlpha: 0 }, { y: 0, autoAlpha: 1, duration: .18, ease: 'power2.out' }, 6.2)
    .fromTo('.speed small', { autoAlpha: 0 }, { autoAlpha: 1, duration: .15 }, 6.32)
    .to({}, { duration: .3 }, 6.5); // Hold it still long enough to read.
}

function promises(wide) {
  const names = $$('.names');
  if (!wide) {
    $$('article').forEach((a) => {
      gsap.from([$('h2', a), $('p', a)], { y: 50, autoAlpha: 0, duration: .6, stagger: .09, ease: 'power3.out', scrollTrigger: { trigger: a, start: 'top 75%' } });
      const img = $('img', a);
      if (img) gsap.fromTo(img, { y: 90, rotation: -4 }, { y: 0, rotation: 0, ease: 'none', scrollTrigger: { trigger: img, start: 'top bottom', end: 'top 45%', scrub: .4 } });
    });
    names.forEach((n) => gsap.fromTo(n.children, { y: -24, rotation: (i) => [-14, 11, -8][i], autoAlpha: 0 }, {
      y: 0, rotation: 0, autoAlpha: 1, stagger: .3, ease: 'power2.in', scrollTrigger: { trigger: n, start: 'top 85%', end: 'top 40%', scrub: .4 } }));
    return;
  }
  const track = $('.track');
  const far = () => track.scrollWidth - innerWidth;
  // The browser holds the track in place (position: sticky), so nothing jumps when it locks.
  const section = $('.promises');
  const size = () => { section.style.height = `${far() + track.offsetHeight}px`; };
  size();
  ScrollTrigger.addEventListener('refreshInit', size);
  const slide = gsap.to(track, {
    x: () => -far(), ease: 'none',
    scrollTrigger: { trigger: '.promises', start: 'top top', end: () => `+=${far()}`, scrub: .5, invalidateOnRefresh: true },
  });
  $$('article').forEach((a, i) => {
    const when = (start, end) => ({ trigger: a, containerAnimation: slide, start, end, scrub: true });
    const img = $('img', a);
    if (i) gsap.fromTo($('h2', a).parentElement, { x: 220 }, { x: 0, ease: 'none', scrollTrigger: when('left right', 'left left') });
    if (img && i) gsap.fromTo(img, { y: () => -innerHeight * .5, rotation: 9 }, { y: 0, rotation: 0, ease: 'power1.in', scrollTrigger: when('left 95%', 'left 38%') });
    const list = $('.names', a);
    if (list) gsap.fromTo(list.children, { y: () => -innerHeight, rotation: (n) => [-16, 13, -9][n] }, {
      y: 0, rotation: 0, ease: 'power2.in', stagger: .35, scrollTrigger: when('left 90%', 'left 25%') });
  });
  // The first panel arrives by ordinary scrolling, before the track starts to move.
  gsap.fromTo('article:first-child img', { y: 160, rotation: -7 }, { y: 0, rotation: 0, ease: 'power1.out', scrollTrigger: { trigger: '.promises', start: 'top 90%', end: 'top top', scrub: .4 } });
  return () => {
    ScrollTrigger.removeEventListener('refreshInit', size);
    section.style.height = '';
  };
}

function sections() {
  gsap.from('.try h2, .try h2 + p, .try form, .samples', { y: 44, autoAlpha: 0, duration: .6, ease: 'power3.out', stagger: { each: .08, ease: 'power1.in' }, scrollTrigger: { trigger: '.try', start: 'top 65%' } });
  gsap.from('#try-case .box', {
    y: -120, rotation: (i) => (i % 2 ? 6 : -7), autoAlpha: 0, duration: .5, ease: 'power2.in', stagger: { each: .06, from: 'end' },
    scrollTrigger: { trigger: '#try-case', start: 'top 80%' }, clearProps: 'transform',
  });
}

function ending_() {
  gsap.from('.questions h2', { y: 60, autoAlpha: 0, duration: .6, ease: 'power3.out', scrollTrigger: { trigger: '.questions', start: 'top 70%' } });
  $$('details').forEach((d, i) => gsap.from(d, { y: 70, rotation: i % 2 ? 1.6 : -1.6, duration: .55, ease: 'power3.out', scrollTrigger: { trigger: d, start: 'top 94%' } }));
  gsap.from('.get h2, .get .say > div', { y: 50, autoAlpha: 0, duration: .6, ease: 'power3.out', stagger: .07, scrollTrigger: { trigger: '.get', start: 'top 65%' } });

  const word = $('.get .word');
  const tl = gsap.timeline({ scrollTrigger: { trigger: word, start: 'top bottom', endTrigger: '.get', end: 'bottom bottom', scrub: .4 } });
  $$('span', word).forEach((s, i) => {
    const isF = s.classList.contains('f');
    const at = isF ? .62 : [.06, 0, .2, .12, 0, .3, .16, .38][i];
    tl.fromTo(s, { yPercent: -125, rotation: [-20, 14, -9, 24, -28, 12, -17, 21][i] }, { yPercent: 0, rotation: isF ? -6 : [4, -3, 3, -4, 0, 3, -4, 3][i], duration: .26, ease: 'power2.in' }, at)
      .to(s, { rotation: 0, duration: .06, ease: 'power2.out' }, at + .26);
    if (isF) {
      tl.fromTo($('.body', s), { fill: RED }, { fill: INK, duration: .06 }, .94)
        .fromTo($('.cut', s), { fill: '#fff' }, { fill: SAGE, duration: .06 }, .94);
    }
  });

  // The credit slides up, then the logo's red dots drop into their letters.
  const credit = { trigger: '.by', start: 'top 88%' };
  gsap.from('.by p, .by image', { y: 46, autoAlpha: 0, duration: .6, ease: 'power3.out', stagger: .1, scrollTrigger: credit });
  gsap.timeline({ delay: .45, scrollTrigger: credit })
    .from('.by circle', { y: -330, duration: .42, ease: 'power2.in', stagger: { each: .13, ease: 'power1.in' } });
}

if (window.gsap && document.documentElement.classList.contains('motion')) {
  gsap.registerPlugin(ScrollTrigger);
  // Phones resize as their address bar hides; that must not restart the page.
  ScrollTrigger.config({ ignoreMobileResize: true });
  document.fonts.ready.then(() => {
    gsap.matchMedia().add({ wide: '(min-width: 900px)', narrow: '(max-width: 899.98px)' }, (context) => {
      seed = 11;
      hero(); sorting(); sections();
      const undo = promises(context.conditions.wide);
      ending_();
      return undo;
    });
    if (location.hash) $(location.hash)?.scrollIntoView();
  });
} else {
  document.documentElement.classList.remove('motion');
}
