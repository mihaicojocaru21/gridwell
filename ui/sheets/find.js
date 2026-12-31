// Finding: the search panel, Go to, and checking formulas with arrows, steps, a list of problems and watched cells.
const ask = (what, args) => invoke('ask', { sheet, question: { ask: what, ...args } });
const iconButton = (i, label, fn) => h('button', { type: 'button', class: 'k-cmd', 'data-tip': label, 'aria-label': label, onclick: fn }, icon(i));

// ---- Find and replace ----
let found = [], spot = -1, findBar = null;
const seekHow = { case: false, whole: false, within: '', all: false, rect: null };
function openFind(replacing) {
  if (!findBar) {
    const text = (label, on) => h('input', { class: 'k-field', placeholder: label, 'aria-label': label, oninput: on, spellcheck: 'false' }), set = p => { Object.assign(seekHow, p); search(); };
    const what = text('Find', () => search()), with_ = text('Replace with'), tally = h('small', {}), list = h('div', { class: 'hits', hidden: true });
    const second = h('div', {}, with_, h('button', { class: 'k-btn', onclick: () => replaceWith(false) }, 'Replace'), h('button', { class: 'k-btn', onclick: () => replaceWith(true) }, 'Replace all'));
    const where = pickOne([['sheet', 'This sheet'], ['all', 'Workbook'], ['cells', 'Selected cells']], 'sheet', v => set({ all: v === 'all', rect: v === 'cells' ? selection() : null })), look = pickOne([['', 'Formulas and values'], ['formulas', 'Formulas'], ['values', 'Values'], ['notes', 'Notes']], '', v => set({ within: v }));
    where.setAttribute('aria-label', 'Search in'); look.setAttribute('aria-label', 'Look in');
    const options_ = h('div', { class: 'seekhow', hidden: true }, where, look, tick('Match case', false, on => set({ case: on })), tick('Match entire cell', false, on => set({ whole: on })));
    const el = h('div', { id: 'findbar', role: 'dialog', 'aria-label': 'Find and replace' }, h('div', {}, what, tally, iconButton('up', 'Previous', () => findNext(-1)), iconButton('down', 'Next', () => findNext(1)), iconButton('bullets', 'List all', () => { list.hidden = !list.hidden; showHits(); }), iconButton('settings', 'Options', () => { options_.hidden = !options_.hidden; }), iconButton('close', 'Close', closeFind)), second, options_, list);
    el.addEventListener('keydown', e => { if (e.key === 'Escape') closeFind(); if (e.key === 'Enter' && e.target === what) findNext(e.shiftKey ? -1 : 1); if (e.key === 'Enter' && e.target === with_) replaceWith(false); });
    $('sheet').append(el); findBar = { el, what, with_, tally, second, list };
  }
  findBar.el.hidden = false; findBar.second.hidden = !replacing; findBar.what.focus(); findBar.what.select(); search();
}
function closeFind() { findBar.el.hidden = true; focusGrid(); }
const tallyUp = () => { findBar.tally.textContent = !findBar.what.value ? '' : !found.length ? 'None' : spot < 0 ? `${found.length} found` : `${spot + 1} of ${found.length}`; showHits(); };
function showHits() {
  if (findBar.list.hidden) return;
  findBar.list.replaceChildren(...found.slice(0, 500).map((f, i) => h('button', { type: 'button', 'aria-selected': String(i === spot), onclick: () => { spot = i; showFound(); } }, h('b', {}, (seekHow.all ? sheets[f.sheet] + '!' : '') + name(f.r, f.c)), h('span', {}, f.text), f.input.startsWith('=') && h('small', {}, f.input))));
  findBar.list.querySelector('[aria-selected=true]')?.scrollIntoView({ block: 'nearest' });
}
async function search() { await queue; const text = findBar.what.value; found = text ? await ask('find', { text, how: seekHow }) : []; spot = found.findIndex(f => f.sheet === sheet && f.r === at.r && f.c === at.c); tallyUp(); }
async function findNext(dir) {
  if (!findBar) return openFind(false);
  await search();
  if (!found.length) return;
  if (spot >= 0) spot = (spot + dir + found.length) % found.length;
  else { const after = found.findIndex(f => f.sheet > sheet || f.sheet === sheet && (f.r > at.r || f.r === at.r && f.c > at.c)); spot = dir > 0 ? Math.max(after, 0) : ((after < 0 ? found.length : after) - 1 + found.length) % found.length; }
  return showFound();
}
async function showFound() {
  const f = found[spot], area = seekHow.rect;
  if (f.sheet !== sheet) { if (status.tabs[f.sheet].hidden) { toast(`${sheets[f.sheet]}!${name(f.r, f.c)} is on a hidden sheet`); return tallyUp(); } await go(f.sheet); }
  if (hiddenSet.has(f.r) || hiddenCols.has(f.c)) { at = from = { r: f.r, c: f.c }; select(); toast(`${name(f.r, f.c)} is hidden`); }
  else if (area && inside(area, f.r, f.c)) cycle(area, { r: f.r, c: f.c }); else await moveTo(f.r, f.c);
  tallyUp();
}
async function replaceWith(everywhere) {
  const text = findBar.what.value;
  if (!text) return;
  await queue;
  try {
    const { count, shut, status: s } = await invoke('replace', { sheet, text, with: findBar.with_.value, how: seekHow, only: everywhere ? null : [at.r, at.c] });
    applyStatus(s); await refresh();
    if (shut) toast(`${count ? `Replaced in ${plural(count, 'cell')}. ` : ''}Locked cells on ${plural(shut, 'protected sheet')} were left as they are`, { error: !count });
    else if (everywhere) toast(count ? `Replaced in ${plural(count, 'cell')}` : 'Nothing was replaced');
    if (everywhere) search(); else findNext(1);
  } catch (e) { toast(String(e), { error: true }); }
}
const plural = (n, one) => n === 1 ? `1 ${one}` : `${n} ${one}s`;

// ---- Go to ----
/** Selects several areas at once; the first one has the active cell. */
function selectAreas(l) { const [a, ...rest] = l; reveal({ r: Math.min(a.r0, ROWS - 1), c: a.c0 }); selectRect(a); more = rest; drawSelection(); return select(); }
async function gotoDialog() {
  const box = h('input', { class: 'k-field', placeholder: 'B25', spellcheck: 'false' }), list = names.filter(n => n.area).map(n => h('button', { type: 'button', onclick: () => { box.value = n.name; }, ondblclick: e => e.target.closest('form').requestSubmit() }, n.name));
  const r = await dialog({ title: 'Go to', body: h('div', { class: 'page', style: { minHeight: 0 } }, field('Cell, range or name', box), list.length > 0 && h('div', { class: 'pick', style: { height: '140px' } }, list)), buttons: [{ label: 'Go', primary: true, value: () => box.value }, { label: 'Special…', value: { special: true } }, { label: 'Cancel', value: null }] });
  if (r?.special) return specialDialog();
  if (r) jumpTo(r);
}
const SPECIAL = [['constants', 'Constants'], ['formulas', 'Formulas'], ['blanks', 'Blanks'], ['visible', 'Visible cells only'], ['region', 'Current region'], ['array', 'Current array'], ['last', 'Last cell'], ['notes', 'Notes'], ['links', 'Links'], ['conds', 'Conditional formats'], ['checks', 'Data validation'], ['row_diff', 'Row differences'], ['col_diff', 'Column differences'], ['back', 'Precedents'], ['ahead', 'Dependents'], ['objects', 'Objects']];
async function goSpecial(what, kinds = []) {
  if (what === 'objects') { const o = info.charts.length ? { chart: 0 } : info.pictures.length ? { picture: 0 } : info.shapes.length ? { shape: 0 } : null; return o ? choose(o) : toast('There are no charts, pictures or shapes on this sheet', { error: true }); }
  if (what === 'back' || what === 'ahead') { const l = (await ask('trace', { r: at.r, c: at.c, back: what === 'back' })).map(t => what === 'back' ? [t.from, t.area] : [t.to, { r0: t.r, r1: t.r, c0: t.c, c1: t.c }]).filter(t => t[0] === sheet).map(t => t[1]); return l.length ? selectAreas(l) : toast('No such cells were found on this sheet', { error: true }); }
  // From one cell the whole sheet is searched, as in Excel.
  const s = selection(), local = ['region', 'array', 'last'].includes(what), rect = isOne(s) && !local ? { r0: 0, c0: 0, r1: info.used[0], c1: info.used[1] } : s;
  try { await selectAreas(await ask('special', { rect: local ? { ...s, r0: at.r, c0: at.c, r1: at.r, c1: at.c } : rect, what, kinds })); } catch (e) { toast(String(e), { error: true }); }
}
async function specialDialog() {
  let what = 'constants';
  const kinds = [['number', 'Numbers'], ['text', 'Text'], ['bool', 'Logicals'], ['error', 'Errors']].map(([k, label]) => Object.assign(tick(label, true), { k })), sub = h('div', { class: 'rowline' }, kinds), show = () => { for (const t of kinds) t.box.disabled = !['constants', 'formulas'].includes(what); };
  const radios = h('div', { class: 'two', style: { gap: '4px 24px' } }, SPECIAL.map(([k, label]) => h('label', { class: 'k-check' }, h('input', { type: 'radio', name: 'special', checked: k === what, onchange: () => { what = k; show(); } }), label)));
  if (await dialog({ title: 'Go to special', body: h('div', { class: 'page', style: { minHeight: 0 } }, radios, sub), buttons: [{ label: 'OK', value: true, primary: true }, { label: 'Cancel', value: false }] })) return goSpecial(what, kinds.filter(t => t.box.checked).map(t => t.k));
}

// ---- Marks over the cells: arrows, circles, notes that stay open, ends of pages ----
let arrows = [], circled = null, allNotes = false, pageMarks = false;
/** Shows where a formula gets its values, or what uses the cell. Again on the same cell follows them all the way. */
async function traceCell(back) {
  await queue;
  const mine = arrows.some(a => a.home === key(at.r, at.c) && a.back === back), got = await ask('trace', { r: at.r, c: at.c, back, deep: mine }), k = a => JSON.stringify([a.from, a.area, a.to, a.r, a.c]), had = new Set(arrows.filter(a => a.sheet === sheet).map(k));
  if (!got.length) return toast(back ? 'This cell has no formula that uses other cells' : 'No formula uses this cell', { error: true });
  arrows = [...arrows.filter(a => a.sheet === sheet), ...got.filter(a => !had.has(k(a))).map(a => ({ ...a, sheet, back, home: key(at.r, at.c) }))];
  drawMarks();
}
function clearMarks() { arrows = []; circled = null; drawMarks(); }
async function circleInvalid() { await queue; circled = { sheet, cells: await ask('invalid') }; if (!circled.cells.length) toast(info.checks.length ? 'Every value meets its rule' : 'This sheet has no data validation'); drawMarks(); }
const arrowPart = (tag, attrs) => { const e = document.createElementNS('http://www.w3.org/2000/svg', tag); for (const k in attrs) e.setAttribute(k, attrs[k]); return e; };
function drawMarks() {
  const lines = arrows.filter(a => a.sheet === sheet), rings = circled?.sheet === sheet ? circled.cells : [], notes = allNotes ? info.notes : [], ends = pageMarks ? pageEnds() : null;
  for (const [p, w] of panes()) {
    if (!lines.length && !rings.length && !notes.length && !ends) { p.marks.replaceChildren(); continue; }
    const s = arrowPart('svg', { width: 1, height: 1, class: 'arrows' }), out = [s], mid = (r, c) => [left[c] + Math.min(16, (left[c + 1] - left[c]) / 2), topOf(Math.min(r, ROWS - 1)) + heightOf(r) / 2];
    for (const a of lines) {
      const [x1, y1] = mid(a.r, a.c), here = a.from === sheet && a.to === sheet;
      if (a.to !== sheet) { const [x, y] = mid(a.area.r0, a.area.c0); awayArrow(s, x, y, `${sheets[a.to]}!${name(a.r, a.c)}`, true); continue; }
      if (!here) { awayArrow(s, x1, y1, `${sheets[a.from]}!${rectName(a.area)}`); continue; }
      const [x0, y0] = mid(a.area.r0, a.area.c0), t = Math.atan2(y1 - y0, x1 - x0), tip_ = d => `${x1 - 9 * Math.cos(t + d)} ${y1 - 9 * Math.sin(t + d)}`;
      if (a.area.r0 !== a.area.r1 || a.area.c0 !== a.area.c1) { const [x, y, b, h_] = boxOf(a.area); s.append(arrowPart('rect', { x, y, width: b, height: h_ })); }
      s.append(arrowPart('path', { d: `M${x0} ${y0}L${x1} ${y1}` }), arrowPart('circle', { cx: x0, cy: y0, r: 3, class: 'end' }), arrowPart('path', { d: `M${tip_(.4)}L${x1} ${y1}L${tip_(-.4)}z`, class: 'end' }));
    }
    for (const [r, c] of rings) if (inside(w, r, c)) { const [x, y, a, b] = boxOf(mergeAt(r, c) || { r0: r, c0: c, r1: r, c1: c }); s.append(arrowPart('ellipse', { cx: x + a / 2, cy: y + b / 2, rx: a / 2 + 3, ry: b / 2 + 2 })); }
    for (const [r, c, text] of notes) if (inside(w, r, c)) out.push(Object.assign(div('opennote'), { textContent: text, style: `left:${left[c + 1] + 10}px;top:${Math.max(2, topOf(r) - 6)}px` }));
    if (ends) out.push(...ends.lines.map(([across, at_, manual]) => place(div('pageend' + (manual ? ' manual' : '')), ...(across ? [at_ - 1, 0, 2, topOf(ends.r1 + 1)] : [0, at_ - 1, left[ends.c1 + 1], 2]))), ...ends.pages.map(([x, y, a, b, n]) => Object.assign(place(div('pageno'), x, y, a, b), { textContent: `Page ${n}` })));
    p.marks.replaceChildren(...out);
  }
}
function awayArrow(s, x, y, label, out) {
  const g = arrowPart('g', { class: 'away' }), t = arrowPart('text', { x: x + 14, y: y - 14 });
  t.textContent = label;
  g.append(arrowPart('path', { d: `M${x} ${y}L${x + 12} ${y - 16}` }), arrowPart('circle', { cx: x + (out ? 12 : 0), cy: y - (out ? 16 : 0), r: 3, class: 'end' }), t); s.append(g);
}
addEventListener('drawn', drawMarks);

// ---- Formula checks ----
async function evaluateDialog() {
  if (!current.input.startsWith('=')) return toast('Select a cell with a formula first', { error: true });
  const { r, c } = at, body = h('div', { class: 'sample formula-steps' }), where = h('p', {}, `${sheets[sheet]}!${name(r, c)}: ${current.input}`), note = h('p', { class: 'quiet-text' });
  let n = 0;
  const show = async () => {
    try {
      const x = await ask('evaluate', { r, c, steps: n }), l = [...x.text];
      body.replaceChildren(...(x.next && !x.done ? [l.slice(0, x.next[0]).join(''), h('u', {}, l.slice(...x.next).join('')), l.slice(x.next[1]).join('')] : [x.done ? x.shown ?? x.text : x.text]));
      note.textContent = x.done ? 'This is the result' : 'The underlined part is worked out next'; go_.textContent = x.done ? 'Start again' : 'Evaluate'; if (x.done) n = -1;
    } catch (e) { body.textContent = String(e); }
  };
  const go_ = h('button', { type: 'button', class: 'k-btn', onclick: () => { n++; show(); } }, 'Evaluate');
  await show(); setTimeout(() => go_.focus());
  await dialog({ title: 'Evaluate formula', wide: true, body: h('div', { class: 'page', style: { minHeight: 0 } }, where, body, note, h('div', {}, go_)), buttons: [{ label: 'Close', value: true, primary: true }] });
}
async function problemsDialog() {
  await queue;
  const list = await ask('problems');
  if (!list.length) return toast('No problems were found on this sheet');
  const go_ = await dialog({ title: 'Error checking', wide: true, body: h('div', { class: 'page', style: { minHeight: 0 } }, h('p', {}, `${plural(list.length, 'cell')} to look at. Choose one to go there.`), h('div', { class: 'pick hits' }, list.map(p => h('button', { type: 'button', onclick: e => e.currentTarget.closest('form').end(p) }, h('b', {}, name(p.r, p.c)), h('span', {}, p.text), h('small', {}, p.input))))), buttons: [{ label: 'Close', value: null, primary: true }] });
  if (go_) moveTo(go_.r, go_.c);
}
let watchBox = null, watched = [];
function watchWindow() {
  if (!watchBox) {
    const list = h('div', {});
    watchBox = { list, el: h('div', { id: 'watch', role: 'dialog', 'aria-label': 'Watch window' }, h('div', { class: 'rowline' }, h('b', {}, 'Watch window'), h('button', { class: 'k-btn', onclick: watchThese }, 'Add selected cells'), iconButton('close', 'Close', () => { watchBox.el.hidden = true; focusGrid(); })), list) };
    watchBox.el.addEventListener('keydown', e => { if (e.key === 'Escape') { watchBox.el.hidden = true; focusGrid(); } });
    $('sheet').append(watchBox.el);
  } else watchBox.el.hidden = !watchBox.el.hidden;
  if (!watchBox.el.hidden && !watched.length) watchThese(); else drawWatch();
}
function watchThese() {
  const s = selection(), n = (s.r1 - s.r0 + 1) * (s.c1 - s.c0 + 1);
  if (n > 200) return toast('Select up to 200 cells to watch', { error: true });
  for (let r = s.r0; r <= s.r1; r++) for (let c = s.c0; c <= s.c1; c++) if (!watched.some(w => w[0] === sheets[sheet] && w[1] === r && w[2] === c)) watched.push([sheets[sheet], r, c]);
  drawWatch();
}
async function drawWatch() {
  if (!watchBox || watchBox.el.hidden) return;
  const got = await ask('watch', { cells: watched });
  watchBox.list.replaceChildren(watched.length ? h('table', { class: 'table' }, h('tr', {}, ['Cell', 'Value', 'Formula', ''].map(x => h('th', {}, x))), watched.map((w, i) => h('tr', { ondblclick: () => { const n = sheets.indexOf(w[0]); if (n >= 0) go2(n, { r0: w[1], r1: w[1], c0: w[2], c1: w[2] }); } }, h('td', {}, `${w[0]}!${name(w[1], w[2])}`), h('td', {}, got[i] ? got[i].value : 'No longer there'), h('td', {}, got[i]?.formula || ''), h('td', {}, iconButton('delete', 'Stop watching', () => { watched.splice(i, 1); drawWatch(); }))))) : h('p', { class: 'quiet-text' }, 'Select cells and add them to see their values from any sheet'));
}
addEventListener('drawn', drawWatch);
const findCommands = {
  find: () => openFind(false), replace: () => openFind(true), goto: () => gotoDialog(), special: () => specialDialog(), tracePre: () => traceCell(true), traceDep: () => traceCell(false), clearArrows: () => clearMarks(), evaluate: () => evaluateDialog(), problems: () => problemsDialog(), watch: () => watchWindow(),
  circle: () => circleInvalid(), showNotes: () => { allNotes = !allNotes; drawMarks(); showState(); }, pageBreaks: () => { pageMarks = !pageMarks; drawMarks(); showState(); },
};
const goItems = () => [{ label: 'Find…', icon: 'find', keys: 'Ctrl+F', run: () => run('find') }, { label: 'Replace…', icon: 'replace', keys: 'Ctrl+H', run: () => run('replace') }, { label: 'Go to…', icon: 'right', keys: 'Ctrl+G', run: () => run('goto') }, { label: 'Go to special…', run: () => run('special') }, '-', ...[['formulas', 'Formulas'], ['notes', 'Notes'], ['conds', 'Conditional formats'], ['constants', 'Constants'], ['checks', 'Data validation'], ['blanks', 'Blanks'], ['visible', 'Visible cells only']].map(([k, label]) => ({ label, keys: k === 'visible' ? 'Alt+;' : '', run: () => goSpecial(k, ['number', 'text', 'bool', 'error']) }))];
