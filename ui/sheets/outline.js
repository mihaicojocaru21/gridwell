// Groups of rows and columns: the brackets beside the headings, and subtotals.
const STEP = 15;                                    // the width of one level beside the headings
const deepest = o => Math.max(0, ...Object.values(o?.levels || {}));
/** The groups of a level, as [first, last]. */
function groupsOf(o, level) {
  const out = [];
  for (const [k, l] of Object.entries(o.levels)) { const i = +k; if (l < level) continue; if (out.length && out.at(-1)[1] + 1 === i) out.at(-1)[1] = i; else out.push([i, i]); }
  return out;
}
let brackets = {};                                  // the groups of each level, worked out once for each change
/** Makes room beside the headings. Called when the shape of the sheet changes. */
function measureOutline() {
  brackets = {};
  for (const k of ['rows', 'cols']) {
    const n = deepest(info[k]), set = k === 'rows' ? hiddenSet : hiddenCols;
    brackets[k] = Array.from({ length: n }, (_, i) => groupsOf(info[k], i + 1).map(([a, b]) => { let shut = true; for (let x = a; x <= b && shut; x++) shut = set.has(x); return { a, b, shut }; }));
    // A group inside a folded one shows nothing of its own.
    brackets[k].forEach((l, i) => l.forEach(g => { g.gone = i > 0 && brackets[k].slice(0, i).some(p => p.some(q => q.shut && q.a <= g.a && q.b >= g.b)); }));
    $('sheet').style.setProperty(k === 'rows' ? '--sides' : '--tops', n ? (n + 1) * STEP + 4 + 'px' : '0px');
  }
  const button = (rows, level, n) => h('button', { class: 'level', tabindex: '-1', 'aria-label': `Show ${rows ? 'row' : 'column'} level ${level}`, style: rows ? { left: 2 + (level - 1) * STEP + 'px', bottom: '4px' } : { top: 2 + (level - 1) * STEP + 'px', right: '4px' }, onclick: () => task('fold_to', { rows, level }).then(focusGrid) }, String(level));
  const levels = rows => { const n = brackets[rows ? 'rows' : 'cols'].length; return n ? Array.from({ length: n + 1 }, (_, i) => button(rows, i + 1)) : []; };
  $('rowlevels').replaceChildren(...levels(true)); $('collevels').replaceChildren(...levels(false));
}
function drawOutline(w) {
  for (const rows of [true, false]) {
    const box = $(rows ? 'rowgroups' : 'colgroups'), list = brackets[rows ? 'rows' : 'cols'] || [], o = info[rows ? 'rows' : 'cols'], pos = i => rows ? topOf(i) : left[i], fix = info.freeze[rows ? 0 : 1];
    const make = (a, z) => list.flatMap((l, i) => l.filter(g => !g.gone && g.b + 1 >= a && g.a - 1 <= z).flatMap(g => {
      const sum = o.before ? Math.max(0, g.a - 1) : g.b + 1, mid = (pos(sum) + pos(sum + 1)) / 2, across = 2 + i * STEP, out = [];
      if (!g.shut) {
        const from = o.before ? mid : pos(g.a) + 3, to = o.before ? pos(g.b + 1) - 3 : mid, d = div(o.before ? 'bracket before' : 'bracket');
        out.push(rows ? place(d, across + 6, from, 5, to - from) : place(d, from, across + 6, to - from, 5));
      }
      const b = h('button', { class: 'plus', tabindex: '-1', 'aria-label': g.shut ? 'Show detail' : 'Hide detail', onclick: () => task('fold', { rows, at: g.a, level: i + 1, hide: !g.shut }).then(focusGrid) }, g.shut ? '+' : '−');
      if (pos(sum + 1) > pos(sum)) out.push(rows ? place(b, across, mid - 6, 13, 13) : place(b, mid - 6, across, 13, 13));
      return out;
    }));
    box.firstElementChild.replaceChildren(...make(rows ? w.r0 : w.c0, rows ? w.r1 : w.c1));
    box.lastElementChild.replaceChildren(...fix ? make(0, fix - 1) : []);
    box.lastElementChild.style[rows ? 'height' : 'width'] = pos(fix) + 'px';
  }
}

// ---- Commands ----
/** Rows or columns: clear from a selection of whole ones, else asked for. */
async function alongRows(title) {
  const s = selection();
  if (wholeRows(s) || wholeCols(s)) return wholeRows(s);
  const f = await form({ title, fields: [{ id: 'k', label: title, type: 'select', options: [{ value: 'rows', label: 'Rows' }, { value: 'cols', label: 'Columns' }] }] });
  return f ? f.k === 'rows' : null;
}
async function groupCells(on) {
  const rows = await alongRows(on ? 'Group' : 'Ungroup');
  if (rows !== null) await every(s => stepOf.task('group', { rows, a: rows ? s.r0 : s.c0, b: rows ? s.r1 : s.c1, on }));
  focusGrid();
}
function detail(show) {
  const s = selection(), rows = wholeRows(s) || !wholeCols(s) && !(deepest(info.cols) && !deepest(info.rows));
  return task('detail', { rows, a: rows ? s.r0 : s.c0, b: rows ? s.r1 : s.c1, show });
}
async function outlineSettings() {
  const f = await form({ title: 'Outline settings', fields: [{ id: 'below', label: 'Summary rows below detail', type: 'check', value: !info.rows.before }, { id: 'right', label: 'Summary columns to right of detail', type: 'check', value: !info.cols.before }] });
  if (f) task('outline_sides', { above: !f.below, left: !f.right });
}
const HOWS = [['sum', 'Sum'], ['count', 'Count'], ['average', 'Average'], ['max', 'Max'], ['min', 'Min'], ['product', 'Product'], ['numbers', 'Count numbers'], ['stdev', 'StdDev'], ['stdevp', 'StdDevp'], ['var', 'Var'], ['varp', 'Varp']];
async function subtotalDialog() {
  if (listHere()) return toast('Subtotals do not work in a table. Turn it into cells on the Table design tab first', { error: true });
  const s = listArea();
  if (s.r0 === s.r1) return toast('Select a cell in a list with headings first', { error: true });
  const cols = await headingNames(s), first = await invoke('get_view', { sheet, rects: [{ ...s, r0: s.r0 + 1, r1: s.r0 + 1 }] }), nums = first.cells.filter(c => c.kind === 'number').map(c => c.c);
  const by = pickOne(cols, s.c0), how = pickOne(HOWS, 'sum'), ticks = cols.map(c => tick(c.label, c.value === (nums.at(-1) ?? s.c1))), replace = tick('Replace current subtotals', true), pages = tick('Page break between groups', false), below = tick('Summary below data', true);
  const ok = await dialog({ title: 'Subtotal', body: h('div', { style: { display: 'grid', gap: '12px' } }, field('At each change in', by), field('Use function', how), h('div', { class: 'k-label' }, h('span', {}, 'Add subtotal to'), h('div', { class: 'pick short' }, ticks)), h('div', {}, replace, pages, below)),
    buttons: [{ label: 'OK', value: 'ok', primary: true, check: () => ticks.some(t => t.box.checked) || (toast('Tick at least one column', { error: true }), false) }, { label: 'Remove all', value: 'drop' }, { label: 'Cancel', value: null }] });
  if (ok === 'drop') return task('remove_subtotals', { rect: s });
  if (ok) return task('subtotal', { rect: s, by: +by.value, how: how.value, cols: cols.filter((c, i) => ticks[i].box.checked).map(c => c.value), replace: replace.box.checked, pages: pages.box.checked, below: below.box.checked });
}
