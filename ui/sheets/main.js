// The window: ribbon, sheet tabs, files, filter, find, charts and pictures.
const svgPaths = {
  top: 'M2.500 3h11M8 13V6M5.500 8.500 8 6l2.500 2.500', middle: 'M2.500 8h11M8 1.500V5.500M6.500 4 8 5.500 9.500 4M8 14.500V10.500M6.500 12 8 10.500 9.500 12', bottom: 'M2.500 13h11M8 3v7M5.500 7.500 8 10l2.500-2.500',
  more0: 'M2 12h.1M4.500 8.500v2a1.500 1.500 0 0 0 3 0v-2a1.500 1.500 0 0 0-3 0M9.500 8.500v2a1.500 1.500 0 0 0 3 0v-2a1.500 1.500 0 0 0-3 0M12.500 4H6M8 2 6 4l2 2', less0: 'M2 12h.1M4.500 8.500v2a1.500 1.500 0 0 0 3 0v-2a1.500 1.500 0 0 0-3 0M9.500 11h.1M6 4h6.500M10.500 2l2 2-2 2',
  comma: 'M7 9.500a1.200 1.200 0 1 1 2 1c0 1.500-.8 2.500-2 3', cond: 'M2.500 2.500h11v11h-11zM2.500 6h11M2.500 9.700h11M6 6v7.500M8 7.900h3.500M8 11.600h2', styles: 'M2.500 2.500h4.500v4.500H2.500zM9 2.500h4.500v4.500H9zM2.500 9h4.500v4.500H2.500zM9 9h4.500v4.500H9z',
  insertCells: 'M2.500 9h11v4.500h-11zM8 9v4.500M8 2v4.500M5.800 4.200h4.400', deleteCells: 'M2.500 9h11v4.500h-11zM8 9v4.500M6 2.500l4 4M10 2.500l-4 4', formatCells: 'M2.500 5h11v8.500h-11zM2.500 9h11M8 5v8.500M4 2.500h8', pivot: 'M2.500 2.500h11v11h-11zM2.500 6h11M6 2.500v11M9 11l2-2M11 11V9H9', bars: 'M3 13.500V9M6.500 13.500V6M10 13.500V3M13.500 13.500V7.500',
  scatter: 'M2.500 2v11.500H14M5.500 10h.1M7.500 6.500h.1M10 8.500h.1M12 4h.1', area: 'M2.500 13.500V9l3.500-4 3 2.500 4.500-5v11z', doughnut: 'M8 2a6 6 0 1 0 0 12A6 6 0 0 0 8 2zM8 5.500a2.500 2.500 0 1 1 0 5 2.500 2.500 0 0 1 0-5z', hbar: 'M2.500 2v12M2.500 3.500H12M2.500 8H9M2.500 12.500h9', target: 'M8 2a6 6 0 1 0 .1 0M8 5a3 3 0 1 0 .1 0M8 8h.1', dedupe: 'M2.500 3h7M2.500 6.500h7M2.500 10h5M10.500 9.500l3.500 3.500M14 9.500 10.500 13', split: 'M2 3h12v10H2zM8 3v10M4 8h2M10 8h2M10 6h2', sortUp: 'M4 13V3M2 5l2-2 2 2M9 3h2M9 6.500h3M9 10h4M9 13.300h5', sortDown: 'M4 3v10M2 11l2 2 2-2M9 3h5M9 6.500h4M9 10h3M9 13.300h2', check: 'M3 8.500 6.500 12 13 4.500', name: 'M2.500 5.500v5h7L13 8 9.500 5.500z', sheetAdd: 'M3 2.500h10v11H3zM8 5.500v5M5.500 8h5', grid: 'M2.500 2.500h11v11h-11zM2.500 6.200h11M2.500 9.800h11M6.200 2.500v11M9.800 2.500v11',
  sparkLine: 'M2 11.500 5.500 6l3 4 2.500-5.500L14 8', sparkWins: 'M3.500 7.500v-4M6.500 7.500v-4M9.500 12.500v-4M12.500 7.500v-4M2 8h12',
  group: 'M6 2.500H2.500v11H6M8.500 4h5M8.500 8h5M8.500 12h5', ungroup: 'M5 2.500H2.500V6M2.500 10v3.500H5M8.500 4h5M8.500 8h5M8.500 12h5M1 8h3', subtotal: 'M2.500 3h7M2.500 6h7M2.500 9.500h11M2.500 12.500h11M11.500 2.500 13.500 4.500 11.500 6.500', plusBox: 'M2.500 2.500h11v11h-11zM8 5.500v5M5.500 8h5', minusBox: 'M2.500 2.500h11v11h-11zM5.500 8h5',
  slicer: 'M2.500 2.500h11v11h-11zM2.500 5.500h11M5 7.500h6v1.500H5zM5 11h6', unfilter: 'M2 3h9.500L8 7.500v4.500l-2.500-1.200V7.500zM10.500 10.500 14 14M14 10.500 10.500 14', multi: 'M2 4 3.200 5.200 5.500 2.800M2 10l1.200 1.200L5.500 8.800M8 4h6M8 10h6',
  combo: 'M3 13.500v-4M6.300 13.500v-6M9.600 13.500v-3.500M13 13.500v-5M2.500 6l3.500-3 3.500 2.500L13.500 2',
  turnText: 'M2.500 11.500 6 3l3.500 8.500M3.700 8.700h4.600M11 13.500 14 10.500M14 13v-2.500h-2.500',
  flash: 'M9.500 1.500 4 9h4l-1.500 5.500L12 7H8z',
  trace: 'M2.500 2.500h4v4h-4zM2.500 9.500h4v4h-4zM9 8h5M12 6l2 2-2 2M6.500 4.500 9 8 6.500 11.500', traceOut: 'M9.500 2.500h4v4h-4zM9.500 9.500h4v4h-4zM2 8h4.500M6.500 8l3-3.500M6.500 8l3 3.500',
  weightI: 'M2.5 3.5h11M2.5 7.500h11v1h-11zM2.5 11.500h11v2h-11z', headingsI: 'M2.500 2.500h11v11h-11zM2.500 6h11M6 2.500v11', repeatRows: 'M2.500 2.500h11v3h-11zM2.500 8h11M2.500 11h11M2.500 13.500h11',
};
Kit.addIcons(svgPaths);

// ---- Status after each change ----
function applyStatus(s) {
  if (s.sheets.length !== sheets.length) places = [];
  status = s; sheets = s.sheets;
  if (sheet >= sheets.length) sheet = sheets.length - 1;
  if (status.tabs[sheet]?.hidden) { sheet = Math.max(0, status.tabs.findIndex(t => !t.hidden)); at = from = { r: 0, c: 0 }; }
  ribbon.set({ undo: { disabled: !s.can_undo }, redo: { disabled: !s.can_redo } });
  document.title = `${s.dirty ? '*' : ''}${s.name} - Gridwell`; ribbon.title(s.name, s.dirty, !!s.path);
  drawTabs();
  invoke('names').then(l => { names = l; });
}

// ---- Sheet tabs ----
function drawTabs() {
  $('tabs').replaceChildren(...status.tabs.map((t, i) => {
    const b = h('button', { role: 'tab', tabindex: '-1', 'aria-selected': String(i === sheet) }, t.name, t.color && h('i', { style: { background: '#' + t.color } }));
    b.hidden = t.hidden;
    b.addEventListener('pointerdown', e => dragTab(e, i));
    b.ondblclick = () => rename(i);
    b.oncontextmenu = async e => { if (await commit() && await go(i) !== false) menu({ x: e.clientX, y: e.clientY }, tabMenu(i)); };
    return b;
  }));
  $('tabs').children[sheet]?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
}
const tabMenu = i => [
  { label: 'Insert sheet', icon: 'add', run: () => run('addSheet') }, { label: 'Delete', icon: 'delete', disabled: status.tabs.filter(t => !t.hidden).length < 2, run: () => deleteSheet(i) }, { label: 'Rename', icon: 'edit', run: () => rename(i) }, { label: 'Duplicate', icon: 'copy', run: () => sheetTask('duplicate') }, '-',
  { label: 'Move left', icon: 'left', disabled: !i, run: () => sheetTask('move_sheet', { to: i - 1 }) }, { label: 'Move right', icon: 'right', disabled: i === sheets.length - 1, run: () => sheetTask('move_sheet', { to: i + 1 }) }, '-',
  { label: 'Tab colour', icon: 'color', run: () => Kit.colors($('tabs').children[i], { value: status.tabs[i].color && '#' + status.tabs[i].color, none: 'No colour', pick: c => task('tab_color', { color: hex(c) }) }) },
  { label: status.tabs[i].protected ? 'Unprotect sheet' : 'Protect sheet…', icon: 'lock', run: () => run('protect') }, '-',
  { label: 'Hide', icon: 'hide', disabled: status.tabs.filter(t => !t.hidden).length < 2, run: () => sheetTask('conceal', { hide: true }) }, { label: 'Unhide…', icon: 'view', disabled: !status.tabs.some(t => t.hidden), run: unhide },
];
const hex = c => c ? c.slice(1).toUpperCase() : null;
async function sheetTask(what, args) { const r = await task(what, args); places = []; if (r.status?.sheet !== null && r.status?.sheet !== undefined && r.status.sheet !== sheet) await go(r.status.sheet); }
async function deleteSheet(i) {
  if (info.used[0] + info.used[1] > 0 && !await confirmBox(`Delete “${sheets[i]}”?`, 'Everything on the sheet is deleted. You can bring it back with Undo.', 'Delete')) return;
  await act('deleteSheet'); drawTabs();
}
async function unhide() {
  const f = await form({ title: 'Unhide sheet', fields: [{ id: 'i', label: 'Sheet', type: 'select', options: status.tabs.flatMap((t, i) => t.hidden ? [{ value: i, label: t.name }] : []) }], ok: 'Unhide' });
  if (f) { await change('task', { sheet: +f.i, task: { do: 'conceal', hide: false } }); go(+f.i); }
}
function dragTab(e, i) {
  e.preventDefault();
  if (e.button) return;
  let to = i, moved = false;
  go(i);
  drag(m => {
    if (Math.abs(m.clientX - e.clientX) < 6 && !moved) return;
    moved = true;
    const all = [...$('tabs').children];
    to = all.findIndex(b => !b.hidden && m.clientX < b.getBoundingClientRect().right); if (to < 0) to = all.length - 1;
    all.forEach((b, j) => { b.classList.toggle('before', j === to && to < i); b.classList.toggle('after', j === to && to > i); });
  }, () => { if (moved && to !== i) sheetTask('move_sheet', { to }); else if (moved) drawTabs(); });
}
function showSheet(i) {
  if (i === sheet) return;
  places[sheet] = { at, from, x: scroll.scrollLeft, y: scroll.scrollTop, info };
  sheet = i; choose(null);
  const p = places[i] || { at: { r: 0, c: 0 }, from: { r: 0, c: 0 }, x: 0, y: 0 };
  at = p.at; from = p.from;
  // The size of the sheet must be known before it can be scrolled.
  if (p.info) setInfo(p.info);
  [...$('tabs').children].forEach((b, j) => { b.ariaSelected = String(j === i); });
  scroll.scrollTo(p.x, p.y);
}
async function go(i) {
  if (i === sheet) return;
  // In the middle of a formula, another sheet can be opened to pick cells from it.
  if (editing && (editing.point || canPoint())) { showSheet(i); return refresh(); }
  if (!await commit()) return false;
  showSheet(i); await refresh(); focusGrid();
}
async function go2(i, rect) { await go(i); goTo(rect); }
function nextSheet(d) { for (let i = sheet + d; i >= 0 && i < sheets.length; i += d) if (!status.tabs[i].hidden) return go(i); }
async function rename(i) {
  if (!await commit()) return;
  const tab = $('tabs').children[i], input = h('input', { class: 'k-field', maxlength: '31', 'aria-label': 'Sheet name', style: { width: Math.max(96, tab.offsetWidth + 16) + 'px' } });
  input.value = sheets[i]; tab.replaceWith(input); input.select();
  let done = false;
  const end = async keep => { if (done) return; done = true; if (keep && input.value !== sheets[i]) await change('act', { sheet: i, action: { do: 'renameSheet', name: input.value } }); drawTabs(); focusGrid(); };
  input.onblur = () => end(true);
  input.onkeydown = e => { e.stopPropagation(); if (e.key === 'Enter') end(true); if (e.key === 'Escape') end(false); };
}
$('add').append(icon('add')); $('add').onclick = () => run('addSheet');
$('allsheets').append(icon('bullets')); $('allsheets').onclick = () => menu($('allsheets'), status.tabs.map((t, i) => ({ label: t.name, checked: i === sheet, disabled: t.hidden, run: () => go(i) })));

// ---- Files ----
const unsaved = () => status.dirty || !!editing;
/** Asks what to do with unsaved work. False means the user wants to stay. */
async function mayLeave() {
  if (editing && !await commit()) return false;
  await queue;
  if (!status.dirty) return true;
  const go = await dialog({ title: `Save changes to ${status.name}?`, body: 'Your changes will be lost if you do not save them.', buttons: [{ label: 'Save', value: 'save', primary: true }, { label: "Don't save", value: 'drop' }, { label: 'Cancel', value: null }] });
  return go === 'save' ? save(false) : go === 'drop';
}
async function save(choose_, kind) { const r = await change('save_file', { choose: choose_, sheet, path: null, kind: kind || null }); if (r.ok && r.status) toast(kind ? 'Exported this sheet as CSV' : `Saved ${r.status.name}`); return !!(r.ok && r.status); }
async function load(cmd, args) {
  const { ok, status: s } = await change(cmd, args);
  if (!s) { if (!ok && !sheets.length) await change('get_status', {}); return false; }
  places = []; sheet = 0; at = from = { r: 0, c: 0 }; ants = null; formulas = false;
  document.querySelector('.k-toast.error')?.remove();
  scroll.scrollTo(0, 0);
  applyStatus(s); await refresh(); Kit.closeBack(true); focusGrid();
  return true;
}
const openFile = async path => { if (await mayLeave()) return load('open_file', { path: path || null }); };
const newFile = async plan => { if (await mayLeave()) return load('new_file', { plan: plan || null }); };
async function filePage(first = 'home', required = false) {
  if (editing && !await commit()) return;
  await queue;
  const files = await invoke('recent').catch(() => []), list = () => [{ label: 'Blank workbook', thumb: blankThumb, run: () => newFile() }, ...Object.values(TEMPLATES).map(t => ({ label: t.label, thumb: () => miniature(t.plan()), run: () => newFile(t.plan()) }))];
  Kit.backstage([
    { id: 'home', label: 'Home', icon: 'home', body: m => m.append(h('h1', {}, 'Gridwell'), h('h2', { style: { marginTop: 0 } }, 'New'), Kit.templates(list()), h('h2', {}, 'Recent'), Kit.recent(files, openFile)) },
    { id: 'new', label: 'New', icon: 'add', body: m => m.append(h('h1', {}, 'New'), Kit.templates(list())) },
    { id: 'open', label: 'Open', icon: 'folder', body: m => m.append(h('h1', {}, 'Open'), h('button', { class: 'k-btn primary', onclick: () => openFile() }, icon('folder'), 'Browse this computer'), h('h2', {}, 'Recent'), Kit.recent(files, openFile)) }, '-',
    { id: 'save', label: 'Save', icon: 'save', run: () => save(false) }, { id: 'saveAs', label: 'Save as', icon: 'saveAs', run: () => save(true) }, { id: 'print', label: 'Print', icon: 'print', body: printPage },
    { id: 'export', label: 'Export', icon: 'export', body: m => m.append(h('h1', {}, 'Export'), h('div', { style: { display: 'grid', gap: '12px', maxWidth: '480px' } },
      h('h2', { style: { margin: 0 } }, 'PDF'), h('p', { style: { margin: 0 } }, 'This sheet, or every sheet, page by page as it prints'), h('div', {}, h('button', { class: 'k-btn', onclick: () => sheetPdf(false) }, icon('document'), 'Save this sheet'), ' ', h('button', { class: 'k-btn', onclick: () => sheetPdf(true) }, 'Save all sheets')),
      h('h2', { style: { margin: '16px 0 0' } }, 'CSV'), h('p', { style: { margin: 0 } }, 'The values of this sheet as plain text, for other programs. Formats and formulas are left out.'), h('div', {}, h('button', { class: 'k-btn', onclick: () => save(true, 'csv') }, icon('export'), 'Export as CSV')))) }, '-',
    { id: 'options', label: 'Options', icon: 'settings', end: true, body: optionsPage },
  ], first, { required });
}
function blankThumb() {
  const s = svg('svg', { viewBox: '0 0 160 110', width: '100%', height: '100%', preserveAspectRatio: 'none' });
  for (let i = 1; i < 11; i++) s.append(svg('path', { d: `M0 ${i * 10 + .5}H160M${i * 32 + .5} 0V110`, stroke: '#e1e3e3', fill: 'none', 'vector-effect': 'non-scaling-stroke' }));
  s.append(svg('rect', { x: .75, y: .75, width: 31, height: 9.500, fill: 'none', stroke: '#a3205f', 'stroke-width': 1.5 }));
  return s;
}
const prefs = { stats: ['average', 'count', 'sum'], enter: 'down', ...JSON.parse(localStorage.getItem('gridwell') || '{}') };
const keepPrefs = () => localStorage.setItem('gridwell', JSON.stringify(prefs));
function optionsPage(m) {
  m.append(h('h1', {}, 'Options'), h('h2', { style: { marginTop: 0 } }, 'Status bar shows'), ...Object.entries(STATS).map(([k, v]) => h('label', { class: 'k-check' }, h('input', { type: 'checkbox', checked: prefs.stats.includes(k), onchange: e => { toggleStat(k, e.target.checked); } }), v)),
    h('h2', {}, 'Work kept for you'), h('p', { style: { maxWidth: '60ch' } }, 'While a workbook has unsaved changes, a copy is kept every 20 seconds. If Gridwell stops unexpectedly, it offers that copy the next time it starts.'), Kit.about());
}
window.__TAURI__.event.listen('ask-close', async () => { if (await mayLeave()) invoke('leave'); });
setInterval(() => { if (status.dirty) invoke('rescue').catch(e => toast(`The safety copy could not be kept. ${e}`, { error: true })); }, 20000);

// ---- Status bar ----
const zoomer = Kit.zoomer(z => setZoom(z), { min: 25, max: 400 });
$('status').append(zoomer.el);
const STATS = { average: 'Average', count: 'Count', numbers: 'Numerical count', min: 'Minimum', max: 'Maximum', sum: 'Sum' };
let lastStats = null;
function toggleStat(k, on) { prefs.stats = Object.keys(STATS).filter(x => x === k ? on : prefs.stats.includes(x)); keepPrefs(); showStats(); }
function showStats(s = lastStats) { lastStats = s; $('stats').replaceChildren(...(!s || s.count < 2 ? [] : Object.keys(STATS).filter(k => prefs.stats.includes(k) && (s.numbers || k === 'count')).map(k => h('span', {}, `${STATS[k]}: ${s[k]}`)))); }
const statMenu = e => menu(e ? { x: e.clientX, y: e.clientY - 220 } : $('stats'), Object.entries(STATS).map(([k, v]) => ({ label: v, checked: prefs.stats.includes(k), run: () => toggleStat(k, !prefs.stats.includes(k)) })));
$('stats').onclick = () => statMenu(); $('status').addEventListener('contextmenu', statMenu);
addEventListener('selected', e => { showStats(e.detail); showState(); });

// ---- Formula bar ----
for (const [id, i] of [['wheremore', 'down'], ['cancel', 'close'], ['enter', 'check'], ['fx', 'function'], ['taller', 'down']]) $(id).append(icon(i));
$('wheremore').firstChild.style.fontSize = $('taller').firstChild.style.fontSize = '10px';
for (const id of ['cancel', 'enter', 'fx', 'taller', 'wheremore', 'add', 'allsheets', 'stats']) $(id).addEventListener('mousedown', e => e.preventDefault());
$('cancel').onclick = () => editing && cancel(); $('enter').onclick = () => commit(); $('fx').onclick = () => run('fx');
const tallBar = () => $('formula').classList.toggle('tall'); $('taller').onclick = tallBar;
$('wheremore').onclick = () => menu($('wherebox'), names.length ? names.map(n => ({ label: n.name, run: () => jumpTo(n.name) })) : [{ label: 'No names yet', disabled: true }, { label: 'Define name…', run: () => run('defineName') }]);
$('where').onfocus = () => $('where').select();
$('where').onblur = () => drawSelection();
$('where').onkeydown = e => { e.stopPropagation(); if (e.key === 'Enter') { const v = $('where').value; focusGrid(); jumpTo(v, true); } if (e.key === 'Escape') focusGrid(); };
/** Goes to a cell, an area or a name. A new word becomes the name of the selected cells. */
async function jumpTo(text, naming) {
  const cut = text.lastIndexOf('!'), on = cut > 0 ? sheets.findIndex(n => n.toLowerCase() === text.slice(0, cut).replace(/^'|'$/g, '').replace(/''/g, "'").toLowerCase()) : sheet, s = parseRect(text.slice(cut + 1));
  if (s && on >= 0) return go2(on, s);
  const n = names.find(n => n.name.toLowerCase() === text.trim().toLowerCase());
  if (n?.area) return go2(n.area[0], n.area[1]);
  if (naming && /^[\p{L}_][\p{L}\w.]*$/u.test(text.trim())) return task('set_name', { old: null, name: text.trim(), refers: '=' + quoted(sheets[sheet]) + absName(selection()) });
  toast(`There is no cell or name called “${text}”`, { error: true });
}

// ---- Tables and PivotTables ----
const listIndex = () => (info.lists || []).findIndex(l => inside(l.rect, at.r, at.c)), listHere = () => info.lists?.[listIndex()];
async function listCommand(id) {
  const index = listIndex(), l = info.lists[index];
  if (!l) return toast('Click a cell in the table first', { error: true });
  if (id === 'listRow') { const r = await task('list_row', { index }); if (r.status?.rect) { reveal({ r: r.status.rect.r0, c: r.status.rect.c0 }); selectRect(r.status.rect); } }
  if (id === 'listTotals') return task('list_totals', { index, on: !l.totals });
  if (id === 'listFilter') return run('filter');
  if (id === 'listDrop') return task('list_drop', { index }).then(r => r.ok && toast('The cells stay as they are, but no longer grow as a table'));
  if (id === 'listName') { const f = await form({ title: 'Table name', intro: `Formulas can use it, as in =SUM(${l.name}[Amount])`, fields: [{ id: 'name', label: 'Name', value: l.name }] }); if (f) task('list_name', { index, name: f.name }); }
  if (id === 'listSize') { const f = await form({ title: 'Change size', intro: 'The headings stay in the same row', fields: [{ id: 'at', label: 'New area', value: rectName(l.rect) }] }), rect = f && rangeFrom(f.at); if (rect) task('list_size', { index, rect }); }
}


// ---- Charts and pictures ----
var chosen = null;                                  // { chart: i }, { picture: i } or { slicer: i }; read by the other files
const lifted = () => chosenChart() || info.pictures[chosen.picture] || chosenShape();
const chosenChart = () => chosen?.chart !== undefined ? info.charts[chosen.chart]?.chart : null;
function choose(what) {
  if (JSON.stringify(what) === JSON.stringify(chosen)) return;
  chosen = what;
  document.querySelectorAll('.pane .chosen, #content .chosen').forEach(d => d.classList.remove('chosen'));
  for (const [type, i] of Object.entries(what || {})) grid.querySelectorAll(`[data-${type}="${i}"]`).forEach(d => d.classList.add('chosen'));
  ribbon.context('chart', what?.chart !== undefined, true);
  if (sheets.length) { showChart(); showSlicer(); showShape(); drawSelection(); }
}
function deleteChosen() { const c = chosen; choose(null); return c.shape !== undefined ? task('delete_shape', { index: c.shape }) : c.slicer !== undefined ? task('delete_slicer', { index: c.slicer }) : c.chart !== undefined ? act('deleteChart', { index: c.chart }) : task('delete_picture', { index: c.picture }); }
const saveChart = (i, patch) => act('setChart', { index: i, chart: { ...info.charts[i].chart, ...patch } });
const movePicture = (i, patch) => { const { r, c, dx, dy, w, h: t } = { ...info.pictures[i], ...patch }; return task('move_picture', { index: i, r, c, dx, dy, w, h: t }); };
function nudgeChosen([dr, dc]) { const s = chosenSlicer(); if (s) return setSlicer({ x: Math.max(0, s.x + dc * 4), y: Math.max(0, s.y + dr * 4) }); const o = lifted(), p = anchor(left[o.c] + (o.dx + dc * 4) * Z, topOf(o.r) + (o.dy + dr * 4) * Z); return chosen.shape !== undefined ? setShape(p) : chosen.chart !== undefined ? saveChart(chosen.chart, p) : movePicture(chosen.picture, p); }
/** Turns a position in the sheet into a cell and the distance from its corner. */
function anchor(x, y) { x = Math.max(0, x); y = Math.max(0, y); const r = rowAt(y), c = colAt(x); return { r, c, dx: Math.round((x - left[c]) / Z), dy: Math.round((y - topOf(r)) / Z) }; }
async function addChart(kind, more = {}) {
  const s = listArea();
  if (s.r1 === s.r0 && s.c1 === s.c0) return toast('Select the cells to draw, with their headings, and choose the chart again', { error: true });
  // To the right of the data, or as close as fits on screen; moved a little rather than covering another chart.
  const x = clamp(left[Math.min(COLS, s.c1 + 1)] + 24, scroll.scrollLeft + frozen().w + 8, scroll.scrollLeft + Math.max(8, scroll.clientWidth - 500 * Z)), y = Math.max(scroll.scrollTop + frozen().h + 24, topOf(s.r0));
  let off = 0;
  while (info.charts.some(({ chart: o }) => Math.abs(left[o.c] + o.dx * Z - x - off) < 12 && Math.abs(topOf(o.r) + o.dy * Z - y - off) < 12)) off += 28;
  const r = await act('setChart', { index: null, chart: { kind, title: '', data: s, w: 480, h: 300, stacked: false, x_title: '', y_title: '', legend: '', labels: false, ...more, ...anchor(x + off, y + off) } });
  if (r.ok) choose({ chart: info.charts.length - 1 });
  return r;
}
const tipBox = document.body.appendChild(h('div', { id: 'tip', hidden: true }));
function tip(e, heading, list) {
  tipBox.hidden = !list;
  if (!list) return;
  tipBox.replaceChildren(h('div', {}, heading), ...list.map(r => h('p', {}, h('i', { style: { background: r.color } }), h('b', {}, r.value || 'No value'), h('span', {}, r.name))));
  tipBox.style.left = clamp(e.clientX + 14, 4, innerWidth - tipBox.offsetWidth - 4) + 'px'; tipBox.style.top = clamp(e.clientY + 14, 4, innerHeight - tipBox.offsetHeight - 4) + 'px';
}
const urls = new Map();
function pictureUrl(s, i, p) {
  const k = [p.name, p.w, i, s, sheets[s]].join('|');
  if (!urls.has(k)) { urls.set(k, ''); invoke('picture', { sheet: s, index: i }).then(b => { const type = /\.png$/i.test(p.name) ? 'image/png' : /\.gif$/i.test(p.name) ? 'image/gif' : 'image/jpeg'; urls.set(k, URL.createObjectURL(new Blob([b], { type }))); drawObjects(); }); }
  return urls.get(k);
}
let drawnObjects = '';
function drawObjects() {
  const now = JSON.stringify([info.charts, info.pictures, info.slicers, info.shapes, Z, left[1], urls.size, [...urls.values()], shape(info)]);
  if (now === drawnObjects) return;
  drawnObjects = now;
  const make = (o, i, type) => {
    const d = div(type + (chosen?.[type] === i ? ' chosen' : '')), size = div('resize'), body = d.appendChild(div('body'));
    d.dataset[type] = i; body.style.height = '100%'; d.append(size);
    let x = type === 'slicer' ? o.x * Z : left[o.c] + o.dx * Z, y = type === 'slicer' ? o.y * Z : topOf(o.r) + o.dy * Z, w = o.w, t = o.h;
    const lay = () => { place(d, x, y, w * Z, t * Z); if (type === 'shape') { Object.assign(body.style, { width: w + 'px', height: t + 'px' }); d.style.setProperty('--z', Z); drawShape(body, { ...o, w, h: t }); } if (type === 'slicer') Object.assign(body.style, { width: w + 'px', height: t + 'px', transform: `scale(${Z})` }); if (type === 'chart') drawChart(body, o, info.charts[i].data, w, t, tip); };
    if (type === 'slicer') drawSlicer(body, o, i);
    if (type === 'picture') { const u = pictureUrl(sheet, i, o); if (u) body.append(h('img', { src: u, alt: o.name, draggable: 'false' })); }
    d.addEventListener('pointerdown', async e => {
      e.preventDefault(); e.stopPropagation(); closePops();
      document.activeElement?.classList.contains('words') && document.activeElement.blur();
      const s0 = { x, y, w, t }, grow = e.target === size;
      let moved = false, up = false;
      addEventListener('pointerup', () => { up = true; }, { once: true });
      if (!await commit()) return;
      choose({ [type]: i }); focusGrid();
      if (e.button || up) return;
      drag(m => {
        const dx = m.clientX - e.clientX, dy = m.clientY - e.clientY;
        if (!moved && Math.hypot(dx, dy) < 4) return;
        moved = true; tip();
        if (grow && type === 'shape') { const least = isLine(o) ? 0 : 8; w = clamp(s0.w + dx / Z, least, 2400); t = clamp(s0.t + dy / Z, least, 2000); if (m.shiftKey && !isLine(o)) t = w * s0.t / s0.w; lay(); }
        else if (grow) { w = clamp(s0.w + dx / Z, 40, 2400); t = clamp(s0.t + dy / Z, 30, 2000); if (type === 'chart') { w = Math.max(200, w); t = Math.max(140, t); } else if (type === 'slicer') { w = Math.max(60, w); t = Math.max(40, t); } else if (!m.shiftKey) t = w * s0.t / s0.w; lay(); }
        else { x = Math.max(0, s0.x + dx); y = Math.max(0, s0.y + dy); place(d, x, y, w * Z, t * Z); }
      }, () => { if (moved && type === 'slicer') moveSlicer(i, { x: Math.round(x / Z), y: Math.round(y / Z), w: Math.round(w), h: Math.round(t) }); else if (moved) { const p = { w: Math.round(w), h: Math.round(t), ...anchor(x, y) }; type === 'chart' ? saveChart(i, p) : type === 'shape' ? setShape(p, i) : movePicture(i, p); } });
    });
    d.addEventListener('dblclick', e => { if (type === 'shape') { if (!isLine(o)) editShape(i); } else if (type === 'chart') openPart(e.target.closest('[data-part]')?.dataset.part); else if (type === 'slicer') run('slicerSettings'); });
    d.addEventListener('contextmenu', e => { e.stopPropagation(); e.preventDefault(); choose({ [type]: i }); menu({ x: e.clientX, y: e.clientY }, type === 'slicer' ? slicerItems(i) : type === 'shape' ? shapeMenu(i) : type === 'chart' ? chartMenu(i, e.target.closest('[data-part]')?.dataset.part) : [{ label: 'Delete', icon: 'delete', run: deleteChosen }]); });
    lay();
    return d;
  };
  // Frozen panes cover the sheet, so they get their own copy.
  for (const [p] of panes()) p.objects.replaceChildren(...info.charts.map((x, i) => make(x.chart, i, 'chart')), ...info.pictures.map((o, i) => make(o, i, 'picture')), ...info.shapes.map((o, i) => make(o, i, 'shape')), ...info.slicers.map((o, i) => make(o, i, 'slicer')));
}
/** The kinds of chart, each with its variants; `only` gives the variants of these kinds in one list. */
function chartItems(pick, only) {
  const kinds = [['column', 'Column', 'chart', 3], ['bar', 'Bar', 'hbar', 3], ['line', 'Line', 'chartLine', 3], ['area', 'Area', 'area', 3], ['pie', 'Pie', 'chartPie'], ['doughnut', 'Doughnut', 'doughnut'], ['scatter', 'Scatter', 'scatter']];
  const variants = ([kind, name, i, many]) => (many ? [kind === 'column' || kind === 'bar' ? `Clustered ${kind}` : name, `Stacked ${kind}`, `100% stacked ${kind}`] : [name]).map((label, n) => ({ label, icon: i, run: () => pick({ kind, stacked: n > 0, percent: n > 1 }) }));
  return only ? kinds.filter(k => only.includes(k[0])).flatMap(variants) : kinds.map(k => k[3] ? { label: k[1], icon: k[2], items: variants(k) } : variants(k)[0]);
}
const comboItems = pick => [['Clustered column and line', ['column', 'line']], ['Clustered column and line on secondary axis', ['column', 'line'], true], ['Stacked area and clustered column', ['area', 'column']]].map(([label, [a, b], second]) => ({ label, icon: 'combo', run: () => pick({ kind: 'combo', parts: [{ kind: a, stacked: a === 'area' }, { kind: b, second: !!second }] }) }));
const typeItems = i => [...chartItems(k => saveChart(i, k)), { label: 'Combined', icon: 'combo', items: [...comboItems(k => saveChart(i, k)), '-', { label: 'Choose for each series…', run: () => run('seriesType') }] }];
async function addPicture(file) {
  if (file.size > 20e6) return toast('That picture is larger than 20 MB. Make it smaller and try again.', { error: true });
  let img;
  try { img = await createImageBitmap(file); } catch { return toast('That file could not be read as a picture. Use PNG, JPEG or GIF.', { error: true }); }
  const k = Math.min(1, 480 / img.width, 400 / img.height), data = [...new Uint8Array(await file.arrayBuffer())];
  const r = await change('add_picture', { sheet, r: at.r, c: at.c, name: file.name || 'picture.png', data, w: Math.round(img.width * k), h: Math.round(img.height * k) });
  if (r.ok) choose({ picture: info.pictures.length - 1 });
}

// ---- Filter ----
async function openFilter(col, near) {
  const rect = info.filter.rect, list = await invoke('filter_choices', { sheet, col });
  const boxes = list.map(c => h('label', { class: 'k-check' }, h('input', { type: 'checkbox', checked: c.shown }), h('span', {}, c.text === '' ? '(Blanks)' : c.text))), tick = l => l.firstChild;
  const all = h('input', { type: 'checkbox' }), ok = h('button', { class: 'k-btn primary', type: 'submit' }, 'OK');
  const sync = () => { const n = boxes.filter(b => tick(b).checked).length; all.checked = n === boxes.length; all.indeterminate = n > 0 && n < boxes.length; ok.disabled = !n; };
  all.onchange = () => { boxes.forEach(b => { if (!b.hidden) tick(b).checked = all.checked; }); sync(); };
  // Searching keeps only what matches, as in Excel.
  const search = h('input', { class: 'k-field', placeholder: 'Search', 'aria-label': 'Search', style: { width: '100%' }, oninput: () => { const t = search.value.toLowerCase(); boxes.forEach(b => { b.hidden = !b.textContent.toLowerCase().includes(t); tick(b).checked = t ? !b.hidden : list[boxes.indexOf(b)].shown; }); sync(); } });
  let close;
  const body = { ...rect, r0: rect.r0 }, sortIt = asc => { close(); task('sort_by', { rect: body, keys: [[col, asc]], headings: true }); }, numeric = list.filter(c => c.text !== '').every(c => /\d/.test(c.text)) && list.length > 0;
  const rule = (op, label, two_) => ({ label, run: async () => {
    const plain = ['above', 'below'].includes(op), n = ['top', 'bottom'].includes(op);
    const f = plain ? { a: '', b: '' } : await form({ title: `Filter: ${label.replace('…', '').toLowerCase()}`, fields: [{ id: 'a', label: n ? 'How many' : two_ ? 'From' : 'Value', type: n ? 'number' : 'text', value: n ? 10 : '' }, two_ && { id: 'b', label: 'To' }].filter(Boolean) });
    if (f) task('filter_rule', { col, op, a: String(f.a), b: String(f.b ?? '') });
  } });
  const rules = numeric ? [rule('eq', 'Equals…'), rule('ne', 'Does not equal…'), rule('gt', 'Greater than…'), rule('ge', 'Greater than or equal to…'), rule('lt', 'Less than…'), rule('le', 'Less than or equal to…'), rule('between', 'Between…', true), '-', rule('top', 'Top 10…'), rule('bottom', 'Bottom 10…'), rule('above', 'Above average'), rule('below', 'Below average')]
    : [rule('eq', 'Equals…'), rule('ne', 'Does not equal…'), rule('begins', 'Begins with…'), rule('ends', 'Ends with…'), rule('contains', 'Contains…'), rule('notcontains', 'Does not contain…')];
  const item = (label, i, fn, off) => h('button', { type: 'button', class: 'k-item', disabled: !!off, onclick: fn }, icon(i), label);
  const more = item(numeric ? 'Number filters' : 'Text filters', 'filter', () => { const b = more.getBoundingClientRect(); menu({ x: b.right, y: b.top }, rules); });
  const panel = h('form', { class: 'filter', onsubmit: e => { e.preventDefault(); close(); act('filter', { col, excluded: list.filter((c, i) => !tick(boxes[i]).checked).map(c => c.text) }); } },
    item(numeric ? 'Sort smallest to largest' : 'Sort A to Z', 'sortUp', () => sortIt(true)), item(numeric ? 'Sort largest to smallest' : 'Sort Z to A', 'sortDown', () => sortIt(false)), more, item('Clear filter from this column', 'clear', () => { close(); act('filter', { col, excluded: [] }); }, !(info.filter.excluded?.[col] || info.filter.rules?.[col])),
    h('div', { style: { marginTop: '8px' } }, search), h('div', { class: 'list', onchange: sync }, h('label', { class: 'k-check' }, all, h('span', {}, '(Select all)')), boxes), h('footer', {}, ok, h('button', { class: 'k-btn', type: 'button', onclick: () => close() }, 'Cancel')));
  panel.addEventListener('keydown', e => { e.stopPropagation(); if (e.key === 'Escape') close(); });
  sync();
  close = flyout(near || document.querySelector(`[data-drop="${col}"]`) || { x: innerWidth / 2, y: 200 }, panel, { pad: true, onclose: focusGrid });
  search.focus();
}

// ---- Spelling ----
/** Checks the words that were typed on this sheet, from the active cell on. */
async function spellCheck() {
  await queue; const s = sheet, list = await invoke('words', { sheet: s }), first = list.findIndex(([r, c]) => r > at.r || r === at.r && c >= at.c);
  Kit.speller({ host: document.querySelector('#sheet'), from: () => ({ i: Math.max(0, first), a: 0 }), texts: async () => { await queue; return (await invoke('words', { sheet: s })).map(([r, c, text]) => ({ key: `${r},${c}`, text: text.replace(/\n/g, ' ') })); },
    show: async key => { if (sheet !== s) await go(s); const [r, c] = key.split(',').map(Number); goTo({ r0: r, r1: r, c0: c, c1: c }); },
    change: async (l, w) => { await queue; const now = new Map((await invoke('words', { sheet: s })).map(([r, c, t]) => [`${r},${c}`, t])); for (const x of l.slice().reverse()) { const t = now.get(x.key); now.set(x.key, t.slice(0, x.a) + w + t.slice(x.b)); } await change('several', { sheet: s, steps: [...new Set(l.map(x => x.key))].map(k => { const [r, c] = k.split(',').map(Number); return { step: 'enter', rect: { r0: r, r1: r, c0: c, c1: c }, r, c, input: now.get(k) }; }) }); } });
}

// ---- Right-click menus ----
$('sheet').addEventListener('contextmenu', async e => {
  if (e.target.closest('.chart, .picture, .shape, #findbar, #watch, #edit') && editing || !await commit()) return;
  const head = e.target.closest('.head');
  let s = selection(), kind = 'cell';
  if (head?.dataset.c !== undefined) { const c = +head.dataset.c; kind = 'col'; if (!areas().some(s => wholeCols(s) && c >= s.c0 && c <= s.c1)) selectRect({ r0: 0, r1: MAX_ROWS - 1, c0: c, c1: c }); }
  else if (head) { const r = +head.dataset.r; kind = 'row'; if (!areas().some(s => wholeRows(s) && r >= s.r0 && r <= s.r1)) selectRect({ r0: r, r1: r, c0: 0, c1: COLS - 1 }); }
  else if (grid.contains(e.target)) { const p = cellAt(e); if (!areas().some(a => inside(a, p.r, p.c))) await moveTo(p.r, p.c); } else return;
  hideHint();
  s = selection();
  if (kind === 'cell' && pivotIndex() >= 0) return menu({ x: e.clientX, y: e.clientY }, pivotMenu());
  const n = s.r1 - s.r0 + 1, m = s.c1 - s.c0 + 1, k = key(at.r, at.c), note = info.notes.some(x => key(x[0], x[1]) === k), link = linkAt(at.r, at.c);
  menu({ x: e.clientX, y: e.clientY }, [
    { label: 'Cut', icon: 'cut', keys: 'Ctrl+X', run: () => copyCells(true) }, { label: 'Copy', icon: 'copy', keys: 'Ctrl+C', run: () => copyCells(false) }, { label: 'Paste', icon: 'paste', keys: 'Ctrl+V', run: () => pasteButton() }, { label: 'Paste special', items: pasteItems() }, '-',
    ...(kind === 'col' ? [...sortItems(), { label: info.filter ? 'Remove the filter' : 'Create a filter', icon: 'filter', run: () => run('filter') }, '-', { label: 'Insert', icon: 'add', run: () => insert(false, s.c0, m) }, { label: 'Delete', icon: 'delete', run: () => removeAll(false) }] : kind === 'row' ? [{ label: 'Insert', icon: 'add', run: () => insert(true, s.r0, n) }, { label: 'Delete', icon: 'delete', run: () => removeAll(true) }]
      : [{ label: 'Insert', icon: 'add', items: insertItems() }, { label: 'Delete', icon: 'delete', items: deleteItems() }]),
    { label: 'Clear contents', icon: 'clear', keys: 'Delete', run: clearCells }, '-',
    ...(kind === 'cell' ? [about.spark && { label: 'Sparklines', icon: 'sparkLine', items: [{ label: 'Edit data of the group…', run: () => sparkData(true) }, { label: 'Edit data of this sparkline…', run: () => sparkData(false) }, '-', { label: 'Group', run: () => run('sparkJoin') }, { label: 'Ungroup', run: () => run('sparkPart') }, '-', { label: 'Clear selected sparklines', run: () => clearSparks(false) }, { label: 'Clear selected sparkline groups', run: () => clearSparks(true) }] }, { label: 'Filter', icon: 'filter', run: () => run('filter') }, { label: 'Sort', icon: 'sort', items: sortItems() }, '-', { label: note ? 'Edit note' : 'New note', icon: 'comment', keys: 'Shift+F2', run: () => run('note') }, note && { label: 'Delete note', run: () => task('note', { r: at.r, c: at.c, text: null }) }, { label: 'Format cells…', icon: 'formatCells', keys: 'Ctrl+1', run: () => run('formatCells') }, about.list && { label: 'Pick from list…', keys: 'Alt+Down', run: pickFromList }, { label: 'Define name…', icon: 'name', run: () => run('defineName') }, { label: link ? 'Edit link…' : 'Link…', icon: 'link', keys: 'Ctrl+K', run: () => run('link') }, link && { label: 'Open link', run: () => openLink(link) }, link && { label: 'Remove link', run: () => task('link', { r: at.r, c: at.c, to: null, text: null }) }]
      : kind === 'col' ? [{ label: 'Format cells…', icon: 'formatCells', keys: 'Ctrl+1', run: () => run('formatCells') }, { label: 'Column width…', run: () => run('colWidth') }, { label: 'Autofit column width', run: () => autofit(true, s.c0, s.c1) }, { label: 'Hide', icon: 'hide', run: hideColumns }, { label: 'Unhide', icon: 'view', run: () => showHidden(false) }]
      : [{ label: 'Format cells…', icon: 'formatCells', keys: 'Ctrl+1', run: () => run('formatCells') }, { label: 'Row height…', run: () => run('rowHeight') }, { label: 'Autofit row height', run: () => autofit(false, s.r0, s.r1) }, { label: 'Hide', icon: 'hide', run: hideRows }, { label: 'Unhide', icon: 'view', run: () => showHidden(true) }]),
  ].filter(Boolean));
});
function openLink(to) {
  if (/^#/.test(to)) return jumpTo(to.slice(1));
  if (!/^(https?|mailto):/i.test(to)) return toast('Only web and mail links can be opened', { error: true });
  window.open(to, '_blank');
}
const pasteItems = () => [['all', 'Paste'], ['values', 'Values'], ['numbers', 'Values and number formats'], ['formulas', 'Formulas'], ['formats', 'Formatting'], ['plain', 'All but borders'], ['widths', 'Column widths']].map(([what, label]) => ({ label, run: () => run('paste:' + what) })).concat([{ label: 'Transpose', run: () => run('paste:transpose') }, { label: 'Link', disabled: !ants, run: () => pasteLink() }, '-', { label: 'Paste special…', run: () => run('pasteSpecial') }]);
const shiftItems = remove_ => remove_ ? [{ label: 'Delete cells, shift left', run: () => slide(false, true) }, { label: 'Delete cells, shift up', run: () => slide(true, true) }, '-'] : [{ label: 'Insert cells, shift right', run: () => slide(false, false) }, { label: 'Insert cells, shift down', run: () => slide(true, false) }, '-'];
const insertItems = () => { const s = selection(), n = Math.min(s.r1 - s.r0 + 1, 100000), m = Math.min(s.c1 - s.c0 + 1, 1000); return [...shiftItems(false), { label: `Insert ${n > 1 ? n + ' ' : ''}sheet row${n > 1 ? 's' : ''}`, icon: 'rows', run: () => insert(true, s.r0, n) }, { label: `Insert ${m > 1 ? m + ' ' : ''}sheet column${m > 1 ? 's' : ''}`, icon: 'columns', run: () => insert(false, s.c0, m) }, '-', { label: 'Insert sheet', icon: 'sheetAdd', keys: 'Shift+F11', run: () => run('addSheet') }]; };
const deleteItems = () => [...shiftItems(true), { label: 'Delete sheet rows', icon: 'rows', run: () => removeAll(true) }, { label: 'Delete sheet columns', icon: 'columns', run: () => removeAll(false) }, '-', { label: 'Delete sheet', icon: 'delete', disabled: sheets.length < 2, run: () => deleteSheet(sheet) }];
const sortItems = () => [{ label: 'Sort A to Z', icon: 'sortUp', run: () => run('sortUp') }, { label: 'Sort Z to A', icon: 'sortDown', run: () => run('sortDown') }, { label: 'Custom sort…', icon: 'sort', run: () => run('sort') }];
/** Sorts the list around the cell. The top row counts as headings when it is text over numbers, or is filtered or bold. */
/** What sorting works on, and whether its first row holds headings. With a whole column selected, that is the list the column belongs to: its rows stay together. */
async function sortWhat() {
  if (info.filter && inside(info.filter.rect, at.r, at.c)) return [info.filter.rect, true];
  if (wholeCols(selection())) return invoke('sort_area', { sheet, col: at.c });
  const s = listArea(); return [s, hasHeadings(s)];
}
async function sortNow(asc) {
  const whole = wholeCols(selection()), col = at.c; let s, headings;
  try { [s, headings] = await sortWhat(); } catch (e) { return toast(String(e), { error: true }); }
  const r = await task('sort_by', { rect: s, keys: [[clamp(at.c, s.c0, s.c1), asc]], headings });
  if (whole && r.status) toast(`Rows ${s.r0 + 1 + headings} to ${s.r1 + 1} are sorted by column ${colName(col)}`, { action: 'Undo', run: () => run('undo') });
  return r;
}
function hasHeadings(s) {
  if (s.r1 <= s.r0) return false;
  if (info.filter && info.filter.rect.r0 === s.r0) return true;
  const row = r => Array.from({ length: Math.min(40, s.c1 - s.c0 + 1) }, (_, i) => cells.get(key(r, s.c0 + i))), top = row(s.r0), next = row(s.r0 + 1);
  if (!top.some(Boolean) || top.some(x => x && x.kind === 'number')) return false;
  return next.some(x => x?.kind === 'number') || top.every(x => !x || x.kind === 'empty' || x.fmt.bold);
}

// ---- Ribbon ----
const FONTS = ['Calibri', 'Aptos', 'Arial', 'Bahnschrift', 'Cambria', 'Candara', 'Cascadia Mono', 'Comic Sans MS', 'Consolas', 'Constantia', 'Corbel', 'Courier New', 'Georgia', 'Segoe UI', 'Sitka Text', 'Tahoma', 'Times New Roman', 'Trebuchet MS', 'Verdana'];
const NUMS = [['general', 'General', { num: 'general', decimals: null, code: null }], ['number', 'Number', { num: 'number', decimals: 2 }], ['currency', 'Currency', { num: 'currency', decimals: 2 }], ['accounting', 'Accounting', { num: 'custom', code: '_-$* #,##0.00_-;-$* #,##0.00_-;_-$* "-"??_-;_-@_-' }], ['date', 'Short date', { num: 'date' }], ['long', 'Long date', { num: 'custom', code: 'dddd, d mmmm yyyy' }], ['time', 'Time', { num: 'custom', code: 'hh:mm:ss' }], ['percent', 'Percentage', { num: 'percent', decimals: 2 }], ['fraction', 'Fraction', { num: 'custom', code: '# ?/?' }], ['science', 'Scientific', { num: 'custom', code: '0.00E+00' }], ['text', 'Text', { num: 'custom', code: '@' }]];
const numNow = f => { const c = NUMS.find(n => f.num === 'custom' ? n[2].code === f.code : n[0] === (f.num || 'general')); return c ? c[0] : 'custom'; };
const cmd = (id, label, i, keys, more = {}) => ({ id, label, icon: i, keys, ...more }), big = (id, label, i, more = {}) => ({ id, label, icon: i, size: 'large', ...more }), small = (id, label, i, more = {}) => ({ id, label, icon: i, size: 'small', ...more });
const lineNow = { style: 'thin', color: null };
const LINE_NAMES = { thin: 'Thin', medium: 'Medium', thick: 'Thick', dashed: 'Dashed', dotted: 'Dotted', double: 'Double' };
// Which lines of a small table each border sets: the four sides, and h and v between the cells.
const BORDERS = [['all', 'All borders', 'trblhv'], ['inside', 'Inside borders', 'hv'], ['horizontal', 'Horizontal borders', 'h'], ['vertical', 'Vertical borders', 'v'], ['outline', 'Outside borders', 'trbl'], ['left', 'Left border', 'l'], ['top', 'Top border', 't'], ['right', 'Right border', 'r'], ['bottom', 'Bottom border', 'b'], ['none', 'No border', '']];
function borderIcon(on) {
  const ns = 'http://www.w3.org/2000/svg', s = document.createElementNS(ns, 'svg'); s.setAttribute('viewBox', '0 0 16 16');
  // The solid lines come last, so they lie over the dotted ones.
  for (const [k, d] of Object.entries({ t: 'M2 2.5h12', r: 'M13.5 2v12', b: 'M2 13.5h12', l: 'M2.5 2v12', h: 'M2 8h12', v: 'M8 2v12' }).sort((a, b) => on.includes(a[0]) - on.includes(b[0]))) { const p = document.createElementNS(ns, 'path'); p.setAttribute('d', d); p.setAttribute('class', on.includes(k) ? 'on' : ''); s.append(p); }
  return h('span', { class: 'ic', 'aria-hidden': 'true' }, s);
}
/** Stays open, so several borders can be set one after the other. A new colour or style also changes the border just set. */
const borderItems = () => BORDERS.map(([k, label]) => ({ label, run: () => format({ border: k, ...(k === 'none' ? {} : { line: { ...lineNow } }) }) }));
function borderPanel() {
  let last = null;
  const put = b => { last = b; return format({ border: b, ...(b === 'none' ? {} : { line: { ...lineNow } }) }); }, again = () => { show(); if (last && last !== 'none') put(last); };
  const sample = style => h('i', { class: 'line', style: { borderTop: `${CSS_LINE[style]} currentColor` } }), ink = h('i', { class: 'ink' }), line = h('span', { class: 'linebox' });
  const show = () => { ink.style.background = lineNow.color ? '#' + lineNow.color : 'currentColor'; line.replaceChildren(sample(lineNow.style)); };
  const arrow = () => Object.assign(icon('down'), { className: 'ic drop' });
  const hue = h('button', { class: 'k-cmd', 'aria-label': 'Line colour', 'data-tip': 'Line colour', 'aria-haspopup': 'true', onclick: () => Kit.colors(hue, { level: 1, value: lineNow.color && '#' + lineNow.color, pick: c => { lineNow.color = hex(c); again(); } }) }, h('span', { class: 'pen' }, icon('edit'), ink), arrow());
  const kind = h('button', { class: 'k-cmd', 'aria-label': 'Line style', 'data-tip': 'Line style', 'aria-haspopup': 'true', onclick: () => { const shut = Kit.flyout(kind, h('div', { class: 'linelist' }, Object.entries(LINE_NAMES).map(([k, label]) => h('button', { class: 'k-item', 'aria-label': label, 'aria-pressed': String(lineNow.style === k), onclick: () => { lineNow.style = k; shut(); again(); } }, sample(k), h('span', {}, label)))), { level: 1, pad: false }); } }, line, arrow());
  show();
  const box = h('div', { class: 'borders' }, h('div', { class: 'where' }, BORDERS.map(([k, label, on]) => h('button', { class: 'k-cmd', 'aria-label': label, 'data-tip': label, onclick: () => put(k) }, borderIcon(on)))), h('div', { class: 'how' }, hue, kind), h('button', { class: 'k-item', onclick: () => { Kit.closePops(); formatDialog('Border'); } }, 'More borders…'));
  // The cells keep the keyboard while the mouse is used here.
  box.addEventListener('pointerdown', e => e.preventDefault());
  return box;
}
const wrapMerge = [{ label: 'Merge and centre', run: () => merge('center') }, { label: 'Merge across', run: () => merge('across') }, { label: 'Merge cells', run: () => merge('merge') }, { label: 'Unmerge cells', run: () => merge('none') }];
async function merge(mode) {
  const s = selection();
  if (mode !== 'none' && isOne(s)) { if (mode === 'center' && mergeAt(at.r, at.c)) return task('merge', { rect: s, mode: 'none' }); return toast('Select at least two cells to merge', { error: true }); }
  let full = 0;
  for (const c of cells.values()) if (inside(s, c.r, c.c) && c.kind !== 'empty') full++;
  if (mode !== 'none' && full > 1 && !await confirmBox('Merge these cells?', 'Only the value in the upper-left cell is kept.', 'Merge')) return;
  return task('merge', { rect: s, mode });
}
const CELL_STYLES = [['Normal', { reset: true }], ['Good', { fill: 'C6EFCE', color: '006100' }], ['Neutral', { fill: 'FFEB9C', color: '9C5700' }], ['Bad', { fill: 'FFC7CE', color: '9C0006' }], ['Input', { fill: 'FFCC99', color: '3F3F76', border: 'outline', line: { style: 'thin', color: '7F7F7F' } }], ['Output', { fill: 'F2F2F2', color: '3F3F3F', bold: true, border: 'outline', line: { style: 'thin', color: '3F3F3F' } }], ['Calculation', { fill: 'F2F2F2', color: 'C05A00', bold: true, border: 'outline', line: { style: 'thin', color: '7F7F7F' } }], ['Note', { fill: 'FFFFCC', border: 'outline', line: { style: 'thin', color: 'B2B2B2' } }],
  ['Title', { size: 180, color: '7A1647', bold: true }], ['Heading 1', { size: 150, color: '7A1647', bold: true, border: 'bottom', line: { style: 'thick', color: 'A3205F' } }], ['Heading 2', { size: 130, color: '7A1647', bold: true, border: 'bottom', line: { style: 'medium', color: 'D9A3BF' } }], ['Total', { bold: true, border: 'top', line: { style: 'thin', color: '1B1B1B' } }], ['Light accent', { fill: 'F6E3ED' }], ['Medium accent', { fill: 'DBA0BF' }], ['Accent', { fill: 'A3205F', color: 'FFFFFF' }], ['Explanation', { italic: true, color: '7F7F7F' }]];
const styleTile = ([label, p]) => h('span', { class: 'styletile', style: { background: '#' + (p.fill || 'ffffff'), color: '#' + (p.color || '1b1b1b'), fontWeight: p.bold ? 700 : 400, fontStyle: p.italic ? 'italic' : 'normal', borderBottom: p.border === 'bottom' ? `2px solid #${p.line.color}` : undefined } }, label);
const gallery = (items, cols) => h('div', { class: 'k-tiles', style: { '--cols': cols } }, items.map(([label, tile, fn]) => h('button', { class: 'k-tile', 'data-tip': label, 'aria-label': label, onclick: () => { closePops(); fn(); } }, tile)));
const stylesFlyout = () => { const g = gallery(CELL_STYLES.map(s => [s[0], styleTile(s), () => format(s[1])]), 4); g.style.setProperty('--cols', 4); return g; };
const freezeItems = () => [info.freeze[0] || info.freeze[1] ? { label: 'Unfreeze panes', run: () => act('freeze', { rows: 0, cols: 0 }) } : { label: 'Freeze panes', disabled: !at.r && !at.c, run: () => act('freeze', { rows: at.r, cols: at.c }) }, { label: 'Freeze top row', run: () => act('freeze', { rows: 1, cols: 0 }) }, { label: 'Freeze first column', run: () => act('freeze', { rows: 0, cols: 1 }) }];
const functionMenu = cat => () => Object.entries(FUNCTIONS).filter(f => f[1].category === cat).map(([n, f]) => ({ label: n, run: () => insertFunction(n) }));
const fnButton = (cat, i) => small('cat' + cat, cat, i, { menu: functionMenu(cat) });
const sumItems = [['SUM', 'Sum'], ['AVERAGE', 'Average'], ['COUNT', 'Count numbers'], ['MAX', 'Max'], ['MIN', 'Min']].map(([f, label]) => ({ label, keys: f === 'SUM' ? 'Alt+=' : '', run: () => autoSum(f) })).concat(['-', { label: 'More functions…', run: () => run('fx') }]);
const pageSet = patch => task('page', { page: { ...info.page, ...patch } });

const SIZES = [8, 9, 10, 11, 12, 14, 16, 18, 20, 22, 24, 26, 28, 36, 48, 72];
const ACROSS = [['left', 'Left', 'alignLeft'], ['center', 'Centre', 'alignCenter'], ['right', 'Right', 'alignRight']], UPRIGHT = [['top', 'Top', 'top'], ['middle', 'Middle', 'middle'], ['bottom', 'Bottom', 'bottom']];
const flowItems = () => { const f = current.fmt; return [['Overflow', !f.wrap && !f.shrink, { wrap: false, shrink: false }], ['Wrap', !!f.wrap, { wrap: true, shrink: false }], ['Shrink to fit', !f.wrap && !!f.shrink, { wrap: false, shrink: true }]].map(([label, checked, set]) => ({ label, checked, run: () => format(set) })); };
const turnItems = () => [[0, 'None'], [45, 'Tilt up'], [-45, 'Tilt down'], [255, 'Stack vertically'], [90, 'Rotate up'], [-90, 'Rotate down']].map(([a, label]) => ({ label, checked: (current.fmt.rotate || 0) === a, run: () => format({ rotate: a }) })).concat(['-', { label: 'Custom angle…', run: () => formatDialog('Alignment') }]);
const symbolItems = () => ['$', '€', '£', 'lei', '¥'].map(s => ({ label: s, run: () => format({ num: 'currency', decimals: 2, symbol: s }) }));
const ROWS_ = () => { const s = selection(); return [s.r1 - s.r0 + 1, s.c1 - s.c0 + 1]; }, many = (n, one) => n > 1 ? `${n} ${one}s` : `1 ${one}`;
/** The menus, in the places people know from online spreadsheets. */
const MENUS = [
  { label: 'File', key: 'f', items: () => [
    { label: 'New', icon: 'add', keys: 'Ctrl+N', items: [{ label: 'Blank workbook', run: () => newFile() }, { label: 'From a template…', run: () => filePage('new') }] }, { label: 'Open…', icon: 'folder', keys: 'Ctrl+O', run: () => openFile() }, { label: 'Recent files', run: () => filePage('home') }, '-',
    { label: 'Save', icon: 'save', keys: 'Ctrl+S', run: () => run('save') }, { label: 'Make a copy…', icon: 'copy', keys: 'F12', run: () => run('saveAs') }, { label: 'Download as', icon: 'export', items: [{ label: 'Excel workbook (.xlsx)', run: () => save(true) }, { label: 'PDF, this sheet', run: () => sheetPdf(false) }, { label: 'PDF, all sheets', run: () => sheetPdf(true) }, { label: 'CSV, this sheet', run: () => save(true, 'csv') }] }, { label: 'Rename', icon: 'edit', run: () => ribbon.editTitle() }, '-',
    { label: 'Page setup', icon: 'settings', items: ['pageSetup|All settings…', '-', 'margins', 'orientation', 'paper|Paper size', 'area', 'breaks', 'titles', '-', 'fitWide', 'fitPage', 'printGrid', 'printHead'] }, 'print', '-', { label: 'Settings', icon: 'settings', run: () => filePage('options') }] },
  { label: 'Edit', key: 'e', items: () => [
    'undo', 'redo', '-', 'cut', 'copy', 'paste', 'paste>|Paste special', 'painter|Copy formatting', '-', 'fillMenu', 'clearMenu', { label: 'Delete', icon: 'delete', items: [{ label: 'Cells, shift left', run: () => slide(false, true) }, { label: 'Cells, shift up', run: () => slide(true, true) }, '-', { label: many(ROWS_()[0], 'row'), run: () => removeAll(true) }, { label: many(ROWS_()[1], 'column'), run: () => removeAll(false) }, '-', { label: 'Sheet', disabled: sheets.length < 2, run: () => deleteSheet(sheet) }] }, '-', { label: 'Find and replace', icon: 'find', keys: 'Ctrl+H', run: () => run('replace') }, 'findMenu|Find and select'] },
  { label: 'View', key: 'v', items: () => [
    { label: 'Show', icon: 'view', items: ['formulaBar', 'grid|Gridlines', 'heads|Headings', 'showFormulas|Formulas', 'showNotes|Notes', 'pageBreaks|Page breaks'] }, { label: 'Freeze', icon: 'freeze', items: () => freezeItems() }, { label: 'Group', icon: 'group', items: ['group', 'ungroup', 'showDetail', 'hideDetail'] }, '-', 'zoom', 'zoom100|Zoom to 100%', 'zoomSel', '-', { label: 'Appearance', icon: 'theme', items: () => Kit.looks() }, { label: 'Show the full ribbon', icon: 'rowOnly', run: () => ribbon.oneRow(false) }] },
  { label: 'Insert', key: 'i', items: () => { const s = selection(), [n, m] = ROWS_(); return [
    { label: 'Cells', icon: 'insertCells', items: shiftItems(false).filter(x => x !== '-') }, { label: 'Rows', icon: 'rows', items: [{ label: `${many(n, 'row')} above`, hint: 'Insert cells, rows or columns', keys: 'Ctrl+Alt+=', run: () => insert(true, s.r0, n) }, { label: `${many(n, 'row')} below`, run: () => insert(true, s.r1 + 1, n) }] }, { label: 'Columns', icon: 'columns', items: [{ label: `${many(m, 'column')} left`, run: () => insert(false, s.c0, m) }, { label: `${many(m, 'column')} right`, run: () => insert(false, s.c1 + 1, m) }] }, { label: 'Sheet', icon: 'sheetAdd', keys: 'Shift+F11', run: () => run('addSheet') }, '-',
    { label: 'Chart', icon: 'chart', items: ['chart:column>|Column and bar', 'chart:line>|Line and area', 'chart:pie>|Pie and doughnut', 'chart:scatter|Scatter', 'comboMenu'] }, 'pivot|Pivot table', 'table2|Table', 'picture|Image', 'shape|Shapes', 'textBox', { label: 'Sparkline', icon: 'sparkLine', items: ['addSpark:line', 'addSpark:column', 'addSpark:stacked'] }, 'slicer', '-', { label: 'Function', icon: 'function', items: ['sum>|Common', ...['Financial', 'Logical', 'Text', 'Lookup', 'Maths', 'Statistics', 'Information', 'Date and time'].map(c => 'cat' + c), '-', 'fx|All functions…'] }, 'link', { label: 'Drop-down list', icon: 'check', run: () => run('validate') }, 'symbol', '-', 'note', 'headfoot']; } },
  { label: 'Format', key: 'o', items: () => [
    { label: 'Number', icon: 'percent', items: ['num|Format', '-', 'percent', 'comma', 'money>|Currency', '-', 'moreDec', 'lessDec', '-', { label: 'Custom number format…', run: () => run('num', 'custom') }] },
    { label: 'Text', icon: 'bold', items: ['bold', 'italic', 'underline', 'strike', 'font', 'color'] }, { label: 'Alignment', icon: 'alignLeft', items: ['a:left|Left', 'a:center', 'a:right|Right', '-', 'v:top|Top', 'v:middle|Middle', 'v:bottom|Bottom', '-', 'indent', 'outdent'] }, { label: 'Wrapping', icon: 'wrap', items: () => flowItems() }, { label: 'Rotation', icon: 'turnText', items: () => turnItems() }, '-',
    { label: 'Font size', icon: 'font', items: ['grow', 'shrink', '-', 'size|Choose a size'] }, 'merge>|Merge cells', 'borders', 'fill', '-', 'cond', 'table|Convert to table', 'styles', 'formatMenu|Rows, columns and sheet', '-', { label: 'Clear formatting', icon: 'clear', keys: 'Ctrl+\\', run: () => clearFormats() }] },
  { label: 'Data', key: 'd', items: () => [
    'sortUp', 'sortDown', 'sort|Sort range…', '-', 'filter|Create a filter', 'clearFilter|Clear the filter', 'reapply', 'advanced|Advanced filter…', '-', { label: 'Named ranges', icon: 'name', items: ['names|All names', 'defineName', 'namesFrom', 'pasteName'] }, { label: 'Protect', icon: 'lock', items: ['protect', 'protectBook', 'lockCell'] }, '-', 'validate', 'dedupe', 'split', 'flash', 'subtotal', '-', 'pivot2|Pivot table', 'refreshAll'] },
  { label: 'Tools', key: 't', items: () => [
    'spelling', { label: 'Notes', icon: 'notes', items: ['prevNote|Previous note', 'nextNote|Next note', 'deleteNote|Delete note'] }, '-', { label: 'Check formulas', icon: 'trace', items: ['tracePre', 'traceDep', 'clearArrows', '-', 'problems', 'explain', 'evaluate', 'watch'] }, 'goal', 'recalc'] },
  { label: 'Help', key: 'h', items: () => [{ label: 'Search the menus', icon: 'find', keys: 'Alt+/', run: () => document.querySelector('.k-find input')?.focus() }, { label: 'Keyboard shortcuts', keys: 'Ctrl+/', run: () => ribbon.shortcuts() }, 'fx|Function list', '-', { label: 'Check for updates', run: () => Kit.updates() }] },
];
const clearFormats = () => every(rect => stepOf.task('clear', { rect, what: 'formats' }));

/** The Home tab as one row, in the order people know from online spreadsheets. */
const homeLine = () => [
  [{ finder: true }],
  [cmd('undo', 'Undo', 'undo', 'Ctrl+Z'), cmd('redo', 'Redo', 'redo', 'Ctrl+Y'), cmd('print', 'Print', 'print', 'Ctrl+P'), cmd('painter', 'Format painter', 'painter', '', { toggle: true, more: 'Click a cell to give it the look of the selected one. Double-click the button to keep going.' }), { id: 'zoomTo', label: 'Zoom', type: 'combo', width: 68, options: [50, 75, 90, 100, 125, 150, 200].map(z => z + '%') }],
  [cmd('money', 'Currency', 'money', '', { split: true, menu: symbolItems }), cmd('percent', 'Percent style', 'percent', 'Ctrl+Shift+%'), cmd('lessDec', 'Decrease decimal', 'less0'), cmd('moreDec', 'Increase decimal', 'more0'), { id: 'num123', label: 'Number format', face: '123', menu: () => [...NUMS.map(n => ({ label: n[1], checked: numNow(current.fmt) === n[0], run: () => run('num', n[0]) })), '-', { label: 'More formats…', run: () => run('num', 'custom') }] }],
  [{ id: 'font', label: 'Font', type: 'combo', width: 98, options: FONTS.map(f => ({ value: f, label: f, style: { fontFamily: f } })) }],
  [cmd('shrink', 'Decrease font size', 'minus'), { id: 'size', label: 'Font size', type: 'combo', width: 46, options: SIZES }, cmd('grow', 'Increase font size', 'plus')],
  [cmd('bold', 'Bold', 'bold', 'Ctrl+B', { toggle: true }), cmd('italic', 'Italic', 'italic', 'Ctrl+I', { toggle: true }), cmd('underline', 'Underline', 'underline', 'Ctrl+U', { toggle: true }), cmd('strike', 'Strikethrough', 'strike', 'Ctrl+5', { toggle: true }), { id: 'color', label: 'Font colour', type: 'color', icon: 'fontColor', value: '#b01e1e' }],
  [{ id: 'fill', label: 'Fill colour', type: 'color', icon: 'fill', value: '#f7d038', none: 'No fill' }, cmd('borders', 'Borders', 'borders', '', { flyout: () => borderPanel(), find: borderItems }), cmd('merge', 'Merge and centre', 'merge', '', { split: true, menu: wrapMerge })],
  [{ id: 'across', label: 'Horizontal align', icon: 'alignLeft', menu: () => ACROSS.map(([k, label, icon]) => ({ label, icon, checked: current.fmt.align === k, run: () => run('a:' + k) })) }, { id: 'upright', label: 'Vertical align', icon: 'bottom', menu: () => UPRIGHT.map(([k, label, icon]) => ({ label, icon, checked: (current.fmt.valign || 'bottom') === k, run: () => run('v:' + k) })) }, { id: 'flow', label: 'Text wrapping', icon: 'wrap', menu: flowItems }, { id: 'turn', label: 'Text rotation', icon: 'turnText', menu: turnItems }],
  [cmd('link', 'Link', 'link', 'Ctrl+K'), cmd('note', 'Note', 'comment', 'Shift+F2'), cmd('chart:column', 'Chart', 'chart', '', { split: true, menu: () => chartItems(k => addChart(k.kind, k), ['column', 'bar', 'line', 'area', 'pie', 'doughnut', 'scatter']) }), cmd('filter', 'Filter', 'filter', 'Ctrl+Shift+L', { toggle: true }), cmd('table', 'Format as table', 'table', '', { flyout: () => tableFlyout(tableDialog) }), cmd('sum', 'AutoSum', 'sum', 'Alt+=', { split: true, menu: sumItems })],
];

const ribbon = Kit.ribbon($('ribbon'), {
  menus: MENUS, rename: async name => { const s = await invoke('rename_file', { name }); applyStatus(s); },
  file: () => filePage(), run: (id, v, el) => run(id, v, el),
  quick: [cmd('save', 'Save', 'save', 'Ctrl+S'), cmd('undo', 'Undo', 'undo', 'Ctrl+Z'), cmd('redo', 'Redo', 'redo', 'Ctrl+Y')],
  tabs: [
    { id: 'home', label: 'Home', line: homeLine(), groups: [
      { label: 'Clipboard', icon: 'paste', items: [big('paste', 'Paste', 'paste', { keys: 'Ctrl+V', split: true, menu: pasteItems }), { rows: [[cmd('cut', 'Cut', 'cut', 'Ctrl+X'), cmd('copy', 'Copy', 'copy', 'Ctrl+C')], [cmd('painter', 'Format painter', 'painter', '', { toggle: true, more: 'Click a cell to give it the look of the selected one. Double-click the button to keep going.' })]] }] },
      { label: 'Font', icon: 'font', items: [{ rows: [[{ id: 'font', label: 'Font', type: 'combo', width: 124, options: FONTS.map(f => ({ value: f, label: f, style: { fontFamily: f } })) }, { id: 'size', label: 'Font size', type: 'combo', width: 56, options: [8, 9, 10, 11, 12, 14, 16, 18, 20, 22, 24, 28, 36, 48, 72] }, cmd('grow', 'Increase font size', 'grow'), cmd('shrink', 'Decrease font size', 'shrink')],
        [cmd('bold', 'Bold', 'bold', 'Ctrl+B', { toggle: true }), cmd('italic', 'Italic', 'italic', 'Ctrl+I', { toggle: true }), cmd('underline', 'Underline', 'underline', 'Ctrl+U', { toggle: true }), cmd('strike', 'Strikethrough', 'strike', 'Ctrl+5', { toggle: true }), cmd('borders', 'Borders', 'borders', '', { flyout: () => borderPanel(), find: borderItems, more: 'Lines around and between the selected cells, their colour and their style' }), { id: 'fill', label: 'Fill colour', type: 'color', icon: 'fill', value: '#f7d038', none: 'No fill' }, { id: 'color', label: 'Font colour', type: 'color', icon: 'fontColor', value: '#b01e1e' }]] }] },
      { label: 'Alignment', icon: 'alignLeft', items: [{ rows: [[cmd('v:top', 'Top align', 'top', '', { toggle: true }), cmd('v:middle', 'Middle align', 'middle', '', { toggle: true }), cmd('v:bottom', 'Bottom align', 'bottom', '', { toggle: true }), cmd('outdent', 'Decrease indent', 'outdent'), cmd('indent', 'Increase indent', 'indent')], [cmd('a:left', 'Align left', 'alignLeft', '', { toggle: true }), cmd('a:center', 'Centre', 'alignCenter', '', { toggle: true }), cmd('a:right', 'Align right', 'alignRight', '', { toggle: true }), cmd('wrap', 'Wrap text', 'wrap', '', { toggle: true }), cmd('merge', 'Merge and centre', 'merge', '', { split: true, menu: wrapMerge })]] }] },
      { label: 'Number', icon: 'percent', items: [{ rows: [[{ id: 'num', label: 'Number format', type: 'combo', editable: false, width: 136, options: () => [...NUMS.map(n => ({ value: n[0], label: n[1] })), { value: 'custom', label: 'More formats…' }] }], [cmd('money', 'Currency', 'money', '', { split: true, menu: symbolItems }), cmd('percent', 'Percent style', 'percent', 'Ctrl+Shift+%'), cmd('comma', 'Comma style', 'comma'), cmd('moreDec', 'Increase decimal', 'more0'), cmd('lessDec', 'Decrease decimal', 'less0')]] }] },
      { label: 'Styles', icon: 'styles', items: [big('cond', 'Conditional formatting', 'cond', { menu: () => condMenu() }), big('table', 'Format as table', 'table', { flyout: () => tableFlyout(tableDialog) }), big('styles', 'Cell styles', 'styles', { flyout: stylesFlyout })] },
      { label: 'Cells', icon: 'insertCells', items: [{ rows: [[small('insertMenu', 'Insert', 'insertCells', { menu: insertItems })], [small('deleteMenu', 'Delete', 'deleteCells', { menu: deleteItems })]] }, big('formatMenu', 'Format', 'formatCells', { menu: () => formatMenu() })] },
      { label: 'Editing', icon: 'sum', items: [big('sum', 'AutoSum', 'sum', { keys: 'Alt+=', split: true, menu: sumItems }), { rows: [[small('fillMenu', 'Fill', 'down', { menu: () => fillItems() })], [small('clearMenu', 'Clear', 'clear', { menu: () => clearItems() })]] }, big('sortMenu', 'Sort and filter', 'sort', { menu: () => [...sortItems(), '-', { label: 'Filter', icon: 'filter', keys: 'Ctrl+Shift+L', checked: !!info.filter, run: () => run('filter') }] }), big('findMenu', 'Find and select', 'find', { menu: goItems })] },
    ] },
    { id: 'insert', label: 'Insert', groups: [
      { label: 'Tables', items: [big('pivot', 'PivotTable', 'pivot'), big('table2', 'Table', 'table', { keys: 'Ctrl+T' })] },
      { label: 'Illustrations', items: [big('picture', 'Picture', 'picture'), big('shape', 'Shapes', 'shapes', { flyout: () => shapeFlyout() })] },
      { label: 'Charts', items: [big('chart:column', 'Column', 'chart', { split: true, menu: () => chartItems(k => addChart(k.kind, k), ['column', 'bar']) }), big('chart:line', 'Line', 'chartLine', { split: true, menu: () => chartItems(k => addChart(k.kind, k), ['line', 'area']) }), big('chart:pie', 'Pie', 'chartPie', { split: true, menu: () => chartItems(k => addChart(k.kind, k), ['pie', 'doughnut']) }), { rows: [[small('chart:bar', 'Bar', 'hbar'), small('chart:scatter', 'Scatter', 'scatter')], [small('chart:area', 'Area', 'area'), small('comboMenu', 'Combined', 'combo', { menu: () => [...comboItems(k => addChart(k.kind, k)), '-', { label: 'Choose for each series…', run: async () => { if ((await addChart('combo', { parts: [] }))?.ok) run('seriesType'); } }] })]] }] },
      { label: 'Sparklines', icon: 'sparkLine', items: [big('addSpark:line', 'Line', 'sparkLine'), big('addSpark:column', 'Column', 'bars'), big('addSpark:stacked', 'Win/loss', 'sparkWins')] },
      { label: 'Filters', items: [big('slicer', 'Slicer', 'slicer')] },
      { label: 'Links', items: [big('link', 'Link', 'link', { keys: 'Ctrl+K' })] }, { label: 'Comments', items: [big('note', 'Note', 'comment', { keys: 'Shift+F2' })] }, { label: 'Text', items: [big('textBox', 'Text box', 'textbox'), big('headfoot', 'Header and footer', 'header'), big('symbol', 'Symbol', 'symbols')] },
    ] },
    { id: 'page', label: 'Page layout', groups: [
      { label: 'Page setup', items: [big('margins', 'Margins', 'margins', { menu: () => [...MARGINS.map(([label, m]) => ({ label, checked: m.join() === info.page.margins.join(), run: () => pageSet({ margins: m }) })), '-', { label: 'Custom margins…', run: () => pageDialog('Margins') }] }), big('orientation', 'Orientation', 'portrait', { menu: () => [{ label: 'Portrait', icon: 'portrait', checked: !info.page.landscape, run: () => pageSet({ landscape: false }) }, { label: 'Landscape', icon: 'landscape', checked: info.page.landscape, run: () => pageSet({ landscape: true }) }] }), big('paper', 'Size', 'document', { menu: () => Object.entries(PAPER).map(([k, v]) => ({ label: `${v[0]}  ${v[1]} × ${v[2]} mm`, checked: +k === info.page.paper, run: () => pageSet({ paper: +k }) })) }), big('area', 'Print area', 'crop', { menu: () => [{ label: 'Set print area', run: () => pageSet({ area: selection() }).then(() => toast('Only these cells will be printed')) }, { label: 'Clear print area', disabled: !info.page.area, run: () => pageSet({ area: null }) }] }), big('breaks', 'Breaks', 'break', { menu: () => { const { breaks: b, col_breaks: d } = info.page, r = wholeCols(selection()) ? 0 : at.r, c = wholeRows(selection()) ? 0 : at.c, sorted = (l, x) => x && !l.includes(x) ? [...l, x].sort((x, y) => x - y) : l; return [{ label: 'Insert page break', disabled: !r && !c || (!r || b.includes(r)) && (!c || d.includes(c)), run: () => pageSet({ breaks: sorted(b, r), col_breaks: sorted(d, c) }) }, { label: 'Remove page break', disabled: !b.includes(r) && !d.includes(c), run: () => pageSet({ breaks: b.filter(x => x !== r), col_breaks: d.filter(x => x !== c) }) }, { label: 'Reset all page breaks', disabled: !b.length && !d.length, run: () => pageSet({ breaks: [], col_breaks: [] }) }]; } }), big('titles', 'Print titles', 'repeatRows', { more: 'Repeats rows at the top, or columns at the left, of every page' })] },
      { label: 'Scale to fit', items: [{ rows: [[small('fitWide', 'One page wide', 'columns', { toggle: true })], [small('fitPage', 'Whole sheet on one page', 'document', { toggle: true })]] }, big('pageSetup', 'Page setup', 'settings')] },
      { label: 'Sheet options', items: [{ rows: [[small('grid', 'View gridlines', 'grid', { toggle: true }), small('printGrid', 'Print gridlines', 'grid', { toggle: true })], [small('heads', 'View headings', 'headingsI', { toggle: true }), small('printHead', 'Print headings', 'headingsI', { toggle: true })]] }] },
      { label: 'Print', items: [big('print', 'Print preview', 'print', { keys: 'Ctrl+P' }), big('headfoot2', 'Header and footer', 'header')] },
    ] },
    { id: 'formulas', label: 'Formulas', groups: [
      { label: 'Function library', icon: 'function', items: [big('fx', 'Insert function', 'function', { keys: 'Shift+F3' }), big('sum', 'AutoSum', 'sum', { keys: 'Alt+=', split: true, menu: sumItems }), { rows: [[fnButton('Financial', 'money'), fnButton('Logical', 'help')], [fnButton('Text', 'textbox'), fnButton('Date and time', 'calendar')]] }, { rows: [[fnButton('Lookup', 'find'), fnButton('Maths', 'calculator')], [fnButton('Statistics', 'bars'), fnButton('Information', 'info')]] }] },
      { label: 'Defined names', items: [big('names', 'Name manager', 'name', { keys: 'Ctrl+F3' }), { rows: [[small('defineName', 'Define name', 'name'), small('namesFrom', 'Create from selection', 'grid', { keys: 'Ctrl+Shift+F3' })], [small('pasteName', 'Use in formula', 'function', { menu: () => names.length ? names.map(n => ({ label: n.name, run: () => putInFormula(n.name) })) : [{ label: 'No names yet', disabled: true }] })]] }] },
      { label: 'Formula auditing', icon: 'trace', items: [{ rows: [[small('tracePre', 'Trace precedents', 'trace', { more: 'Arrows from the cells this formula uses. Again follows them all the way back' }), small('showFormulas', 'Show formulas', 'view', { toggle: true, keys: 'Ctrl+`' })], [small('traceDep', 'Trace dependents', 'traceOut', { more: 'Arrows to the formulas that use this cell. Again follows them all the way' }), small('problems', 'Error checking', 'warning')]] }, { rows: [[small('clearArrows', 'Remove arrows', 'clear'), small('explain', 'Check this cell', 'info')], [small('evaluate', 'Evaluate formula', 'function')]] }, big('watch', 'Watch window', 'view')] },
      { label: 'Calculation', items: [big('recalc', 'Calculate now', 'calculator', { keys: 'F9' })] },
    ] },
    { id: 'data', label: 'Data', groups: [
      { label: 'Get data', items: [big('open', 'From CSV or Excel', 'folder'), big('refreshAll', 'Refresh all', 'refresh', { keys: 'Ctrl+Alt+F5' })] },
      { label: 'Sort and filter', items: [{ rows: [[small('sortUp', 'Sort A to Z', 'sortUp')], [small('sortDown', 'Sort Z to A', 'sortDown')]] }, big('sort', 'Sort', 'sort'), big('filter', 'Filter', 'filter', { toggle: true, keys: 'Ctrl+Shift+L' }), { rows: [[small('clearFilter', 'Clear', 'clear')], [small('reapply', 'Reapply', 'refresh'), small('advanced', 'Advanced', 'filter')]] }] },
      { label: 'Data tools', items: [big('split', 'Text to columns', 'split'), big('flash', 'Flash Fill', 'flash', { keys: 'Ctrl+E', more: 'Type one or two results next to the data, and the rest of the column is filled in the same way' }), big('dedupe', 'Remove duplicates', 'dedupe'), big('validate', 'Data validation', 'check', { split: true, menu: () => [{ label: 'Data validation…', run: () => run('validate') }, { label: 'Circle invalid data', run: () => run('circle') }, { label: 'Clear circles', run: () => run('clearArrows') }] })] },
      { label: 'Analysis', items: [big('goal', 'Goal seek', 'target'), big('pivot2', 'PivotTable', 'pivot')] },
      { label: 'Outline', icon: 'group', items: [big('group', 'Group', 'group', { keys: 'Alt+Shift+Right', split: true, menu: () => [{ label: 'Group…', keys: 'Alt+Shift+Right', run: () => run('group') }, { label: 'Settings…', run: outlineSettings }] }), big('ungroup', 'Ungroup', 'ungroup', { keys: 'Alt+Shift+Left', split: true, menu: () => [{ label: 'Ungroup…', keys: 'Alt+Shift+Left', run: () => run('ungroup') }, { label: 'Clear outline', run: () => run('clearOutline') }] }), big('subtotal', 'Subtotal', 'subtotal'), { rows: [[small('showDetail', 'Show detail', 'plusBox')], [small('hideDetail', 'Hide detail', 'minusBox')]] }] },
    ] },
    { id: 'review', label: 'Review', groups: [
      { label: 'Proofing', items: [big('spelling', 'Check spelling', 'spelling', { keys: 'F7', more: 'Goes through the words on this sheet and suggests others. It works without the internet' })] },
      { label: 'Notes', items: [big('note', 'New note', 'comment', { keys: 'Shift+F2' }), big('deleteNote', 'Delete', 'delete'), { rows: [[small('prevNote', 'Previous', 'up')], [small('nextNote', 'Next', 'down')]] }, big('showNotes', 'Show all notes', 'notes', { toggle: true })] },
      { label: 'Protect', items: [big('protect', 'Protect sheet', 'lock', { toggle: true }), big('protectBook', 'Protect workbook', 'lock', { toggle: true }), big('lockCell', 'Lock cell', 'unlock', { toggle: true, more: 'Locked cells cannot be changed once the sheet is protected' })] },
    ] },
    { id: 'view', label: 'View', groups: [
      { label: 'Workbook views', items: [big('pageBreaks', 'Page break preview', 'break', { toggle: true })] },
      { label: 'Show', items: [{ rows: [[small('grid', 'Gridlines', 'grid', { toggle: true }), small('heads', 'Headings', 'headingsI', { toggle: true })], [small('formulaBar', 'Formula bar', 'function', { toggle: true })]] }] },
      { label: 'Zoom', items: [big('zoom', 'Zoom', 'zoom', { menu: () => [200, 150, 125, 100, 75, 50].map(z => ({ label: z + '%', checked: zoomer.value === z, run: () => zoomTo(z) })) }), big('zoom100', '100%', 'document'), big('zoomSel', 'Zoom to selection', 'crop')] },
      { label: 'Window', items: [big('freeze', 'Freeze panes', 'freeze', { menu: freezeItems })] },
    ] },
    tableTab(), ...pivotTabs(), sparkTab(), slicerTab(), shapeTab(),
    chartTab(),
  ],
});
ribbon.focusBack = focusGrid;
addEventListener('dblclick', e => { if (!e.target.closest?.('[data-id=painter]')) return; if (!painting) paint(true); else painting.keep = true; grid.classList.add('painting'); ribbon.set('painter', { on: true }); });
const zoomTo = z => { zoomer.set(z); return setZoom(z); };

const formatMenu = () => { const s = selection(); return [{ header: 'Cell size' }, { label: 'Row height…', run: () => run('rowHeight') }, { label: 'Autofit row height', run: () => autofit(false, s.r0, s.r1) }, { label: 'Column width…', run: () => run('colWidth') }, { label: 'Autofit column width', run: () => autofit(true, s.c0, s.c1) }, '-', { header: 'Visibility' }, { label: 'Hide rows', keys: 'Ctrl+9', run: hideRows }, { label: 'Hide columns', keys: 'Ctrl+0', run: hideColumns }, { label: 'Unhide rows', keys: 'Ctrl+Shift+9', run: () => showHidden(true) }, { label: 'Unhide columns', keys: 'Ctrl+Shift+0', run: () => showHidden(false) }, '-', { label: 'Rename sheet', run: () => rename(sheet) }, { label: info.protected ? 'Unprotect sheet' : 'Protect sheet…', run: () => run('protect') }, { label: 'Lock cell', checked: !current.fmt.unlocked, run: () => run('lockCell') }, { label: 'Format cells…', keys: 'Ctrl+1', run: () => run('formatCells') }]; };
const fillItems = () => { const s = selection(); return [{ label: 'Down', hint: 'Fill down', keys: 'Ctrl+D', run: () => fillTowards('down') }, { label: 'Right', hint: 'Fill right', keys: 'Ctrl+R', run: () => fillTowards('right') }, { label: 'Up', run: () => fillTowards('up') }, { label: 'Left', run: () => fillTowards('left') }, '-', { label: 'Series', disabled: s.r1 === s.r0 && s.c1 === s.c0, run: () => { const down = s.r1 - s.r0 >= s.c1 - s.c0, n = down ? s.r1 - s.r0 + 1 : s.c1 - s.c0 + 1, k = Math.min(2, n - 1), has = k > 1 && (cells.get(down ? key(s.r0 + 1, s.c0) : key(s.r0, s.c0 + 1))?.kind || 'empty') !== 'empty' ? 2 : 1; act('autofill', { src: down ? { ...s, r1: s.r0 + has - 1 } : { ...s, c1: s.c0 + has - 1 }, dest: s }); } }, { label: 'Flash Fill', icon: 'flash', keys: 'Ctrl+E', run: () => run('flash') }]; };
const clearItems = () => [['all', 'Clear all'], ['formats', 'Clear formats'], ['contents', 'Clear contents'], ['notes', 'Clear notes'], ['links', 'Remove links']].map(([what, label]) => ({ label, keys: what === 'contents' ? 'Delete' : '', run: () => every(rect => stepOf.task('clear', { rect, what })) }));

/** Lights up the buttons that match the selected cell. */
function showState() {
  const f = current.fmt, p = info.page;
  ribbon.set({
    bold: { on: !!f.bold }, italic: { on: !!f.italic }, underline: { on: !!f.underline }, strike: { on: !!f.strike }, wrap: { on: !!f.wrap }, font: { value: f.font || 'Calibri' }, size: { value: (f.size || 110) / 10 }, num: { value: numNow(f) }, zoomTo: { value: zoomer.value + '%' }, across: { icon: ACROSS.find(a => a[0] === f.align)?.[2] || 'alignLeft' }, upright: { icon: UPRIGHT.find(a => a[0] === f.valign)?.[2] || 'bottom' },
    'a:left': { on: f.align === 'left' }, 'a:center': { on: f.align === 'center' }, 'a:right': { on: f.align === 'right' }, 'v:top': { on: f.valign === 'top' }, 'v:middle': { on: f.valign === 'middle' }, 'v:bottom': { on: !f.valign || f.valign === 'bottom' }, fill: { value: f.fill ? '#' + f.fill.toLowerCase() : null }, color: { value: f.color ? '#' + f.color.toLowerCase() : null },
    filter: { on: !!info.filter }, clearFilter: { disabled: !info.filter }, reapply: { disabled: !info.filter }, grid: { on: !info.no_grid }, printGrid: { on: !!p.gridlines }, printHead: { on: !!p.headings }, heads: { on: !info.no_heads }, showNotes: { on: allNotes }, pageBreaks: { on: pageMarks }, lockCell: { on: !f.unlocked }, protectBook: { on: info.shut, label: info.shut ? 'Unprotect workbook' : 'Protect workbook' }, fitWide: { on: p.fit?.join() === '1,0' }, fitPage: { on: p.fit?.join() === '1,1' }, protect: { on: info.protected, label: info.protected ? 'Unprotect sheet' : 'Protect sheet' }, showFormulas: { on: formulas }, formulaBar: { on: !$('formula').hidden },
    deleteNote: { disabled: !about.note }, prevNote: { disabled: !info.notes.length }, nextNote: { disabled: !info.notes.length },
  });
  const list = listHere();
  ribbon.context('list', !!list); showPivot();
  ribbon.set({ listTotals: { on: !!list?.totals }, listFilter: { on: !!info.filter && !!list && info.filter.rect.r0 === list.rect.r0 && info.filter.rect.c0 === list.rect.c0 } });
  showTable(list);
  showSpark();
  showChart();
  showSlicer(); showShape();
}
addEventListener('drawn', showState);

// ---- Every command by name ----
const setSize = n => format({ size: clamp(Math.round(n * 10), 10, 4090) });
function decimals(by) {
  const f = current.fmt;
  if (f.num === 'custom' && /0/.test(f.code || '')) { const c = f.code, n = (c.match(/\.(0+)/)?.[1] || '').length + by; return format({ num: 'custom', code: c.replace(/0(\.0+)?(?!.*0)/, n > 0 ? '0.' + '0'.repeat(n) : '0') }); }
  const usual = { number: 2, currency: 2, percent: 0 }[f.num] ?? (current.text?.match(/\.(\d+)/)?.[1] || '').length;
  return format({ decimals: clamp((f.decimals ?? usual) + by, 0, 10) });
}
const noteStep = d => { const l = info.notes.map(n => [n[0], n[1]]).sort((a, b) => a[0] - b[0] || a[1] - b[1]), i = d > 0 ? l.find(n => n[0] > at.r || n[0] === at.r && n[1] > at.c) || l[0] : l.findLast(n => n[0] < at.r || n[0] === at.r && n[1] < at.c) || l.at(-1); moveTo(...i).then(() => { const n = info.notes.find(n => n[0] === at.r && n[1] === at.c); showHint(at.r, at.c, null, n[2]); }); };
const toggle = k => () => format({ [k]: !current.fmt[k] });
const commands = {
  new: () => filePage('new'), open: () => openFile(), save: () => save(false), saveAs: () => save(true), print: () => filePage('print'),
  undo: () => step(false), redo: () => step(true), cut: () => copyCells(true), copy: () => copyCells(false), paste: () => pasteButton(), painter: () => paint(false), pasteSpecial: () => pasteDialog(),
  font: v => format({ font: v === 'Calibri' ? null : v }), size: v => { const n = parseFloat(v); if (n >= 1 && n <= 409) setSize(n); else toast('Font size must be between 1 and 409', { error: true }); }, grow: () => setSize(Math.min(409, (current.fmt.size || 110) / 10 + 1)), shrink: () => setSize(Math.max(1, (current.fmt.size || 110) / 10 - 1)),
  bold: toggle('bold'), italic: toggle('italic'), underline: toggle('underline'), strike: toggle('strike'), wrap: toggle('wrap'), borders: () => format({ border: 'bottom', line: lineNow }), fill: v => format({ fill: hex(v) }), color: v => format({ color: hex(v) }),
  indent: () => format({ indent: Math.min(15, (current.fmt.indent || 0) + 1), ...(current.fmt.align ? {} : { align: 'left' }) }), outdent: () => format({ indent: Math.max(0, (current.fmt.indent || 0) - 1) }), merge: () => merge('center'),
  num: v => v === 'custom' ? formatDialog('Number') : format(NUMS.find(n => n[0] === v)[2]), money: () => format({ num: 'currency', decimals: 2 }), percent: () => format({ num: 'percent', decimals: 0 }), comma: () => format({ num: 'number', decimals: 2 }), moreDec: () => decimals(1), lessDec: () => decimals(-1),
  sum: () => autoSum(), spelling: () => spellCheck(), formatCells: () => formatDialog(), addSheet: async () => { const { status: s } = await change('add_sheet', {}); if (s) await go(s.sheet); },
  table: () => tableDialog(), table2: () => tableDialog(), ...tableCommands, ...findCommands, ...protectCommands, ...shapeCommands, dedupe2: () => dedupeDialog(), ...Object.fromEntries(['listName', 'listSize', 'listDrop', 'listRow', 'listTotals', 'listFilter'].map(id => [id, () => listCommand(id)])), picture: () => { const i = h('input', { type: 'file', accept: 'image/png,image/jpeg,image/gif', onchange: () => i.files[0] && addPicture(i.files[0]) }); i.click(); }, link: () => linkDialog(), note: () => noteDialog(), headfoot: () => headerDialog(), headfoot2: () => headerDialog(),
  deleteNote: () => task('note', { r: at.r, c: at.c, text: null }), prevNote: () => noteStep(-1), nextNote: () => noteStep(1),
  titles: () => pageDialog('Sheet'), pageSetup: () => pageDialog(), symbol: () => symbolDialog(), namesFrom: () => namesFrom(), advanced: () => advancedDialog(), heads: () => task('headings', { on: info.no_heads }),
  fitWide: () => pageSet({ fit: info.page.fit?.join() === '1,0' ? null : [1, 0] }), fitPage: () => pageSet({ fit: info.page.fit?.join() === '1,1' ? null : [1, 1] }), printGrid: () => pageSet({ gridlines: !info.page.gridlines }), printHead: () => pageSet({ headings: !info.page.headings }), grid: () => task('gridlines', { on: info.no_grid }),
  fx: () => functionDialog(), names: () => nameManager(), defineName: () => nameDialog(), showFormulas: () => { formulas = !formulas; refresh(); }, explain: () => explainCell(), recalc: () => change('get_status', {}),
  sortUp: () => sortNow(true), sortDown: () => sortNow(false), sort: () => sortDialog(), filter: async () => { let rect = info.filter?.rect; if (!rect) try { rect = wholeCols(selection()) ? (await sortWhat())[0] : listArea(); } catch (e) { return toast(String(e), { error: true }); } return act('toggleFilter', { rect }); }, clearFilter: async () => { const f = info.filter; for (const c of new Set([...Object.keys(f.excluded || {}), ...Object.keys(f.rules || {})])) await act('filter', { col: +c, excluded: [] }); }, reapply: async () => { for (const [c, x] of Object.entries(info.filter.excluded || {})) await act('filter', { col: +c, excluded: x }); },
  ...Object.fromEntries(['line', 'column', 'stacked'].map(k => ['addSpark:' + k, () => sparkDialog(k)])), ...sparkCommands, ...slicerCommands, ...pivotCommands,
  group: () => groupCells(true), ungroup: () => groupCells(false), clearOutline: () => { const s = selection(); return task('clear_outline', { rect: isOne(s) ? null : s }); }, subtotal: () => subtotalDialog(), showDetail: () => detail(true), hideDetail: () => detail(false),
  flash: () => task('flash', { r: at.r, c: at.c }), split: () => splitDialog(), dedupe: () => dedupeDialog(), validate: () => checkDialog(), goal: () => goalDialog(),

  zoomTo: v => { const n = parseFloat(v); if (n) return zoomTo(clamp(n, 25, 400)); toast('Type a zoom such as 100%', { error: true }); },
  formulaBar: () => { $('formula').hidden = !$('formula').hidden; showState(); }, zoom100: () => zoomTo(100), zoomSel: () => { const [, , w, t] = boxOf(selection()); zoomTo(clamp(Math.floor(Math.min(scroll.clientWidth / w, scroll.clientHeight / t) * Z * 100), 25, 400)).then(() => { const s = selection(); scroll.scrollTo(left[s.c0], topOf(s.r0)); }); },
  rowHeight: async () => { const s = selection(), f = await form({ title: 'Row height', fields: [{ id: 'v', label: 'Height in points', type: 'number', min: 0, max: 409, value: Math.round(heightOf(s.r0) / Z * 75) / 100 }] }); if (f?.v !== null && f) task('heights', { r0: s.r0, r1: s.r1, px: Math.round(f.v / .75) }); },
  colWidth: async () => { const s = selection(), f = await form({ title: 'Column width', fields: [{ id: 'v', label: 'Width in characters', type: 'number', min: 0, max: 255, value: Math.round(((left[s.c0 + 1] - left[s.c0]) / Z - 5) / 7 * 100) / 100 }] }); if (f && f.v !== null) task('widths', { c0: s.c0, c1: s.c1, px: Math.round(f.v * 7 + 5) }); },
  ...chartCommands, deleteObject: () => deleteChosen(),
};
async function run(id, value) {
  // Commands about formulas work inside the one being typed.
  if (editing && (id === 'fx' || id === 'symbol')) return commands[id]();
  if (!await commit()) return;
  await queue;
  if (chosenShape() && (id === 'grow' || id === 'shrink')) return setShape({ size: Math.max(1, chosenShape().size + (id === 'grow' ? 2 : -2)) });
  if (chosen === null || chosenShape() || !['bold', 'italic'].includes(id)) {
    const [k, arg] = id.split(':');
    if (k === 'a') await format({ align: !chosenShape() && current.fmt.align === arg ? null : arg }); else if (k === 'v') await format({ valign: arg === 'bottom' ? null : arg });
    else if (k === 'paste' && arg) await pasteButton(arg === 'transpose' ? { transpose: true } : { what: arg }); else if (k === 'chart' && arg) await addChart(arg);
    else { if (['bold', 'italic', 'underline', 'strike', 'wrap', 'fill', 'color', 'font', 'borders', 'merge', 'indent', 'outdent', 'percent', 'money', 'comma'].includes(id)) repeat = () => run(id, value); await commands[id]?.(value); }
  }
  if (!Kit.backOpen && !Kit.popOpen && !document.querySelector('.k-veil') && !['find', 'replace', 'watch'].includes(id) && !document.activeElement?.classList.contains('words') && !editing) focusGrid();
}
async function step(redo) {
  const { status: s } = await change('step', { redo });
  if (s?.rect) { if (s.sheet !== sheet) await go(s.sheet); await moveTo(s.rect.r0, s.rect.c0); }
}

// ---- Start ----
measure();
focusGrid();   // at once, so the first keys typed are not lost
invoke('start').then(async s => {
  applyStatus(s.status); await refresh();
  if (s.error) toast(`The file could not be opened. ${s.error}`, { error: true });
  if (!s.opened) await filePage('home');
  for (const r of s.rescues) {
    const go = await dialog({ title: `Bring back ${r.name}?`, body: `Gridwell stopped before your changes to ${r.name} were saved. A copy from ${new Date(r.time).toLocaleString([], { dateStyle: 'medium', timeStyle: 'short' })} was kept.`, buttons: [{ label: 'Bring it back', value: 'keep', primary: true }, { label: 'Discard it', value: 'drop' }, { label: 'Ask me later', value: null }] });
    if (go === 'drop') await invoke('take_rescue', { file: r.file, keep: false });
    if (go === 'keep' && await mayLeave()) { await load('take_rescue', { file: r.file, keep: true }); break; }
  }
});
