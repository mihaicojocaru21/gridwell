// Slicers: buttons that filter a table by the values of one column.
const chosenSlicer = () => chosen?.slicer !== undefined ? info.slicers[chosen.slicer] : null;
const setSlicer = set => task('set_slicer', { index: chosen.slicer, set });
const moveSlicer = (i, set) => task('set_slicer', { index: i, set });
const ACCENTS = ['4472c4', 'ed7d31', 'a5a5a5', 'ffc000', '5b9bd5', '70ad47'].map(c => '#' + c);
function slicerLook(style) {
  const [, dark, n] = style.match(/(Light|Dark|Other)(\d)$/) || [0, 'Light', 1], c = dark === 'Other' ? '#7f7f7f' : ACCENTS[n - 1] || ACCENTS[0];
  return dark === 'Dark' ? { line: c, on: c, ink: '#ffffff', faint: Kit.mix(c, '#ffffff', .6) } : { line: c, on: Kit.mix(c, '#ffffff', .6), ink: '#1b1b1b', faint: Kit.mix(c, '#ffffff', .85) };
}
const several = new Set(), slicerScroll = new Map();   // slicers in multi-select mode, and how far each list is scrolled
/** Draws a slicer. `live` is its number on the sheet, or nothing on paper. */
function drawSlicer(box, o, live) {
  const look = slicerLook(o.style), list = h('div', { class: 'items', style: { gridTemplateColumns: `repeat(${o.columns}, minmax(0, 1fr))`, gridAutoRows: o.row - 2 + 'px' } });
  const button = (id, label, i, on, off) => h('button', { class: 'k-cmd', type: 'button', tabindex: '-1', 'data-tip': label, 'aria-label': label, 'aria-pressed': on ? 'true' : null, disabled: off, onclick: () => slicerRun(id, live) }, icon(i));
  box.style.setProperty('--line', look.line);
  if (o.header) box.append(h('header', { style: { borderColor: look.line } }, h('b', {}, o.caption), live !== undefined && button('multi', 'Multi-select (Alt+S)', 'multi', several.has(o.name)), live !== undefined && button('clear', 'Clear filter (Alt+C)', 'unfilter', false, !o.cut)));
  o.items.forEach((x, i) => list.append(h('button', { type: 'button', tabindex: '-1', class: x.data ? '' : 'none', 'aria-pressed': String(x.on), style: x.on ? { background: x.data ? look.on : look.faint, borderColor: look.line, color: x.data ? look.ink : null } : {}, onclick: e => pickItem(live, i, e) }, x.text === '' ? '(blank)' : x.text)));
  box.append(list);
  if (live === undefined) return;
  // The buttons are for choosing; the rest of the box is for moving.
  box.addEventListener('pointerdown', e => { if (!e.target.closest('button') || e.button) return; e.preventDefault(); e.stopPropagation(); closePops(); });
  list.addEventListener('scroll', () => slicerScroll.set(o.name, list.scrollTop));
  requestAnimationFrame(() => { list.scrollTop = slicerScroll.get(o.name) || 0; });
}
let lastItem = 0;
async function pickItem(i, k, e) {
  if (!await commit()) return;
  choose({ slicer: i }); focusGrid();
  const o = info.slicers[i], text = o.items[k].text, flip = e.ctrlKey || several.has(o.name), from = o.items.findIndex(x => x.text === lastItem);
  const pick = e.shiftKey && from >= 0 ? o.items.slice(Math.min(from, k), Math.max(from, k) + 1).map(x => x.text) : [text];
  if (!e.shiftKey) lastItem = text;
  await task('slice', { index: i, pick, flip: flip && !e.shiftKey });
}
async function slicerRun(id, i = chosen?.slicer) {
  if (i === undefined || !await commit()) return;
  choose({ slicer: i }); focusGrid();
  const o = info.slicers[i];
  if (id === 'clear') return o.cut && task('slice', { index: i, pick: null, flip: false });
  several.has(o.name) ? several.delete(o.name) : several.add(o.name);
  drawnObjects = ''; drawObjects(); showSlicer();
}
async function slicerDialog() {
  const list = listHere();
  if (pivotIndex() >= 0) return run('pivotSlicer');
  if (!list) return toast('Click a cell in a table or PivotTable first. To make a table, use Insert > Table.', { error: true });
  const cols = await headingNames(list.rect), ticks_ = cols.map(c => tick(c.label, false)), n = listIndex();
  if (!await dialog({ title: 'Insert slicers', body: h('div', { class: 'pick', style: { height: '220px', padding: '4px 12px' } }, ticks_), buttons: [{ label: 'OK', value: true, primary: true }, { label: 'Cancel', value: false }] })) return;
  const picked = cols.flatMap((c, i) => ticks_[i].box.checked ? [i] : []);
  if (!picked.length) return;
  const x = clamp(left[list.rect.c1 + 1] + 24, scroll.scrollLeft + frozen().w + 8, scroll.scrollLeft + Math.max(8, scroll.clientWidth - 220 * Z)), y = scroll.scrollTop + frozen().h + 24, r = await task('slicers', { list: n, cols: picked, x: Math.round(x / Z), y: Math.round(y / Z) });
  if (r.ok) choose({ slicer: info.slicers.length - 1 });
}
async function slicerSettings() {
  const o = chosenSlicer(), f = await form({ title: 'Slicer settings', fields: [{ id: 'caption', label: 'Caption', value: o.caption }, { id: 'header', label: 'Show the header', type: 'check', value: o.header }, { id: 'order', label: 'Order of the items', type: 'select', options: [{ value: 'up', label: 'A to Z, smallest first' }, { value: 'down', label: 'Z to A, largest first' }], value: o.descending ? 'down' : 'up' }, { id: 'columns', label: 'Columns of buttons', type: 'number', min: 1, max: 100, value: o.columns }, { id: 'row', label: 'Button height in pixels', type: 'number', min: 12, max: 200, value: o.row }, { id: 'w', label: 'Width in pixels', type: 'number', min: 60, max: 2000, value: o.w }, { id: 'h', label: 'Height in pixels', type: 'number', min: 40, max: 2000, value: o.h }] });
  if (f) setSlicer({ caption: f.caption, header: f.header, descending: f.order === 'down', ...Object.fromEntries(['columns', 'row', 'w', 'h'].filter(k => f[k] !== null).map(k => [k, Math.round(f[k])])) });
}
const slicerStyles = () => { const g = gallery(['Light', 'Dark'].flatMap(d => ACCENTS.map((_, i) => { const s = `SlicerStyle${d}${i + 1}`, l = slicerLook(s); return [`${d} ${i + 1}`, h('span', { class: 'slicertile', style: { borderColor: l.line } }, h('i', { style: { background: l.on } }), h('i', { style: { background: l.on } }), h('i', { style: { background: '#fff' } })), () => setSlicer({ style: s })]; })), 6); g.style.setProperty('--cols', 6); return g; };
const slicerItems = i => { const o = info.slicers[i]; return [{ label: `Clear filter from “${o.caption}”`, icon: 'unfilter', keys: 'Alt+C', disabled: !o.cut, run: () => slicerRun('clear', i) }, { label: 'Multi-select', icon: 'multi', keys: 'Alt+S', checked: several.has(o.name), run: () => slicerRun('multi', i) }, '-', { label: 'Sort A to Z', icon: 'sortUp', checked: !o.descending, run: () => setSlicer({ descending: false }) }, { label: 'Sort Z to A', icon: 'sortDown', checked: o.descending, run: () => setSlicer({ descending: true }) }, '-', { label: 'Slicer settings…', icon: 'edit', run: () => run('slicerSettings') }, { label: `Remove “${o.caption}”`, icon: 'delete', keys: 'Delete', run: deleteChosen }]; };
const slicerTab = () => ({ id: 'slicer', label: 'Slicer', context: true, groups: [
  { label: 'Slicer', items: [big('slicerSettings', 'Settings', 'edit'), big('slicerLinks', 'Report connections', 'pivot')] },
  { label: 'Filter', items: [big('slicerClear', 'Clear filter', 'unfilter', { keys: 'Alt+C' }), big('slicerMulti', 'Multi-select', 'multi', { toggle: true, keys: 'Alt+S' })] },
  { label: 'Style', items: [big('slicerStyle', 'Slicer style', 'styles', { flyout: slicerStyles })] },
  { label: 'Buttons', items: [big('slicerColumns', 'Columns', 'columns', { menu: () => [1, 2, 3, 4, 5, 6].map(n => ({ label: String(n), checked: chosenSlicer().columns === n, run: () => setSlicer({ columns: n }) })) })] },
  { label: 'Arrange', items: [big('deleteObject', 'Delete', 'delete')] },
] });
const slicerCommands = { slicer: () => slicerDialog(), slicer2: () => slicerDialog(), slicerSettings: () => slicerSettings(), slicerClear: () => slicerRun('clear'), slicerMulti: () => slicerRun('multi') };
function showSlicer() {
  const o = chosenSlicer();
  ribbon.context('slicer', !!o, !!o);
  if (o) ribbon.set({ slicerClear: { disabled: !o.cut }, slicerMulti: { on: several.has(o.name) }, slicerLinks: { disabled: !o.pivots.length } });
}
