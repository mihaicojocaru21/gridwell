// The grid: draws the visible part of the sheet, keeps the selection, and follows the mouse.
const { h, icon, menu, flyout, dialog, form, toast, clamp, closePops } = Kit;
const invoke = Kit.invoke, $ = id => document.getElementById(id);
const MAX_ROWS = 1048576, MAX_COLS = 16384, COLS = MAX_COLS;
const REF_COLORS = ['#1f6fb2', '#b3541e', '#2f7d4f', '#7a4fb5', '#8a6d00', '#b01e5a', '#0f7c86'];

const scroll = $('scroll'), content = $('content'), edit = $('edit'), bar = $('bar'), grid = $('grid'), over = $('over');
let sheet = 0, sheets = [], status = { tabs: [] };
let at = { r: 0, c: 0 }, from = { r: 0, c: 0 };   // the active cell, and the far corner of the selection
let more = [];                                       // areas selected before this one with Ctrl held
let cells = new Map();                              // the cells last drawn, by "r,c"
let current = { input: '', text: '', fmt: {} }, about = {};
let editing = null;                                 // { r, c, sheet, typed, point } while a cell is edited
let places = [];                                    // where each sheet was left
let info = { col: 100, row: 20, widths: {}, heights: {}, hidden: [], hidden_cols: [], freeze: [0, 0], filter: null, charts: [], slicers: [], pivots: [], sparks: [], rows: { levels: {} }, cols: { levels: {} }, pictures: [], shapes: [], merges: [], notes: [], links: [], checks: [], conds: [], page: {}, used: [0, 0] };
let hiddenSet = new Set(), hiddenCols = new Set();
let fillTo = null, ants = null, formulas = false;   // the area being filled, the copied area, and Show formulas

const colName = c => { let s = ''; for (c++; c; c = Math.floor((c - 1) / 26)) s = String.fromCharCode(65 + (c - 1) % 26) + s; return s; };
const colOf = s => [...s.toUpperCase()].reduce((n, ch) => n * 26 + ch.charCodeAt(0) - 64, 0) - 1;
const name = (r, c) => colName(c) + (r + 1);
const rectName = s => wholeCols(s) ? `${colName(s.c0)}:${colName(s.c1)}` : wholeRows(s) ? `${s.r0 + 1}:${s.r1 + 1}` : s.r0 === s.r1 && s.c0 === s.c1 ? name(s.r0, s.c0) : `${name(s.r0, s.c0)}:${name(s.r1, s.c1)}`;
const absName = s => rectName(s).replace(/([A-Z]+)?(\d+)?/g, (m, a, b) => (a ? '$' + a : '') + (b ? '$' + b : ''));
const quoted = n => /^[A-Za-z_]\w*$/.test(n) && !/^[A-Za-z]{1,3}\d+$/.test(n) ? n + '!' : `'${n.replace(/'/g, "''")}'!`;
/** Reads "B4", "$A$1:C9", "A:C" or "3:7" on this sheet. */
function parseRect(text) {
  const t = text.trim().replace(/\$/g, '').toUpperCase();
  let m = t.match(/^([A-Z]{1,3})(\d{1,7})(?::([A-Z]{1,3})(\d{1,7}))?$/), a, b;
  if (m) { a = [m[2] - 1, colOf(m[1])]; b = m[3] ? [m[4] - 1, colOf(m[3])] : a; }
  else if ((m = t.match(/^([A-Z]{1,3}):([A-Z]{1,3})$/))) { a = [0, colOf(m[1])]; b = [MAX_ROWS - 1, colOf(m[2])]; }
  else if ((m = t.match(/^(\d{1,7}):(\d{1,7})$/))) { a = [m[1] - 1, 0]; b = [m[2] - 1, COLS - 1]; } else return null;
  const s = { r0: Math.min(a[0], b[0]), c0: Math.min(a[1], b[1]), r1: Math.max(a[0], b[0]), c1: Math.max(a[1], b[1]) };
  return s.r0 < 0 || s.r1 >= MAX_ROWS || s.c1 >= COLS ? null : s;
}
const key = (r, c) => r + ',' + c;
const inside = (s, r, c) => r >= s.r0 && r <= s.r1 && c >= s.c0 && c <= s.c1;
const meets = (a, b) => a.r0 <= b.r1 && b.r0 <= a.r1 && a.c0 <= b.c1 && b.c0 <= a.c1;
const place = (el, x, y, w, t) => { Object.assign(el.style, { left: x + 'px', top: y + 'px', width: w + 'px', height: t + 'px' }); return el; };
const div = cls => { const d = document.createElement('div'); d.className = cls; return d; };
const wholeCols = s => s.r0 === 0 && s.r1 === MAX_ROWS - 1, wholeRows = s => s.c0 === 0 && s.c1 === COLS - 1;

// ---- Sizes. Everything is measured in screen pixels, zoom included. ----
let Z = 1, ROW = 20, ROWS = 500000, left = new Float64Array(COLS + 1);
let special = [], extra = [0];                      // rows with their own height, and the running difference it makes

function measure() {
  ROW = info.row * Z;
  // Browsers limit how tall an element can be, so the window shows as many rows as fit in that.
  ROWS = Math.min(500000, Math.floor(30e6 / ROW));
  let x = 0;
  for (let c = 0; c < COLS; c++) { left[c] = x; if (!hiddenCols.has(c)) x += (info.widths[c] ?? info.col) * Z; }
  left[COLS] = x;
  const own = Object.keys(info.heights).map(Number).filter(r => !hiddenSet.has(r));
  special = own.length ? [...info.hidden, ...own].sort((a, b) => a - b) : info.hidden;
  extra = new Float64Array(special.length + 1);
  special.forEach((r, i) => { extra[i + 1] = extra[i] + (hiddenSet.has(r) ? 0 : info.heights[r] * Z) - ROW; });
  content.style.width = x + 'px';
  content.style.height = topOf(ROWS) + 'px';
}
function topOf(r) {
  let lo = 0, hi = special.length;
  while (lo < hi) { const m = (lo + hi) >> 1; if (special[m] < r) lo = m + 1; else hi = m; }
  return r * ROW + extra[lo];
}
const heightOf = r => hiddenSet.has(r) ? 0 : (info.heights[r] ?? info.row) * Z;
function rowAt(y) {
  let lo = 0, hi = ROWS - 1;
  while (lo < hi) { const m = (lo + hi + 1) >> 1; if (topOf(m) <= y) lo = m; else hi = m - 1; }
  return lo;
}
function colAt(x) {
  let lo = 0, hi = COLS - 1;
  while (lo < hi) { const m = (lo + hi + 1) >> 1; if (left[m] <= x) lo = m; else hi = m - 1; }
  return lo;
}
/** The nearest row (or column) that is not hidden, looking first in the given direction. */
function shown(i, dir, set, max) {
  for (const d of [dir, -dir]) for (let n = i; n >= 0 && n < max; n += d) if (!set.has(n)) return n;
  return i;
}
const frozen = () => ({ h: topOf(info.freeze[0]), w: left[info.freeze[1]] });
const screenX = (x, c) => c < info.freeze[1] ? x : x - scroll.scrollLeft;
const screenY = (y, r) => r < info.freeze[0] ? y : y - scroll.scrollTop;
const boxOf = s => { const y = topOf(s.r0); return [left[s.c0], y, left[s.c1 + 1] - left[s.c0], topOf(Math.min(s.r1, ROWS - 1) + 1) - y]; };

const mergeAt = (r, c) => info.merges.find(m => inside(m, r, c));
/** The selected area, grown to take in every merged cell it touches. */
let selection = function () {
  let s = { r0: Math.min(at.r, from.r), c0: Math.min(at.c, from.c), r1: Math.max(at.r, from.r), c1: Math.max(at.c, from.c) };
  for (let again = true; again;) {
    again = false;
    for (const m of info.merges) if (meets(m, s) && (m.r0 < s.r0 || m.c0 < s.c0 || m.r1 > s.r1 || m.c1 > s.c1)) { s = { r0: Math.min(s.r0, m.r0), c0: Math.min(s.c0, m.c0), r1: Math.max(s.r1, m.r1), c1: Math.max(s.c1, m.c1) }; again = true; }
  }
  if (s.r0 === 0 && s.r1 >= ROWS - 1) s.r1 = MAX_ROWS - 1;
  return s;
};
const areas = () => [...more, selection()];
const isOne = s => { const m = mergeAt(s.r0, s.c0); return s.r0 === s.r1 && s.c0 === s.c1 || !!m && m.r1 === s.r1 && m.c1 === s.c1; };

// ---- Drawing ----
// The sheet is drawn in up to four panes: the scrolling one, and copies of the frozen rows, the
// frozen columns and the corner where they meet. All use the same sheet coordinates.
const makePane = root => { const p = { root }; for (const n of ['lines', 'cells', 'objects', 'marks', 'refs', 'extra', 'range', 'ants', 'fill', 'active', 'handle']) root.append(p[n] = div(n)); return p; };
const mainPane = makePane(content);
const [paneT, paneL, paneC] = ['top', 'left', 'corner'].map(n => {
  const el = div('pane ' + n), inner = div('inner');
  el.append(inner); grid.insertBefore(el, over);
  return Object.assign(makePane(inner), { el });
});

let win = {};
function visible() {
  // Drawn a little beyond the edges, and in steps, so small scrolls need no new drawing.
  const y = Math.floor(scroll.scrollTop / ROW / 10) * 10 * ROW;
  return { r0: rowAt(Math.max(0, y - 10 * ROW)), r1: rowAt(y + scroll.clientHeight + 20 * ROW), c0: Math.max(0, colAt(scroll.scrollLeft) - 2), c1: Math.min(COLS - 1, colAt(scroll.scrollLeft + scroll.clientWidth) + 2) };
}
function panes() {
  const w = visible(), [fr, fc] = info.freeze, out = [[mainPane, w]];
  if (fr) out.push([paneT, { ...w, r0: 0, r1: fr - 1 }]);
  if (fc) out.push([paneL, { ...w, c0: 0, c1: fc - 1 }]);
  if (fr && fc) out.push([paneC, { r0: 0, r1: fr - 1, c0: 0, c1: fc - 1 }]);
  return out;
}
/** Merged cells that start outside a part of the sheet but reach into it need their first cell too. */
const anchors = (w, merges) => merges.filter(m => meets(m, w) && !inside(w, m.r0, m.c0)).map(m => ({ r0: m.r0, c0: m.c0, r1: m.r0, c1: m.c0 }));
function useTheme() { if (info.theme && info.theme.join() !== Kit.theme.join()) { Kit.setTheme(info.theme); ACCENTS.splice(0, 6, ...info.theme.slice(4)); } }
function setInfo(next) { info = next; hiddenSet = new Set(info.hidden); hiddenCols = new Set(info.hidden_cols); measure(); measureOutline(); win = {}; }
const shape = i => JSON.stringify([i.col, i.row, i.widths, i.heights, i.hidden, i.hidden_cols, i.freeze, i.rows, i.cols]);

let drawing = 0;
async function refresh() {
  const id = ++drawing, s = sheet, parts = panes().map(p => p[1]);
  const [view] = await Promise.all([invoke('get_view', { sheet: s, rects: [...parts, ...parts.flatMap(w => anchors(w, info.merges))] }), select()]);
  if (id !== drawing) return;
  const moved = shape(info) !== shape(view.info), merged = JSON.stringify(info.merges) !== JSON.stringify(view.info.merges), lines = info.no_grid !== view.info.no_grid;
  if (moved || merged || lines) setInfo(view.info); else info = view.info;
  useTheme();
  $('sheet').classList.toggle('noheads', !!info.no_heads);
  // Other cells may be in view now, so their contents are needed too.
  if (moved || merged) return refresh();
  cells = new Map(view.cells.map(c => [key(c.r, c.c), c]));
  drawFrame();
  for (const [p, w] of panes()) drawCells(p.cells, w);
  drawObjects();
  drawSelection();
  dispatchEvent(new Event('drawn'));
}

function gridLines(host, v) {
  const lines = [], top = topOf(v.r0), x0 = left[v.c0], t = topOf(v.r1 + 1) - top, wide = left[v.c1 + 1] - x0;
  for (let c = v.c0; c <= v.c1; c++) if (!hiddenCols.has(c)) lines.push(place(document.createElement('i'), left[c + 1] - 1, top, 1, t));
  for (let r = v.r0; r <= v.r1; r++) if (!hiddenSet.has(r)) lines.push(place(document.createElement('i'), x0, topOf(r + 1) - 1, wide, 1));
  host.replaceChildren(...lines);
}
function drawFrame() {
  const w = visible(), { h: fh, w: fw } = frozen();
  const slide = (el, x, y) => { el.style.transform = `translate(${-x}px, ${-y}px)`; };
  slide($('cols').firstElementChild, scroll.scrollLeft, 0); slide($('rows').firstElementChild, 0, scroll.scrollTop);
  slide($('colgroups').firstElementChild, scroll.scrollLeft, 0); slide($('rowgroups').firstElementChild, 0, scroll.scrollTop);
  slide(paneT.root, scroll.scrollLeft, 0); slide(paneL.root, 0, scroll.scrollTop);
  placeEdit();
  if (w.r0 === win.r0 && w.r1 === win.r1 && w.c0 === win.c0 && w.c1 === win.c1) return false;
  win = w;
  const [fr, fc] = info.freeze;
  place(paneT.el, 0, 0, scroll.clientWidth, fh).hidden = !fr;
  place(paneL.el, 0, 0, fw, scroll.clientHeight).hidden = !fc;
  place(paneC.el, 0, 0, fw, fh).hidden = !(fr && fc);
  for (const [p, v] of panes()) if (info.no_grid) p.lines.replaceChildren(); else gridLines(p.lines, v);
  const heads = (box, a, b, make) => { const out = []; for (let i = a; i <= b; i++) { const d = make(i); if (d) out.push(d); } box.replaceChildren(...out); };
  const make = (cols, i) => {
    const set = cols ? hiddenCols : hiddenSet;
    if (set.has(i)) return null;
    const d = div(set.has(i + 1) ? 'head gap' : 'head'), g = div('grip');
    d.textContent = cols ? colName(i) : i + 1;
    d.dataset[cols ? 'c' : 'r'] = g.dataset.grip = i;
    if (cols) { d.style.left = left[i] + 'px'; d.style.width = left[i + 1] - left[i] + 'px'; } else { d.style.top = topOf(i) + 'px'; d.style.height = heightOf(i) + 'px'; }
    d.append(g);
    // The arrow opens the same menu as a right-click, for people who do not think of one.
    if (cols && left[i + 1] - left[i] >= 44) d.append(h('button', { class: 'more', tabindex: '-1', 'aria-label': `Sort and more for column ${colName(i)}`, onpointerdown: e => e.stopPropagation(), onclick: e => { const b = e.currentTarget.getBoundingClientRect(); d.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true, clientX: b.left, clientY: b.bottom + 4 })); } }, icon('down')));
    return d;
  };
  heads($('cols').firstElementChild, w.c0, w.c1, i => make(true, i)); heads($('rows').firstElementChild, w.r0, w.r1, i => make(false, i));
  heads($('cols').lastElementChild, 0, fc - 1, i => make(true, i)); heads($('rows').lastElementChild, 0, fr - 1, i => make(false, i));
  $('cols').lastElementChild.style.width = fw + 'px'; $('rows').lastElementChild.style.height = fh + 'px';
  drawOutline(w);
  markHeads();
  return true;
}

const pen = document.createElement('canvas').getContext('2d');
const fontPx = f => (f.size || 110) / 7.5 * Z;
const familyOf = f => `"${(f.font || 'Calibri').replace(/["\\]/g, '')}", Calibri, "Segoe UI", sans-serif`;
const looks = cell => { const f = { ...cell.fmt }, s = cell.shown || {}; for (const k in s) if (s[k] !== null && s[k] !== undefined && s[k] !== false) f[k] = s[k]; return f; };
function textWidth(text, f) {
  pen.font = `${f.italic ? 'italic ' : ''}${f.bold ? '700 ' : ''}${fontPx(f)}px ${familyOf(f)}`;
  let w = 0;
  for (const t of text.split('\n')) w = Math.max(w, pen.measureText(t).width);
  return w + 7;
}
const CSS_LINE = { thin: '1px solid', medium: '2px solid', thick: '3px solid', dashed: '1px dashed', dotted: '1px dotted', hair: '1px dotted', double: '3px double' };
const ICONS = {
  arrows: ['M8 2.500v11M4 9.500l4 4 4-4', 'M2.500 8h11M9.500 4l4 4-4 4', 'M8 13.500v-11M4 6.500l4-4 4 4'], flags: Array(3).fill('M4 14V2.500h8l-2 3 2 3H4'),
  lights: Array(3).fill('M8 3a5 5 0 1 0 .01 0z'), signs: ['M4 4l8 8M12 4l-8 8', 'M8 3v6.500M8 12.500v.1', 'M3 8.500 6.500 12 13 4.500'], bars: ['M3 13v-3', 'M3 13v-3M8 13V7', 'M3 13v-3M8 13V7M13 13V3'],
};
function iconMark([set, level]) {
  const s = document.createElementNS('http://www.w3.org/2000/svg', 'svg'), p = document.createElementNS(s.namespaceURI, 'path'), color = ['#c42b1c', '#c98a00', '#0f7b3a'][level], size = 13 * Z;
  s.setAttribute('viewBox', '0 0 16 16'); s.setAttribute('width', size); s.setAttribute('height', size);
  p.setAttribute('d', ICONS[set]?.[level] || ICONS.lights[0]);
  p.style.cssText = set === 'lights' || set === 'flags' ? `fill:${color};stroke:${color}` : `fill:none;stroke:${color};stroke-width:2;stroke-linecap:round;stroke-linejoin:round`;
  s.append(p);
  return s;
}
/** Draws the cells of one part of the sheet. Also used for the printed pages and the small template pictures. */
function drawCells(host, w, plain) {
  const back = [], lines = [], front = [], merges = info.merges.filter(m => meets(m, w));
  const covered = new Map();
  for (const m of merges) for (let r = Math.max(m.r0, w.r0); r <= Math.min(m.r1, w.r1); r++) for (let c = Math.max(m.c0, w.c0); c <= Math.min(m.c1, w.c1); c++) covered.set(key(r, c), m);
  for (const m of merges) { const [x, y, a, b] = boxOf(m), d = place(div('back'), x, y, a - 1, b - 1); d.style.background = '#fff'; back.push(d); }
  const flt = plain ? null : info.filter?.rect, pivots = pivotMarks(w, plain), tables = tableMarks(w);
  back.push(...tables.fills, ...pivots.fills);
  for (const cell of cells.values()) {
    const { r, c } = cell, merge = covered.get(key(r, c)) || (merges.length && merges.find(m => m.r0 === r && m.c0 === c));
    if (!merge && !inside(w, r, c) || hiddenSet.has(r) && !merge || hiddenCols.has(c) && !merge) continue;
    const first = !merge || merge.r0 === r && merge.c0 === c, f = looks(cell), as = pivots.looks.get(key(r, c)) || tables.looks.get(key(r, c)), fold = pivots.folds.get(key(r, c));
    if (as) { f.bold ||= as.bold; if (as.color && !f.fill) f.color ??= as.color.slice(1); }
    let [x, y, width, tall] = boxOf(first && merge ? merge : { r0: r, c0: c, r1: r, c1: c });
    if (f.fill && first) { const lx = Math.max(0, x - 1), ly = Math.max(0, y - 1), d = place(div('back'), lx, ly, x + width - lx, y + tall - ly); d.style.background = '#' + f.fill; back.push(d); }
    if (f.borders) {
      const lx = Math.max(0, x - 1), ly = Math.max(0, y - 1), own = merge ? boxOf({ r0: r, c0: c, r1: r, c1: c }) : [x, y, width, tall], d = place(div('back'), Math.max(0, own[0] - 1), Math.max(0, own[1] - 1), own[0] + own[2] - Math.max(0, own[0] - 1), own[1] + own[3] - Math.max(0, own[1] - 1));
      ['Top', 'Right', 'Bottom', 'Left'].forEach((side, i) => { if (f.borders >> i & 1) { const l = f.lines?.[i] || {}; d.style['border' + side] = `${CSS_LINE[l.style] || CSS_LINE.thin} ${l.color ? '#' + l.color : '#1b1b1b'}`; } });
      lines.push(d);
    }
    if (!first) continue;
    const mark = cell.shown || {};
    if (mark.bar) {
      const b = mark.bar, room = width - 5, d = place(div('databar'), x + 2 + room * b.from, y + 2, Math.max(1, room * (b.to - b.from)), tall - 5);
      d.style.background = '#' + b.color;
      back.push(d);
      if (b.axis) back.push(place(div('baraxis'), x + 2 + room * b.axis, y, 0, tall - 1));
    }
    if (cell.spark && info.sparks[cell.spark.group]) { const d = place(div('spark'), x, y, width - 1, tall - 1); d.append(sparkMark(info.sparks[cell.spark.group], cell.spark, width - 1, tall - 1, Z)); back.push(d); }
    const formula = formulas && cell.input.startsWith('=');
    if (cell.kind === 'empty' && !formula || mark.hide && !mark.icon && !formula) continue;
    const number = cell.kind === 'number' && !formula, button = flt && r === flt.r0 && c >= flt.c0 && c <= flt.c1 || pivots.drops.has(key(r, c));
    let text = formula ? cell.input : mark.hide ? '' : cell.text, room = width - (button ? 18 * Z : 0);
    const align = (!formula && f.align) || (number ? 'right' : cell.kind === 'text' || formula ? 'left' : 'center'), d = div('cell'), s = d.appendChild(document.createElement('span'));
    if (!f.wrap || number) text = text.replace(/\s*\n\s*/g, ' ');
    const indent = (f.indent || 0) * 9 * Z + (fold ? 15 * Z : 0), turned = f.rotate && !formula;
    let need = textWidth(text, f) + indent + (mark.icon ? 16 * Z : 0);
    if (f.shrink && !f.wrap && !turned && need > room) { f.size = Math.max(10, Math.floor((f.size || 110) * (room - 7) / (need - 7))); need = room; }
    if (need > room && !turned && !(f.wrap && !number)) {
      if (number) {
        // General numbers lose decimals to fit; anything else cut short would be misleading, so it is hidden.
        let short = null;
        if ((!f.num || f.num === 'general') && f.decimals === undefined && /^-?\d+\.\d+$/.test(text)) for (let n = text.split('.')[1].length - 1; n >= 0 && !short; n--) { const t = (+text).toFixed(n); if (textWidth(t, f) + indent <= room) short = t; }
        text = short ?? '#'.repeat(Math.max(1, Math.floor((room - 6) / (fontPx(f) * .5))));
      } else if (!button && !merge && cell.kind === 'text') {
        // Text runs over empty neighbours.
        const free = n => { const o = cells.get(key(r, n)); return (!o || o.kind === 'empty') && !covered.has(key(r, n)); };
        if (align !== 'right') for (let n = c + 1; n <= Math.min(COLS - 1, w.c1 + 8) && need > width && free(n); n++) width += left[n + 1] - left[n];
        else for (let n = c - 1; n >= 0 && need > width && free(n); n--) { width += left[n + 1] - left[n]; x = left[n]; }
        room = width;
      }
    }
    s.textContent = text;
    place(d, x, y, room - 1, tall - 1);
    d.style.font = `${f.italic ? 'italic ' : ''}${f.bold ? '700 ' : ''}${fontPx(f)}px/1.22 ${familyOf(f)}`;
    d.style.justifyContent = { left: 'flex-start', right: 'flex-end', center: 'center' }[align];
    d.style.alignItems = { top: 'flex-start', middle: 'center' }[f.valign] || 'flex-end';
    d.style.textAlign = align;
    if (indent) d.style[align === 'right' ? 'paddingRight' : 'paddingLeft'] = 3 + indent + 'px';
    if (f.wrap && !number) d.classList.add('wrap');
    const line = [f.underline && 'underline', f.strike && 'line-through'].filter(Boolean).join(' ');
    if (line) s.style.textDecoration = line + (f.double && f.underline ? ' double' : '');
    if (f.script) Object.assign(s.style, { fontSize: '.68em', position: 'relative', top: f.script > 0 ? '-.45em' : '.15em' });
    if (turned) turn(d, s, f, text, width, tall, f.align || (f.rotate > 0 && f.rotate < 90 ? 'left' : f.rotate === 255 || Math.abs(f.rotate) === 90 ? 'center' : align));
    if (cell.tint || f.color) d.style.color = '#' + (mark.color || cell.tint || f.color);
    if (mark.icon) { d.prepend(iconMark(mark.icon)); if (align !== 'left' && !mark.hide) d.firstChild.style.marginRight = 'auto'; }
    front.push(d);
    if (fold) { const size = 11 * Z, b = place(h('button', { class: 'fold', tabindex: '-1', 'aria-label': fold[2] ? 'Expand' : 'Collapse' }, h('i', {}), fold[2] && h('b', {})), x + 3 + indent - 15 * Z, y + (tall - size) / 2 - 1, size, size); b.dataset.fold = fold[0] + ',' + fold[1]; front.push(b); }
    if (cell.kind === 'error' && !plain) front.push(place(div('mark-error'), x, y, 0, 0));
  }
  if (!plain) {
    for (const [r, c] of info.notes) if (inside(w, r, c)) front.push(place(div('mark-note'), left[c + 1] - 9, topOf(r), 0, 0));
    if (flt && flt.r0 >= w.r0 && flt.r0 <= w.r1) for (let c = Math.max(flt.c0, w.c0); c <= Math.min(flt.c1, w.c1); c++) {
      if (hiddenCols.has(c)) continue;
      const used = info.filter.excluded?.[c] || info.filter.rules?.[c], b = h('button', { class: used ? 'dropper used' : 'dropper', tabindex: '-1', 'aria-label': `Filter column ${colName(c)}` }, icon(used ? 'filter' : 'down')), size = 16 * Z;
      b.dataset.drop = c;
      front.push(place(b, left[c + 1] - size - 2, topOf(flt.r0 + 1) - size - 2, size, size));
    }
    for (const [k, [i, n]] of pivots.drops) {
      const [r, c] = k.split(',').map(Number), p = info.pivots[i], b_ = p.shape.buttons[n], own = b_.field === null ? p[b_.area] : [b_.field], used = own.some(f => f >= 0 && (p.fields[f].hidden.length || p.fields[f].only !== null)), size = 16 * Z;
      if (!inside(w, r, c) || hiddenSet.has(r) || hiddenCols.has(c)) continue;
      const b = h('button', { class: used ? 'dropper used' : 'dropper', tabindex: '-1', 'aria-label': 'Sort and filter' }, icon(used ? 'filter' : 'down'));
      b.dataset.pivot = i + ',' + n;
      front.push(place(b, left[c + 1] - size - 2, topOf(r + 1) - size - 2, size, size));
    }
  }
  host.replaceChildren(...back, ...lines, ...front);
}

/** The size of a text that is turned: its box grows with the angle. */
function turnedSize(f, text) {
  const w = textWidth(text, f) - 7, t = fontPx(f) * 1.22;
  if (f.rotate === 255) return [t, t * [...text].length];
  const a = Math.abs(f.rotate) * Math.PI / 180;
  return [w * Math.cos(a) + t * Math.sin(a), w * Math.sin(a) + t * Math.cos(a)];
}
function turn(d, s, f, text, width, tall, side) {
  const [w, t] = turnedSize(f, text), own = f.rotate === 255 ? [w, t] : [textWidth(text, f) - 7, fontPx(f) * 1.22], x = side === 'right' ? width - w - 3 : side === 'center' ? (width - w) / 2 : 3, y = f.valign === 'top' ? 1 : f.valign === 'middle' ? (tall - t) / 2 : tall - t - 2;
  Object.assign(s.style, { position: 'absolute', left: x + (w - own[0]) / 2 + 'px', top: y + (t - own[1]) / 2 + 'px', width: own[0] + 'px', maxWidth: 'none', whiteSpace: f.rotate === 255 ? 'pre-wrap' : 'pre', textAlign: 'center', transform: f.rotate === 255 ? undefined : `rotate(${-f.rotate}deg)` });
  if (f.rotate === 255) s.textContent = [...text].join('\n');
  // Slanted headings run on over the next cell, as in Excel.
  if (t <= tall && f.rotate !== 255) d.style.overflow = 'visible';
}

function box(el, s) { const [x, y, w, t] = boxOf(s); return place(el, x - 1, y - 1, w + 1, t + 1); }
function markHeads() {
  const all = areas(), on = (a, z, i) => all.some(s => i >= s[a] && i <= s[z]);
  for (const d of $('cols').querySelectorAll('.head')) d.classList.toggle('on', on('c0', 'c1', +d.dataset.c));
  for (const d of $('rows').querySelectorAll('.head')) d.classList.toggle('on', on('r0', 'r1', +d.dataset.r));
}
function drawSelection() {
  const s = selection(), one = isOne(s), whole = wholeCols(s) || wholeRows(s), cell = mergeAt(at.r, at.c) || { r0: at.r, c0: at.c, r1: at.r, c1: at.c };
  for (const [p] of panes()) {
    box(p.range, s).hidden = one && !more.length || chosen !== null;
    p.extra.replaceChildren(...chosen === null ? more.map(a => box(div('range'), a)) : []);
    box(p.active, cell).hidden = !!editing && sheet === editing.sheet || chosen !== null;
    if (fillTo) box(p.fill, fillTo);
    p.fill.hidden = !fillTo;
    const a = ants?.sheet === sheet && ants.rect;
    if (a) box(p.ants, a);
    p.ants.hidden = !a;
    place(p.handle, left[s.c1 + 1] - 5, topOf(Math.min(s.r1, ROWS - 1) + 1) - 5, 8, 8).hidden = whole || !!editing || chosen !== null || more.length > 0;
  }
  if (document.activeElement !== $('where')) $('where').value = one ? name(at.r, at.c) : rectName(s);
  placeEdit(); markHeads(); drawRefs();
}

/** The cells that a formula names on the sheet in view, with their place in the text. */
function refsIn(f, home) {
  const out = [], bare = f.replace(/"(?:[^"]|"")*"?/g, m => ' '.repeat(m.length));
  const re = /('(?:[^']|'')+'!|[\w.]+!)?(?<![\w.$])\$?([A-Z]{1,3})\$?(\d{1,7})(?::\$?([A-Z]{1,3})\$?(\d{1,7}))?(?![\w(!])/gi;
  for (const m of bare.matchAll(re)) {
    const on = m[1] ? sheets.findIndex(n => n.toLowerCase() === m[1].slice(0, -1).replace(/^'|'$/g, '').replace(/''/g, "'").toLowerCase()) : home;
    const s = parseRect(m[0].slice((m[1] || '').length));
    if (s) out.push({ on, s, start: m.index, end: m.index + m[0].length });
  }
  return out;
}
// Outlines the cells that the current formula uses.
function drawRefs() {
  const f = editing ? edit.value : current.input, areas = f.startsWith('=') ? refsIn(f, editing ? editing.sheet : sheet).filter(x => x.on === sheet && x.s.r0 < ROWS) : [];
  for (const [p] of panes()) p.refs.replaceChildren(...areas.map(({ s }, i) => { const d = box(document.createElement('div'), s), color = REF_COLORS[i % REF_COLORS.length]; d.style.borderColor = color; d.style.background = color + '14'; return d; }));
}

let selecting = 0;
async function select() {
  const id = ++selecting, s = sheet, here = { ...at };
  const got = await invoke('get_selected', { sheet: s, r: here.r, c: here.c, rect: selection(), more });
  if (id !== selecting) return;
  current = got.cell || { input: '', text: '', fmt: {} }; about = got.info;
  if (info.protected && current.fmt.veiled) current.input = '';
  if (!editing) { bar.value = current.input; edit.value = ''; }
  edit.ariaLabel = `${name(here.r, here.c)} ${current.text}`;
  dispatchEvent(new CustomEvent('selected', { detail: got.stats }));
  drawSelection();
}

function reveal(p) {
  const x = left[p.c], x1 = left[p.c + 1], y = topOf(p.r), y1 = topOf(p.r + 1), f = frozen();
  if (p.c >= info.freeze[1]) {
    if (x < scroll.scrollLeft + f.w) scroll.scrollLeft = x - f.w;
    else if (x1 > scroll.scrollLeft + scroll.clientWidth) scroll.scrollLeft = Math.min(x - f.w, x1 - scroll.clientWidth + 1);
  }
  if (p.r < info.freeze[0]) return;
  if (y < scroll.scrollTop + f.h) scroll.scrollTop = y - f.h;
  else if (y1 > scroll.scrollTop + scroll.clientHeight) scroll.scrollTop = Math.min(y - f.h, y1 - scroll.clientHeight + 1);
}
function moveTo(r, c, extend, add) {
  if (info.protected && !info.guard.allow.includes('selectLockedCells') && lockedHere(r, c)) return;
  choose(null);
  if (add) {
    // A second Ctrl+click on a single cell takes it out again.
    const i = more.findIndex(s => s.r0 === r && s.r1 === r && s.c0 === c && s.c1 === c), s = selection();
    if (i >= 0) { more.splice(i, 1); drawSelection(); return select(); }
    if (more.length && isOne(s) && s.r0 === r && s.c0 === c) { const l = more.pop(); at = { r: l.r0, c: l.c0 }; from = { r: Math.min(l.r1, ROWS - 1), c: l.c1 }; drawSelection(); return select(); }
    if (!isOne(s) || s.r0 !== r || s.c0 !== c) more.push(s);
  } else if (!extend) more = [];
  const old = extend ? from : at, p = { r: clamp(r, 0, ROWS - 1), c: clamp(c, 0, COLS - 1) };
  p.r = shown(p.r, r < old.r ? -1 : 1, hiddenSet, ROWS); p.c = shown(p.c, c < old.c ? -1 : 1, hiddenCols, COLS);
  const m = !extend && mergeAt(p.r, p.c);
  if (m) { p.r = m.r0; p.c = m.c0; }
  from = p;
  if (!extend) at = p;
  reveal(p); drawSelection();
  return select();
}
function selectRect(s) {
  if (!s) return;
  choose(null); more = [];
  at = { r: Math.min(s.r0, ROWS - 1), c: s.c0 }; from = { r: Math.min(s.r1, ROWS - 1), c: s.c1 };
  drawSelection();
  return select();
}
function goTo(s) { reveal({ r: Math.min(s.r0, ROWS - 1), c: s.c0 }); return selectRect(s); }
const selectAll = () => selectRect({ r0: 0, c0: 0, r1: MAX_ROWS - 1, c1: COLS - 1 });

let frame = 0;
scroll.addEventListener('scroll', () => { hideHint(); frame ||= requestAnimationFrame(() => { frame = 0; if (drawFrame()) refresh(); }); });
new ResizeObserver(() => { win = {}; if (sheets.length) refresh(); }).observe(scroll);
function setZoom(z) {
  const r = rowAt(scroll.scrollTop + frozen().h), c = colAt(scroll.scrollLeft + frozen().w);
  Z = z / 100; measure(); win = {};
  scroll.scrollTo(left[c] - frozen().w, topOf(r) - frozen().h);
  return refresh();
}
grid.addEventListener('wheel', e => { if (e.ctrlKey) { e.preventDefault(); zoomer.step(-e.deltaY); } }, { passive: false });

// ---- Mouse ----
function cellAt(e) {
  const b = scroll.getBoundingClientRect(), x = e.clientX - b.left, y = e.clientY - b.top, f = frozen();
  return { r: rowAt(Math.max(0, y < f.h ? y : y + scroll.scrollTop)), c: colAt(Math.max(0, x < f.w ? x : x + scroll.scrollLeft)) };
}
/** Whether the pointer is on the small square that fills cells, or on the edge that moves them. */
function spotAt(e) {
  const s = selection(), b = scroll.getBoundingClientRect();
  if (editing || chosen !== null || painting || more.length) return null;
  const x = e.clientX - b.left, y = e.clientY - b.top, x1 = screenX(left[s.c1 + 1], s.c1), y1 = screenY(topOf(Math.min(s.r1, ROWS - 1) + 1), s.r1), x0 = screenX(left[s.c0], s.c0), y0 = screenY(topOf(s.r0), s.r0);
  if (!wholeCols(s) && !wholeRows(s) && Math.abs(x - x1) < 6 && Math.abs(y - y1) < 6) return 'fill';
  const near = (v, a) => Math.abs(v - a) < 3, w = x > x0 - 3 && x < x1 + 3, t = y > y0 - 3 && y < y1 + 3;
  return (near(x, x0) || near(x, x1)) && t || (near(y, y0) || near(y, y1)) && w ? 'move' : null;
}
const edgeScroll = m => {
  const b = scroll.getBoundingClientRect();
  if (m.clientY > b.top + scroll.clientHeight - 16) scroll.scrollTop += ROW; else if (m.clientY < b.top + 4) scroll.scrollTop -= ROW;
  if (m.clientX > b.left + scroll.clientWidth - 16) scroll.scrollLeft += 40; else if (m.clientX < b.left + 4) scroll.scrollLeft -= 40;
};
function drag(onMove, onEnd) {
  // A button released outside the window sends no event here, so each move checks it is still down.
  const move = e => { if (e.buttons & 1) onMove(e); else up(e); };
  const up = e => { removeEventListener('pointermove', move); removeEventListener('pointerup', up); onEnd?.(e); };
  addEventListener('pointermove', move); addEventListener('pointerup', up);
}
function dragFill() {
  const src = selection();
  drag(m => {
    const p = cellAt(m), down = Math.max(0, p.r - src.r1), across = Math.max(0, p.c - src.c1);
    fillTo = down && down * 3 >= across ? { ...src, r1: p.r } : across ? { ...src, c1: p.c } : null;
    edgeScroll(m); drawSelection();
  }, async () => {
    const dest = fillTo; fillTo = null; drawSelection();
    if (dest) selectRect((await act('autofill', { src, dest })).status?.rect);
  });
}
function dragCells(e) {
  const src = selection(), start = cellAt(e);
  let copy = false;
  drag(m => {
    const p = cellAt(m), r = clamp(src.r0 + p.r - start.r, 0, ROWS - 1 - (src.r1 - src.r0)), c = clamp(src.c0 + p.c - start.c, 0, COLS - 1 - (src.c1 - src.c0));
    fillTo = { r0: r, c0: c, r1: r + src.r1 - src.r0, c1: c + src.c1 - src.c0 }; copy = m.ctrlKey;
    edgeScroll(m); drawSelection();
  }, async () => {
    const dest = fillTo; fillTo = null; drawSelection();
    if (!dest || dest.r0 === src.r0 && dest.c0 === src.c0) return;
    const has = !copy && (await invoke('get_selected', { sheet, r: dest.r0, c: dest.c0, rect: dest })).stats.count > 0;
    if (has && !meets(src, dest) && !await confirmBox('Replace the cells there?', 'The place you are moving to already has data.', 'Replace')) return;
    const s = sheet;
    queue = queue.then(() => invoke('keep_copy', { sheet: s, rect: src, cut: !copy })).catch(err => toast(String(err), { error: true }));
    ants = null;
    const { status: st } = await change('paste', { sheet, rect: dest, text: null });
    selectRect(st?.rect);
  });
}
grid.addEventListener('pointermove', e => { if (!e.buttons) scroll.style.cursor = { fill: 'crosshair', move: 'move' }[spotAt(e)] || ''; hover(e); });
grid.addEventListener('pointerdown', async e => {
  const b = scroll.getBoundingClientRect();
  if (e.target === edit && editing || e.target.closest('.chart, .picture, .shape, #findbar, #watch')) return;
  if (e.clientX - b.left >= scroll.clientWidth || e.clientY - b.top >= scroll.clientHeight) return; // scrollbars
  e.preventDefault(); hideHint();
  if (e.button) return;
  const drop = e.target.closest('.dropper');
  if (drop) { if (await commit()) { if (drop.dataset.pivot) openItems(...drop.dataset.pivot.split(',').map(Number), drop); else openFilter(+drop.dataset.drop, drop); } return; }
  const fold = e.target.closest('.fold');
  if (fold) { if (await commit()) foldPivot(...fold.dataset.fold.split(',').map(Number)); return; }
  const spot = spotAt(e);
  if (spot === 'fill') return dragFill();
  if (spot === 'move' && !e.shiftKey && !isOneClick(e)) return dragCells(e);
  const p = cellAt(e);
  if (editing && point(p, e.shiftKey)) { drag(m => { const q = cellAt(m); if (editing?.point) { point(q, true); edgeScroll(m); } }); return; }
  let last = p, released = false;
  addEventListener('pointerup', () => { released = true; }, { once: true });
  if (!await commit()) return;
  focusGrid();
  const link = linkAt(p.r, p.c);
  moveTo(p.r, p.c, e.shiftKey || extending, e.ctrlKey && !e.shiftKey && !link && !painting);
  const done = () => { if (painting) paintHere(); else if (link && last === p && !e.shiftKey && e.ctrlKey) openLink(link); };
  if (released) return done();
  drag(m => { const q = cellAt(m); edgeScroll(m); if (q.r !== last.r || q.c !== last.c) { last = q; moveTo(q.r, q.c, true); } }, done);
});
// The active cell's own edge is thin, so a second click near it still counts as a click in the cell.
const isOneClick = e => e.detail > 1;
// Keeps focus where it is; without this, clicking the grid would take it from the text box.
grid.addEventListener('mousedown', e => { if (!(e.target === edit && editing) && e.target !== scroll && !e.target.closest('input')) e.preventDefault(); });
grid.addEventListener('dblclick', async e => {
  if (editing || e.target.closest('.chart, .picture, .shape, .dropper, .fold, #findbar')) return;
  if (pivotIndex() >= 0) return pivotDouble();
  if (spotAt(e) === 'fill') return fillDown();
  begin(current.input); focusGrid();
});
/** Double click on the fill square: fills down as far as the column next to it goes. */
async function fillDown() {
  const s = selection();
  for (const c of [s.c0 - 1, s.c1 + 1]) if (c >= 0) {
    const [r] = await invoke('jump', { sheet, r: s.r0, c, dr: 1, dc: 0, rows: ROWS, cols: COLS });
    if (r > s.r1 && r < ROWS - 1) return selectRect((await act('autofill', { src: s, dest: { ...s, r1: r } })).status?.rect);
  }
}

for (const cols of [true, false]) {
  const el = $(cols ? 'cols' : 'rows'), d = cols ? 'c' : 'r', set = cols ? 'widths' : 'heights';
  const span = () => { const s = selection(); return cols ? wholeCols(s) && [s.c0, s.c1] : wholeRows(s) && [s.r0, s.r1]; };
  el.addEventListener('pointerdown', async e => {
    e.preventDefault();
    if (e.button) return;
    const grip = e.target.dataset.grip;
    if (grip !== undefined) {
      const i = +grip, w0 = cols ? left[i + 1] - left[i] : heightOf(i), start = cols ? e.clientX : e.clientY;
      let px = null;
      drag(m => { px = Math.round(clamp((w0 + (cols ? m.clientX : m.clientY) - start) / Z, 0, 1200)); info[set] = { ...info[set], [i]: Math.max(px, 4) }; measure(); win = {}; drawFrame(); for (const [p, v] of panes()) drawCells(p.cells, v); drawObjects(); drawSelection(); },
        () => {
          if (px === null) return;
          const s = span(), [a, z] = s && i >= s[0] && i <= s[1] ? s : [i, i];
          if (px < 5) return cols ? task('hide_cols', { c0: a, c1: z, hide: true }) : act('hide', { r0: a, r1: z, hide: true });
          cols ? task('widths', { c0: a, c1: z, px }) : task('heights', { r0: a, r1: z, px });
        });
      return;
    }
    const i = e.target.closest('.head')?.dataset[d];
    if (i === undefined || !await commit()) return;
    focusGrid(); choose(null);
    if (!e.shiftKey) { if (e.ctrlKey) more.push(selection()); else more = []; }
    const to = (n, start) => { if (start) at = cols ? { r: 0, c: n } : { r: n, c: 0 }; from = cols ? { r: ROWS - 1, c: n } : { r: n, c: COLS - 1 }; drawSelection(); select(); };
    to(+i, !e.shiftKey);
    drag(m => { const n = m.target.closest?.('.head')?.dataset[d]; if (n !== undefined && +n !== from[d]) to(+n); });
  });
  el.addEventListener('dblclick', e => {
    const i = e.target.dataset.grip;
    if (i === undefined) return;
    const s = span(), [a, z] = s && +i >= s[0] && +i <= s[1] ? s : [+i, +i];
    autofit(cols, a, z);
  });
}
/** Makes columns as wide, or rows as tall, as their contents need. */
async function autofit(cols, a, z) {
  a = Math.min(a, info.used[cols ? 1 : 0]); z = Math.min(z, info.used[cols ? 1 : 0]);
  if (!cols) return task('heights', { r0: a, r1: z, px: null }).then(() => fitRows(a, z));
  const list = await invoke('longest', { sheet, rect: { r0: 0, r1: MAX_ROWS - 1, c0: a, c1: z }, rows: false }), need = {};
  for (const x of list) if (x.text && !mergeAt(x.r, x.c)) need[x.c] = Math.max(need[x.c] || 0, textWidth(x.text, looks(x)) / Z + (x.fmt.indent || 0) * 9 + 5 + (info.filter?.rect.r0 === x.r ? 18 : 0));
  const sizes = Object.entries(need).map(([c, w]) => [+c, Math.min(800, Math.ceil(w))]);
  if (sizes.length) return task('fit', { rows: false, sizes });
}
/** Rows grow with wrapped text and larger letters, as they do in Excel. */
async function fitRows(r0, r1) {
  if (r1 - r0 > 2000) return;
  const list = await invoke('longest', { sheet, rect: { r0, r1, c0: 0, c1: MAX_COLS - 1 }, rows: true }), need = {};
  for (const x of list) {
    const f = looks(x), line = fontPx(f) / Z * 1.22, m = mergeAt(x.r, x.c);
    if (m && m.r1 > m.r0) continue;
    let n = 1;
    if (f.wrap) { const w = (left[(m || x).c1 !== undefined ? m.c1 + 1 : x.c + 1] - left[x.c]) - 7; n = x.text.split('\n').reduce((k, t) => k + Math.max(1, wrapCount(t, f, w)), 0); }
    need[x.r] = Math.max(need[x.r] || 0, Math.ceil(f.rotate ? turnedSize(f, x.text)[1] / Z : line * n) + 2);
  }
  const sizes = Object.entries(need).filter(([r, v]) => v > info.row).map(([r, v]) => [+r, Math.min(v, 546)]);
  if (sizes.length) return task('fit', { rows: true, sizes });
}
function wrapCount(text, f, width) {
  let lines = 1, x = 0;
  const space = textWidth(' ', f) - 7;
  for (const word of text.split(' ')) { const w = textWidth(word, f) - 7; if (x && x + w > width) { lines++; x = 0; } if (w > width) { lines += Math.floor(w / width); x = w % width; } else x += w + space; }
  return lines;
}
$('corner').onclick = async () => { if (await commit()) { selectAll(); focusGrid(); } };
over.addEventListener('scroll', () => over.scrollTo(0, 0));
