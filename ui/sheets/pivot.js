// PivotTables: their looks and buttons in the grid, the pane with the fields, the menus and the ribbon tabs.
const VALUES = -2, AREAS = [['filters', 'Filters', 'filter'], ['cols', 'Columns', 'columns'], ['rows', 'Rows', 'rows'], ['values', 'Values', 'sum']];
const PIVOT_HOWS = [['sum', 'Sum'], ['count', 'Count'], ['average', 'Average'], ['max', 'Max'], ['min', 'Min'], ['product', 'Product'], ['countNums', 'Count numbers', 'Count'], ['stdDev', 'StdDev'], ['stdDevp', 'StdDevp'], ['var', 'Var'], ['varp', 'Varp']];
const PIVOT_SHOWS = [['normal', 'No calculation'], ['percentOfTotal', '% of grand total'], ['percentOfCol', '% of column total'], ['percentOfRow', '% of row total']];
const pivotIndex = (r = at.r, c = at.c) => (info.pivots || []).findIndex(p => inside(p.area, r, c)), pivotHere = () => info.pivots?.[pivotIndex()];
const setPivot = (set, index = pivotIndex()) => task('set_pivot', { index, set });
const setField = (field, set, index = pivotIndex()) => task('pivot_field', { index, field, set });
const fieldName = (p, f) => f === VALUES ? 'Σ Values' : p.fields[f].name;
const pivotItemsOf = (index, field) => invoke('pivot_items', { sheet, index, field });

// ---- In the grid ----
function pivotStyle(name) {
  const [, kind, no] = name.match(/^PivotStyle(Light|Medium|Dark)(\d+)$/) || [], n = no - 1, a = n % 7 ? ACCENTS[n % 7 - 1] : '#7f7f7f', set = Math.floor(n / 7), pale = Kit.mix(a, '#ffffff', .8), mid = Kit.mix(a, '#ffffff', .6), deep = Kit.mix(a, '#000000', .35);
  if (!kind) return { line: null, head: {}, sub: {}, body: {}, total: {}, band: '#f2f2f2' };
  if (kind === 'Light') return { line: a, band: Kit.mix(a, '#ffffff', .88), head: set === 1 ? { fill: a, color: '#ffffff' } : set > 1 ? { fill: pale } : {}, sub: {}, body: {}, total: set > 1 ? { fill: pale } : {} };
  if (kind === 'Medium') return { line: a, band: pale, head: set === 3 ? { fill: mid } : { fill: set === 2 ? deep : a, color: '#ffffff' }, sub: { fill: set % 2 ? mid : pale }, body: set % 2 ? { fill: pale } : {}, total: set === 1 ? { fill: a, color: '#ffffff' } : set === 3 ? { fill: mid } : {} };
  return { line: '#ffffff', band: deep, head: { fill: Kit.mix(a, '#000000', .6), color: '#ffffff' }, sub: { fill: deep, color: '#ffffff' }, body: { fill: a, color: '#ffffff' }, total: { fill: Kit.mix(a, '#000000', .6), color: '#ffffff' } };
}
/** What the PivotTables add to a part of the sheet: fills, the look of the text, and where buttons go. */
function pivotMarks(w, plain) {
  const out = { fills: [], looks: new Map(), drops: new Map(), folds: new Map() };
  (info.pivots || []).forEach((p, i) => {
    if (!meets(p.area, w)) return;
    const s = p.shape, st = pivotStyle(p.style), top = p.r + s.heads, last = p.c + Math.max(1, s.cols) - 1;
    if (!plain && !p.fixed) {
      s.buttons.forEach((b, k) => out.drops.set(key(p.area.r0 + b.r, p.c + b.c), [i, k]));
      s.folds.forEach((f, k) => out.folds.set(key(p.r + f.r, p.c + f.c), [i, k, f.shut]));
    }
    if (!s.row_kinds.length && !s.heads) return;
    for (let r = Math.max(p.r, w.r0); r <= Math.min(p.r + s.rows - 1, w.r1); r++) {
      if (hiddenSet.has(r)) continue;
      const kind = r < top ? 'head' : ['body', 'sub', 'sub', 'total'][s.row_kinds[r - top] || 0], look = st[kind], strong = kind === 'head' ? p.col_heads : kind !== 'body', band = kind === 'body' && p.row_bands && (r - top) % 2;
      const fill = band ? st.band : (kind !== 'head' || p.col_heads) && look.fill;
      if (fill) out.fills.push(fillBox({ r0: r, r1: r, c0: p.c, c1: last }, fill));
      if (st.line && (r === top - 1 || kind === 'total')) { const [x, y, a, b] = boxOf({ r0: r, r1: r, c0: p.c, c1: last }), d = place(div('back'), x, r < top ? y + b - 2 : Math.max(0, y - 1), a - 1, 1); d.style.background = st.line; out.fills.push(d); }
      for (let c = p.c; c <= last; c++) out.looks.set(key(r, c), { bold: strong || c >= p.c + s.labels && r >= top - 1 && (s.col_kinds[c - p.c - s.labels] || 0) >= 2, color: look.color });
    }
    if (p.col_bands) for (let c = p.c + s.labels; c <= last; c += 2) if (s.row_kinds.length) out.fills.push(fillBox({ r0: top, r1: top + s.row_kinds.length - 1, c0: c, c1: c }, st.band));
  });
  return out;
}
function fillBox(s, color) { const [x, y, a, b] = boxOf(s), lx = Math.max(0, x - 1), ly = Math.max(0, y - 1), d = place(div('back'), lx, ly, x + a - lx, y + b - ly); d.style.background = color; return d; }
/** What a cell of a PivotTable is about: its field, item and value. */
function pivotSpot(p, r, c) {
  const s = p.shape, i = r - p.r - s.heads, j = c - p.c - s.labels, clean = (field, k) => ({ field: field >= 0 ? field : null, key: field >= 0 ? k : null });
  if (r < p.r) return clean(p.filters[r - p.area.r0] ?? -1, null);
  const drop = s.buttons.find(b => b.r + p.area.r0 === r && b.c + p.c === c);
  if (i < 0) {
    if (drop?.field >= 0) return clean(drop.field, null);
    const f = p.cols[r - p.r - 1], l = s.col_lines[j];
    return j >= 0 && l && r > p.r ? { ...clean(f === l[0] ? f : f ?? -1, f === l[0] ? l[1] : null), col: true } : { field: null };
  }
  const row = s.row_lines[i], col = s.col_lines[j];
  if (!row) return { field: null };
  if (j >= 0 && col) return { ...clean(row[0], row[1]), cell: true, value: p.values.length ? (p.rows.includes(VALUES) ? row[2] : p.cols.includes(VALUES) ? col[2] : 0) : undefined };
  const f = p.form === 'compact' ? row[0] : p.rows[c - p.c] ?? -1;
  return clean(f, f === row[0] ? row[1] : null);
}
async function foldPivot(i, k) {
  const p = info.pivots[i], f = p.shape.folds[k], now = p.fields[f.field].folded;
  return setField(f.field, { folded: f.shut ? now.filter(x => x !== f.key) : [...now, f.key] }, i);
}
/** Lists the rows behind the selected value on a new sheet. */
async function pivotDetail() { const r = await task('pivot_detail', { r: at.r, c: at.c }); if (!r.ok) return; places = []; if (r.status.sheet !== sheet) await go(r.status.sheet); goTo({ r0: 0, c0: 0, r1: 0, c1: 0 }); }
/** Double click: folds a label, or lists the rows behind a value on a new sheet. */
function pivotDouble() {
  const i = pivotIndex(), p = info.pivots[i], k = p.shape.folds.findIndex(f => f.r + p.r === at.r && f.c + p.c === at.c);
  if (p.fixed) return toast(PIVOT_FIXED, { error: true });
  if (k >= 0) return foldPivot(i, k);
  if (pivotSpot(p, at.r, at.c).cell && p.values.length) return pivotDetail();
  toast('Part of a PivotTable cannot be typed over. Change its fields instead.', { error: true });
}
const PIVOT_FIXED = 'This PivotTable uses a layout that Gridwell cannot change. It is kept as it is in the file.';

// ---- Changing fields ----
const how2 = h_ => PIVOT_HOWS.find(x => x[0] === h_), stemOf = h_ => how2(h_)[2] || how2(h_)[1];
function measureName(p, f, how, but = -1) {
  const base = `${stemOf(how)} of ${p.fields[f].name}`, used = new Set([...p.values.filter((_, i) => i !== but).map(v => v.name), ...p.fields.map(x => x.name)].map(x => x.toLowerCase()));
  let n = base; for (let i = 2; used.has(n.toLowerCase()); i++) n = base + i;
  return n;
}
const isDefaultName = (p, m) => new RegExp(`^(${PIVOT_HOWS.map(stemOf).join('|')}) of `).test(m.name) && m.name.replace(/^\w+ of /, '').startsWith(p.fields[m.field].name);
const setMeasure = (i, set) => { const p = pivotHere(), m = p.values[i]; return setPivot({ values: p.values.map((v, k) => k === i ? { ...v, ...(set.how && !set.name && isDefaultName(p, m) ? { name: measureName(p, m.field, set.how, i) } : {}), ...set } : v) }); };
/** Puts a field, or one of the values, in an area at a place; no area takes it out. */
function placeField({ field, from, i }, to, spot = Infinity) {
  const p = pivotHere(), l = { filters: [...p.filters], cols: [...p.cols], rows: [...p.rows], values: [...p.values] };
  if (field === VALUES && to !== 'rows' && to !== 'cols') return to || !from ? null : setPivot({ values: [] });
  const moved = from === 'values' ? l.values[i] : null;
  if (from) { l[from].splice(i, 1); if (from === to && i < spot) spot--; }
  if (to === 'values') l.values.splice(spot, 0, moved || { field, how: p.fields[field].kind === 'number' ? 'sum' : 'count', name: measureName(p, field, p.fields[field].kind === 'number' ? 'sum' : 'count') });
  else if (to) { for (const a of ['filters', 'cols', 'rows']) { const k = l[a].indexOf(field); if (k >= 0) { l[a].splice(k, 1); if (a === to && k < spot) spot--; } } l[to].splice(spot, 0, field); }
  const set = Object.fromEntries(Object.entries(l).filter(([k, v]) => JSON.stringify(v) !== JSON.stringify(p[k])));
  return Object.keys(set).length ? setPivot(set) : null;
}
const NUM_CHOICES = () => [{ value: 'plain', label: 'General' }, ...NUMS.slice(1).map(n => ({ value: n[0], label: n[1] })), { value: 'custom', label: 'Custom code' }];
async function valueSettings(i) {
  const p = pivotHere(), m = p.values[i], n = numNow(m.num), f = await form({ title: 'Value field settings', intro: `Source: ${p.fields[m.field].name}`, fields: [{ id: 'name', label: 'Name', value: m.name }, { id: 'how', label: 'Summarise by', type: 'select', options: PIVOT_HOWS.map(([value, label]) => ({ value, label })), value: m.how }, { id: 'show', label: 'Show values as', type: 'select', options: PIVOT_SHOWS.map(([value, label]) => ({ value, label })), value: m.show },
    { id: 'num', label: 'Number format', type: 'select', options: NUM_CHOICES(), value: n === 'general' ? 'plain' : n }, { id: 'decimals', label: 'Decimal places, where the format has them', type: 'number', min: 0, max: 10, step: 1, value: m.num.decimals ?? 2 }, { id: 'code', label: 'Custom code', value: m.num.code || '', placeholder: '#,##0.0' }] });
  if (!f) return;
  const pick = NUMS.find(x => x[0] === f.num)?.[2], num = f.num === 'plain' ? {} : f.num === 'custom' ? (f.code.trim() ? { num: 'custom', code: f.code.trim() } : m.num) : { ...pick, ...('decimals' in pick ? { decimals: f.decimals ?? 2 } : {}) };
  return setMeasure(i, { ...(f.name.trim() !== m.name ? { name: f.name } : {}), how: f.how, show: f.show, num });
}
async function fieldSettings(field) {
  const p = pivotHere(), x = p.fields[field], sorts = [{ value: '', label: 'As they are now' }, { value: 'up', label: 'A to Z, smallest first' }, { value: 'down', label: 'Z to A, largest first' }, ...p.values.flatMap((v, i) => [{ value: 'up' + i, label: `By ${v.name}, smallest first` }, { value: 'down' + i, label: `By ${v.name}, largest first` }])];
  const now = x.sort ? (x.sort.down ? 'down' : 'up') + (x.sort.by ?? '') : '';
  const f = await form({ title: 'Field settings', fields: [{ id: 'name', label: 'Name', value: x.name }, { id: 'sort', label: 'Order of the items', type: 'select', options: sorts, value: now }, { id: 'sub', label: 'Show subtotals', type: 'check', value: !x.no_subtotal }] });
  if (f) return setField(field, { name: f.name.trim(), no_subtotal: !f.sub, ...(f.sort !== now ? { sort: f.sort ? { down: f.sort.startsWith('down'), by: /\d+$/.test(f.sort) ? +f.sort.match(/\d+$/)[0] : null } : null } : {}) });
}
const sortField = (field, down, by = null) => setField(field, { sort: { down, by } });
const groupable = (p, f) => f !== null && f !== undefined && f !== VALUES && (p.fields[f].kind === 'date' || p.fields[f].by);
async function groupDialog(field) {
  const p = pivotHere(), base = p.fields[field].base ?? field, on = new Set(p.fields.filter((x, i) => x.by && (x.base ?? i) === base || i === base && x.by).map(x => x.by));
  if (!on.size) { on.add('months'); on.add('years'); }
  const ticks_ = [['days', 'Days'], ['months', 'Months'], ['quarters', 'Quarters'], ['years', 'Years']].map(([k, label]) => Object.assign(tick(label, on.has(k)), { k }));
  if (!await dialog({ title: 'Group dates', body: h('div', { style: { display: 'grid', gap: '4px' } }, h('p', {}, `Group ${p.fields[base].name} by`), ticks_), buttons: [{ label: 'OK', value: true, primary: true }, { label: 'Cancel', value: false }] })) return;
  const by = ticks_.filter(t => t.box.checked).map(t => t.k);
  if (by.length) return task('pivot_group', { index: pivotIndex(), field, by });
}
const foldAll = async (field, shut) => setField(field, { folded: shut ? (await pivotItemsOf(pivotIndex(), field)).map(x => x.key) : [] });
async function moveItem(field, k, step) {
  const l = (await pivotItemsOf(pivotIndex(), field)).map(x => x.key), i = l.indexOf(k), to = clamp(step === -9 ? 0 : step === 9 ? l.length - 1 : i + step, 0, l.length - 1);
  l.splice(i, 1); l.splice(to, 0, k);
  return setField(field, { sort: null, order: l });
}

/** The menu under a button in the table: sorting, and which items are shown. */
async function openItems(i, k, near) {
  const p = info.pivots[i], b = p.shape.buttons[k], fields = b.field === null ? p[b.area].filter(f => f !== VALUES) : [b.field], host = h('div', { class: 'filter' });
  const close = flyout(near, host, { pad: true, onclose: focusGrid });
  async function fill(f) {
    const list = await pivotItemsOf(i, f), x = p.fields[f], boxes = list.map(c => h('label', { class: 'k-check' }, h('input', { type: 'checkbox', checked: c.on }), h('span', {}, c.text))), box = l => l.firstChild;
    const all = h('input', { type: 'checkbox' }), ok = h('button', { class: 'k-btn primary', type: 'submit' }, 'OK');
    const sync = () => { const n = boxes.filter(b => box(b).checked).length; all.checked = n === boxes.length; all.indeterminate = n > 0 && n < boxes.length; ok.disabled = !n; };
    all.onchange = () => { boxes.forEach(b => { if (!b.hidden) box(b).checked = all.checked; }); sync(); };
    const search = h('input', { class: 'k-field', placeholder: 'Search', 'aria-label': 'Search', style: { width: '100%' }, oninput: () => { const t = search.value.toLowerCase(); boxes.forEach((b, n) => { b.hidden = !b.textContent.toLowerCase().includes(t); box(b).checked = t ? !b.hidden : list[n].on; }); sync(); } });
    const item = (label, i_, fn, on) => h('button', { type: 'button', class: 'k-item', 'aria-pressed': on ? 'true' : null, onclick: fn }, icon(on ? 'check' : i_), label), run_ = fn => () => { close(); fn(); };
    const more = item('Sort by a value', 'sort', () => { const r = more.getBoundingClientRect(); menu({ x: r.right, y: r.top }, p.values.flatMap((v, n) => [false, true].map(down => ({ label: `${v.name}, ${down ? 'largest' : 'smallest'} first`, checked: x.sort?.by === n && x.sort.down === down, run: () => sortField(f, down, n) })))); }, x.sort && x.sort.by !== null);
    const send = () => { const off = list.filter((_, n) => !box(boxes[n]).checked).map(c => c.key), on = list.filter((_, n) => box(boxes[n]).checked); return setField(f, b.area === 'filters' && on.length === 1 && list.length > 1 ? { only: on[0].key, hidden: [] } : { only: null, hidden: off }, i); };
    const panel = h('form', { style: { display: 'grid', gap: '2px' }, onsubmit: e => { e.preventDefault(); close(); send(); } },
      fields.length > 1 && h('label', { class: 'k-label', style: { marginBottom: '4px' } }, h('span', {}, 'Field'), pickOne(fields.map(f_ => [f_, fieldName(p, f_)]), f, v => fill(+v))),
      item('Sort A to Z', 'sortUp', run_(() => sortField(f, false)), x.sort && !x.sort.down && x.sort.by === null), item('Sort Z to A', 'sortDown', run_(() => sortField(f, true)), x.sort?.down && x.sort.by === null), b.area !== 'filters' && p.values.length > 0 && more,
      item(`Clear filter from “${x.name}”`, 'unfilter', run_(() => setField(f, { hidden: [], only: null }, i))),
      h('div', { style: { marginTop: '8px' } }, search), h('div', { class: 'list', onchange: sync }, h('label', { class: 'k-check' }, all, h('span', {}, '(Select all)')), boxes), h('footer', {}, ok, h('button', { class: 'k-btn', type: 'button', onclick: () => close() }, 'Cancel')));
    host.replaceChildren(panel); sync(); search.focus();
  }
  host.addEventListener('keydown', e => { e.stopPropagation(); if (e.key === 'Escape') close(); });
  return fill(fields[0]);
}

// ---- The pane ----
let pivotPane = null, pivotClosed = false, panePainted = '', paneFind = '';
function drawPivotPane() {
  const i = pivotIndex(), p = info.pivots?.[i], show = !!p && !pivotClosed;
  if (!show) { if (pivotPane) { pivotPane.remove(); pivotPane = null; panePainted = ''; } return; }
  const now = JSON.stringify([sheet, i, p.name, p.fields, p.rows, p.cols, p.filters, p.values, p.fixed]);
  if (now === panePainted) return;
  panePainted = now;
  if (!pivotPane) { pivotPane = Kit.pane('PivotTable fields', h('div', { class: 'pivotpane' }), () => { pivotClosed = true; pivotPane = null; panePainted = ''; showPivot(); focusGrid(); }); $('middle').append(pivotPane); }
  const body = pivotPane.querySelector('.pivotpane'), y = body.querySelector('.fields')?.scrollTop || 0;
  if (p.fixed) return body.replaceChildren(h('p', {}, PIVOT_FIXED));
  const used = f => p.rows.includes(f) || p.cols.includes(f) || p.filters.includes(f) || p.values.some(v => v.field === f);
  const list = h('div', { class: 'fields' }, p.fields.map((x, f) => {
    const box = h('input', { type: 'checkbox', checked: used(f), 'aria-label': x.name, onchange: () => box.checked ? placeField({ field: f }, x.kind === 'number' && !x.by ? 'values' : 'rows') : dropField(f) });
    const row = h('div', { class: 'fieldrow', 'data-name': x.name.toLowerCase(), oncontextmenu: e => { e.preventDefault(); e.stopPropagation(); menu({ x: e.clientX, y: e.clientY }, listItems(p, f)); } }, box, h('span', { class: used(f) ? 'used' : '' }, x.name), (x.hidden.length > 0 || x.only !== null) && icon('filter'));
    dragField(row, { field: f }, () => { box.checked = !box.checked; box.onchange(); });
    return row;
  }));
  const look = h('input', { class: 'k-field', placeholder: 'Search fields', 'aria-label': 'Search fields', value: paneFind, oninput: () => { paneFind = look.value; sift(); } }), sift = () => { for (const r of list.children) r.hidden = !r.dataset.name.includes(paneFind.toLowerCase()); };
  const chip = (area, f, k) => {
    const b = h('button', { type: 'button', class: 'chip', 'aria-haspopup': 'menu' }, h('span', {}, area === 'values' ? p.values[k].name : fieldName(p, f)), icon('down')), open = () => menu(b, chipItems(p, area, f, k));
    b.addEventListener('click', e => { if (!e.detail) open(); });
    dragField(b, { field: f, from: area, i: k }, open);
    return b;
  };
  body.replaceChildren(look, list, h('p', { class: 'quiet-text' }, 'Drag fields between the areas below'), h('div', { class: 'areas' }, AREAS.map(([area, label, i_]) => h('section', { 'data-area': area }, h('h3', {}, icon(i_), label), h('div', {}, area === 'values' ? p.values.map((v, k) => chip(area, v.field, k)) : p[area].map((f, k) => chip(area, f, k)))))));
  sift(); list.scrollTop = y;
}
function dropField(f) { const p = pivotHere(), not = x => x !== f; return setPivot({ rows: p.rows.filter(not), cols: p.cols.filter(not), filters: p.filters.filter(not), values: p.values.filter(v => v.field !== f) }); }
const listItems = (p, f) => [['filters', 'Add to filters'], ['rows', 'Add to rows'], ['cols', 'Add to columns'], ['values', 'Add to values']].map(([a, label]) => ({ label, disabled: a !== 'values' && p[a].includes(f), run: () => placeField({ field: f }, a) }));
function chipItems(p, area, f, k) {
  const l = p[area], what = { field: f, from: area, i: k }, to = (a, spot) => () => placeField(what, a, spot);
  return [{ label: 'Move up', icon: 'up', disabled: !k, run: to(area, k - 1) }, { label: 'Move down', icon: 'down', disabled: k === l.length - 1, run: to(area, k + 2) }, { label: 'Move to beginning', disabled: !k, run: to(area, 0) }, { label: 'Move to end', disabled: k === l.length - 1, run: to(area) }, '-',
    ...AREAS.filter(a => a[0] !== area && (f !== VALUES || a[0] === 'rows' || a[0] === 'cols')).map(a => ({ label: `Move to ${a[1].toLowerCase()}`, icon: a[2], run: to(a[0]) })), '-', { label: 'Remove field', icon: 'delete', run: to(null) },
    ...(f === VALUES ? [] : [{ label: area === 'values' ? 'Value field settings…' : 'Field settings…', icon: 'edit', run: () => area === 'values' ? valueSettings(k) : fieldSettings(f) }])];
}
/** Lets a field be dragged to an area; a press without moving runs `click`. */
function dragField(el, what, click) {
  el.addEventListener('pointerdown', e => {
    if (e.button || e.target.matches('input')) return;
    e.preventDefault(); closePops();
    let ghost = null, to = null, spot = 0;
    const area = m => {
      document.querySelectorAll('.areas .before, .areas .end').forEach(x => x.classList.remove('before', 'end'));
      to = document.elementFromPoint(m.clientX, m.clientY)?.closest('[data-area]');
      if (!to) return;
      const all = [...to.querySelectorAll('.chip')]; spot = all.findIndex(c => { const b = c.getBoundingClientRect(); return m.clientY < b.top + b.height / 2; });
      if (spot < 0) { spot = all.length; to.classList.add('end'); } else all[spot].classList.add('before');
    };
    drag(m => {
      if (!ghost && Math.hypot(m.clientX - e.clientX, m.clientY - e.clientY) < 5) return;
      ghost ||= document.body.appendChild(h('div', { class: 'chip ghost' }, el.querySelector('span').textContent));
      ghost.style.left = m.clientX + 8 + 'px'; ghost.style.top = m.clientY + 8 + 'px'; area(m);
    }, () => {
      if (!ghost) return click();
      ghost.remove(); document.querySelectorAll('.areas .before, .areas .end').forEach(x => x.classList.remove('before', 'end'));
      if (to) placeField(what, to.dataset.area, spot); else if (what.from) placeField(what, null);
    });
  });
}

// ---- Commands ----
async function pivotDialog() {
  const l = listHere(), s = listArea(), f = await form({ title: 'PivotTable', fields: [{ id: 'source', label: 'Table or range', value: l ? l.name : quoted(sheets[sheet]) + absName(s) }, { id: 'to', label: 'Place it at a cell of a sheet, or leave empty for a new sheet', placeholder: `${quoted(sheets[sheet])}H3` }], ok: 'Create' });
  if (!f) return;
  pivotClosed = false;
  const r = await task('pivot', { source: f.source.trim().replace(/^=/, ''), to: f.to.trim().replace(/^=/, '') || null });
  if (r.ok && r.status?.sheet !== null) { places = []; if (r.status.sheet !== sheet) await go(r.status.sheet); if (r.status.rect) goTo({ ...r.status.rect, r1: r.status.rect.r0, c1: r.status.rect.c0 }); }
}
async function pivotData() {
  const p = pivotHere(), d = p.source, f = await form({ title: 'Change data source', fields: [{ id: 'source', label: 'Table or range', value: d.table || quoted(d.sheet) + absName(d.rect) }] });
  if (f) return task('pivot_source', { index: pivotIndex(), source: f.source.trim().replace(/^=/, '') });
}
async function pivotMove() {
  const p = pivotHere(), f = await form({ title: 'Move PivotTable', fields: [{ id: 'to', label: 'Upper-left cell of the new place', value: quoted(sheets[sheet]) + '$' + colName(p.c) + '$' + (p.r + 1) }], ok: 'Move' });
  if (f) { const r = await task('pivot_move', { index: pivotIndex(), to: f.to.trim().replace(/^=/, '') }); if (r.ok && r.status?.rect) { places = []; await go2(r.status.sheet ?? sheet, { ...r.status.rect, r1: r.status.rect.r0, c1: r.status.rect.c0 }); } }
}
async function pivotOptions() {
  const p = pivotHere(), f = await form({ title: 'PivotTable options', fields: [{ id: 'name', label: 'Name', value: p.name }, { id: 'right', label: 'Grand totals for rows, at the right', type: 'check', value: p.right_totals }, { id: 'below', label: 'Grand totals for columns, at the bottom', type: 'check', value: p.below_totals }] });
  if (f) return setPivot({ name: f.name, right_totals: f.right, below_totals: f.below });
}
async function refreshPivot(all) { const r = await task('refresh', { index: all ? null : pivotIndex() }); if (r.ok && !r.status?.text) toast(all ? 'All PivotTables are up to date' : 'The PivotTable is up to date'); }
async function pivotSlicerDialog() {
  const i = pivotIndex(), p = info.pivots[i], ticks_ = p.fields.map(f => tick(f.name, false));
  if (!await dialog({ title: 'Insert slicers', body: h('div', { class: 'pick', style: { height: '220px', padding: '4px 12px' } }, ticks_), buttons: [{ label: 'OK', value: true, primary: true }, { label: 'Cancel', value: false }] })) return;
  const fields = ticks_.flatMap((t, k) => t.box.checked ? [k] : []);
  if (!fields.length) return;
  const x = clamp(left[p.area.c1 + 1] + 24, scroll.scrollLeft + frozen().w + 8, scroll.scrollLeft + Math.max(8, scroll.clientWidth - 220 * Z)), y = scroll.scrollTop + frozen().h + 24, r = await task('pivot_slicers', { index: i, fields, x: Math.round(x / Z), y: Math.round(y / Z) });
  if (r.ok) choose({ slicer: info.slicers.length - 1 });
}
/** Which PivotTables a slicer filters. */
async function slicerLinks() {
  const o = chosenSlicer(), ticks_ = o.mates.map(([n, on]) => tick(`${n} on ${on}`, o.pivots.includes(n)));
  if (!await dialog({ title: 'Report connections', body: h('div', { class: 'pick short' }, ticks_), buttons: [{ label: 'OK', value: true, primary: true }, { label: 'Cancel', value: false }] })) return;
  setSlicer({ pivots: o.mates.flatMap((m, i) => ticks_[i].box.checked ? [m[0]] : []) });
}
const activeField = p => { const s = pivotSpot(p, at.r, at.c); return s.field ?? null; };
const subtotals = on => { const p = pivotHere(); return change('several', { sheet, steps: [...p.rows, ...p.cols].filter(f => f !== VALUES).map(field => stepOf.task('pivot_field', { index: pivotIndex(), field, set: { no_subtotal: !on } })) }); };
const pivotStyles = () => { const g = gallery([['None', '', 'None'], ...[15, 16, 17, 18, 19, 20, 21, 8, 9, 10, 11, 12, 13, 14].map(n => ['PivotStyleLight' + n, '', `Light ${n}`]), ...[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14].map(n => ['PivotStyleMedium' + n, '', `Medium ${n}`]), ...[1, 2, 3, 4, 5, 6, 7].map(n => ['PivotStyleDark' + n, '', `Dark ${n}`])].map(([v, , label]) => { const s = pivotStyle(v); return [label, h('span', { class: 'tabletile' }, [s.head, s.sub, s.body, s.body, s.total].map(x => h('i', { style: { background: x.fill || '#fff' } }))), () => setPivot({ style: v === 'None' ? '' : v })]; }), 7); g.style.setProperty('--cols', 7); return g; };
const pivotTabs = () => [
  { id: 'pivot', label: 'PivotTable analyse', context: true, groups: [
    { label: 'PivotTable', items: [big('pivotOptions', 'Options', 'settings')] },
    { label: 'Active field', items: [big('pivotField', 'Field settings', 'edit'), { rows: [[small('pivotOpen', 'Expand field', 'plusBox')], [small('pivotShut', 'Collapse field', 'minusBox')]] }] },
    { label: 'Group', items: [big('pivotGroup', 'Group dates', 'group'), big('pivotUngroup', 'Ungroup', 'ungroup')] },
    { label: 'Filter', items: [big('pivotSlicer', 'Insert slicer', 'slicer')] },
    { label: 'Data', items: [big('pivotRefresh', 'Refresh', 'refresh', { keys: 'Alt+F5', split: true, menu: () => [{ label: 'Refresh', keys: 'Alt+F5', run: () => run('pivotRefresh') }, { label: 'Refresh all', keys: 'Ctrl+Alt+F5', run: () => run('refreshAll') }] }), big('pivotData', 'Change data source', 'table')] },
    { label: 'Actions', items: [big('pivotDetail', 'Show details', 'view', { more: 'Lists the rows behind the selected value on a new sheet. Double-clicking the value does the same' }), { rows: [[small('pivotClear', 'Clear', 'clear', { menu: () => [{ label: 'Clear all fields', run: () => setPivot({ rows: [], cols: [], filters: [], values: [] }) }, { label: 'Clear filters', run: clearPivotFilters }] }), small('pivotSelect', 'Select', 'crop')], [small('pivotMove', 'Move', 'right'), small('pivotDelete', 'Delete', 'delete')]] }] },
    { label: 'Show', items: [big('pivotPane', 'Field list', 'columns', { toggle: true })] },
  ] },
  { id: 'pivotlook', label: 'PivotTable design', context: true, groups: [
    { label: 'Layout', items: [big('pivotSubs', 'Subtotals', 'subtotal', { menu: () => [{ label: 'Do not show subtotals', run: () => subtotals(false) }, { label: 'Show subtotals', run: () => subtotals(true) }] }),
      big('pivotTotals', 'Grand totals', 'sum', { menu: () => { const p = pivotHere(); return [['Off for rows and columns', false, false], ['On for rows and columns', true, true], ['On for rows only', true, false], ['On for columns only', false, true]].map(([label, a, b]) => ({ label, checked: p.right_totals === a && p.below_totals === b, run: () => setPivot({ right_totals: a, below_totals: b }) })); } }),
      big('pivotForm', 'Report layout', 'pivot', { menu: () => [['compact', 'Compact form'], ['outline', 'Outline form'], ['tabular', 'Tabular form']].map(([v, label]) => ({ label, checked: pivotHere().form === v, run: () => setPivot({ form: v }) })) })] },
    { label: 'Style options', items: [{ rows: [[small('pivotSet:row_heads', 'Row headers', 'rows', { toggle: true }), small('pivotSet:row_bands', 'Banded rows', 'rows', { toggle: true })], [small('pivotSet:col_heads', 'Column headers', 'columns', { toggle: true }), small('pivotSet:col_bands', 'Banded columns', 'columns', { toggle: true })]] }] },
    { label: 'Style', items: [big('pivotLook', 'PivotTable style', 'styles', { flyout: pivotStyles })] },
  ] },
  { id: 'summary', label: 'PivotTable', context: true, groups: [{ label: 'Older summary', items: [big('convertSummary', 'Turn into a PivotTable', 'pivot', { more: 'This sheet was made by an earlier version of Gridwell, with formulas. As a PivotTable its fields can be changed, here and in Excel' })] }] },
];
const clearPivotFilters = () => { const p = pivotHere(), l = p.fields.flatMap((x, i) => x.hidden.length || x.only !== null ? [i] : []); return l.length && change('several', { sheet, steps: l.map(field => stepOf.task('pivot_field', { index: pivotIndex(), field, set: { hidden: [], only: null } })) }); };
/** Runs a command on the PivotTable at the active cell, or says to select one. */
const onPivot = fn => () => { const p = pivotHere(); if (!p) return toast('Click a cell in the PivotTable first', { error: true }); return p.fixed ? toast(PIVOT_FIXED, { error: true }) : fn(p); };
const onField = fn => onPivot(p => { const s = pivotSpot(p, at.r, at.c); return s.field === null || s.field === undefined ? toast('Click a label of the field first', { error: true }) : fn(s.field, p, s); });
const pivotCommands = {
  pivot: () => pivotDialog(), pivot2: () => pivotDialog(), pivot3: () => pivotDialog(), pivotOptions: onPivot(pivotOptions), pivotRefresh: onPivot(() => refreshPivot(false)), refreshAll: () => refreshPivot(true), pivotData: onPivot(pivotData), pivotMove: onPivot(pivotMove), pivotSlicer: onPivot(pivotSlicerDialog),
  pivotField: onPivot(p => { const s = pivotSpot(p, at.r, at.c); return s.value !== undefined ? valueSettings(s.value) : onField(fieldSettings)(); }), pivotOpen: onField(f => foldAll(f, false)), pivotShut: onField(f => foldAll(f, true)),
  pivotGroup: onField((f, p) => groupable(p, f) ? groupDialog(f) : toast('Only dates can be grouped. Click a date in the PivotTable first.', { error: true })), pivotUngroup: onField((f, p) => groupable(p, f) && p.fields[f].by ? task('pivot_group', { index: pivotIndex(), field: f, by: [] }) : toast('Click a group of dates first', { error: true })),
  pivotDetail: onPivot(p => pivotSpot(p, at.r, at.c).cell ? pivotDetail() : toast('Click a value in the PivotTable first', { error: true })),
  pivotSelect: () => selectRect(pivotHere()?.area), pivotDelete: () => task('delete_pivot', { index: pivotIndex() }), pivotPane: () => { pivotClosed = !pivotClosed; showPivot(); }, convertSummary: () => task('convert_summary'), slicerLinks: () => slicerLinks(),
  ...Object.fromEntries(['row_heads', 'row_bands', 'col_heads', 'col_bands'].map(k => ['pivotSet:' + k, onPivot(p => setPivot({ [k]: !p[k] }))])),
};
/** The right-click menu inside a PivotTable. */
function pivotMenu() {
  const p = pivotHere(), s = pivotSpot(p, at.r, at.c), f = s.field, named = f !== null && f !== undefined, v = s.value, last = p.rows.filter(x => x !== VALUES).at(-1);
  if (p.fixed) return [{ label: 'Copy', icon: 'copy', keys: 'Ctrl+C', run: () => copyCells(false) }];
  const sorting = v !== undefined ? [false, true].map(down => ({ label: down ? 'Largest to smallest' : 'Smallest to largest', icon: down ? 'sortDown' : 'sortUp', disabled: (named ? f : last) === undefined, run: () => sortField(named ? f : last, down, v) })) : [false, true].map(down => ({ label: down ? 'Sort Z to A' : 'Sort A to Z', icon: down ? 'sortDown' : 'sortUp', run: () => sortField(f, down) }));
  return [{ label: 'Copy', icon: 'copy', keys: 'Ctrl+C', run: () => copyCells(false) }, { label: 'Format cells…', icon: 'formatCells', keys: 'Ctrl+1', run: () => run('formatCells') }, { label: 'Refresh', icon: 'refresh', keys: 'Alt+F5', run: () => run('pivotRefresh') }, '-',
    (v !== undefined || named) && { label: 'Sort', icon: 'sort', items: sorting },
    named && v === undefined && s.key !== null && s.key !== undefined && { label: 'Filter', icon: 'filter', items: [{ label: 'Keep only this item', run: async () => setField(f, { only: null, hidden: (await pivotItemsOf(pivotIndex(), f)).map(x => x.key).filter(k => k !== s.key) }) }, { label: 'Hide this item', run: () => setField(f, { only: null, hidden: [...p.fields[f].hidden, s.key] }) }, { label: 'Clear filter', run: () => setField(f, { only: null, hidden: [] }) }] },
    named && v === undefined && s.key !== null && s.key !== undefined && { label: 'Move', items: [['Move to beginning', -9], ['Move up', -1], ['Move down', 1], ['Move to end', 9]].map(([label, n]) => ({ label, run: () => moveItem(f, s.key, n) })) },
    named && v === undefined && { label: `Subtotal “${p.fields[f].name}”`, checked: !p.fields[f].no_subtotal, run: () => setField(f, { no_subtotal: !p.fields[f].no_subtotal }) },
    named && v === undefined && { label: 'Expand or collapse', items: [{ label: 'Expand field', icon: 'plusBox', run: () => foldAll(f, false) }, { label: 'Collapse field', icon: 'minusBox', run: () => foldAll(f, true) }] },
    groupable(p, f) && v === undefined && { label: 'Group…', icon: 'group', run: () => groupDialog(f) }, groupable(p, f) && v === undefined && p.fields[f].by && { label: 'Ungroup', icon: 'ungroup', run: () => run('pivotUngroup') },
    v !== undefined && { label: 'Summarise values by', icon: 'sum', items: PIVOT_HOWS.slice(0, 6).map(([k, label]) => ({ label, checked: p.values[v].how === k, run: () => setMeasure(v, { how: k }) })) }, v !== undefined && { label: 'Show values as', icon: 'percent', items: PIVOT_SHOWS.map(([k, label]) => ({ label, checked: p.values[v].show === k, run: () => setMeasure(v, { show: k }) })) },
    s.cell && v !== undefined && { label: 'Show details', icon: 'view', run: () => run('pivotDetail') }, '-',
    (v !== undefined || named) && { label: v !== undefined ? 'Value field settings…' : 'Field settings…', icon: 'edit', run: () => v !== undefined ? valueSettings(v) : fieldSettings(f) }, { label: 'PivotTable options…', icon: 'settings', run: () => run('pivotOptions') }, { label: pivotClosed ? 'Show field list' : 'Hide field list', run: () => run('pivotPane') }].filter(Boolean);
}
function showPivot() {
  const p = pivotHere();
  ribbon.context('pivot', !!p); ribbon.context('pivotlook', !!p && !p.fixed); ribbon.context('summary', !!info.summary && !p);
  if (p) { const s = pivotSpot(p, at.r, at.c); ribbon.set({ pivotPane: { on: !pivotClosed }, pivotUngroup: { disabled: !groupable(p, s.field) || !p.fields[s.field].by }, pivotGroup: { disabled: !groupable(p, s.field) }, pivotDetail: { disabled: !s.cell || !p.values.length }, ...Object.fromEntries(['row_heads', 'row_bands', 'col_heads', 'col_bands'].map(k => ['pivotSet:' + k, { on: p[k] }])) }); }
  drawPivotPane();
}
