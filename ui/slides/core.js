// The open presentation, its history and the geometry of objects inside groups.
// Slides are never changed in place: an edit copies the page it touches, so undo keeps the old one and drawings can tell what changed.
(() => {
const { clamp } = Kit, R = Render;
const clone = v => Array.isArray(v) ? v.map(clone) : v && typeof v === 'object' ? Object.fromEntries(Object.entries(v).map(([k, x]) => [k, clone(x)])) : v;
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
const App = window.App = { deck: null, cur: 0, sel: new Set(), picked: new Set(), view: 'normal', name: 'Untitled', path: null, past: [], future: [], saved: null, master: null, clone, same, onchange: () => {}, text: null };

App.page = (deck = App.deck) => { if (!deck) return; if (App.view === 'master') { for (const m of deck.masters) { if (m.id === App.master) return m; const l = m.layouts.find(l => l.id === App.master); if (l) return l; } return deck.masters[0]; } return deck.slides[App.cur]; };
App.ctx = (p = App.page()) => R.context(App.deck, p || App.deck.masters[0]);
App.dirty = () => App.deck !== App.saved;
const spot = () => ({ deck: App.deck, cur: App.cur, sel: [...App.sel], picked: [...App.picked], view: App.view, master: App.master, text: window.TextEdit?.mark() });
let lastKey = null, lastTime = 0;
/** Records the present and moves to `next`. Edits with the same key in quick succession undo as one. */
App.commit = (next, key) => {
  const now = performance.now();
  if (!(key && key === lastKey && now - lastTime < 1500)) App.past.push(spot());
  if (App.past.length > 200) App.past.shift();
  lastKey = key || null; lastTime = now; App.future = []; App.deck = next; App.onchange();
};
/** Slides inherit from the levels of a master's placeholder, not from its sample text, so formatting the sample moves into the levels. */
function lift(was, now) {
  const at = (e, n) => (e?.text?.paras || []).filter(p => (p.p?.lvl || 0) === n), eq = (a, b) => JSON.stringify(a) === JSON.stringify(b);
  for (const e of now.els) if (e.ph && e.text?.paras) { const old = was.els.find(o => o.id === e.id); if (!old || eq(old.text, e.text)) continue;
    for (let n = 0; n < 9; n++) { const ps = at(e, n), rs = ps.flatMap(p => p.runs || []), before = at(old, n), had = before.flatMap(p => p.runs || []); if (!ps.length) continue;
      const move = (from, prev, put) => { for (const k of Object.keys(from[0] || {})) if (k !== 'raw' && k !== 'lvl' && k !== 'link' && from.every(o => eq(o?.[k], from[0][k])) && !(prev.length && prev.every(o => eq(o?.[k], from[0][k])))) { put()[k] = clone(from[0][k]); for (const o of from.slice().reverse()) delete o[k]; } };
      const level = () => { const l = e.text.lst ||= []; while (l.length <= n) l.push({}); return l[n]; };
      move(ps.map(p => p.p || {}), before.map(p => p.p || {}), level); move(rs.map(r => r.p || {}), had.map(r => r.p || {}), () => level().def ||= {}); } }
}
/** Changes the page in view. fn gets a copy to change and the new deck. Return false to drop the edit. */
App.edit = (fn, { key, page = App.page() } = {}) => {
  const d = { ...App.deck }, p = clone(page);
  if (d.slides.includes(page)) d.slides = d.slides.map(s => s === page ? p : s);
  else d.masters = d.masters.map(m => m === page ? p : m.layouts.includes(page) ? { ...m, layouts: m.layouts.map(l => l === page ? p : l) } : m);
  if (fn(p, d) === false) return; if (App.view === 'master') lift(page, p);
  App.commit(d, key);
};
/** Changes several slides at once. */
App.editSlides = (list, fn, key) => { const d = { ...App.deck, slides: App.deck.slides.map((s, i) => { if (!list.includes(s)) return s; const c = clone(s); fn(c, i); return c; }) }; App.commit(d, key); };
const go = s => { window.TextEdit?.stop(true); App.deck = s.deck; App.view = s.view; App.master = s.master; App.cur = clamp(s.cur, 0, Math.max(0, s.deck.slides.length - 1)); App.sel = new Set(s.sel); App.picked = new Set(s.picked); lastKey = null; App.onchange(); if (s.text) window.TextEdit.restore(s.text); };
App.undo = () => { const s = App.past.pop(); if (s) { App.future.push(spot()); go(s); } };
App.redo = () => { const s = App.future.pop(); if (s) { App.past.push(spot()); go(s); } };
App.breakUndo = () => { lastKey = null; };

App.walk = function* (els, parents = []) { for (const e of els) { yield [e, parents]; if (e.kids && e.kind === 'group') yield* App.walk(e.kids, [...parents, e]); } };
App.find = (page, id) => { for (const [el, parents] of App.walk(page.els)) if (el.id === id) return { el, parents }; return null; };
App.newId = page => { let n = 1; for (const [e] of App.walk(page.els)) n = Math.max(n, e.id); return n + 1; };
App.selected = (page = App.page()) => page ? [...App.sel].map(id => App.find(page, id)?.el).filter(Boolean) : [];
/** Selected objects with the contents of groups, for formatting. */
App.leaves = (page = App.page()) => { const out = []; for (const e of App.selected(page)) if (e.kind === 'group') { for (const [k] of App.walk(e.kids)) if (k.kind !== 'group') out.push(k); } else out.push(e); return out; };

/** Where an object is on the slide, seen through the groups around it. */
App.abs = (el, parents, ctx) => {
  let x = { ...R.place(el, ctx) };
  for (const g of [...parents].reverse()) { const c = g.ch || g.xf, kx = c.w ? g.xf.w / c.w : 1, ky = c.h ? g.xf.h / c.h : 1; x = { ...x, x: g.xf.x + (x.x - c.x) * kx, y: g.xf.y + (x.y - c.y) * ky, w: x.w * kx, h: x.h * ky }; }
  return x;
};
/** Puts an object at a place on the slide; groups around it grow or shrink to hold it. */
App.setAbs = (el, parents, xf) => {
  let x = { ...xf };
  for (const g of parents) { const c = g.ch || g.xf, kx = c.w ? g.xf.w / c.w : 1, ky = c.h ? g.xf.h / c.h : 1; x = { ...x, x: c.x + (x.x - g.xf.x) / (kx || 1), y: c.y + (x.y - g.xf.y) / (ky || 1), w: x.w / (kx || 1), h: x.h / (ky || 1) }; }
  for (const k of ['x', 'y', 'w', 'h', 'rot']) if (x[k] !== undefined) x[k] = Math.round(x[k]);
  x.rot = ((x.rot || 0) % 216e5 + 216e5) % 216e5; if (!x.rot) delete x.rot;
  for (const k of ['fh', 'fv']) if (!x[k]) delete x[k];
  el.xf = x;
  for (const g of [...parents].reverse()) App.regroup(g);
};
App.regroup = g => {
  if (!g.kids?.length) return;
  const b = App.bounds(g.kids.map(k => k.xf).filter(Boolean)), c = g.ch || g.xf, kx = c.w ? g.xf.w / c.w : 1, ky = c.h ? g.xf.h / c.h : 1;
  g.xf = { ...g.xf, x: Math.round(g.xf.x + (b.x - c.x) * kx), y: Math.round(g.xf.y + (b.y - c.y) * ky), w: Math.round(b.w * kx), h: Math.round(b.h * ky) }; g.ch = b;
};
/** The upright box around a turned one. */
App.outer = x => { const a = (x.rot || 0) / 6e4 * Math.PI / 180, c = Math.abs(Math.cos(a)), s = Math.abs(Math.sin(a)), w = x.w * c + x.h * s, h = x.w * s + x.h * c; return { x: x.x + (x.w - w) / 2, y: x.y + (x.h - h) / 2, w, h }; };
App.bounds = list => { const b = list.map(App.outer), x = Math.min(...b.map(q => q.x)), y = Math.min(...b.map(q => q.y)); return { x: Math.round(x), y: Math.round(y), w: Math.round(Math.max(...b.map(q => q.x + q.w)) - x), h: Math.round(Math.max(...b.map(q => q.y + q.h)) - y) }; };

/** Points where connectors attach, in PowerPoint's order for each shape. */
App.sites = (el, xf) => {
  const n = el.geom?.name, p = n === 'ellipse' || n === 'flowChartConnector' ? [[.5, 0], [.146, .146], [0, .5], [.146, .854], [.5, 1], [.854, .854], [1, .5], [.854, .146]] : n === 'triangle' ? [[.5, 0], [.25, .5], [0, 1], [.5, 1], [1, 1], [.75, .5]] : [[.5, 0], [0, .5], [.5, 1], [1, .5]];
  const a = (xf.rot || 0) / 6e4 * Math.PI / 180, cx = xf.x + xf.w / 2, cy = xf.y + xf.h / 2;
  return p.map(([u, v]) => { const x = (u - .5) * xf.w * (xf.fh ? -1 : 1), y = (v - .5) * xf.h * (xf.fv ? -1 : 1); return { x: cx + x * Math.cos(a) - y * Math.sin(a), y: cy + x * Math.sin(a) + y * Math.cos(a) }; });
};
App.lineEnds = xf => { const a = { x: xf.fh ? xf.x + xf.w : xf.x, y: xf.fv ? xf.y + xf.h : xf.y }, b = { x: xf.fh ? xf.x : xf.x + xf.w, y: xf.fv ? xf.y : xf.y + xf.h }; if (!xf.rot) return [a, b]; const t = xf.rot / 6e4 * Math.PI / 180, cx = xf.x + xf.w / 2, cy = xf.y + xf.h / 2, q = p => ({ x: cx + (p.x - cx) * Math.cos(t) - (p.y - cy) * Math.sin(t), y: cy + (p.x - cx) * Math.sin(t) + (p.y - cy) * Math.cos(t) }); return [q(a), q(b)]; };
App.lineXf = (a, b) => ({ x: Math.round(Math.min(a.x, b.x)), y: Math.round(Math.min(a.y, b.y)), w: Math.round(Math.abs(b.x - a.x)), h: Math.round(Math.abs(b.y - a.y)), ...(b.x < a.x && { fh: true }), ...(b.y < a.y && { fv: true }) });
/** Connectors follow the shapes they are attached to. */
App.reconnect = (page, moved) => {
  const ctx = App.ctx(page);
  for (const [c, parents] of App.walk(page.els)) if (c.kind === 'cxn' && (c.st?.length || c.en?.length)) {
    if (moved && !moved.has(c.st?.[0]) && !moved.has(c.en?.[0])) continue;
    const ends = App.lineEnds(App.abs(c, parents, ctx));
    [c.st, c.en].forEach((s, i) => { const f = s?.length && App.find(page, s[0]); const p = f && App.sites(f.el, App.abs(f.el, f.parents, ctx))[s[1]]; if (p) ends[i] = p; });
    App.setAbs(c, parents, App.lineXf(...ends));
  }
};
/** Copies of objects with new numbers; connectors and animations between them stay connected. */
App.copies = (els, page, dx = 0, dy = 0) => {
  let n = App.newId(page); const map = new Map(), out = clone(els);
  for (const [e] of App.walk(out)) { map.set(e.id, n); e.id = n++; }
  for (const [e] of App.walk(out)) for (const k of ['st', 'en']) if (e[k]?.length) { if (map.has(e[k][0])) e[k][0] = map.get(e[k][0]); else delete e[k]; }
  for (const e of out) if (e.xf) { e.xf.x += dx; e.xf.y += dy; }
  return { els: out, map };
};
/** The model as text for saving, without what only the window uses. */
App.json = () => JSON.stringify(App.deck, (k, v) => k === 'spec' ? undefined : v);
})();
