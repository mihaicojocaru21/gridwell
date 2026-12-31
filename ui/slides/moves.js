// How effects and transitions look while they play: frames for the Web Animations of show.js.
(() => {
const { h } = Kit, AWAY = { u: [0, -1], d: [0, 1], l: [-1, 0], r: [1, 0] }, PAD = 12;
const poly = (pts, back) => 'M' + (back ? [...pts].reverse() : pts).map(p => p.map(v => +v.toFixed(2)).join(' ')).join('L') + 'Z', rect = (x, y, w, hh) => poly([[x, y], [x + w, y], [x + w, y + hh], [x, y + hh]]), clip = d => ({ clipPath: `path(evenodd, "${d || 'M0 0'}")` });
const range = (n, f) => Array.from({ length: n }, (_, i) => f(i));
/** The same order every time, so that a slide looks alike in both windows. */
const shuffle = n => { const l = range(n, i => i); let s = 7; for (let i = n - 1; i > 0; i--) { s = s * 16807 % 2147483647; const j = s % (i + 1);[l[i], l[j]] = [l[j], l[i]]; } return l; };
/** Frames that add more and more of the pieces. */
const pieces = (list, n = 24) => { const o = shuffle(list.length); return range(n + 1, i => clip(o.slice(0, Math.round(list.length * i / n)).map(k => list[k]).join(''))); };
const size = el => { const w = el.offsetWidth || 1, hh = el.offsetHeight || 1; return [-PAD, -PAD, w + 2 * PAD, hh + 2 * PAD]; };

/** Ways of uncovering that objects and whole slides share: (option, element) to frames from hidden to shown. */
const UNCOVER = {
  randombar: (o, el) => { const [x, y, w, hh] = size(el), v = o === 'v' || o === 'vert', n = 60; return pieces(range(n, i => v ? rect(x + w * i / n, y, w / n + .3, hh) : rect(x, y + hh * i / n, w, hh / n + .3))); },
  dissolve: (_, el) => { const [x, y, w, hh] = size(el), c = Math.max(8, Math.sqrt(w * hh / 700)), a = Math.ceil(w / c), b = Math.ceil(hh / c); return pieces(range(a * b, i => rect(x + i % a * c, y + Math.floor(i / a) * c, c + .3, c + .3)), 16); },
  checker: (o, el) => { const [x, y, w, hh] = size(el), v = o === 'v' || o === 'vert', a = v ? 8 : 6, b = v ? 6 : 8, cw = w / a, ch = hh / b;
    return [.001, 1].map(k => clip(range((a + 1) * (b + 1), i => { const c = i % (a + 1), r = Math.floor(i / (a + 1)), X = x + (c - (v ? 0 : r % 2 / 2)) * cw, Y = y + (r - (v ? c % 2 / 2 : 0)) * ch; return v ? rect(X, Y, cw + .3, (ch + .3) * k) : rect(X, Y, (cw + .3) * k, ch + .3); }).join(''))); },
  comb: (o, el) => { const [x, y, w, hh] = size(el), v = o === 'vert', n = 10; return [.001, 1].map(k => clip(range(n, i => v ? rect(x + w * i / n, i % 2 ? y + hh * (1 - k) : y, w / n + .3, hh * k) : rect(i % 2 ? x + w * (1 - k) : x, y + hh * i / n, w * k, hh / n + .3)).join(''))); },
  wedge: () => { const at = v => ({ maskImage: 'conic-gradient(from calc(var(--sweep) / -2), #000 var(--sweep), transparent 0)', '--sweep': v }); return [at('0deg'), at('360deg')]; },
  wheel: o => { const n = +o || 1, at = v => ({ maskImage: `repeating-conic-gradient(#000 0 var(--sweep), transparent var(--sweep) ${360 / n}deg)`, '--sweep': v }); return [at('0deg'), at(360 / n + 'deg')]; },
  blinds: o => { const v = o === 'vert' || o === 'v', at = n => ({ maskImage: `linear-gradient(${v ? 'to right' : 'to bottom'}, #000 var(--show), transparent 0)`, maskSize: v ? '16.67% 100%' : '100% 16.67%', '--show': n }); return [at('0%'), at('100%')]; },
  split: (o, el) => { const [x, y, w, hh] = size(el), flat = o?.startsWith('h'), into = o?.endsWith('in'); return [0, 1].map(k => { const a = flat ? w : w * k / 2, b = flat ? hh * k / 2 : hh; return clip(into ? rect(x, y, a, b) + rect(x + w - a, y + hh - b, a, b) : flat ? rect(x, y + hh / 2 - b, w, 2 * b) : rect(x + w / 2 - a, y, 2 * a, hh)); }); },
};
/** Shapes that open from the middle, or close in on it. */
const round = range(48, i => [Math.cos(i * Math.PI / 24), Math.sin(i * Math.PI / 24)]), OPEN = { circle: [round, .7072], box: [[[-1, -1], [1, -1], [1, 1], [-1, 1]], .5], diamond: [[[0, -1], [1, 0], [0, 1], [-1, 0]], 1] };
for (const k in OPEN) UNCOVER[k] = (o, el) => { const [x, y, w, hh] = size(el), [pts, far] = OPEN[k], ring = r => poly(pts.map(([a, b]) => [x + w / 2 + a * r * w, y + hh / 2 + b * r * hh])); return o === 'in' ? [far, 0].map(r => clip(rect(x, y, w, hh) + ring(r))) : [0, far].map(r => clip(ring(r))); };
UNCOVER.plus = (o, el) => { const [x, y, w, hh] = size(el); return [0, .5].map(k => { const a = w * k, b = hh * k; if (o === 'in') return clip([[0, 0], [1, 0], [0, 1], [1, 1]].map(([i, j]) => rect(i ? x + w - a : x, j ? y + hh - b : y, a, b)).join('')); const cx = x + w / 2, cy = y + hh / 2, X = [x, cx - a, cx + a, x + w], Y = [y, cy - b, cy + b, y + hh]; return clip(poly([[X[1], Y[0]], [X[2], Y[0]], [X[2], Y[1]], [X[3], Y[1]], [X[3], Y[2]], [X[2], Y[2]], [X[2], Y[3]], [X[1], Y[3]], [X[1], Y[2]], [X[0], Y[2]], [X[0], Y[1]], [X[1], Y[1]]])); }); };
UNCOVER.randomBar = UNCOVER.randombar;

/** A bouncing ball: where it is after part t of the time, in parts of the slide. */
const FALL = [[0, 0], [.25, .07], [.5, .2], [.75, .467], [1, 1]], ease = t => { const i = Math.max(1, FALL.findIndex(p => p[0] >= t)), [a, b] = [FALL[i - 1], FALL[i]]; return b[1] - (b[0] - t) / (b[0] - a[0]) * (b[1] - a[1]); };
const bounce = (slide, side) => range(61, i => { const t = i / 60 * 2000, part = (from, len, n) => t >= from && t <= from + len ? -Math.sin(Math.PI * (t - from) / len) / n : 0, y = t < 664 ? -Math.sin(Math.PI * (.5 + .5 * ease(t / 664))) / 3 : part(664, 664, 9) || part(1324, 332, 27) || part(1656, 164, 81); return { translate: `${-side * .25 * Math.max(0, 1 - t / 1822) * slide.offsetWidth}px ${y * slide.offsetHeight}px`, opacity: Math.min(1, t / 300) }; });
const TINT = { darken: 'brightness(.75)', lighten: 'brightness(1.25)', desaturate: 'saturate(.3)', complement: 'hue-rotate(120deg)' };
/** Frames of the effects that are not in show.js, or nothing. */
function frames(a, el, slide) {
  if (a.fx === 'bounce') return bounce(slide, a.cls === 'exit' ? -1 : 1);
  if (a.fx === 'swivel') return range(41, i => ({ scale: `${Math.sin(2.5 * Math.PI * i / 40).toFixed(4)} 1` }));
  if (a.fx === 'peek') { const [x, y] = AWAY[a.dir || 'd'], all = 'inset(-5%)'; return [{ translate: `${x * 112.5}% ${y * 112.5}%`, clipPath: { d: 'inset(-5% -5% 112.5% -5%)', u: 'inset(112.5% -5% -5% -5%)', l: 'inset(-5% -5% -5% 112.5%)', r: 'inset(-5% 112.5% -5% -5%)' }[a.dir || 'd'] }, { translate: '0% 0%', clipPath: all }]; }
  if (TINT[a.fx]) return [{ filter: TINT[a.fx].replace(/\(.*/, a.fx === 'complement' ? '(0deg)' : '(1)') }, { filter: TINT[a.fx] }];
  if (a.cls !== 'path' && a.cls !== 'emph' && UNCOVER[a.fx]) return UNCOVER[a.fx](a.dir, el);
}
/** What a colour effect paints: [node, property, colour]. */
const PAINTS = { fillcolor: ['fill'], linecolor: ['stroke'], fontcolor: ['color'], objcolor: ['fill', 'color'], colorpulse: ['fill', 'color'] };
function paints(a, el, hex) {
  const own = n => n.closest('.el') === el || !el.matches('.el');
  return (PAINTS[a.fx] || []).flatMap(p => p === 'color' ? [...el.querySelectorAll('[data-p] span, [data-p]'), ...(el.matches('[data-p]') ? [el] : [])].map(n => [n, 'color', hex]) : [...el.querySelectorAll('svg path')].filter(n => own(n) && !n.closest('defs') && n.getAttribute(p) && !['none', 'transparent'].includes(n.getAttribute(p))).map(n => [n, p, hex]));
}

/** Transitions beyond the simplest: each starts the moves and returns the last one. */
const half = (old, side) => { const c = old.cloneNode(true); c.style.clipPath = side < 0 ? 'inset(0 50% 0 0)' : 'inset(0 0 0 50%)'; c.style.zIndex = 2; old.after(c); old.style.visibility = 'hidden'; return c; };
const TURN = {
  flash(run, old, p, d) { const f = h('div', { style: { position: 'absolute', inset: 0, background: '#fff', zIndex: 3 } }); p.after(f); const m = run(f, [{ opacity: 1 }, { opacity: 0 }], { duration: d }); return [m, [f]]; },
  reveal(run, old, p, d, t) { const s = t.dir === 'r' ? 1 : -1, w = p.offsetWidth * .06; run(old, [{ opacity: 1, translate: '0 0' }, { opacity: 0, translate: `${s * w}px 0` }], { duration: d * .5 }); return [run(p, [{ opacity: 0, translate: `${-s * w}px 0` }, { opacity: 0, translate: `${-s * w}px 0`, offset: .4 }, { opacity: 1, translate: '0 0' }], { duration: d })]; },
  doors(run, old, p, d, t) { const flat = t.dir !== 'vert', l = [-1, 1].map(s => { const c = half(old, s); if (flat) c.style.clipPath = s < 0 ? 'inset(0 0 50% 0)' : 'inset(50% 0 0 0)'; run(c, [{ translate: '0 0' }, { translate: flat ? `0 ${s * 50}%` : `${s * 50}% 0` }], { duration: d }); return c; }); return [run(p, [{ scale: .5, opacity: .3 }, { scale: 1, opacity: 1 }], { duration: d }), l]; },
  window(run, old, p, d, t) { const flat = t.dir !== 'vert', W = p.offsetWidth, l = [-1, 1].map(s => { const c = half(old, s); if (flat) c.style.clipPath = s < 0 ? 'inset(0 0 50% 0)' : 'inset(50% 0 0 0)'; c.style.transformOrigin = flat ? `50% ${s < 0 ? 0 : 100}%` : `${s < 0 ? 0 : 100}% 50%`; run(c, [0, 1].map(k => ({ transform: `perspective(${2 * W}px) ${flat ? 'rotateX' : 'rotateY'}(${k * (flat ? -s : s) * 90}deg)` })), { duration: d }); return c; }); return [run(p, [{ scale: .7, opacity: .3 }, { scale: 1, opacity: 1 }], { duration: d }), l]; },
  flip(run, old, p, d, t) { const s = t.dir === 'r' ? 1 : -1, at = r => ({ transform: `perspective(${2 * p.offsetWidth}px) rotateY(${r * s}deg)` }); run(old, [at(0), at(90)], { duration: d / 2, easing: 'ease-in' }); return [run(p, [at(-90), at(0)], { duration: d / 2, delay: d / 2, easing: 'ease-out' })]; },
  prism(run, old, p, d, t) { const [x, y] = AWAY[t.dir || 'l'], W = p.offsetWidth, D = (x ? W : p.offsetHeight) / 2, at = r => ({ transform: `perspective(${2 * W}px) translateZ(${-D}px) ${x ? `rotateY(${r * x}deg)` : `rotateX(${-r * y}deg)`} translateZ(${D}px)` }); for (const n of [old, p]) n.style.backfaceVisibility = 'hidden'; run(old, [at(0), at(90)], { duration: d }); return [run(p, [at(-90), at(0)], { duration: d })]; },
  gallery(run, old, p, d, t) { const [x] = AWAY[t.dir || 'l'], at = (n, k) => ({ transform: `translateX(${n * x * 105}%) scale(${k})` }); run(old, [at(0, 1), at(0, .8), at(1, .8), at(1, .8)], { duration: d }); return [run(p, [at(-1, .8), at(-1, .8), at(0, .8), at(0, 1)], { duration: d })]; },
  conveyor(run, old, p, d, t) { const [x] = AWAY[t.dir || 'l'], W = p.offsetWidth, at = n => ({ transform: `perspective(${2 * W}px) translateX(${n * x * 105}%) rotateY(${-n * x * 40}deg)` }); run(old, [at(0), at(1)], { duration: d }); return [run(p, [at(-1), at(0)], { duration: d })]; },
  ferris(run, old, p, d, t) { const [x] = AWAY[t.dir || 'l'], at = n => ({ transform: `rotate(${n * x * 60}deg)` }); for (const n of [old, p]) n.style.transformOrigin = '50% 200%'; run(old, [at(0), at(1)], { duration: d }); return [run(p, [at(-1), at(0)], { duration: d })]; },
  pan(run, old, p, d, t) { const [x, y] = AWAY[t.dir || 'l'], W = p.offsetWidth, H = p.offsetHeight, at = n => ({ translate: `${n * x * W}px ${n * y * H}px` }), b = p.querySelector('.objects'); for (const c of [...old.children]) if (!c.matches('.objects')) run(c, [{ opacity: 1 }, { opacity: 0 }], { duration: d }); old.style.background = 'none'; old.style.zIndex = 1; { const o = old.querySelector('.objects'); if (o) run(o, [at(0), at(1)], { duration: d }); } return [run(b, [at(-1), at(0)], { duration: d })]; },
  flythrough(run, old, p, d, t) { const o = t.dir === 'out'; run(old, [{ scale: 1, opacity: 1 }, { scale: o ? .4 : 2.2, opacity: 0 }], { duration: d }); return [run(p, [{ scale: o ? 2.2 : .4, opacity: 0 }, { scale: 1, opacity: 1 }], { duration: d })]; },
  fallOver(run, old, p, d, t) { const s = t.dir === 'r' ? 1 : -1; old.style.zIndex = 1; old.style.transformOrigin = s < 0 ? '0 100%' : '100% 100%'; return [run(old, [{ rotate: '0deg' }, { rotate: s * 95 + 'deg' }], { duration: d, easing: 'cubic-bezier(.6, 0, .9, .6)' })]; },
  pageCurlDouble(run, old, p, d, t) { const s = t.dir === 'r' ? 1 : -1, W = p.offsetWidth, still = half(old, s), leaf = half(old, -s), back = p.cloneNode(true), at = r => ({ transform: `perspective(${2.5 * W}px) rotateY(${r}deg)` }); back.style.clipPath = s < 0 ? 'inset(0 50% 0 0)' : 'inset(0 0 0 50%)'; back.style.zIndex = 3; leaf.style.zIndex = 3; for (const n of [leaf, back]) n.style.backfaceVisibility = 'hidden'; p.after(back); run(leaf, [at(0), at(s * 180)], { duration: d }); return [run(back, [at(-s * 180), at(0)], { duration: d }), [still, leaf, back]]; },
};
window.Moves = { UNCOVER, frames, paints, TINT, TURN };
})();
