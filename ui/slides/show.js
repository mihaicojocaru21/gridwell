// The slide show. One window plays (Player), another may hold the presenter's view; they talk over a BroadcastChannel.
(() => {
const { h, clamp, icon, menu } = Kit, R = Render, { px } = R, { UNCOVER, TURN } = Moves, EASE = 'cubic-bezier(.3, 0, .2, 1)';
const AWAY = { u: [0, -1], d: [0, 1], l: [-1, 0], r: [1, 0], lu: [-1, -1], ru: [1, -1], ld: [-1, 1], rd: [1, 1] };

/** Groups the animations of a slide into clicks: [{first by itself?}, [{a, at}]]. */
function clicks(anims) {
  const steps = [], total = { v: 0, start: 0 };
  for (const a of anims || []) {
    if (a.on === 'click' || !steps.length) { steps.push({ auto: a.on !== 'click', list: [] }); total.v = total.start = 0; }
    const base = a.on === 'after' ? total.v : a.on === 'with' ? total.start : 0; if (a.on === 'after') total.start = total.v;
    const at = base + (a.delay || 0); steps.at(-1).list.push({ a, at }); total.v = Math.max(total.v, at + (a.dur || 0));
  }
  return steps;
}
const target = (page, a) => { const el = page.querySelector(`.objects .el[data-id="${a.el}"]`); return el && a.para !== undefined && a.para !== null ? el.querySelector(`[data-p="${a.para}"]`) : el; };
for (const [name, syntax, initialValue] of [['--show', '<percentage>', '0%'], ['--sweep', '<angle>', '0deg']]) try { CSS.registerProperty({ name, syntax, inherits: false, initialValue }); } catch { /* already there */ }
/** The places along a motion path, in pixels of the slide. */
function along(path, slide) {
  const p = document.createElementNS('http://www.w3.org/2000/svg', 'path'), W = slide.offsetWidth, H = slide.offsetHeight; p.setAttribute('d', (path || '').replace(/E\s*$/i, '').replace(/-?\d*\.?\d+(?:e-?\d+)?/gi, n => +n * 1000)); const L = p.getTotalLength(); if (!L) return [[0, 0]];
  return Array.from({ length: 41 }, (_, i) => { const q = p.getPointAtLength(L * i / 40); return [q.x / 1000 * W, q.y / 1000 * H]; });
}
/** Frames for an effect, from hidden to shown. Moves use translate and scale, so the turn of an object stays. */
function frames(a, el, slide) {
  const b = el.getBoundingClientRect(), s = slide.getBoundingClientRect(), k = s.width / slide.offsetWidth || 1;
  if (a.fx === 'fly') { const [x, y] = AWAY[a.dir || 'd'] || AWAY.d, dx = x < 0 ? (s.left - b.right) / k : x > 0 ? (s.right - b.left) / k : 0, dy = y < 0 ? (s.top - b.bottom) / k : y > 0 ? (s.bottom - b.top) / k : 0; return [{ translate: `${dx}px ${dy}px` }, { translate: '0px 0px' }]; }
  if (a.fx === 'wipe') return [{ clipPath: { l: 'inset(-5% 105% -5% -5%)', r: 'inset(-5% -5% -5% 105%)', u: 'inset(-5% -5% 105% -5%)', d: 'inset(105% -5% -5% -5%)' }[a.dir || 'd'] }, { clipPath: 'inset(-5% -5% -5% -5%)' }];
  if (a.fx === 'zoom') return [{ scale: '0', opacity: 0 }, { scale: '1', opacity: 1 }];
  if (a.path) return along(a.path, slide).map(([x, y]) => ({ translate: `${x}px ${y}px` })); const more = Moves.frames(a, el, slide); if (more) return more;
  if (a.fx === 'float') return [{ opacity: 0, translate: `0 ${slide.offsetHeight * (a.dir === 'd' ? -.1 : .1)}px` }, { opacity: 1, translate: '0 0' }]; if (a.fx === 'turn') return [{ opacity: 0, scale: '0', rotate: '90deg' }, { opacity: 1, scale: '1', rotate: '0deg' }];
  if (a.fx === 'teeter') return [0, 2, -2, 2, -2, 0].map(r => ({ rotate: r + 'deg' })); if (a.fx === 'blink') return [{ opacity: 0 }, { opacity: 0, offset: .5 }, { opacity: 1, offset: .5 }, { opacity: 1 }];
  if (a.fx === 'grow') return [{ scale: '1' }, { scale: (a.amt ?? 150) / 100 }]; if (a.fx === 'spin') return [{ rotate: '0deg' }, { rotate: `${a.amt ?? 360}deg` }]; if (a.fx === 'pulse') return [{ scale: '1' }, { scale: '1.08', opacity: .7 }, { scale: '1' }];
  return a.cls === 'emph' || a.cls === 'path' ? [{}, {}] : [{ opacity: 0 }, { opacity: 1 }];
}

class Player {
  constructor(host, deck, tell = () => {}, opt = {}) { Object.assign(this, { host, deck, tell, opt, list: opt.list || deck.slides.flatMap((s, i) => s.hidden ? [] : [i]), at: -1, i: -1, step: 0, ink: {}, black: null, tool: null, running: [], timers: [] }); this.box = h('div', { class: 'show-box' }); this.pen = h('canvas', { class: 'show-ink' }); this.dot = h('i', { class: 'laser', hidden: true }); host.append(this.box, this.pen, this.dot); this.watch = new ResizeObserver(() => this.size()); this.watch.observe(host); this.size(); }
  close() { this.stop(); this.watch.disconnect(); for (const v of this.box.querySelectorAll('video, audio')) v.pause(); this.box.remove(); this.pen.remove(); this.dot.remove(); this.closed = true; }
  size() { const W = px(this.deck.w), H = px(this.deck.h), w = this.host.clientWidth, hh = this.host.clientHeight; this.k = Math.min(w / W, hh / H) || 1; Object.assign(this.box.style, { width: W + 'px', height: H + 'px', transform: `scale(${this.k})`, left: (w - W * this.k) / 2 + 'px', top: (hh - H * this.k) / 2 + 'px' }); Object.assign(this.pen.style, { left: (w - W * this.k) / 2 + 'px', top: (hh - H * this.k) / 2 + 'px' }); this.pen.width = W * this.k; this.pen.height = H * this.k; this.draw(); }
  slide() { return this.deck.slides[this.i]; }
  /** The next place in the list of slides to show, or the one before; a slide outside the list continues from where it stands. */
  near(d) { const l = this.list, n = this.at >= 0 ? this.at + d : d > 0 ? l.findIndex(v => v > this.i) : l.findLastIndex(v => v < this.i); return n >= 0 && n < l.length ? n : -1; }
  jump(n, step, o) { this.go(this.list[n], step, { ...o, at: n }); }
  state() { const n = this.near(1); return { nx: n < 0 ? -1 : this.list[n], of: this.opt.named && this.at >= 0 ? [this.at + 1, this.list.length] : null, i: this.i, step: this.step, steps: this.steps?.length || 0, black: this.black, done: !!this.done, ink: this.ink[this.slide()?.id] || [] }; }
  stop() { this.timers.forEach(clearTimeout); this.timers = []; for (const a of this.running) a.finish(); this.running = []; }
  later(f, ms) { this.timers.push(setTimeout(() => { if (!this.closed) f(); }, ms)); }
  /** Shows slide i as it is after `step` clicks. */
  go(i, step = 0, { moving = true, at } = {}) {
    this.stop(); const s = this.deck.slides[i]; if (!s) return; if (at === undefined) { at = this.list.indexOf(i, Math.max(0, this.at)); if (at < 0) at = this.list.indexOf(i); } this.at = at; const old = this.page, before = this.slide(); this.i = i; this.done = false; this.black = null; this.host.dataset.black = ''; for (const v of this.box.querySelectorAll('video, audio')) v.pause();
    const p = this.page = R.page(this.deck, s, { number: i + (this.deck.first ?? 1) }); p.classList.add('playing'); this.steps = this.opt.noanim ? [] : clicks(s.anims); this.box.append(p);
    this.first = this.steps[0]?.auto ? 1 : 0; this.step = Math.max(step, 0);
    // Objects that enter later are hidden until their click.
    const first = new Map(); this.steps.forEach((st, n) => st.list.forEach(({ a }) => { const k = a.el + ':' + (a.para ?? ''); if (!first.has(k)) first.set(k, { a, n }); }));
    for (const { a } of first.values()) if (a.cls === 'entr') { const t = target(p, a); if (t) t.style.visibility = 'hidden'; } for (let n = 0; n < this.step; n++) for (const { a } of this.steps[n].list) this.rest(a);
    const end = () => { old?.remove(); if (this.first && this.step === 0) this.play(); this.auto(); }, t = s.trans;
    if (old && moving && t && t.kind !== 'none') this.transition(old, p, t, before, s, end); else end();
    this.draw(); this.tell(this.state());
  }
  /** Leaves an object as it is after its animation. */
  rest(a) { const t = target(this.page, a); if (!t) return; if (a.cls === 'entr') t.style.visibility = 'visible'; if (a.cls === 'exit') t.style.visibility = 'hidden'; if (a.fx === 'grow') t.style.scale = (a.amt ?? 150) / 100; if (a.fx === 'spin') t.style.rotate = `${a.amt ?? 360}deg`; if (Moves.TINT[a.fx]) t.style.filter = Moves.TINT[a.fx]; if (a.fx !== 'colorpulse') for (const [n, p, v] of Moves.paints(a, t, this.hex(a))) n.style[p] = v; if (a.fx === 'clear') t.style.opacity = '.5'; if (a.path) { const [x, y] = along(a.path, this.page).at(-1); t.style.translate = `${x}px ${y}px`; } }
  hex(a) { return R.css(R.color(a.c || { c: a.fx === 'colorpulse' ? 'bg1' : 'accent2' }, R.context(this.deck, this.slide()))); }
  run(el, kf, o) { const a = el.animate(kf, { fill: 'both', easing: EASE, ...o }); this.running.push(a); return a; }
  transition(old, p, t, before, s, end) {
    if (t.kind === 'random') { const l = ['push', 'wipe', 'split', 'randomBar', 'circle', 'cover', 'dissolve', 'checker', 'blinds', 'wheel', 'comb', 'fade']; t = { kind: l[Math.floor(Math.random() * l.length)], dur: t.dur }; }
    const d = t.dur || 700, [x, y] = AWAY[t.dir] || AWAY.l, W = p.offsetWidth, H = p.offsetHeight; let last;
    if (t.kind === 'push') { this.run(old, [{ translate: '0 0' }, { translate: `${x * W}px ${y * H}px` }], { duration: d }); last = this.run(p, [{ translate: `${-x * W}px ${-y * H}px` }, { translate: '0 0' }], { duration: d }); }
    else if (TURN[t.kind]) { const [m, extra] = TURN[t.kind]((...a) => this.run(...a), old, p, d, t); last = m; if (extra) last.finished.then(() => extra.forEach(n => n.remove()), () => {}); }
    else if (t.kind === 'pull') { old.style.zIndex = '1'; last = this.run(old, [{ translate: '0 0' }, { translate: `${x * W}px ${y * H}px` }], { duration: d }); }
    else if (t.kind === 'cut') last = this.run(p, [{}, {}], { duration: 1 }); else if (UNCOVER[t.kind]) last = this.run(p, UNCOVER[t.kind](t.dir, p), { duration: d });
    else if (t.kind === 'cover') last = this.run(p, [{ translate: `${-x * W}px ${-y * H}px` }, { translate: '0 0' }], { duration: d });
    else if (t.kind === 'wipe') last = this.run(p, [{ clipPath: { r: 'inset(0 100% 0 0)', l: 'inset(0 0 0 100%)', d: 'inset(0 0 100% 0)', u: 'inset(100% 0 0 0)' }[t.dir || 'l'] }, { clipPath: 'inset(0)' }], { duration: d });
    else if (t.kind === 'zoom') { const out = t.dir === 'out'; this.run(old, [{ scale: '1', opacity: 1 }, { scale: out ? '.5' : '1.6', opacity: 0 }], { duration: d }); last = this.run(p, [{ scale: out ? '1.6' : '.5', opacity: 0 }, { scale: '1', opacity: 1 }], { duration: d }); }
    else if (t.kind === 'morph') last = this.morph(old, p, before, s, d);
    else if (t.dir === 'black' && t.kind === 'fade') { this.run(old, [{ filter: 'brightness(1)' }, { filter: 'brightness(0)' }], { duration: d / 2 }); last = this.run(p, [{ opacity: 0, filter: 'brightness(0)' }, { opacity: 0, filter: 'brightness(0)', offset: .49 }, { opacity: 1, filter: 'brightness(0)', offset: .5 }, { opacity: 1, filter: 'brightness(1)' }], { duration: d }); }
    else last = this.run(p, [{ opacity: 0 }, { opacity: 1 }], { duration: d, easing: 'linear' });
    last.finished.then(() => { for (const a of p.getAnimations({ subtree: true })) if (this.running.includes(a)) a.cancel(); this.running = []; if (!this.closed && this.page === p) end(); else old.remove(); }, () => {});
  }
  /** Objects with the same name on both slides glide from one place to the other; the rest fades. */
  morph(old, p, was, now, d) {
    const a = R.context(this.deck, was), b = R.context(this.deck, now), left = [...was.els]; this.run(p.querySelector('.bg'), [{ opacity: 0 }, { opacity: 1 }], { duration: d });
    for (const e of now.els) { const n = target(p, { el: e.id }), i = left.findIndex(q => q.kind === e.kind && q.name === e.name && (q.pic?.media || '') === (e.pic?.media || '')); if (!n) continue; if (i < 0) { this.run(n, [{ opacity: 0 }, { opacity: 0, offset: .5 }, { opacity: 1 }], { duration: d }); continue; }
      const [q] = left.splice(i, 1), x = R.place(q, a), y = R.place(e, b), m = target(old, { el: q.id }); if (m) m.style.visibility = 'hidden'; this.run(n, [{ translate: `${px(x.x + x.w / 2 - y.x - y.w / 2)}px ${px(x.y + x.h / 2 - y.y - y.h / 2)}px`, scale: e.kind === 'sp' && e.text?.paras?.length && !e.fill ? '1' : `${y.w ? x.w / y.w : 1} ${y.h ? x.h / y.h : 1}`, rotate: `${((x.rot || 0) - (y.rot || 0)) / 6e4}deg` }, { translate: '0px 0px', scale: '1 1', rotate: '0deg' }], { duration: d }); }
    return this.run(old, [{ opacity: 1 }, { opacity: 0 }], { duration: d });
  }
  play() {
    const st = this.steps[this.step++]; if (!st) return; let end = 0;
    for (const { a, at } of st.list) { const t = target(this.page, a); if (!t) continue; const kf = frames(a, t, this.page), out = a.cls === 'exit'; if (out) kf.reverse(); end = Math.max(end, at + (a.dur || 0)); if (a.fx === 'appear' || !a.dur) { this.later(() => this.rest(a), at); continue; } const paint = Moves.paints(a, t, this.hex(a)); if (paint.length) { const pulse = a.fx === 'colorpulse'; paint.forEach(([m, p, v], i) => { const now = getComputedStyle(m)[p], q = this.run(m, pulse ? [{ [p]: now }, { [p]: v }, { [p]: now }] : [{ [p]: now }, { [p]: v }], { duration: a.dur, delay: at, fill: pulse ? 'none' : 'forwards' }); if (!i) q.finished.then(() => { if (!this.closed) this.rest(a); }, () => {}); }); continue; }
      const n = this.run(t, kf, { duration: a.dur, delay: at, ...(['bounce', 'swivel'].includes(a.fx) && { easing: 'linear' }), fill: a.cls === 'emph' || a.path ? 'forwards' : out ? 'forwards' : 'none' }); if (!out) this.later(() => { if (a.cls === 'entr') t.style.visibility = 'visible'; }, at); n.finished.then(() => { if (!this.closed) { this.rest(a); n.cancel(); } }, () => {}); }
    this.auto(end); this.tell(this.state());
  }
  /** Goes on by itself when the slide says so, once its animations are over. */
  auto(wait = 0) { const s = this.slide(), t = s?.trans; if (!this.opt.notimes && t?.after && this.step >= this.steps.length) this.later(() => this.next(true), t.after + wait); }
  next(auto) {
    if (this.black) return this.cover(null); if (this.done) return this.tell({ ...this.state(), end: true }); if (this.running.length) { this.stop(); if (!auto) this.settle(); }
    if (this.step < this.steps.length && !auto) return this.play(); const n = this.near(1); if (n >= 0) return this.jump(n);
    if (this.deck.loopshow && !this.opt.rehearse || this.opt.kiosk) return this.jump(0); this.done = true; this.stop(); this.host.dataset.black = 'end'; this.tell(this.state());
  }
  settle() { for (let n = 0; n < this.step; n++) for (const { a } of this.steps[n].list) this.rest(a); }
  prev() { if (this.black) return this.cover(null); if (this.done) { this.done = false; this.host.dataset.black = ''; return this.tell(this.state()); } if (this.step > this.first) return this.go(this.i, this.step - 1, { moving: false }); const n = this.near(-1); if (n >= 0) this.jump(n, this.opt.noanim ? 0 : clicks(this.deck.slides[this.list[n]].anims).length, { moving: false }); }
  cover(c) { this.black = this.black === c ? null : c; this.host.dataset.black = this.black || ''; this.tell(this.state()); }
  first_() { this.jump(0); } last_() { this.jump(this.list.length - 1); }
  // ---- Ink: points are kept in slide units so they fit every window ----
  draw() { const g = this.pen.getContext('2d'), s = this.slide(), k = this.k; g.clearRect(0, 0, this.pen.width, this.pen.height); g.lineCap = g.lineJoin = 'round'; for (const l of this.ink[s?.id] || []) { g.strokeStyle = l.c; g.globalAlpha = l.a || 1; g.lineWidth = l.w * k; g.beginPath(); l.p.forEach(([x, y], i) => i ? g.lineTo(x * k, y * k) : g.moveTo(x * k, y * k)); g.stroke(); } g.globalAlpha = 1; }
  point(e) { const b = this.pen.getBoundingClientRect(); return [(e.clientX - b.left) / this.k, (e.clientY - b.top) / this.k]; }
  laser(p) { this.dot.hidden = !p; if (p) { const b = this.pen; this.dot.style.translate = `${parseFloat(b.style.left) + p[0] * this.k}px ${parseFloat(b.style.top) + p[1] * this.k}px`; } }
  command([k, v]) { if (k === 'next') this.next(); if (k === 'prev') this.prev(); if (k === 'go') this.go(clamp(v, 0, this.deck.slides.length - 1)); if (k === 'cover') this.cover(v); if (k === 'laser') this.laser(v); if (k === 'ink') { this.ink[this.slide()?.id] = v; this.draw(); } if (k === 'first') this.first_(); if (k === 'last') this.last_(); }
}

/** Mouse, keys and the small bar of a playing show. */
function controls(host, pl, end, { see }) {
  let digits = '', idle, line = null; const COLORS = ['#d62828', '#1f6fb2', '#2e8b57', '#f7d038', '#1b1b1b', '#ffffff']; let ink = COLORS[0];
  const tool = t => { pl.tool = pl.tool === t ? null : t; host.dataset.tool = pl.tool || ''; if (t !== 'laser') pl.laser(null); wake(); }, erase = () => { pl.command(['ink', []]); }, wake = () => { host.classList.remove('idle'); clearTimeout(idle); idle = setTimeout(() => { if (!Kit.popOpen) host.classList.add('idle'); }, 2500); };
  const all = () => { const g = h('div', { class: 'show-all' }, pl.deck.slides.map((s, i) => h('button', { class: i === pl.i ? 'on' : '', 'aria-label': `Slide ${i + 1}`, onclick: e => { e.stopPropagation(); g.remove(); pl.go(i); } }, R.thumb(pl.deck, s, 224, {}), h('span', {}, String(i + 1))))); host.append(g); g.addEventListener('pointerdown', e => e.stopPropagation()); g.querySelector('.on')?.focus(); };
  const penMenu = () => [{ label: 'Laser pointer', keys: 'Ctrl+L', checked: pl.tool === 'laser', run: () => tool('laser') }, { label: 'Pen', keys: 'Ctrl+P', checked: pl.tool === 'pen', run: () => tool('pen') }, { label: 'Highlighter', keys: 'Ctrl+I', checked: pl.tool === 'mark', run: () => tool('mark') }, { label: 'Eraser', keys: 'Ctrl+E', checked: pl.tool === 'eraser', run: () => tool('eraser') }, { label: 'Erase all ink on slide', keys: 'E', run: erase }, '-', { custom: h('div', { class: 'inks' }, COLORS.map(c => h('button', { 'aria-label': `Ink ${c}`, class: c === ink ? 'on' : '', style: { background: c }, onclick: () => { ink = c; Kit.closePops(); if (pl.tool !== 'mark') { pl.tool = null; tool('pen'); } } }))) }];
  const more = () => [{ label: 'Next', keys: 'N', run: () => pl.next() }, { label: 'Previous', keys: 'P', run: () => pl.prev() }, { label: 'See all slides', keys: 'G', run: all }, '-', { label: 'Pointer options', items: penMenu() }, { label: 'Screen', items: [{ label: 'Black screen', keys: 'B', run: () => pl.cover('black') }, { label: 'White screen', keys: 'W', run: () => pl.cover('white') }] }, ...(see ? [{ label: 'Show presenter view', run: see }] : []), '-', { label: 'End show', keys: 'Esc', run: end }];
  const b = (label, ic, fn) => { const e = h('button', { 'aria-label': label, 'data-tip': label, onclick: q => { q.stopPropagation(); fn(e); } }, icon(ic)); return e; }, bar = h('div', { class: 'show-bar' }, b('Previous', 'left', () => pl.prev()), b('Next', 'right', () => pl.next()), b('Pointer and pen', 'pen', e => menu(e, penMenu())), b('See all slides', 'sorter', all), b('More options', 'more', e => menu(e, more())), b('End show', 'close', end)); if (!pl.opt.kiosk) host.append(bar); bar.addEventListener('pointerdown', e => e.stopPropagation());
  const down = e => { if (e.button !== 0) return; if (pl.tool === 'pen' || pl.tool === 'mark') { const s = pl.slide(); line = { c: ink, w: pl.tool === 'mark' ? 22 : 4, a: pl.tool === 'mark' ? .4 : 1, p: [pl.point(e)] }; pl.ink[s.id] = [...(pl.ink[s.id] || []), line]; host.setPointerCapture(e.pointerId); } if (pl.tool === 'eraser') line = 'erase'; };
  const move = e => { wake(); if (pl.tool === 'laser') pl.laser(pl.point(e)); if (line === 'erase') { const [x, y] = pl.point(e), id = pl.slide().id; pl.ink[id] = (pl.ink[id] || []).filter(l => !l.p.some(p => Math.hypot(p[0] - x, p[1] - y) < 14)); pl.draw(); } else if (line) { line.p.push(pl.point(e)); pl.draw(); } };
  const up = () => { if (line) { line = null; pl.tell(pl.state()); skip = true; setTimeout(() => { skip = false; }); } }; let skip = false;
  const click = e => { if (skip || pl.tool && pl.tool !== 'laser' || e.target.closest('.show-bar, .show-all, .k-pop')) return; const l = e.target.closest?.('[data-link]')?.link, m = e.target.closest?.('[data-play]'); if (e.target.closest('video, audio')) return; if (l) return follow(l, pl, end); if (m) { const el = [...(pl.slide().els)].find(x => x.id === +m.dataset.id); if (el?.media) return play(m, el); } if (pl.opt.kiosk) return; if (pl.slide()?.trans?.noclick && pl.step >= pl.steps.length && !pl.done && !pl.black) return; if (pl.done) return end(); pl.next(); };
  const key = e => {
    if (Kit.popOpen) return; if (pl.opt.kiosk && e.key !== 'Escape') return e.preventDefault(); const k = e.key.length === 1 ? e.key.toLowerCase() : e.key, stop = () => { e.preventDefault(); e.stopPropagation(); }; const over = host.querySelector('.show-all');
    if (over) { if (e.key === 'Escape') { stop(); over.remove(); } return; } if (e.target.closest?.('video, audio') && e.key === ' ') return;
    if (e.ctrlKey) { const t = { p: 'pen', l: 'laser', i: 'mark', e: 'eraser' }[k]; if (t) { stop(); tool(t); } if (k === 'a') { stop(); pl.tool = null; host.dataset.tool = ''; pl.laser(null); } return; }
    if (/^\d$/.test(e.key)) { digits += e.key; return stop(); } if (e.key === 'Enter' && digits) { const n = +digits - 1; digits = ''; stop(); return pl.go(clamp(n, 0, pl.deck.slides.length - 1)); } digits = '';
    if ([' ', 'Enter', 'ArrowRight', 'ArrowDown', 'PageDown', 'n'].includes(k)) { stop(); return pl.done ? end() : pl.next(); } if (['Backspace', 'ArrowLeft', 'ArrowUp', 'PageUp', 'p'].includes(k)) { stop(); return pl.prev(); }
    if (k === 'b' || k === '.') { stop(); pl.cover('black'); } if (k === 'w' || k === ',') { stop(); pl.cover('white'); } if (k === 'e') { stop(); erase(); } if (k === 'g' || k === '-') { stop(); all(); } if (e.key === 'Home') { stop(); pl.first_(); } if (e.key === 'End') { stop(); pl.last_(); }
    if (e.key === 'Escape') { stop(); if (pl.tool) { pl.tool = null; host.dataset.tool = ''; pl.laser(null); } else end(); }
  };
  const ctx = e => { e.preventDefault(); if (pl.opt.kiosk) return; wake(); menu({ x: e.clientX, y: e.clientY }, more()); }; host.addEventListener('pointerdown', down); host.addEventListener('pointermove', move); host.addEventListener('pointerup', up); host.addEventListener('click', click); host.addEventListener('contextmenu', ctx); addEventListener('keydown', key, true); let turned = 0; host.addEventListener('wheel', e => { if (pl.opt.kiosk || e.target.closest('.show-all')) return; const t = performance.now(); if (t - turned < 250) return; turned = t; e.deltaY > 0 ? pl.next() : pl.prev(); }, { passive: true }); wake();
  return () => { clearTimeout(idle); removeEventListener('keydown', key, true); };
}
function follow(l, pl, end) { if (l.kind === 'url') return Kit.invoke('open_link', { url: l.to }).catch(e => Kit.toast(String(e), { error: true })); if (l.kind === 'next') pl.next(true); if (l.kind === 'prev') { const n = pl.near(-1); if (n >= 0) pl.jump(n); } if (l.kind === 'first') pl.first_(); if (l.kind === 'last') pl.last_(); if (l.kind === 'end') end(); if (l.kind === 'slide') { const i = pl.deck.slides.findIndex(s => s.id === l.to); if (i >= 0) pl.go(i); } }
function play(node, el) { const old = node?.querySelector('video, audio'); if (old) return old.paused ? old.play() : old.pause(); const v = h(el.media.kind === 'audio' ? 'audio' : 'video', { controls: true, class: 'player' }); node.append(v); node.addEventListener('pointerdown', e => { if (v.contains(e.target)) e.stopPropagation(); }, true); R.mediaBlob(el.media.part).then(b => { v.src = URL.createObjectURL(b); return v.play(); }).catch(() => { v.remove(); Kit.toast('This film or sound cannot be played here. Its format may not be supported.', { error: true }); }); }

/** The presenter's view: what is on screen, what comes next, notes and time. */
function presenter(host, deck, send, end) {
  let st = { i: 0, step: 0, steps: 0 }, began = Date.now(), paused = 0, note = +(localStorage.getItem('notes-size') || 20), stamp;
  const clock = h('output', { class: 'timer', 'aria-label': 'Time since the start' }), now = h('span', { class: 'now' }), cur = h('div', { class: 'p-cur' }), next = h('div', { class: 'p-next' }), label = h('h3', {}, 'Next slide'), notes = h('div', { class: 'p-notes', tabindex: '0' }), count = h('span', {}), tick = () => { const t = Math.floor(((paused || Date.now()) - began) / 1000), z = n => String(n).padStart(2, '0'); clock.textContent = `${Math.floor(t / 3600)}:${z(Math.floor(t / 60) % 60)}:${z(t % 60)}`; now.textContent = new Date().toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' }); }, timer = setInterval(tick, 500);
  const b = (text, ic, fn) => h('button', { class: 'k-cmd', 'aria-label': text, 'data-tip': text, onclick: fn }, icon(ic)), size = d => { note = clamp(note + d, 12, 48); localStorage.setItem('notes-size', String(note)); notes.style.fontSize = note + 'px'; notes.style.lineHeight = '1.45'; };
  const pause = b('Pause the timer', 'clock', () => { if (paused) { began += Date.now() - paused; paused = 0; } else paused = Date.now(); pause.classList.toggle('on', !!paused); tick(); });
  let laser = false; const point = b('Laser pointer', 'pen', () => { laser = !laser; point.classList.toggle('on', laser); cur.classList.toggle('pointing', laser); if (!laser) send(['laser', null]); }); cur.onpointermove = e => { if (!laser) return; const r = cur.firstChild.getBoundingClientRect(), k = r.width / px(deck.w); send(['laser', [(e.clientX - r.left) / k, (e.clientY - r.top) / k]]); }; cur.onpointerleave = () => laser && send(['laser', null]); cur.onclick = () => { if (!laser) send(['next']); };
  const el = h('div', { class: 'presenter' }, h('header', {}, clock, pause, b('Restart the timer', 'refresh', () => { began = Date.now(); if (paused) paused = began; tick(); }), h('i', { class: 'k-space' }), now), h('section', {}, h('div', { class: 'p-main' }, cur, h('nav', {}, b('Previous', 'left', () => send(['prev'])), count, b('Next', 'right', () => send(['next'])), h('i', { class: 'k-space' }), point, b('Black screen', 'hide', () => send(['cover', 'black'])), h('button', { class: 'k-btn', onclick: end }, 'End show'))), h('div', { class: 'p-side' }, label, next, h('h3', { class: 'p-head' }, 'Notes', h('i', { class: 'k-space' }), b('Smaller notes', 'shrink', () => size(-2)), b('Larger notes', 'grow', () => size(2))), notes))); host.append(el); size(0); tick();
  const draw = () => {
    const s = deck.slides[st.i]; if (!s) return; const w = Math.max(200, cur.clientWidth), hh = cur.clientHeight || 1e4, W = Math.min(w, hh * deck.w / deck.h), key = [st.i, st.step, W, st.done].join(); if (key !== stamp) { stamp = key; const t = R.thumb(deck, s, W, { number: st.i + (deck.first ?? 1) }), sl = t.firstChild, steps = clicks(s.anims); steps.forEach((x, n) => { if (n >= st.step) for (const { a } of x.list) if (a.cls === 'entr') { const e = target(sl, a); if (e) e.style.opacity = '.25'; } }); cur.replaceChildren(t); const n = st.nx ?? st.i + 1; const more = st.step < st.steps; label.textContent = more ? `Next: click ${st.step + 1} of ${st.steps} on this slide` : 'Next slide'; next.replaceChildren(deck.slides[n] ? R.thumb(deck, deck.slides[n], Math.max(160, next.clientWidth), { number: n + 1 }) : h('p', {}, 'This is the last slide')); }
    count.textContent = st.done ? 'End of show' : st.of ? `Slide ${st.of[0]} of ${st.of[1]}` : `Slide ${st.i + 1} of ${deck.slides.length}`; const t = (s.notes?.paras || []).map(p => (p.runs || []).map(r => r.t).join('')); notes.replaceChildren(...(t.some(Boolean) ? t.map(x => h('p', {}, x || '\u00a0')) : [h('p', { class: 'hint' }, 'No notes for this slide')])); el.dataset.black = st.black || '';
  }, key = e => { const k = e.key; if (Kit.popOpen) return; if ([' ', 'Enter', 'ArrowRight', 'ArrowDown', 'PageDown'].includes(k)) { if (e.target.closest?.('button')) e.target.blur(); e.preventDefault(); e.stopPropagation(); send(['next']); } else if (['Backspace', 'ArrowLeft', 'ArrowUp', 'PageUp'].includes(k)) { e.preventDefault(); e.stopPropagation(); send(['prev']); } else if (k === 'b' || k === '.') send(['cover', 'black']); else if (k === 'w' || k === ',') send(['cover', 'white']); else if (k === 'Home') send(['first']); else if (k === 'End') send(['last']); else if (k === 'Escape') { e.preventDefault(); e.stopPropagation(); end(); } }, ro = new ResizeObserver(draw); ro.observe(cur); addEventListener('keydown', key, true);
  return { set(s) { st = s; draw(); }, close() { clearInterval(timer); ro.disconnect(); removeEventListener('keydown', key, true); el.remove(); } };
}

const line = new BroadcastChannel('slidewell-show'), role = document.body.dataset.role;
if (role) {
  // The second window: asks for the presentation, then plays it or shows the presenter's view.
  let pl, pr; const end = () => line.postMessage({ end: true });
  line.onmessage = ({ data: m }) => {
    if (m.deck && !pl && !pr) { document.body.replaceChildren(); if (role === 'show') { const host = h('div', { class: 'show' }); document.body.append(host); pl = new Player(host, m.deck, s => { if (s.end) return end(); line.postMessage({ state: s }); }, m.opt); controls(host, pl, end, {}); pl.go(m.i, 0, { moving: false }); } else { pr = presenter(document.body, m.deck, c => line.postMessage({ command: c }), end); if (m.state) pr.set(m.state); } }
    if (m.command && pl) pl.command(m.command); if (m.state && pr) pr.set(m.state);
  }; line.postMessage({ hello: role }); return;
}

/** Times every slide while someone practises. Returns a function that ends the clock and gives the milliseconds by slide id. */
const spell = ms => { const s = Math.round(ms / 1000), z = n => String(n).padStart(2, '0'); return `${Math.floor(s / 3600)}:${z(Math.floor(s / 60) % 60)}:${z(s % 60)}`; };
function rehearsal(host, pl, end) {
  const times = new Map(); let id = null, spent = 0, since = performance.now(), held = false; const now = () => spent + (held ? 0 : performance.now() - since), sum = () => [...times.values()].reduce((a, b) => a + b, 0), one = h('output', { 'aria-label': 'Time on this slide' }), all = h('output', { class: 'sum', 'aria-label': 'Time in all' });
  const zero = () => { spent = 0; since = performance.now(); }, hold = v => { if (v === held) return; if (v) spent = now(); else since = performance.now(); held = v; stop.classList.toggle('on', held); stop.dataset.tip = held ? 'Go on' : 'Pause'; }, b = (label, ic, fn) => h('button', { 'aria-label': label, 'data-tip': label, onclick: e => { e.stopPropagation(); fn(); } }, icon(ic));
  const stop = b('Pause', 'clock', () => hold(!held)), bar = h('div', { class: 'show-bar rehearse' }, b('Next', 'right', () => pl.next()), stop, one, b('Time this slide again', 'refresh', () => { zero(); if (pl.steps.length) pl.go(pl.i, 0, { moving: false, at: pl.at }); }), all), tick = () => { one.textContent = spell(now()); all.textContent = spell(sum() + now()); }, t = setInterval(tick, 250);
  bar.addEventListener('pointerdown', e => e.stopPropagation()); host.append(bar); tick(); const tell = pl.tell;
  const keep = () => { if (id !== null) times.set(id, (times.get(id) || 0) + Math.round(now())); zero(); }; pl.tell = s => { const k = s.done ? null : pl.slide()?.id ?? null; if (k !== id) { keep(); id = k; hold(false); tick(); } if (s.done) return end(); tell(s); };
  return () => { clearInterval(t); keep(); return times; };
}
const Show = window.Show = { spell, on: false, play };
/** The slides to show, by number: those of a custom show, of a range, or all, without the hidden ones. */
Show.list = (deck, custom) => { const s = deck.setup || {}, c = (deck.customs || []).find(c => c.id === (custom ?? s.custom)), all = c ? c.slides.map(id => deck.slides.findIndex(x => x.id === id)).filter(i => i >= 0) : deck.slides.map((_, i) => i).slice(s.from ? s.from - 1 : 0, s.to || undefined); return { named: !!c, list: all.filter(i => !deck.slides[i].hidden) }; };
/** Starts at slide i, or at the beginning when it is null. */
Show.start = async (i = null, { presenter: two = false, inside = false, custom, rehearse = false } = {}) => {
  const deck = App.deck; if (Show.on || !deck?.slides.length) return; TextEdit.stop(true); Kit.closePops(); Show.preview(null); if (App.view === 'master') App.setView('normal'); 
  const set = deck.setup || {}, opt = { ...Show.list(deck, custom), noanim: set.noanim, notimes: set.notimes || rehearse, kiosk: set.kind === 'kiosk' && !rehearse, rehearse }; if (set.kind === 'browse') inside = true; if (i === null || opt.named && !opt.list.includes(i)) i = opt.list[0]; if (i === undefined || !opt.list.length) return Kit.toast('There are no slides to show. They may be hidden');
  Show.on = true; const host = h('div', { class: 'show', tabindex: '-1', 'aria-label': 'Slide show' }); document.body.append(host); host.focus(); let pl, pr, off, timer, over = false;
  const end = async () => { if (over) return; over = true; const at = pl ? pl.i : Show.at ?? i, times = timer?.(); off?.(); pl?.close(); pr?.close(); line.onmessage = null; host.remove(); Show.on = false; Kit.closePops(); try { if (!inside) await Kit.invoke('full_screen', { on: false }); if (two || pr) await Kit.invoke('close_second'); } catch { } if (App.view === 'normal') App.go(at); else { App.cur = at; App.onchange(true); } Stage.el.focus(); if (times) App.keepTimes(times); };
  Show.end = end;
  const playHere = () => { pl = new Player(host, deck, s => { if (s.end) return end(); line.postMessage({ state: s }); }, opt); off = controls(host, pl, end, { see: rehearse ? null : () => second() }); if (rehearse) timer = rehearsal(host, pl, end); pl.go(i, 0, { moving: false }); Show.player = pl; };
  const second = async () => { two = true; line.onmessage = ({ data: m }) => { if (m.hello) line.postMessage({ deck, i, opt, state: pl?.state() }); if (m.command) pl?.command(m.command); if (m.state && pr) { Show.at = m.state.i; pr.set(m.state); } if (m.end) end(); }; try { const role = await Kit.invoke('second_window'); if (role === 'show') { if (pl) { i = pl.i; off(); pl.close(); pl = null; host.replaceChildren(); } pr = presenter(host, deck, c => line.postMessage({ command: c }), end); pr.set({ i, step: 0, steps: 0, nx: opt.list[opt.list.indexOf(i) + 1] ?? -1 }); } else if (!pl) playHere(); } catch (e) { Kit.toast(`The second window could not be opened. ${e}`, { error: true }); if (!pl) playHere(); } };
  try { if (two) await second(); else playHere(); if (!inside && !pr) await Kit.invoke('full_screen', { on: true }); } catch (e) { Kit.toast(String(e), { error: true }); if (!pl) playHere(); }
};
window.__TAURI__?.event.listen('second-closed', () => { if (Show.on && !Show.player) Show.end(); });
/** Plays the transition or the animations of the current slide over the editor. */
let trial; Show.preview = kind => {
  trial?.(); trial = null; const s = App.deck?.slides[App.cur]; if (!kind || !s || App.view !== 'normal') return; const sheet = document.querySelector('#sheet'), host = h('div', { class: 'show trial' }); sheet.append(host); const pl = new Player(host, App.deck), stop = () => { removeEventListener('pointerdown', stop, true); removeEventListener('keydown', stop, true); clearTimeout(t); pl.close(); host.remove(); trial = null; }; let t; addEventListener('pointerdown', stop, true); addEventListener('keydown', stop, true); trial = stop;
  if (kind === 'transition') { const before = App.deck.slides[App.cur - 1]; pl.auto = () => {}; if (before) { pl.page = R.page(App.deck, before); pl.i = App.cur - 1; pl.box.append(pl.page); } else { pl.page = h('div', { class: 'slide blank' }); pl.box.append(pl.page); pl.i = App.cur; } pl.go(App.cur, 0); pl.settle(); t = setTimeout(stop, (s.trans?.dur || 700) + 350); }
  else { pl.auto = wait => { if (pl.step < pl.steps.length) pl.later(() => pl.play(), (wait || 0) + 250); else t = setTimeout(stop, (wait || 0) + 500); }; pl.go(App.cur, 0, { moving: false }); }
};
Show.Player = Player; Show.clicks = clicks;
})();
