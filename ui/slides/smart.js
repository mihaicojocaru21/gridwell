// Diagrams (SmartArt): items at levels, laid out as PowerPoint does with the definitions in layouts.rs. The drawing is kept in el.kids.
(() => {
const { h, clamp } = Kit, R = Render;
const LAYOUTS = [
  { id: 'default', label: 'Basic block list', group: 'List', about: 'Shows ideas that have no order or belong together loosely. Uses the space both ways.', n: 5 },
  { id: 'vList2', label: 'Vertical bullet list', group: 'List', about: 'Shows groups of information, with long titles and points under each.', n: 3 },
  { id: 'process1', label: 'Basic process', group: 'Process', about: 'Shows the steps of a task or a way of working, one after the other.', n: 3 },
  { id: 'chevron1', label: 'Basic chevron process', group: 'Process', about: 'Shows steps or a timeline. Points of the second level stand below the arrows.', n: 3 },
  { id: 'cycle2', label: 'Basic cycle', group: 'Cycle', about: 'Shows stages that follow each other in a circle.', n: 5 },
  { id: 'orgChart1', label: 'Organisation chart', group: 'Hierarchy', about: 'Shows who reports to whom, with room for assistants.', n: 4 },
  { id: 'hierarchy2', label: 'Horizontal hierarchy', group: 'Hierarchy', about: 'Shows how something branches out, from left to right.', n: 5 },
  { id: 'venn1', label: 'Basic Venn', group: 'Relationship', about: 'Shows what several things have in common. Works best with up to seven.', n: 3, max: 7 },
  { id: 'matrix3', label: 'Basic matrix', group: 'Matrix', about: 'Shows four parts of a whole. Only the first four items are drawn.', n: 4, max: 4 },
  { id: 'pyramid1', label: 'Basic pyramid', group: 'Pyramid', about: 'Shows levels that build on the widest one at the bottom. Draws up to eight.', n: 3, max: 8 },
];
const info = id => LAYOUTS.find(l => l.id === id), tree = id => id === 'orgChart1' || id === 'hierarchy2';
/** Reversing these changes nothing in PowerPoint either. */
const turns = id => ['default', 'process1', 'chevron1', 'cycle2', 'orgChart1', 'matrix3'].includes(id);
const NAMES = ['Dark', 'Accent 1', 'Accent 2', 'Accent 3', 'Accent 4', 'Accent 5', 'Accent 6'];
const COLORS = [{ id: 'colorful1', label: 'Colourful' }, ...NAMES.flatMap((n, i) => [['1', 'outline'], ['2', 'fill'], ['3', 'range']].map(([k, w]) => ({ id: `accent${i}_${k}`, label: `${n}, ${w}` })))];
const STYLES = [['simple1', 'Simple fill'], ['simple2', 'White outline'], ['simple3', 'Subtle effect'], ['simple4', 'Moderate effect'], ['simple5', 'Intense effect']].map(([id, label]) => ({ id, label }));
const refs = id => ({ simple2: [3, 1], simple3: [0, 2], simple4: [0, 3], simple5: [0, 3] })[id] || [2, 1];
const guid = () => `{${crypto.randomUUID().toUpperCase()}}`, node = (t = '', lvl = 0, more) => ({ id: guid(), lvl, t, asst: false, ...more });

// ---- Colours ----
function colors(s) {
  const all = !/^accent\d_/.test(s.color || ''), [, a, k] = /^accent(\d)_(\d)/.exec(s.color) || [], base = a === '0' ? 'dk2' : `accent${a}`, C = (c, ...m) => m.length ? { c, m } : { c }, main = (i, ...m) => all ? C(`accent${2 + i % 5}`, ...m) : C(base, ...m), [line, fill] = refs(s.style);
  const st = (line, linec, fill, fillc, fontc) => ({ line, linec, fill, fillc, font: 'minor', fontc });
  return {
    node: (i, n) => k === '1' ? st(line, C(base, ['shade', 80000]), fill, C('lt1'), C('dk1')) : k === '3' && n > 1 ? (t => st(line, C('lt1'), fill, t ? C(base, ['lumMod', Math.round(75000 - 15000 * t)], ['lumOff', Math.round(40000 * t)]) : C(base, ['lumMod', 75000]), C('lt1')))(i / (n - 1)) : st(line, C('lt1'), fill, main(i), C('lt1')),
    venn: i => k === '1' ? st(line, C(base, ['shade', 80000]), fill, C('lt1', ['alpha', 50000]), C('tx1')) : st(line, C('lt1'), fill, main(i, ['alpha', 50000]), C('tx1')),
    arrow: i => st(0, C('lt1'), fill, main(i, ['tint', 60000]), C('lt1')), link: i => st(2, main(i, ['shade', 60000]), 0, C('lt1'), C('tx1')),
    pale: () => st(0, C('lt1'), 1, C(all ? 'accent2' : base, ['tint', 40000]), C('dk1')), words: c => st(0, C('lt1'), 0, C('lt1'), c),
  };
}

// ---- Text ----
const pen = document.createElement('canvas').getContext('2d'), PAD = 3810, widths = new Map(); let face = '';
const wide = t => { const k = face + t; if (!widths.has(k)) { if (widths.size > 5000) widths.clear(); pen.font = `100px ${face}`; widths.set(k, pen.measureText(t).width / 100); } return widths.get(k); };
const hint = '[Text]', em = sz => sz * 12700, step = sz => Math.max(1, Math.round(sz * 7500 / 57150)) * 57150;
/** How tall paragraphs are at a size, or Infinity when a word is wider than the room. */
function tall(paras, sz, w, lead) {
  let y = 0;
  paras.forEach((p, i) => { const z = em(p.lvl ? sz * .78 : sz), room = w - (p.lvl ? step(sz * .78) * p.lvl : 0); let n = 0;
    for (const l of (p.t || hint).split('\v')) { let x = 0; n++; for (const q of l.split(/(?<=[\s-])/)) { const b = wide(q.trimEnd()) * z; if (b > room) { n = Infinity; break; } if (x + b > room) { n++; x = 0; } x += wide(q) * z; } }
    y += n * z * lead * .9 + (i < paras.length - 1 ? z * 1.25 * (paras[i + 1].lvl ? .2 : .35) : 0); });
  return y;
}
/** The largest size, up to 65 points, at which every box holds its text. */
function size(boxes, lead) { let a = 5, b = 65; while (a < b) { const m = Math.ceil((a + b) / 2); if (boxes.every(q => tall(q.paras, m, q.w - PAD * m * 2, lead) <= q.h - PAD * m * 2)) a = m; else b = m - 1; } return a; }
function words(paras, sz, o = {}) {
  const list = paras.length > 1 || paras[0]?.lvl, m = Math.round(PAD * sz);
  return { body: { l: m, t: m, r: m, b: m, anchor: o.anchor || (list ? 't' : 'ctr'), ...o.body }, paras: paras.map(p => { const z = Math.round(p.lvl ? sz * .78 : sz) * 100, k = step(sz * .78), q = { sz: z }; return { p: { al: o.al || (list ? 'l' : 'ctr'), ls: { pct: 90000 }, sb: { pct: 0 }, sa: { pct: p.lvl ? 15000 : 35000 }, ...(p.lvl ? { ml: k * p.lvl, ind: -k, bu: { t: 'char', ch: '•' } } : { ml: 0, ind: 0, bu: { t: 'none' } }) }, runs: p.t ? [{ t: p.t, p: q }] : [], end: q }; }) };
}

// ---- Layouts ----
function branch(nodes) { const top = [], up = []; nodes.forEach((n, i) => { const lvl = clamp(n.lvl || 0, 0, up.length), b = { n, i, d: lvl, kids: [] }; up.length = lvl; (lvl ? up[lvl - 1].kids : top).push(b); up.push(b); }); return top; }
const below = (b, d = 1) => b.kids.flatMap(k => [{ t: k.n.t, lvl: d, id: k.n.id }, ...below(k, d + 1)]), all = b => [{ t: b.n.t, lvl: 0, id: b.n.id }, ...below(b)];
/** Draws a diagram anew into el.kids. */
function layout(el, ctx) {
  const s = el.smart, W = el.xf.w, H = el.xf.h, rev = s.rev && turns(s.layout), C = colors(s), out = [], font = R.fontName('+mn-lt', ctx); face = R.family(font); const lead = R.natural(font);
  const put = (name, x, y, w, hh, style, text, more = {}) => { const { rot, ids, ...g } = more; out.push({ id: out.length + 1, name: '', kind: 'sp', xf: { x: Math.round(x), y: Math.round(y), w: Math.round(w), h: Math.round(hh), ...(rot && { rot: Math.round(((rot % 360) + 360) % 360 * 6e4) }) }, geom: { name, ...g }, style, ...(text && { text }), ...(ids && { ids }) }); };
  let top = branch(s.nodes || []); const max = info(s.layout)?.max; if (max) top = top.slice(0, max); const n = top.length;
  const boxes = (name, places, label, geom, room = (b) => [b.w, b.h]) => { const P = top.map(all), sz = size(places.map((b, i) => { const [w, hh] = room(b); return { paras: P[i], w, h: hh }; }), lead); places.forEach((b, i) => put(name, b.x, b.y, b.w, b.h, label(i, n), words(P[i], sz), { ...geom, ids: P[i].map(p => p.id) })); };
  const arrow = (a, b, i, w, hh, dx = 0, dy = 0) => { const t = Math.atan2(b[1] - a[1], b[0] - a[0]), x = (a[0] + b[0]) / 2 + dx, y = (a[1] + b[1]) / 2 + dy; put('rightArrow', x - w / 2, y - hh / 2, w, hh, C.arrow(i), null, { adj: { adj1: 60000, adj2: 50000 }, rot: t * 180 / Math.PI }); };
  if (n) ({
    default() {
      let w = 0, cols = 1; for (let c = 1; c <= n; c++) { const r = Math.ceil(n / c), q = Math.min(W / (c * 1.1 - .1), H / (r * .7 - .1)); if (q > w * 1.0001) { w = q; cols = c; } }
      const rows = Math.ceil(n / cols), y0 = (H - w * (rows * .7 - .1)) / 2;
      boxes('rect', top.map((_, i) => { const r = i / cols | 0, c = i % cols, m = Math.min(cols, n - r * cols), x = (W - w * (m * 1.1 - .1)) / 2 + c * w * 1.1; return { x: rev ? W - x - w : x, y: y0 + r * w * .7, w, h: w * .6 }; }), C.node);
    },
    vList2() {
      const bar = (b, sz) => tall([{ t: b.n.t, lvl: 0 }], sz, W * .95 - PAD * sz * 2, lead) + em(sz) * .85, list = (b, sz) => b.kids.length ? tall(below(b), sz, W * .91 - PAD * sz * 1.4, lead) + PAD * sz * .7 : 0, gap = sz => 2880 * sz, total = sz => top.reduce((a, b, i) => a + bar(b, sz) + (b.kids.length ? list(b, sz) : i < n - 1 ? gap(sz) : 0), 0);
      let sz = 65; while (sz > 5 && !(total(sz) <= H)) sz--; let y = Math.max(0, (H - total(sz)) / 2); const m = Math.round(PAD * sz);
      top.forEach((b, i) => { const q = bar(b, sz), k = list(b, sz); put('roundRect', 0, y, W, q, C.node(i, n), words([{ t: b.n.t, lvl: 0 }], sz, { al: 'l' }), { ids: [b.n.id] }); y += q; if (k) { put('rect', 0, y, W, k, C.words({ c: 'tx1' }), words(below(b), sz, { al: 'l', body: { l: Math.round(W * .03175), r: m, t: Math.round(m * .33), b: Math.round(m * .33) } }), { ids: below(b).map(p => p.id) }); y += k; } else y += gap(sz); });
    },
    process1() { const w = Math.min(W / (n * 1.4 - .4), H / .6), x0 = (W - w * (n * 1.4 - .4)) / 2, y = (H - w * .6) / 2, at = i => { const x = x0 + i * w * 1.4; return rev ? W - x - w : x; }; boxes('roundRect', top.map((_, i) => ({ x: at(i), y, w, h: w * .6 })), C.node, { adj: { adj: 10000 } }); for (let i = 0; i < n - 1; i++) arrow([at(i) + w / 2, H / 2], [at(i + 1) + w / 2, H / 2], i, w * .212, w * .248); },
    chevron1() {
      const deep = top.some(b => b.kids.length), k = deep ? .9 : .4, w = Math.min(W / (n * .9 + .1), H / k), x0 = (W - w * (n * .9 + .1)) / 2, y = (H - w * k) / 2, hh = w * .4, sz = size(top.map(b => ({ paras: [{ t: b.n.t, lvl: 0 }], w: w - hh, h: hh })), lead), low = deep && Math.round(size(top.filter(b => b.kids.length).map(b => ({ paras: below(b, 1), w: w * .8, h: w * .45 })), lead));
      top.forEach((b, i) => { const q = x0 + i * w * .9, x = rev ? W - q - w : q, t = words([{ t: b.n.t, lvl: 0 }], sz); if (rev) { put('chevron', x, y, w, hh, C.node(i, n), null, { rot: 180, ids: [b.n.id] }); put('rect', x, y, w, hh, C.words(C.node(i, n).fontc), t, { ids: [b.n.id] }); } else put('chevron', x, y, w, hh, C.node(i, n), t, { ids: [b.n.id] }); if (b.kids.length) put('rect', x, y + hh * 1.125, w * .8, w * .45, C.words({ c: 'tx1' }), words(below(b), low, { al: 'l' }), { ids: below(b).map(p => p.id) }); });
    },
    cycle2() {
      const r = n > 1 ? 1.35 / (2 * Math.sin(Math.PI / n)) : 0, c = top.map((_, i) => { const a = -Math.PI / 2 + (rev ? -1 : 1) * i / n * 2 * Math.PI; return [r * Math.cos(a), r * Math.sin(a)]; }), x0 = Math.min(...c.map(p => p[0])), x1 = Math.max(...c.map(p => p[0])), y0 = Math.min(...c.map(p => p[1])), y1 = Math.max(...c.map(p => p[1])), d = Math.min(W / (x1 - x0 + 1), H / (y1 - y0 + 1)), mid = c.map(([x, y]) => [W / 2 + (x - (x0 + x1) / 2) * d, H / 2 + (y - (y0 + y1) / 2) * d]);
      boxes('ellipse', mid.map(([x, y]) => ({ x: x - d / 2, y: y - d / 2, w: d, h: d })), C.node, {}, b => [b.w * .7071, b.h * .7071]); if (n > 1) mid.forEach((p, i) => arrow(p, mid[(i + 1) % n], i, d * .186, d * .217, n === 2 ? (i ? -1 : 1) * d * .2 : 0));
    },
    orgChart1() {
      const g = .21, h2 = .5, spots = [], links = [];
      // Every branch: how wide and tall it is, and a way to place it.
      const make = b => { const helpers = b.kids.filter(k => k.n.asst).map(make), kids = b.kids.filter(k => !k.n.asst).map(make), rows = []; for (let i = 0; i < helpers.length; i += 2) rows.push(helpers.slice(i, i + 2)); const kw = kids.reduce((a, k) => a + k.w, 0) + g * Math.max(0, kids.length - 1), hw = rows.length ? 2 * Math.max(...helpers.map(k => k.w)) + g : 0, w = Math.max(1, kw, hw), hr = rows.map(r => Math.max(...r.map(k => k.h))), ah = hr.reduce((a, v) => a + v + g, 0);
        return { b, w, h: h2 + ah + (kids.length ? g + Math.max(...kids.map(k => k.h)) : 0), at(x, y) { const cx = x + w / 2, me = { b, x: cx - .5, y }; spots.push(me); let q = y + h2 + g; rows.forEach((r, i) => { r.forEach((k, j) => { const p = k.at(j ? cx + g / 2 : cx - g / 2 - k.w, q); links.push([me, p, j ? 'l' : 'r']); }); q += hr[i] + g; }); let z = cx - kw / 2; for (const k of kids) { links.push([me, k.at(z, q), 't']); z += k.w + g; } return me; } }; };
      const l = top.map(make), w = l.reduce((a, k) => a + k.w, 0) + g * (n - 1), hh = Math.max(...l.map(k => k.h)), k = Math.min(W / w, H / hh), ox = (W - w * k) / 2, oy = (H - hh * k) / 2; let x = 0; for (const q of l) { q.at(x, 0); x += q.w + g; }
      for (const p of spots) { p.x = ox + (rev ? w - p.x - 1 : p.x) * k; p.y = oy + p.y * k; }
      const path = (x0, y0, x1, y1, i, d) => { const X = Math.min(x0, x1), Y = Math.min(y0, y1), w = Math.abs(x1 - x0), t = Math.abs(y1 - y0); if (w < 2 || t < 2) return put('line', X, Y, w, t, C.link(i)); put('custom', X, Y, w, t, C.link(i), null, { paths: [{ w: Math.round(w), h: Math.round(t), d: d.map(([x, y], j) => `${j ? 'L' : 'M'}${Math.round(x - X)} ${Math.round(y - Y)}`).join(''), nofill: true }] }); };
      links.forEach(([a, c, side], i) => { const x0 = a.x + k / 2, y0 = a.y + k * h2; if (side === 't') { const x1 = c.x + k / 2, y1 = c.y, m = y1 - g * k / 2; path(x0, y0, x1, y1, 0, [[x0, y0], [x0, m], [x1, m], [x1, y1]]); } else { const right = c.x > x0, x1 = right ? c.x : c.x + k, y1 = c.y + k * h2 / 2; path(x0, y0, x1, y1, 0, [[x0, y0], [x0, y1], [x1, y1]]); } });
      trees(spots, k, k * h2, 'rect');
    },
    hierarchy2() {
      const lg = .4, vg = .075, spots = [], links = [], make = b => { const kids = b.kids.map(make), kh = kids.reduce((a, k) => a + k.h, 0) + vg * Math.max(0, kids.length - 1), hh = Math.max(.5, kh); return { w: 1 + (kids.length ? lg + Math.max(...kids.map(k => k.w)) : 0), h: hh, at(x, y) { const me = { b, x, y: y + hh / 2 - .25 }; spots.push(me); let q = y + (hh - kh) / 2; for (const k of kids) { links.push([me, k.at(x + 1 + lg, q)]); q += k.h + vg; } return me; } }; };
      const l = top.map(make), hh = l.reduce((a, k) => a + k.h, 0) + vg * (n - 1), w = Math.max(...l.map(k => k.w)), k = Math.min(W / w, H / hh), ox = (W - w * k) / 2, oy = (H - hh * k) / 2; let y = 0; for (const q of l) { q.at(0, y); y += q.h + vg; }
      for (const p of spots) { p.x = ox + p.x * k; p.y = oy + p.y * k; }
      links.forEach(([a, c]) => { const x0 = a.x + k, y0 = a.y + k / 4, x1 = c.x, y1 = c.y + k / 4, Y = Math.min(y0, y1), t = Math.abs(y1 - y0), w = x1 - x0, m = w / 2; if (t < 2) put('line', x0, y0, w, 0, C.link(0)); else put('custom', x0, Y, w, t, C.link(0), null, { paths: [{ w: Math.round(w), h: Math.round(t), d: `M0 ${Math.round(y0 - Y)}L${Math.round(m)} ${Math.round(y0 - Y)}L${Math.round(m)} ${Math.round(y1 - Y)}L${Math.round(w)} ${Math.round(y1 - Y)}`, nofill: true }] }); });
      trees(spots, k, k / 2, 'roundRect', { adj: { adj: 10000 } });
    },
    pyramid1() {
      const w = Math.min(W, H * 1.25), hh = w / 1.25, x = (W - w) / 2, y = (H - hh) / 2, t = hh / n, P = top.map(all), sz = size(P.map((paras, i) => ({ paras, w: Math.max(w * (i + 1) / n * .65, 1), h: t })), lead);
      top.forEach((b, i) => { const q = w * (i + 1) / n, c = C.node(i, n), ids = P[i].map(p => p.id); put('trapezoid', x + (w - q) / 2, y + i * t, q, t, c, null, { adj: { adj: 62500 }, ids }); put('rect', x + (w - q * .65) / 2, y + i * t, q * .65, t, C.words(c.fontc), words(P[i], sz), { ids }); });
    },
    venn1() { const S = Math.min(W, H), d = [1, 1, .58, .6, .52, .46][n] || .4, r = n < 2 ? 0 : (1 - d) / 2, x = (W - S) / 2, y = (H - S) / 2; boxes('ellipse', top.map((_, i) => { const a = 2 * Math.PI * i / n - (n === 2 ? Math.PI : Math.PI / 2); return { x: x + (.5 + r * Math.cos(a) - d / 2) * S, y: y + (.5 + r * Math.sin(a) - d / 2) * S, w: d * S, h: d * S }; }), C.venn, {}, b => [b.w * .7071, b.h * .7071]); },
    matrix3() { const S = Math.min(W, H), x = (W - S) / 2, y = (H - S) / 2; put('diamond', x, y, S, S, C.pale()); boxes('roundRect', top.map((_, i) => { const u = i % 2 ? .515 : .095; return { x: x + (rev ? .61 - u : u) * S, y: y + (i > 1 ? .515 : .095) * S, w: .39 * S, h: .39 * S }; }), C.node); },
  })[s.layout]?.();
  function trees(spots, w, hh, name, geom) { const sz = size(spots.map(p => ({ paras: [{ t: p.b.n.t, lvl: 0 }], w, h: hh })), lead), count = {}, by = spots.map(p => p.b.n.asst ? 'asst' : p.b.d ? 'under' : 'top'), n = by.reduce((o, d) => (o[d] = (o[d] || 0) + 1, o), {}); spots.map((p, i) => ({ p, d: by[i] })).sort((a, b) => a.p.b.i - b.p.b.i).forEach(({ p, d }) => { count[d] = (count[d] || 0) + 1; put(name, p.x, p.y, w, hh, C.node(count[d] - 1, n[d]), words([{ t: p.b.n.t, lvl: 0 }], sz), { ...geom, ids: [p.b.n.id] }); }); }
  el.kids = out; el.ch = { x: 0, y: 0, w: W, h: H }; el.smart.own = false; return el;
}
/** Which items a drawn shape shows: noted when we drew it, else told by its words. */
function idsOf(el, i) {
  const k = el.kids[i]; if (!k) return []; if (k.ids) return k.ids;
  const said = q => (q.text?.paras || []).map(p => (p.runs || []).map(r => r.t).join('')).filter(Boolean), used = new Set(); let mine = [];
  el.kids.forEach((q, j) => { const ids = said(q).map(t => { const n = el.smart.nodes.find(n => n.t === t && !used.has(n.id)); if (n) used.add(n.id); return n?.id; }).filter(Boolean); if (j === i) mine = ids; }); return mine;
}
/** Only words changed in an arrangement we cannot or should not redo: they are put in place. */
function retype(el, was) {
  const left = el.smart.nodes.filter(n => was.get(n.id) !== n.t).map(n => ({ from: was.get(n.id) || '', to: n.t, id: n.id }));
  for (const c of left) { const k = el.kids.findIndex((q, i) => q.text && idsOf({ ...el, smart: { ...el.smart, nodes: el.smart.nodes.map(n => ({ ...n, t: was.get(n.id) })) } }, i).includes(c.id)); const p = el.kids[k]?.text.paras.find(p => (p.runs || []).map(r => r.t).join('') === c.from); if (p) p.runs = c.to ? [{ t: c.to, p: p.runs?.[0]?.p || p.end || {} }] : []; }
}
const known = s => !!info(s?.layout);
/** After a change of size: laid out again, unless only PowerPoint can. */
function fit(el, ctx) { if (known(el.smart) && !el.smart.own && el.xf && (!el.kids?.length || el.ch?.w !== el.xf.w || el.ch?.h !== el.xf.h)) layout(el, ctx); }
const sample = (id, color = 'accent1_2', style = 'simple1', list, w = 3200000, hh = 2000000) => ({ id: 0, kind: 'smart', name: 'SmartArt', xf: { x: 0, y: 0, w, h: hh }, smart: { layout: id, color, style, rev: false, own: false, nodes: list || starter(id) } });
function starter(id) { const n = info(id)?.n || 3; return id === 'orgChart1' ? [node(), node('', 1, { asst: true }), node('', 1), node('', 1), node('', 1)] : id === 'hierarchy2' ? [node(), node('', 1), node('', 1), node(), node('', 1)] : Array.from({ length: n }, () => node()); }
/** A small picture of a diagram, for galleries. */
function tile(el, ctx, w = 96) { const k = w / R.px(el.xf.w), d = R.draw(layout(el, ctx), ctx, {}); Object.assign(d.style, { transform: `scale(${k})`, transformOrigin: '0 0' }); return h('span', { class: 'smart-tile', style: { width: w + 'px', height: R.px(el.xf.h) * k + 'px' } }, d); }
window.Smart = { LAYOUTS, COLORS, STYLES, info, tree, turns, known, node, branch, layout, idsOf, retype, fit, sample, starter, tile, guid };
})();
