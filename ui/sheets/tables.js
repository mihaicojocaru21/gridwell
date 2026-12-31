// Tables: how Excel's table styles look, and the commands of the Table design tab.
const TABLE_STYLES = [['Light', 21], ['Medium', 28], ['Dark', 11]].map(([kind, n]) => [kind, Array.from({ length: n }, (_, i) => `TableStyle${kind}${i + 1}`)]);
/** The colours of one of Excel's styles, or null for none and for a style of the file's own. */
function tableStyle(name) {
  const [, kind, no] = name.match(/^TableStyle(Light|Medium|Dark)(\d+)$/) || [], n = no - 1;
  if (!kind) return null;
  const a = n % 7 ? ACCENTS[n % 7 - 1] : '#000000', tint = p => n % 7 ? Kit.mix(a, '#ffffff', p) : Kit.mix('#000000', '#ffffff', { .8: .85, .6: .65, .4: .5 }[p]), set = Math.floor(n / 7), white = '#ffffff';
  if (kind === 'Light') return [
    { edge: a, head: { line: a }, band: tint(.8), total: { line: a }, text: n % 7 ? Kit.mix(a, '#000000', .25) : null },
    { edge: a, box: true, head: { fill: a, color: white }, rows: a, total: { line: a, double: true } },
    { edge: a, box: true, grid: a, head: { line: a, thick: true }, band: tint(.8), total: { line: a, double: true } },
  ][set];
  if (kind === 'Medium') return [
    { edge: tint(.4), box: true, head: { fill: a, color: white }, rows: tint(.4), band: tint(.8), total: { line: a, double: true } },
    { grid: white, head: { fill: a, color: white, line: white, thick: true }, body: tint(.8), band: tint(.6), total: { fill: a, color: white, line: white, thick: true }, side: { fill: a, color: white } },
    { edge: '#000000', head: { fill: a, color: white, line: '#000000' }, band: '#d9d9d9', total: { line: '#000000', double: true }, side: { fill: a, color: white } },
    { edge: tint(.4), box: true, grid: tint(.4), head: { fill: tint(.8) }, body: tint(.8), band: tint(.6), total: { line: a } },
  ][set];
  const b = n % 7 ? a : '#737373', deep = Kit.mix(b, '#000000', .25);
  if (set === 0) return { head: { fill: '#000000', color: white, line: white, thick: true }, body: b, band: deep, text: white, total: { fill: Kit.mix(b, '#000000', .45), color: white, line: white, thick: true }, side: { fill: deep, color: white } };
  const pair = [['#000000', '#7f7f7f'], [ACCENTS[1], ACCENTS[0]], [ACCENTS[3], ACCENTS[2]], [ACCENTS[5], ACCENTS[4]]][n - 7], pale = p => Kit.mix(pair[1], '#ffffff', p);
  return { head: { fill: pair[0], color: white }, body: pale(.8), band: pale(.6), total: { line: '#000000', double: true } };
}
/** Fills, lines and text colours that the tables add to a part of the sheet. */
function tableMarks(w) {
  const out = { fills: [], looks: new Map() };
  for (const l of info.lists || []) {
    const st = meets(l.rect, w) && tableStyle(l.style), t = l.rect;
    if (!st) continue;
    const end = l.totals ? t.r1 - 1 : t.r1, line = (s, side, color, wide) => { if (!color) return; const [x, y, a, b] = boxOf(s), d = place(div('back'), side === 'right' ? x + a - 1 : Math.max(0, x - 1), side === 'bottom' ? y + b - wide : Math.max(0, y - 1), side === 'left' || side === 'right' ? 1 : a, side === 'left' || side === 'right' ? b : wide); d.style.background = color; out.fills.push(d); };
    const c0 = Math.max(t.c0, w.c0), c1 = Math.min(t.c1, w.c1);
    // Bands count the rows that can be seen, so they stay even in a filtered table.
    let seen = 0;
    if (l.row_bands && st.band) for (let r = t.r0 + 1; r < Math.max(t.r0 + 1, w.r0); r++) if (!hiddenSet.has(r)) seen++;
    for (let r = Math.max(t.r0, w.r0); r <= Math.min(t.r1, w.r1); r++) {
      if (hiddenSet.has(r)) continue;
      const head = r === t.r0, total = l.totals && r === t.r1, part = head ? st.head : total ? st.total : {}, row = { r0: r, r1: r, c0, c1 }, band = !head && !total && l.row_bands && seen++ % 2 === 0 && st.band;
      const fill = part.fill || (total ? null : band || st.body);
      if (fill) out.fills.push(fillBox(row, fill));
      if (!head && !total && !band && l.col_bands && st.band) for (let c = c0; c <= c1; c++) if ((c - t.c0) % 2 === 0 && !hiddenCols.has(c)) out.fills.push(fillBox({ ...row, c0: c, c1: c }, st.band));
      for (let c = c0; c <= c1; c++) {
        const side = !head && (l.first && c === t.c0 || l.last && c === t.c1);
        if (side && st.side && !total) out.fills.push(fillBox({ ...row, c0: c, c1: c }, st.side.fill));
        if (st.grid && c < t.c1) line({ ...row, c0: c, c1: c }, 'right', st.grid, 1);
        out.looks.set(key(r, c), { bold: head || total || side, color: part.color || side && st.side?.color || st.text || null });
      }
      if (!head && !total && (st.rows || st.grid) && r < end) line(row, 'bottom', st.rows || st.grid, 1);
      if (part.line) { line(row, total ? 'top' : 'bottom', part.line, part.thick ? 2 : 1); if (part.double && total) line({ ...row }, 'bottom', part.line, 1); }
      if (st.box) { if (w.c0 <= t.c0) line({ ...row, c1: t.c0 }, 'left', st.edge, 1); if (w.c1 >= t.c1) line({ ...row, c0: t.c1 }, 'right', st.edge, 1); }
      if (st.edge && head) line(row, 'top', st.edge, 1);
      if (st.edge && r === t.r1) line(row, 'bottom', st.edge, 1);
    }
  }
  return out;
}
const tableTile = name => {
  const st = tableStyle(name);
  return h('span', { class: 'tabletile' }, [0, 1, 2, 3, 4].map(i => { const part = i === 0 ? st?.head : i === 4 ? st?.total : null; return h('i', { style: { background: part?.fill || (i === 4 ? '#fff' : i % 2 && st?.band) || i && i < 4 && st?.body || '#fff', borderTop: i === 0 || i === 4 ? `1px solid ${st?.edge || part?.line || part?.fill || '#ddd'}` : `1px solid ${st?.rows || st?.grid || 'transparent'}`, borderBottom: i === 0 && part?.line ? `1px solid ${part.line}` : undefined } }); }));
};
const tableFlyout = pick => h('div', { class: 'styles' }, TABLE_STYLES.flatMap(([kind, l]) => { const g = gallery(l.map((n, i) => [`${kind} ${i + 1}`, tableTile(n), () => pick(n)]), 7); g.style.setProperty('--cols', 7); return [h('h6', {}, kind), g]; }));
const listFlyout = () => { const d = tableFlyout(n => setList({ style: n, clear: !listHere()?.style })); d.append(h('button', { class: 'k-item', onclick: () => { closePops(); setList({ style: '' }); } }, icon('clear'), 'No style')); return d; };
/** Changes the look of the table at the active cell. */
const setList = set => { const index = listIndex(); return index < 0 ? toast('Click a cell in the table first', { error: true }) : task('set_list', { index, set }); };
async function tableDialog(style = 'TableStyleMedium2') {
  if (listHere()) return setList({ style, clear: !listHere().style });
  const s = listArea();
  await selectRect(s);
  const f = await form({ title: 'Create table', fields: [{ id: 'at', label: 'Where is the data?', value: rectName(s) }, { id: 'header', label: 'The first row has headings', type: 'check', value: isOne(s) || hasHeadings(s) }] }), rect = f && rangeFrom(f.at);
  if (rect) return task('table', { rect, style, header: f.header });
}
const tableTab = () => ({ id: 'list', label: 'Table design', context: true, groups: [
  { label: 'Table', items: [big('listName', 'Rename', 'edit'), big('listSize', 'Resize', 'grid'), big('listDrop', 'Convert to range', 'clear')] },
  { label: 'Tools', items: [big('slicer2', 'Insert slicer', 'slicer'), big('pivot3', 'PivotTable', 'pivot'), big('dedupe2', 'Remove duplicates', 'dedupe')] },
  { label: 'Style options', items: [big('listRow', 'Add row', 'rows'), { rows: [[small('listTotals', 'Total row', 'sum', { toggle: true }), small('listSet:first', 'First column', 'columns', { toggle: true }), small('listSet:last', 'Last column', 'columns', { toggle: true })], [small('listSet:row_bands', 'Banded rows', 'rows', { toggle: true }), small('listSet:col_bands', 'Banded columns', 'columns', { toggle: true }), small('listFilter', 'Filter button', 'filter', { toggle: true })]] }] },
  { label: 'Style', items: [big('listStyle', 'Table style', 'table', { flyout: listFlyout })] },
] });
const TABLE_PARTS = ['row_bands', 'col_bands', 'first', 'last'];
const showTable = list => ribbon.set(Object.fromEntries(TABLE_PARTS.map(k => ['listSet:' + k, { on: !!list?.[k] }])));
const tableCommands = Object.fromEntries(TABLE_PARTS.map(k => ['listSet:' + k, () => setList({ [k]: !listHere()?.[k] })]));
