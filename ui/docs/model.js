// The document and the operations on it. The model is never changed in place: every edit makes a new `D` that shares what stayed
// the same, so undo is keeping the old one, and the view redraws only the blocks whose object is another one.
'use strict';
const { h, icon, menu, flyout, dialog, form, toast, invoke, clamp } = Kit;
let D = null, savedD = null;
let nextId = 1;
const uid = () => nextId++;

// ---- Formatting objects are shared: the same formatting is the same object ----
const formats = new Map();
function fmt(o) {
  const keys = Object.keys(o).filter(k => o[k] !== undefined && o[k] !== null && o[k] !== '' && !(Array.isArray(o[k]) && !o[k].length)).sort();
  const n = {}; for (const k of keys) n[k] = o[k];
  const key = JSON.stringify(n); let f = formats.get(key);
  if (!f) formats.set(key, f = Object.freeze(n));
  return f;
}
const PLAIN = fmt({});
const WHERE = ['ins', 'del', 'cm', 'link', 'w'];
const T = (s, f = PLAIN) => ({ s, f });
const len = i => i.s !== undefined ? i.s.length : 1;
const size = c => { let n = 0; for (const i of c) n += len(i); return n; };
const textOf = c => c.map(i => i.s !== undefined ? i.s : i.k === 'fld' ? i.text : i.k === 'x' && i.v ? i.text || '' : '').join('');
/** Items between two offsets. Text is cut, objects are whole. */
function slice(c, a, b = Infinity) {
  const out = []; let n = 0;
  for (const i of c) { const l = len(i), x = Math.max(a - n, 0), y = Math.min(b - n, l); if (y > x) out.push(l === y - x ? i : { ...i, s: i.s.slice(x, y) }); n += l; if (n >= b) break; }
  return out;
}
function tidy(c) {
  const out = [];
  for (const i of c) { if (i.s === '') continue; const p = out[out.length - 1]; if (p && p.s !== undefined && i.s !== undefined && p.f === i.f) out[out.length - 1] = { s: p.s + i.s, f: p.f }; else out.push(i); }
  return out;
}
const P = (c = [], pp = {}, more = {}) => ({ t: 'p', id: uid(), pp, c: typeof c === 'string' ? (c ? [T(c)] : []) : c, ...more });

/** Gives blocks from a file, the clipboard or a template their ids and shared formatting. */
function adopt(blocks) {
  return blocks.map(b => {
    if (b.t === 'p') return { ...b, id: uid(), pp: b.pp || {}, c: tidy((b.c || []).map(i => ({ ...i, f: fmt(i.f || {}) }))) };
    if (b.t === 't') return { ...b, id: uid(), tp: b.tp || {}, rows: b.rows.map(r => ({ ...r, rp: r.rp || {}, cells: r.cells.map(c => ({ ...c, cp: c.cp || {}, c: adopt(c.c) })) })) };
    return { ...b, id: uid() };
  });
}
const mapValues = (o, f) => Object.fromEntries(Object.entries(o || {}).map(([k, v]) => [k, f(v, k)]));
function adoptDoc(d) { return { ...d, body: adopt(d.body.length ? d.body : [{ t: 'p', pp: {}, c: [] }]), hf: mapValues(d.hf, adopt), fn: mapValues(d.fn, adopt), en: mapValues(d.en, adopt), box: mapValues(d.box, adopt) }; }
/** The document as the engine wants it. */
// A box that was typed in is saved as tall as its text made it, since Word would cut the rest off.
function forSaving() {
  let d = D; for (const [id, h] of View.grown) { const e = index(d).at.get(index(d).boxes.get(id)); if (e) d = setBlock(d, { ...e.p, c: e.p.c.map(i => i.box === id && (!i.raw || View.typedIn.has(id)) ? { ...i, h } : i) }); }
  return { ...d, props: { ...D.props, modified: new Date().toISOString().slice(0, 19) + 'Z' } };
}

// ---- Finding things ----
const indexes = new WeakMap();
/** {at: id -> {path, p, cell}, list: paragraphs in order}. Paragraphs hidden under a merged cell are not in the list. */
function index(d = D) {
  let x = indexes.get(d); if (x) return x;
  x = { at: new Map(), list: [], tables: new Map(), boxes: new Map() }; // boxes: text box -> the paragraph it stands in
  const walk = (blocks, path, cell) => blocks.forEach((b, i) => {
    const p = [...path, i];
    if (b.t === 'p') { const e = { id: b.id, p: b, path: p, cell, n: x.list.length }; x.at.set(b.id, e); x.list.push(e); for (const i of b.c) if (i.k === 'shp' && i.box) x.boxes.set(i.box, b.id); }
    else { x.at.set(b.id, { id: b.id, p: b, path: p, cell, n: x.list.length }); if (b.t === 't') { x.tables.set(b.id, p); b.rows.forEach((r, ri) => r.cells.forEach((c, ci) => { if (c.cp.vm !== 'more') walk(c.c, [...p, 'rows', ri, 'cells', ci, 'c'], { t: b, r: ri, c: ci, up: cell }); })); } }
  });
  walk(d.body, ['body']);
  for (const k of ['hf', 'fn', 'en']) for (const key in d[k]) walk(d[k][key], [k, key]);
  for (const key of x.boxes.keys()) if (d.box?.[key]) walk(d.box[key], ['box', key]);
  indexes.set(d, x); return x;
}
const at = id => index().at.get(id);
const para = id => at(id)?.p;
const getIn = (o, path) => path.reduce((o, k) => o?.[k], o);
function setIn(o, path, v, n = 0) { if (n === path.length) return v; const c = Array.isArray(o) ? o.slice() : { ...o }; c[path[n]] = setIn(o[path[n]], path, v, n + 1); return c; }
const root = path => path[0] === 'body' ? 'body' : path[0] + ':' + path[1];
const before = (a, b) => { const x = at(a.id)?.n ?? 0, y = at(b.id)?.n ?? 0; return x === y ? a.o <= b.o : x < y; };

// ---- History ----
const undoList = [], redoList = [];
let lastKind = '', lastTime = 0;
let sel = null;          // {a: {id, o}, b: {id, o}}; `a` is where the selection started
let pending = null;      // formatting chosen at the caret, for the next typed text
let again = null;        // what F4 does once more
let run_ = { s: '', at: '' }; // the text typed in one go
const collapsed = () => !sel || sel.a.id === sel.b.id && sel.a.o === sel.b.o;
const ends = () => before(sel.a, sel.b) ? [sel.a, sel.b] : [sel.b, sel.a];
/** Makes `d` the document. Typing and other quick repeats of one `kind` join into one step. */
function commit(d, s = sel, kind = '') {
  if (d === D) { if (s) setSel(s); return; }
  if (!mayChange(d)) { refuse(); throw new Refused(); }
  const now = Date.now(), join = kind && kind === lastKind && now - lastTime < 1200 && undoList.length;
  if (!join) { undoList.push({ d: D, sel }); if (undoList.length > 400) undoList.shift(); }
  redoList.length = 0; lastKind = kind; lastTime = now;
  D = d; View.update(); if (s) setSel(s); noteEdit(); changed();
}
const breakTyping = () => { lastKind = ''; };
function step(from, to) {
  const e = from.pop(); if (!e) return;
  to.push({ d: D, sel }); D = e.d; lastKind = ''; pending = null;
  View.update(); if (e.sel) setSel(e.sel, true); changed();
}
const undo = () => step(undoList, redoList), redo = () => step(redoList, undoList);

// ---- Changing blocks ----
/** Replaces the block with this id by others, in document `d`. */
function swap(d, id, blocks) {
  const path = index(d).at.get(id).path, i = path[path.length - 1], up = path.slice(0, -1), list = getIn(d, up).slice();
  list.splice(i, 1, ...blocks);
  return setIn(d, up, list.length ? list : [P()]);
}
const setBlock = (d, b) => setIn(d, index(d).at.get(b.id).path, b);
/** Applies fn to the paragraphs (or tables) with these ids. */
function mapBlocks(d, ids, fn) { for (const id of ids) { const e = index(d).at.get(id); if (!e) continue; const n = fn(e.p); if (n && n !== e.p) d = setIn(d, e.path, n); } return d; }
/** Paragraphs touched by the selection; whole cells when cells are selected. */
function selected() {
  const cells = View.cells(); if (cells) return cells.list.flatMap(c => index().list.filter(e => inCell(e, c)).map(e => ({ e, a: 0, b: size(e.p.c), mark: true })));
  if (!sel) return []; if (multiOn()) return multi.list.filter(r => at(r.id)).map(r => ({ e: at(r.id), a: r.a, b: r.b }));
  const [a, b] = ends(), x = index(), i = x.at.get(a.id)?.n, j = x.at.get(b.id)?.n; if (i === undefined || j === undefined) return [];
  return x.list.slice(i, j + 1).filter(e => root(e.path) === root(x.at.get(a.id).path)).map(e => ({ e, a: e.id === a.id ? a.o : 0, b: e.id === b.id ? b.o : size(e.p.c), mark: e.id !== b.id }));
}
function inCell(e, c) { for (let k = e.cell; k; k = k.up) if (k.t.id === c.t && k.r === c.r && k.c === c.c) return true; return false; }

const me = () => ({ a: settings.author, d: new Date().toISOString().slice(0, 19) + 'Z' });
const tracking = () => !!D.settings.track || limit() === 'trackedChanges';
/** Text that is not tracked, linked or commented on inherits only its looks. */
const looks = f => { const n = { ...f }; for (const k of WHERE) delete n[k]; return n; };

/** What stays of items when they are deleted: nothing, or the items marked as deleted when changes are tracked. */
function removed(c) {
  // Marks that nobody can see, such as bookmarks, stay when the text around them goes.
  const hidden = c.filter(i => i.k === 'x' && !i.v && !i.cref);
  if (!tracking()) return hidden;
  return c.filter(i => !(i.f.ins && i.f.ins.a === settings.author)).map(i => i.f.del ? i : { ...i, f: fmt({ ...i.f, del: me() }) });
}
/** Deletes between two places. Returns [document, caret]. */
function cut(d, a, b) {
  const x = index(d), ea = x.at.get(a.id), eb = x.at.get(b.id);
  if (a.id === b.id) return [setIn(d, ea.path, { ...ea.p, c: tidy([...slice(ea.p.c, 0, a.o), ...removed(slice(ea.p.c, a.o, b.o)), ...slice(ea.p.c, b.o)]) }), a];
  const up = p => p.slice(0, -1).join('/'), mid = x.list.slice(ea.n + 1, eb.n);
  if (tracking()) {
    let n = d;
    for (const e of [ea, ...mid, eb]) {
      const s = e === ea ? a.o : 0, t = e === eb ? b.o : size(e.p.c);
      let p = { ...e.p, c: tidy([...slice(e.p.c, 0, s), ...removed(slice(e.p.c, s, t)), ...slice(e.p.c, t)]) };
      if (e !== eb) p = { ...p, pp: { ...p.pp, md: me() } };
      n = setIn(n, e.path, p);
    }
    return [n, a];
  }
  if (up(ea.path) === up(eb.path)) {
    const list = getIn(d, ea.path.slice(0, -1)).slice(), i = ea.path[ea.path.length - 1], j = eb.path[eb.path.length - 1];
    // Section ends in between stay, as their page settings would be lost with them.
    const merged = { ...ea.p, c: tidy([...slice(ea.p.c, 0, a.o), ...slice(eb.p.c, b.o)]), sect: eb.p.sect };
    if (a.o === 0 && !size(ea.p.c)) Object.assign(merged, { pp: eb.p.pp, raw: eb.p.raw, m: eb.p.m });
    list.splice(i, j - i + 1, merged);
    return [setIn(d, ea.path.slice(0, -1), list), a];
  }
  // The ends are in different cells, or one is outside the table: empty what is inside, remove what lies wholly between.
  let n = setIn(d, ea.path, { ...ea.p, c: slice(ea.p.c, 0, a.o) });
  n = setIn(n, eb.path, { ...eb.p, c: slice(eb.p.c, b.o) });
  for (const e of mid) n = setIn(n, e.path, { ...e.p, c: [] });
  if (ea.path[0] === 'body') { const i = ea.path[1], j = eb.path[1]; if (j > i + 1) n = { ...n, body: [...n.body.slice(0, i + 1), ...n.body.slice(j)] }; }
  return [n, a];
}
/** The formatting new text gets at a place. */
function formatAt(p, o) {
  if (pending) return pending;
  let n = 0, prev = null;
  for (const i of p.c) { if (n >= o && prev) break; if (n >= o && !prev && i.s !== undefined) { prev = i.f; break; } if (i.s !== undefined || !prev) prev = i.f; n += len(i); if (n >= o && i.s !== undefined) break; }
  const f = { ...(prev || p.m || {}) };
  // A note's raised number and the end of a link do not carry over to what is typed after them.
  if (f.style === 'FootnoteReference' || f.style === 'EndnoteReference') return PLAIN;
  if (f.link && !linkGoesOn(p, o)) { delete f.link; if (f.style === 'Hyperlink') delete f.style; }
  delete f.del; if (!tracking()) delete f.ins;
  if (f.cm && o >= size(p.c)) delete f.cm;
  return fmt(f);
}
const linkGoesOn = (p, o) => { const a = slice(p.c, o - 1, o)[0], b = slice(p.c, o, o + 1)[0]; return a?.f.link && b?.f.link && JSON.stringify(a.f.link) === JSON.stringify(b.f.link); };

/** Puts items at a place, after removing the selection when there is one. */
function insertItems(items, kind = '') {
  let d = D, [a, b] = ends();
  if (!collapsed()) [d, a] = cut(d, a, b);
  const e = index(d).at.get(a.id);
  if (tracking()) items = items.map(i => ({ ...i, f: fmt({ ...i.f, ins: me(), del: undefined }) }));
  const p = { ...e.p, c: tidy([...slice(e.p.c, 0, a.o), ...items, ...slice(e.p.c, a.o)]) }, to = { id: a.id, o: a.o + size(items) };
  pending = null; again = () => insertItems(items);
  commit(setIn(d, e.path, p), { a: to, b: to }, kind);
}
function insertText(text, kind = 'type') {
  text = text.replace(/\r\n?/g, '\n'); const [a] = ends(); let f = formatAt(para(a.id), a.o);
  // A new word starts a new step for undo.
  if (kind === 'type' && /\s/.test(text)) breakTyping();
  insertItems([T(text, f)], collapsed() ? kind : ''); const s = kind === 'type' && run_.at === a.id + ':' + a.o ? run_.s + text : text; run_ = { s, at: sel.b.id + ':' + sel.b.o }; again = () => insertText(s, '');
}
/** Enter. */
function splitPara() {
  let d = D, [a, b] = ends(); if (!collapsed()) [d, a] = cut(d, a, b);
  const e = index(d).at.get(a.id), p = e.p, n = size(p.c), s = styleOf(p.pp.style), eff = effective(p, e);
  if (!n && eff.pp.num) { // Enter in an empty list item ends the list
    if ((eff.pp.lvl || 0) > 0) return commit(setIn(d, e.path, { ...p, pp: { ...p.pp, lvl: eff.pp.lvl - 1 } }), { a, b: a });
    const off = listOff(p); if (off.style === 'ListParagraph') delete off.style; return commit(setIn(d, e.path, { ...p, pp: off }), { a, b: a });
  }
  const f = pending || formatAt(p, a.o), f2 = fmt(looks(f));
  let pp = p.pp, raw = p.raw;
  if (a.o === n && n && s?.next && s.next !== s.id) { pp = s.next === defaultStyle() ? {} : { style: s.next }; raw = undefined; }
  const first = { ...p, id: a.o ? p.id : uid(), c: slice(p.c, 0, a.o), sect: undefined, at: a.o ? p.at : undefined }, second = { ...p, id: a.o ? uid() : p.id, pp: { ...pp, pageBreak: a.o ? undefined : pp.pageBreak }, raw, m: pp === p.pp ? f2 === PLAIN ? p.m : f2 : undefined, c: slice(p.c, a.o), at: a.o ? undefined : p.at };
  if (!second.pp.pageBreak) delete second.pp.pageBreak;
  if (!a.o && pp.pageBreak) { first.pp = { ...pp }; delete second.pp.pageBreak; }
  if (tracking()) first.pp = { ...first.pp, mi: me() };
  const to = { id: second.id, o: 0 }; pending = pp === p.pp && f2 !== PLAIN && a.o === n ? f2 : null;
  const keep = pending; commit(swap(d, p.id, [first, second]), { a: to, b: to }); pending = keep;
}

/** Puts blocks at the caret: the first joins the paragraph before it, the last the one after. */
function insertBlocks(blocks, { whole = false } = {}) { if (!blocks.length) return;
  let d = D, [a, b] = ends(); if (!collapsed()) [d, a] = cut(d, a, b);
  if (tracking()) blocks = blocks.map(b => b.t === 'p' ? { ...b, c: b.c.map(i => ({ ...i, f: fmt({ ...i.f, ins: me() }) })) } : b);
  const e = index(d).at.get(a.id), p = e.p, l = slice(p.c, 0, a.o), r = slice(p.c, a.o), n = blocks.length;
  if (!whole && n === 1 && blocks[0].t === 'p') { const to = { id: p.id, o: a.o + size(blocks[0].c) }; const q = l.length || r.length || !Object.keys(blocks[0].pp).length ? p : { ...p, pp: blocks[0].pp, raw: undefined }; return commit(setIn(d, e.path, { ...q, c: tidy([...l, ...blocks[0].c, ...r]) }), { a: to, b: to }); }
  let out = blocks.slice(), to;
  if (!whole && l.length && out[0].t === 'p') out[0] = { ...p, sect: undefined, c: tidy([...l, ...out[0].c]) }; else if (l.length) out.unshift({ ...p, sect: undefined, c: l });
  const last = out[out.length - 1];
  if (!whole && last.t === 'p' && out.length > 1) { to = { id: last.id, o: size(last.c) }; out[out.length - 1] = { ...last, c: tidy([...last.c, ...r]), sect: p.sect }; }
  else { const tail = { ...p, id: l.length ? uid() : p.id, at: l.length ? undefined : p.at, c: r }; out.push(tail); to = { id: tail.id, o: 0 }; }
  commit(swap(d, p.id, out), { a: to, b: to });
  return to;
}

// ---- Styles ----
let styleCache = { of: null };
function styleTable() {
  if (styleCache.of !== D.styles || styleCache.d !== D.defaults) styleCache = { of: D.styles, d: D.defaults, map: new Map(D.styles.map(s => [s.id, s])), full: new Map(), def: D.styles.find(s => s.type === 'p' && s.def)?.id || 'Normal' };
  return styleCache;
}
const styleOf = id => styleTable().map.get(id);
const defaultStyle = () => styleTable().def;
/** Tab stops add up; one of kind "clear" takes away the inherited one at its place. */
const addTabs = (a, b) => !a?.length ? b : !b?.length ? a : [...a.filter(t => !b.some(q => Math.abs(q.p - t.p) < .3)), ...b];
/** A style with everything it inherits. */
function fullStyle(id) {
  const t = styleTable(); let r = t.full.get(id); if (r) return r;
  const chain = []; for (let s = t.map.get(id), n = 0; s && n < 20; s = t.map.get(s.based), n++) chain.unshift(s);
  r = { pp: Object.assign({}, ...chain.map(s => s.pp)), rp: Object.assign({}, ...chain.map(s => s.rp)) }; if (r.pp.tabs) r.pp.tabs = chain.reduce((l, s) => addTabs(l, s.pp.tabs), []);
  t.full.set(id, r); return r;
}
const levelOf = (num, lvl) => D.nums[num]?.levels[lvl || 0];
/** The formatting in force for a paragraph: defaults, table, style, list and its own. */
function effective(p, e) {
  const st = fullStyle(p.pp.style && styleOf(p.pp.style) ? p.pp.style : defaultStyle()), ctx = e?.cell ? cellStyle(e.cell.t, e.cell.r, e.cell.c) : e?.ctx;
  const num = p.pp.num ?? st.pp.num, lv = num ? levelOf(num, p.pp.lvl ?? st.pp.lvl) : null, lp = {};
  if (lv) for (const k of ['left', 'first', 'right']) if (lv.pp[k] !== undefined && (p.pp.num !== undefined || st.pp[k] === undefined)) lp[k] = lv.pp[k];
  const pp = { ...D.defaults.pp, ...ctx?.pp, ...st.pp, ...lp, ...p.pp };
  if (p.pp.tabs && st.pp.tabs) pp.tabs = addTabs(st.pp.tabs, p.pp.tabs); if (num) pp.num = num; else delete pp.num;
  if (lv && pp.lvl === undefined) pp.lvl = 0;
  return { pp, rp: { ...D.defaults.rp, ...ctx?.rp, ...st.rp }, lv };
}
const runLook = (rp, f) => ({ ...rp, ...(f.style ? fullStyle(f.style).rp : null), ...f });

/** What a table style asks of one cell: {pp, rp, shd, bdr (edges), va}. */
const cellCache = new WeakMap();
function cellStyle(t, r, c) {
  let m = cellCache.get(t); if (!m || m.st !== D.styles) cellCache.set(t, m = { st: D.styles });
  const key = r * 100 + c; if (m[key]) return m[key];
  const chain = []; for (let s = styleOf(t.tp.style), n = 0; s && n < 9; s = styleOf(s.based), n++) if (s.tbl) chain.unshift({ ...s.tbl, all: { pp: s.pp, rp: s.rp, ...s.tbl.all } });
  const look = t.tp.look || { fr: 1, fc: 1, nv: 1 }, R = t.rows.length, C = t.rows[r].cells.length, parts = ['all'];
  const fr = look.fr && r === 0, lr = look.lr && r === R - 1, fc = look.fc && c === 0, lc = look.lc && c === C - 1;
  if (!look.nv && !fc && !lc) parts.push((c - (look.fc ? 1 : 0)) % 2 ? 'b2v' : 'b1v');
  if (!look.nh && !fr && !lr) parts.push((r - (look.fr ? 1 : 0)) % 2 ? 'b2h' : 'b1h');
  if (fc) parts.push('fc'); if (lc) parts.push('lc'); if (fr) parts.push('fr'); if (lr) parts.push('lr');
  const o = { pp: {}, rp: {}, cb: {}, tb: {} };
  for (const st of chain) for (const k of parts) { const s = st[k]; if (!s) continue; Object.assign(o.pp, s.pp); Object.assign(o.rp, s.rp); if (s.shd) o.shd = s.shd; if (s.va) o.va = s.va; if (s.mar) o.mar = { ...o.mar, ...s.mar }; if (k === 'all') Object.assign(o.tb, s.bdr); Object.assign(o.cb, s.cb, k !== 'all' && s.bdr); }
  Object.assign(o.tb, t.tp.bdr);
  return m[key] = o;
}

// ---- Lists ----
const BULLETS = [['•', 'Arial'], ['o', 'Courier New'], ['▪', 'Arial']];
const bulletLevels = (sign, font) => Array.from({ length: 9 }, (_, i) => { const [s, f] = i === 0 && sign ? [sign, font || 'Segoe UI Symbol'] : BULLETS[i % 3]; return { fmt: 'bullet', text: s, start: 1, pp: { left: 36 * (i + 1), first: -18 }, rp: { font: f } }; });
const numberLevels = (kinds = ['decimal', 'lowerLetter', 'lowerRoman'], tail = '.') => Array.from({ length: 9 }, (_, i) => ({ fmt: kinds[i % kinds.length], text: tail === '()' ? `(%${i + 1})` : `%${i + 1}${tail}`, start: 1, pp: { left: 36 * (i + 1), first: -18 }, rp: {} }));
const legalLevels = () => Array.from({ length: 9 }, (_, i) => ({ fmt: 'decimal', text: Array.from({ length: i + 1 }, (_, k) => `%${k + 1}`).join('.') + (i ? '' : '.'), start: 1, pp: { left: 18 + 21.6 * i + (i ? 7.2 : 0), first: -(18 + 3.6 * i) }, rp: {} }));
function addList(d, levels) { const id = String(Math.max(0, ...Object.keys(d.nums).map(Number)) + 1); return [{ ...d, nums: { ...d.nums, [id]: { levels, over: {} } } }, +id]; }
/** Paragraph properties without a list. A list that comes from the style is switched off with number 0. */
function listOff(p) { const { num, lvl, left, first, ...pp } = p.pp; if (fullStyle(p.pp.style || defaultStyle()).pp.num) pp.num = 0; return pp; }
const ROMAN = [[1000, 'm'], [900, 'cm'], [500, 'd'], [400, 'cd'], [100, 'c'], [90, 'xc'], [50, 'l'], [40, 'xl'], [10, 'x'], [9, 'ix'], [5, 'v'], [4, 'iv'], [1, 'i']];
function numeral(n, kind) {
  const letters = () => n > 0 ? String.fromCharCode(97 + (n - 1) % 26).repeat(Math.floor((n - 1) / 26) + 1) : '0', roman = () => { let s = '', v = n; for (const [k, t] of ROMAN) while (v >= k) { s += t; v -= k; } return s; };
  switch (kind) { case 'lowerLetter': return letters(); case 'upperLetter': return letters().toUpperCase(); case 'lowerRoman': return roman(); case 'upperRoman': return roman().toUpperCase(); case 'decimalZero': return String(n).padStart(2, '0'); case 'none': return ''; case 'ordinal': return n + (['th', 'st', 'nd', 'rd'][n % 100 > 10 && n % 100 < 14 ? 0 : n % 10] || 'th'); default: return String(n); }
}
/** The label of every numbered paragraph: id -> {text, lv}. */
function labels() {
  const out = new Map(); if (!Object.keys(D.nums).length) return out;
  const counts = {}, begun = new Set(), num = {}; for (const id in D.nums) num[id] = D.nums[id].abs !== undefined ? 'a' + D.nums[id].abs : 'n' + id;
  for (const e of index().list) {
    if (e.path[0] !== 'body') continue;
    const own = e.p.pp.num, st = own === undefined ? fullStyle(e.p.pp.style || defaultStyle()).pp : null, id = own ?? st.num; if (!id || !D.nums[id] || e.p.pp.md) continue;
    const l = e.p.pp.lvl ?? st?.lvl ?? (own !== undefined ? fullStyle(e.p.pp.style || defaultStyle()).pp.lvl : 0) ?? 0, lv = levelOf(id, l); if (!lv) continue;
    const key = num[id], c = counts[key] ||= [];
    if (!begun.has(id)) { begun.add(id); for (const k in D.nums[id].over) c[k] = D.nums[id].over[k] - 1; }
    c[l] = (c[l] ?? lv.start - 1) + 1;
    for (let k = l + 1; k < 9; k++) { const r = D.nums[id].levels[k]?.restart; if (r !== 0) c[k] = undefined; }
    for (let k = 0; k < l; k++) c[k] ??= levelOf(id, k)?.start ?? 1;
    const text = lv.fmt === 'bullet' ? bulletSign(lv) : lv.text.replace(/%(\d)/g, (_, k) => numeral(c[k - 1] ?? 1, lv.lgl ? 'decimal' : levelOf(id, k - 1)?.fmt));
    out.set(e.id, { text, lv });
  }
  return out;
}
// Word keeps bullets as characters of the Symbol and Wingdings fonts; these are the same shapes in Unicode.
const SIGNS = { '\uf0b7': '•', '\uf0a7': '▪', '\uf0d8': '➢', '\uf0fc': '✓', '\uf076': '❖', '\uf0a8': '◻', '\uf06f': '❑', '\uf0e0': '→', '\uf0be': '—' };
const bulletSign = lv => SIGNS[lv.text] || lv.text;

// ---- Sections ----
/** The columns of a section, in points: where each starts and how wide it is. */
const colsOf = s => { const n = Math.max(1, s.cols || 1); if (s.cw?.length === n && n > 1) { let x = 0; return s.cw.map(([w, g]) => { const c = { x, w }; x += w + g; return c; }); } const w = (s.w - s.ml - s.mr - (s.gut || 0) - s.gap * (n - 1)) / n; return Array.from({ length: n }, (_, k) => ({ x: k * (w + s.gap), w })); };
const PAGE = { w: 595.3, h: 841.9, mt: 72, mb: 72, ml: 72, mr: 72, hd: 35.4, fd: 35.4, cols: 1, gap: 35.4 };
/** [{s: settings, from, to (index after the last block), hdr, ftr (with what is inherited), id of the ending paragraph}] */
function sections(d = D) {
  const out = []; let from = 0, hdr = {}, ftr = {};
  const add = (s, to, id) => { hdr = { ...hdr, ...s.hdr }; ftr = { ...ftr, ...s.ftr }; out.push({ s: { ...PAGE, ...s }, own: s, from, to, id, hdr, ftr }); from = to; };
  d.body.forEach((b, i) => { if (b.sect) add(b.sect, i + 1, b.id); });
  add(d.sect, d.body.length, null);
  return out;
}
function setSection(d, sec, patch) { const s = { ...sec.own, ...patch }; for (const k in s) if (s[k] === undefined) delete s[k]; return sec.id ? setBlock(d, { ...index(d).at.get(sec.id).p, sect: s }) : { ...d, sect: s }; }

// ---- Tables ----
/** Every cell with its place on the grid: {r, c, col, span, down (rows it covers)}. */
function cellMap(t) {
  const out = [], open = {};
  t.rows.forEach((row, r) => { let col = row.rp.gb || 0; row.cells.forEach((x, c) => { const span = x.cp.span || 1, m = { r, c, col, span, down: 1, x }; if (x.cp.vm === 'more' && open[col]) { open[col].down++; m.under = open[col]; } else open[col] = x.cp.vm === 'start' ? m : null; out.push(m); col += span; }); });
  return out;
}
const newCell = (from, w) => ({ cp: { w: w ? { pt: w } : from?.cp.w, shd: from?.cp.shd, va: from?.cp.va, bdr: from?.cp.bdr, mar: from?.cp.mar }, c: [P([], from?.c[0]?.t === 'p' ? pick(from.c[0].pp, ['align', 'style', 'before', 'after', 'line', 'rule']) : {}, { m: from?.c[0]?.t === 'p' ? from.c[0].c[0]?.f && fmt(looks(from.c[0].c[0].f)) : undefined })] });
const pick = (o, keys) => Object.fromEntries(keys.filter(k => o?.[k] !== undefined).map(k => [k, o[k]]));
const gridWidth = (t, col, span) => t.grid.slice(col, col + span).reduce((a, b) => a + b, 0);
const Table = {
  make(rows, cols, width, style = 'TableGrid') { const w = width / cols; return { t: 't', id: uid(), tp: { style, w: { pt: width }, look: { fr: true, lr: false, fc: true, lc: false, nh: false, nv: true } }, grid: Array(cols).fill(w), rows: Array.from({ length: rows }, () => ({ rp: {}, cells: Array.from({ length: cols }, () => newCell(null, w)) })) }; },
  insertRow(t, r, below) {
    const from = t.rows[r], to = below ? r + 1 : r, next = t.rows[to];
    const cells = from.cells.map(x => { const n = newCell(x); if (x.cp.span) n.cp.span = x.cp.span; return n; });
    // A cell merged across the new row grows with it.
    if (next) cellMap(t).filter(m => m.r === to && m.under).forEach(m => { const mine = cellMap({ ...t, rows: [from] }).find(q => q.col === m.col); if (mine) cells[mine.c].cp.vm = 'more'; });
    const { head, ins, del, ...rp } = from.rp;
    return { ...t, rows: [...t.rows.slice(0, to), { rp, cells }, ...t.rows.slice(to)] };
  },
  deleteRows(t, a, b) {
    const map = cellMap(t), rows = t.rows.map(r => ({ ...r, cells: r.cells.slice() }));
    for (const m of map) if (m.r >= a && m.r <= b && m.down > 1 && m.r + m.down - 1 > b) { const heir = map.find(q => q.under === m && q.r === b + 1); if (heir) rows[heir.r].cells[heir.c] = { ...heir.x, cp: { ...heir.x.cp, vm: 'start' }, c: m.x.c }; }
    return { ...t, rows: rows.filter((_, r) => r < a || r > b) };
  },
  insertCol(t, col, after) {
    const to = after ? col + 1 : col, w = t.grid[col], total = t.grid.reduce((a, b) => a + b, 0), k = total / (total + w), map = cellMap(t);
    const grid = [...t.grid.slice(0, to), w, ...t.grid.slice(to)].map(v => v * k);
    const rows = t.rows.map((row, r) => { const cells = [], mine = map.filter(m => m.r === r); let done = false;
      for (const m of mine) { if (!done && m.col >= to) { cells.push(newCell(m.x)); done = true; } if (m.col < to && m.col + m.span > to) { cells.push({ ...m.x, cp: { ...m.x.cp, span: m.span + 1 } }); done = true; } else cells.push(m.x); }
      if (!done) cells.push(newCell(mine[mine.length - 1]?.x)); return { ...row, cells }; });
    return Table.widths({ ...t, grid, rows });
  },
  deleteCols(t, a, b) {
    const map = cellMap(t), n = b - a + 1;
    const rows = t.rows.map((row, r) => ({ ...row, cells: map.filter(m => m.r === r).flatMap(m => { const in_ = Math.max(0, Math.min(b + 1, m.col + m.span) - Math.max(a, m.col)); if (in_ === m.span) return []; return [in_ ? { ...m.x, cp: { ...m.x.cp, span: m.span - in_ } } : m.x]; }) })).filter(r => r.cells.length);
    return Table.widths({ ...t, grid: t.grid.filter((_, i) => i < a || i > b), rows });
  },
  /** Writes the grid's widths into the cells. */
  widths(t) { const map = cellMap(t), sum = t.grid.reduce((a, b) => a + b, 0); return { ...t, tp: { ...t.tp, w: t.tp.w?.pct ? t.tp.w : { pt: sum } }, rows: t.rows.map((row, r) => ({ ...row, cells: map.filter(m => m.r === r).map(m => ({ ...m.x, cp: { ...m.x.cp, w: { pt: gridWidth(t, m.col, m.span) } } })) })) }; },
  /** Merges the cells of a rectangle of the grid. */
  merge(t, { r0, r1, c0, c1 }) {
    const map = cellMap(t), hit = map.filter(m => m.r >= r0 && m.r <= r1 && m.col >= c0 && m.col <= c1); if (hit.length < 2) return t;
    let text = hit.filter(m => !m.under).flatMap(m => m.x.c).filter(b => b.t !== 'p' || b.c.length); if (!text.length || text[text.length - 1].t !== 'p') text.push(P());
    const rows = t.rows.map((row, r) => { if (r < r0 || r > r1) return row; const mine = map.filter(m => m.r === r), first = mine.find(m => m.col >= c0 && m.col <= c1);
      return { ...row, cells: mine.flatMap(m => { if (m.col < c0 || m.col > c1) return [m.x]; if (m !== first) return []; const cp = { ...m.x.cp, span: c1 - c0 + 1 > 1 ? c1 - c0 + 1 : undefined, vm: r1 > r0 ? r === r0 ? 'start' : 'more' : undefined }; return [{ ...m.x, cp, c: r === r0 ? text : [P()] }]; }) }; });
    return Table.widths({ ...t, rows });
  },
  split(t, r, c, cols, rows) {
    let map = cellMap(t), m = map.find(m => m.r === r && m.c === c); const made = m.down > 1 ? 1 : rows;
    if (m.down > 1 && rows > 1) { // undo a merge downwards
      const list = map.filter(q => q === m || q.under === m); t = { ...t, rows: t.rows.map((row, ri) => ({ ...row, cells: row.cells.map((x, ci) => list.some(q => q.r === ri && q.c === ci) ? { ...x, cp: { ...x.cp, vm: undefined } } : x) })) }; rows = 1;
    }
    for (; rows > 1; rows--) { // a new row in which every other cell grows
      const row = t.rows[r], fresh = { rp: {}, cells: row.cells.map((x, ci) => ci === c ? { ...newCell(x), cp: { ...x.cp } } : { ...newCell(x), cp: { ...x.cp, vm: 'more' } }) };
      t = { ...t, rows: [...t.rows.slice(0, r), { ...row, cells: row.cells.map((x, ci) => ci === c || x.cp.vm ? x : { ...x, cp: { ...x.cp, vm: 'start' } }) }, fresh, ...t.rows.slice(r + 1)] };
    }
    if (cols > 1) for (let ri = r; ri < r + made; ri++) {
      const { span, col } = cellMap(t).find(q => q.r === ri && q.c === c);
      if (span >= cols) { const each = Math.floor(span / cols); t = { ...t, rows: t.rows.map((row, i) => i !== ri ? row : { ...row, cells: row.cells.flatMap((x, ci) => ci !== c ? [x] : Array.from({ length: cols }, (_, k) => { const s = k === cols - 1 ? span - each * (cols - 1) : each; return k ? { ...newCell(x), cp: { ...newCell(x).cp, span: s > 1 ? s : undefined } } : { ...x, cp: { ...x.cp, span: s > 1 ? s : undefined } }; })) }) }; }
      else { // cut the grid column and let the other rows span the pieces
        const add = cols - span, grid = [...t.grid.slice(0, col), ...Array(cols).fill(gridWidth(t, col, span) / cols), ...t.grid.slice(col + span)], now = cellMap(t);
        t = { ...t, grid, rows: t.rows.map((row, i) => ({ ...row, cells: now.filter(q => q.r === i).flatMap(q => { if (i === ri && q.c === c) return Array.from({ length: cols }, (_, k) => k ? newCell(q.x) : { ...q.x, cp: { ...q.x.cp, span: undefined } }); if (q.col <= col && q.col + q.span > col) return [{ ...q.x, cp: { ...q.x.cp, span: q.span + add } }]; return [q.x]; }) })) };
      }
    }
    return Table.widths(t);
  },
};
