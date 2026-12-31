// The eyedropper, glow, soft edges and reflection, recoloured pictures, crop shapes, and more for tables.
(() => {
const { h, toast, form } = Kit, R = Render, C = App.commands, { px, EMU } = R, { clone } = App, PT = 12700;
Kit.addIcons({ charSpace: 'M4 9l2-6 2 6M4.700 7h2.600M9 3l1.800 6L12.500 3M2 12.500h12M4 10.800l-2 1.700 2 1.700M12 10.800l2 1.700-2 1.700', dropper: 'M9.500 4l2.500 2.500M8.500 5l2.500 2.500-6 6H2.500V11zM10 3.500l1-1a1.700 1.700 0 0 1 2.500 2.500l-1 1z', points: 'M3 12C4 5 8 4 13 4M2 11h2v2H2zM12 3h2v2h-2zM5.500 5.500h2v2h-2z', union: 'M2 2h8v4h4v8H6v-4H2z', combine: 'M2 2h8v8H2zM6 6h8v8H6zM6 8l2-2M6 10l4-4M8 10l2-2', fragment: 'M2 2h7v3H5v4H2zM7 7h2v2H7zM11 7h3v7H7v-3h4z', intersect: 'M2 2h8v8H2zM6 6h8v8H6zM6 7h4M6 8h4M6 9h4', subtract: 'M2 2h8v4H6v4H2zM6 6h8v8H6z', textDir: 'M3 3v10M3 13l-1.500-2M3 13l1.500-2M7 4h7M7 8h7M7 12h4' });
const each = (fn, key) => { if (App.sel.size) App.edit(p => { for (const e of App.leaves(p)) if (e.kind !== 'smart') fn(e, p); }, { key }); }, first = () => App.leaves()[0], put = (e, k, v) => { if (v === null || v === undefined) delete e[k]; else e[k] = clone(v); };

// ---- Eyedropper ----
/** Lets the user take a colour from the slide. use gets it as "#rrggbb", and the pointer event. */
async function dropper(use) {
  App.dropping?.(); const c = await R.toCanvas(App.deck, App.page(), Math.min(2400, Math.round(px(App.deck.w) * 1.5))).catch(e => { toast(String(e.message || e), { error: true }); }); if (!c) return;
  const g = c.getContext('2d', { willReadFrequently: true }), tip = h('div', { class: 'dropper', hidden: true }, h('i'), h('span')), view = Stage.el;
  const read = e => { const b = document.querySelector('#sheet').getBoundingClientRect(), x = Math.floor((e.clientX - b.left) / b.width * c.width), y = Math.floor((e.clientY - b.top) / b.height * c.height); if (x < 0 || y < 0 || x >= c.width || y >= c.height || !view.contains(e.target)) return null; const q = g.getImageData(x, y, 1, 1).data; return R.hex([q[0], q[1], q[2]]); };
  const move = e => { const hex = read(e); tip.hidden = !hex; if (!hex) return; tip.firstChild.style.background = hex; tip.lastChild.textContent = hex.toUpperCase(); Object.assign(tip.style, { left: e.clientX + 16 + 'px', top: e.clientY - 44 + 'px' }); };
  const down = e => { const hex = read(e); off(); if (!hex) return; e.preventDefault(); e.stopPropagation(); use(hex, e); }, key = e => { if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); off(); } };
  const off = App.dropping = () => { removeEventListener('pointermove', move, true); removeEventListener('pointerdown', down, true); removeEventListener('keydown', key, true); tip.remove(); document.body.classList.remove('dropping'); App.dropping = null; };
  addEventListener('pointermove', move, true); addEventListener('pointerdown', down, true); addEventListener('keydown', key, true); document.body.append(tip); document.body.classList.add('dropping');
}
C.eyedropper = where => dropper(hex => App.run(where, hex));

// ---- Effects of shapes and pictures ----
const run = (id, v) => () => App.run(id, v);
C.glow = g => each(e => put(e, 'glow', g)); C.softEdge = r => each(e => put(e, 'soft', r ? r * PT : null)); C.reflect = r => each(e => put(e, 'reflect', r));
const NAMES = ['accent1', 'accent2', 'accent3', 'accent4', 'accent5', 'accent6'], REFLECT = [['Tight', 52000, 35000], ['Half', 50000, 55000], ['Full', 50000, 90000]];
App.lookMenus = shadows => { const e = first(); return [
  { label: 'Shadow', items: shadows },
  { label: 'Reflection', items: [{ label: 'No reflection', checked: !e?.reflect, run: run('reflect', null) }, ...[0, 4].flatMap(d => REFLECT.map(([n, a, end]) => ({ label: `${n}, ${d ? 'a little apart' : 'touching'}`, checked: e?.reflect?.end === end && (e.reflect.dist || 0) === d * PT, run: run('reflect', { a, end, dist: d * PT, blur: 6350 }) })))] },
  { label: 'Glow', items: [{ label: 'No glow', checked: !e?.glow, run: run('glow', null) }, ...[5, 11, 18].flatMap(r => ['-', ...NAMES.map((c, i) => ({ label: `Accent ${i + 1}, ${r} pt`, checked: e?.glow?.r === r * PT && e.glow.c.c === c, run: run('glow', { r: r * PT, c: { c, m: [['satMod', 175000], ['alpha', 40000]] } }) }))])] },
  { label: 'Soft edges', items: [0, 1, 2.5, 5, 10, 25, 50].map(r => ({ label: r ? `${r} pt` : 'No soft edges', checked: (e?.soft || 0) === r * PT, run: run('softEdge', r) })) }]; };

// ---- Pictures ----
const pics = fn => each(e => { if (e.kind === 'pic') fn(e); }), tint = (c, dark) => dark ? [{ c, m: [['shade', 45000], ['satMod', 135000]] }, { c: '#ffffff' }] : [{ c: '#000000' }, { c, m: [['tint', 45000], ['satMod', 400000]] }];
C.recolour = duo => pics(e => { delete e.pic.gray; put(e.pic, 'duo', duo); });
App.recolourMenu = () => { const now = JSON.stringify(first()?.pic?.duo || []), it = (label, d) => ({ label, checked: JSON.stringify(d || []) === now, run: run('recolour', d) }); return [it('No recolour', null), it('Sepia', [{ c: '#000000' }, { c: '#d9c3a5', m: [['tint', 50000], ['satMod', 180000]] }]), '-', { header: 'Dark' }, ...NAMES.map((c, i) => it(`Accent ${i + 1}, dark`, tint(c, true))), { header: 'Light' }, ...NAMES.map((c, i) => it(`Accent ${i + 1}, light`, tint(c)))]; };
/** The colour of the picture itself where the pointer is, before any changes to its look. */
async function pixel(t, e) {
  const p = Stage.spot(e), a = -(t.xf.rot || 0) / 6e4 * Math.PI / 180, dx = p.x - t.xf.x - t.xf.w / 2, dy = p.y - t.xf.y - t.xf.h / 2, [l, u, r, b] = (t.el.pic.crop?.length ? t.el.pic.crop : [0, 0, 0, 0]).map(v => v / 1e5); let x = (dx * Math.cos(a) - dy * Math.sin(a)) / t.xf.w, y = (dx * Math.sin(a) + dy * Math.cos(a)) / t.xf.h; if (t.xf.fh) x = -x; if (t.xf.fv) y = -y; if (Math.abs(x) > .5 || Math.abs(y) > .5) return null;
  const im = await createImageBitmap(await R.mediaBlob(t.el.pic.media)), c = new OffscreenCanvas(1, 1), g = c.getContext('2d'); g.drawImage(im, -Math.floor(im.width * (l + (x + .5) * (1 - l - r))), -Math.floor(im.height * (u + (y + .5) * (1 - u - b)))); const q = g.getImageData(0, 0, 1, 1).data; return q[3] ? R.hex([q[0], q[1], q[2]]) : null;
}
C.clearColour = v => { const t = Stage.targets()[0]; if (t?.el.kind !== 'pic') return; if (v === null) return pics(e => { delete e.pic.clear; }); toast('Click the colour in the picture that should become transparent'); dropper(async (_, e) => { const hex = await pixel(t, e).catch(() => null); if (!hex) return toast('Click inside the picture'); App.edit(p => { App.find(p, t.el.id).el.pic.clear = { c: hex }; }); }); };
/** Crops from the middle to a shape of w to h, or fills or fits the frame that is there. */
C.cropTo = async v => {
  const t = Stage.targets()[0]; if (t?.el.kind !== 'pic') return; let size; try { const im = await createImageBitmap(await R.mediaBlob(t.el.pic.media)); size = [im.width, im.height]; } catch { const [l, u, r, b] = (t.el.pic.crop?.length ? t.el.pic.crop : [0, 0, 0, 0]).map(k => k / 1e5); size = [t.xf.w / (1 - l - r), t.xf.h / (1 - u - b)]; }
  App.edit(p => { const f = App.find(p, t.el.id), k = size[0] / size[1]; let x = { ...t.xf }; if (Array.isArray(v)) { const a = v[0] / v[1], cx = x.x + x.w / 2, cy = x.y + x.h / 2; if (x.w / x.h > a) x.w = x.h * a; else x.h = x.w / a; x.x = cx - x.w / 2; x.y = cy - x.h / 2; }
    const a = x.w / x.h, over = v === 'fit' ? k > a : k < a, q = over ? (1 - k / a) / 2 : (1 - a / k) / 2; f.el.pic.crop = (over ? [0, q, 0, q] : [q, 0, q, 0]).map(n => Math.round(n * 1e5)); if (f.el.pic.crop.every(n => !n)) f.el.pic.crop = []; App.setAbs(f.el, f.parents, x); App.reconnect(p, new Set([t.el.id])); });
};
App.cropMenu = () => [{ label: 'Crop', icon: 'crop', run: run('crop') }, { label: 'Aspect ratio', items: [[1, 1], [2, 3], [3, 4], [4, 5], [3, 2], [4, 3], [5, 4], [16, 9], [16, 10]].map(r => ({ label: r.join(':'), run: run('cropTo', r) })) }, '-', { label: 'Fill the frame', run: run('cropTo', 'fill') }, { label: 'Fit in the frame', run: run('cropTo', 'fit') }];

// ---- Tables ----
const pen = App.pen = { w: 1, c: { c: 'tx1' }, dash: 'solid' };
C.penWidth = v => { const n = parseFloat(String(v).replace(',', '.')); if (n > 0) pen.w = Math.min(n, 100); App.state(); }; C.penDash = v => { pen.dash = v; App.state(); }; C.penColour = v => { pen.c = v ? App.col(v) : { c: 'tx1' }; };
C.borders = k => App.tableEdit((t, s) => {
  const L = k === 'none' ? { fill: { t: 'none' } } : { w: Math.round(pen.w * PT), fill: { t: 'solid', c: clone(pen.c) }, ...(pen.dash !== 'solid' && { dash: pen.dash }) }, on = { all: 'lrtbhv', none: 'lrtbhv', outside: 'lrtb', inside: 'hv', left: 'l', right: 'r', top: 't', bottom: 'b', insideH: 'h', insideV: 'v' }[k];
  // A line between two cells belongs to both, and that of a merged cell to its first one.
  const set = (i, j, q) => { const c = t.rows[i]?.cells[j]; if (!c) return; c[q] = clone(L); if (q === 'b' && c.vm || q === 'r' && c.hm) { while (i > 0 && t.rows[i].cells[j].vm) i--; while (j > 0 && t.rows[i].cells[j].hm) j--; t.rows[i].cells[j][q] = clone(L); } };
  for (let i = s.r0; i <= s.r1; i++) for (let j = s.c0; j <= s.c1; j++) { const c = t.rows[i].cells[j], r = i + (c.rs || 1) - 1, q = j + (c.cs || 1) - 1;
    if (on.includes(j === s.c0 ? 'l' : 'v')) { set(i, j, 'l'); set(i, j - 1, 'r'); } if (on.includes(q >= s.c1 ? 'r' : 'v')) { set(i, j, 'r'); set(i, q + 1, 'l'); }
    if (on.includes(i === s.r0 ? 't' : 'h')) { set(i, j, 't'); set(i - 1, j, 'b'); } if (on.includes(r >= s.r1 ? 'b' : 'h')) { set(i, j, 'b'); set(r + 1, j, 't'); } }
});
App.bordersMenu = () => [['none', 'No border'], ['all', 'All borders'], ['outside', 'Outside borders'], ['inside', 'Inside borders'], '-', ['top', 'Top border'], ['bottom', 'Bottom border'], ['left', 'Left border'], ['right', 'Right border'], ['insideH', 'Inside horizontal border'], ['insideV', 'Inside vertical border']].map(x => x === '-' ? x : { label: x[1], run: run('borders', x[0]) });
const unmerge = C.split, bare = c => ({ text: { paras: [] }, ...(c.fill && { fill: clone(c.fill) }), ...(c.anchor && { anchor: c.anchor }), ...Object.fromEntries(['l', 'r', 't', 'b'].filter(k => c[k]).map(k => [k, clone(c[k])])) });
/** Splits one cell into n columns and m rows; its neighbours in the same column and row span the new ones. */
function splitCell(t, r, c, n, m) {
  if (n > 1) { const w = t.cols[c]; t.cols.splice(c, 1, ...Array.from({ length: n }, (_, i) => Math.round(w * (i + 1) / n) - Math.round(w * i / n))); t.rows.forEach((row, i) => { const q = row.cells[c]; if (i === r) return row.cells.splice(c + 1, 0, ...Array.from({ length: n - 1 }, () => bare(q))); if (q.hm) { let j = c; while (j > 0 && row.cells[j].hm) j--; row.cells[j].cs = (row.cells[j].cs || 1) + n - 1; } else q.cs = (q.cs || 1) + n - 1; row.cells.splice(c + 1, 0, ...Array.from({ length: n - 1 }, () => ({ text: { paras: [] }, hm: true, ...(q.vm && { vm: true }) }))); }); }
  if (m > 1) { const row = t.rows[r], H = Math.max(EMU * 20, Math.round(row.h / m)); const owner = row.cells.map((q, j) => { let i = r; while (i > 0 && t.rows[i].cells[j].vm) i--; return t.rows[i].cells[j]; }), made = Array.from({ length: m - 1 }, () => ({ h: H, cells: row.cells.map((q, j) => j >= c && j < c + n ? bare(q) : { text: { paras: [] }, vm: true, ...(q.hm && { hm: true }), ...(q.cs > 1 && { cs: q.cs }) }) })); owner.forEach((q, j) => { if (j < c || j >= c + n) q.rs = (q.rs || 1) + m - 1; }); row.h = H; t.rows.splice(r + 1, 0, ...made); }
}
C.split = async () => {
  const e = App.selected()[0]; if (e?.kind !== 'table') return; const at = App.cells?.id === e.id ? App.cells : TextEdit.on?.cell ? { a: TextEdit.on.cell, b: TextEdit.on.cell } : null; if (!at) return toast('Click in the cell to split, or select it');
  const [r, c] = [0, 1].map(i => Math.min(at.a[i], at.b[i])), q = e.table.rows[r].cells[c]; if (q.cs > 1 || q.rs > 1 || at.a.join() !== at.b.join()) return unmerge();
  const v = await form({ title: 'Split cells', fields: [{ id: 'n', label: 'Number of columns', type: 'number', value: 2, min: 1, max: 20, step: 1 }, { id: 'm', label: 'Number of rows', type: 'number', value: 1, min: 1, max: 20, step: 1 }] }); if (!v) return; const [n, m] = [v.n, v.m].map(x => Math.min(20, Math.max(1, Math.round(x) || 1))); if (n * m < 2) return;
  App.sel = new Set([e.id]); App.cells = { id: e.id, a: [r, c], b: [r, c] }; App.tableEdit(t => { splitCell(t, r, c, n, m); }); App.cells = { id: e.id, a: [r, c], b: [r + m - 1, c + n - 1] }; Stage.marks();
};
C.selectCells = what => { const e = App.selected()[0]; if (e?.kind !== 'table') return; const at = App.cells?.id === e.id ? App.cells : TextEdit.on?.cell ? { a: TextEdit.on.cell, b: TextEdit.on.cell } : { a: [0, 0], b: [0, 0] }, R1 = e.table.rows.length - 1, C1 = e.table.cols.length - 1; TextEdit.stop(true); App.cells = null; App.sel = new Set([e.id]); if (what !== 'table') App.cells = { id: e.id, a: what === 'row' ? [at.a[0], 0] : [0, at.a[1]], b: what === 'row' ? [at.b[0], C1] : [R1, at.b[1]] }; Stage.marks(); App.onselect(true); };
const CELL = [['Normal', null], ['None', [0, 0]], ['Narrow', [45720, 45720]], ['Wide', [190500, 190500]]]; C.cellMargins = v => App.tableEdit((t, s) => { for (let i = s.r0; i <= s.r1; i++) for (let j = s.c0; j <= s.c1; j++) { const c = t.rows[i].cells[j]; for (const [k, n] of [['ml', 0], ['mr', 0], ['mt', 1], ['mb', 1]]) if (v) c[k] = v[n]; else delete c[k]; } });
C.cellDir = v => App.tableEdit((t, s) => { for (let i = s.r0; i <= s.r1; i++) for (let j = s.c0; j <= s.c1; j++) put(t.rows[i].cells[j], 'vert', v === 'horz' ? null : v); });
App.marginMenu = () => CELL.map(([label, v]) => ({ label, run: run('cellMargins', v) })); App.dirMenu = () => [['horz', 'Horizontal'], ['vert', 'Rotate all text 90°'], ['vert270', 'Rotate all text 270°']].map(([v, label]) => ({ label, run: run('cellDir', v) }));
})();
