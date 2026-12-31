// Pages: the same drawing code as the sheet, cut into sheets of paper.
const PAPER = { 9: ['A4', 210, 297], 1: ['Letter', 215.9, 279.4], 8: ['A3', 297, 420], 11: ['A5', 148, 210], 5: ['Legal', 215.9, 355.6] };
const paperSize = p => { const [, a, b] = PAPER[p.paper] || PAPER[9], mm = 96 / 25.4; return p.landscape ? [b * mm, a * mm] : [a * mm, b * mm]; };
/** Where the pages of the sheet now measured begin and end, up to row `cut`. */
function cutPages(p, area, cut) {
  const [W, H] = paperSize(p), [ml, mr, mt, mb] = p.margins.map(x => x * 96), room = W - ml - mr, tall = H - mt - mb;
  const head = p.headings ? 40 : 0, headTop = p.headings ? 20 : 0, wide = left[area.c1 + 1] - left[area.c0], high = topOf(area.r1 + 1) - topOf(area.r0);
  const titleH = p.title_rows ? topOf(p.title_rows[1] + 1) - topOf(p.title_rows[0]) : 0, titleW = p.title_cols ? left[p.title_cols[1] + 1] - left[p.title_cols[0]] : 0;
  let scale = p.scale / 100;
  if (p.fit) scale = Math.max(.1, Math.min(1, p.fit[0] ? room * p.fit[0] / (wide + head) : 1, p.fit[1] ? tall * p.fit[1] / (high + headTop) : 1));
  const pw = room / scale - head, ph = tall / scale - headTop;
  const split = (from, to, pos, size, breaks) => { const list = []; let a = from; for (let i = from; i <= to; i++) { if (i > a && (pos(i + 1) - pos(a) > size(a) + .5 || breaks.includes(i))) { list.push([a, i - 1]); a = i; } } list.push([a, to]); return list; };
  return { W, H, ml, mt, room, tall, head, headTop, titleH, titleW, scale, pw,
    across: split(area.c0, area.c1, c => left[c], c => p.title_cols && c > p.title_cols[1] ? pw - titleW : pw, p.fit?.[0] ? [] : p.col_breaks), down: split(area.r0, cut, topOf, r => p.title_rows && r > p.title_rows[1] ? ph - titleH : ph, p.fit?.[1] ? [] : p.breaks) };
}
let endsKept = '', ends_;
/** The ends of the pages on the sheet in view, for lines over its cells. */
function pageEnds() {
  const p = info.page, area = p.area || { r0: 0, c0: 0, r1: info.used[0], c1: info.used[1] }, now = JSON.stringify([p, area, shape(info), sheet]);
  if (now !== endsKept) { endsKept = now; ends_ = withSheet({ info, cells: [] }, 1, () => cutPages(p, area, area.r1)); }
  const lines = [...ends_.across.map(([, c]) => [true, left[c + 1], p.col_breaks.includes(c + 1)]), ...ends_.down.map(([, r]) => [false, topOf(r + 1), p.breaks.includes(r + 1)])], pages = [];
  let n = 0;
  for (const [c0, c1] of ends_.across) for (const [r0, r1] of ends_.down) if (++n && pages.length < 400) { const [x, y, a, b] = boxOf({ r0, r1, c0, c1 }); pages.push([x, y, a, b, n]); }
  return { lines, pages, r1: area.r1, c1: area.c1 };
}
/** Splits a sheet into pages and draws them. Returns the page elements. */
async function makePages(s, limit = Infinity) {
  let view = await invoke('get_view', { sheet: s, rects: [] });
  const p = view.info.page, used = view.info.used;
  // Charts and pictures are printed too, so they count as used space.
  const objects = [...view.info.charts.map(c => c.chart), ...view.info.pictures, ...view.info.shapes, ...view.info.slicers.map(o => ({ ...o, c: 0, r: 0, dx: o.x, dy: o.y }))];
  let area = p.area || { r0: 0, c0: 0, r1: used[0], c1: used[1] };
  if (!p.area) withSheet(view, 1, () => { for (const o of objects) { area.c1 = Math.max(area.c1, colAt(left[o.c] + o.dx + o.w)); area.r1 = Math.max(area.r1, rowAt(topOf(o.r) + o.dy + o.h)); } });
  area.r1 = Math.min(area.r1, ROWS - 1);
  const cut = limit < Infinity ? Math.min(area.r1, area.r0 + limit * 90) : area.r1, title = p.title_rows ? { ...area, r0: p.title_rows[0], r1: p.title_rows[1] } : null, side = p.title_cols ? { ...area, c0: p.title_cols[0], c1: p.title_cols[1] } : null;
  const outside = [title && title.r0 < area.r0 && title, side && side.c0 < area.c0 && { ...side, r1: cut }, title && side && title.r0 < area.r0 && side.c0 < area.c0 && { ...title, c0: side.c0, c1: side.c1 }].filter(Boolean);
  view = await invoke('get_view', { sheet: s, rects: [{ ...area, r1: cut }, ...outside] });
  const book = status.name || 'Untitled', out = [];
  withSheet(view, 1, () => {
    formulas = false;
    const { W, H, ml, mt, room, tall, head, headTop, titleH, titleW, scale, pw, across, down } = cutPages(p, area, cut);
    const total = across.length * (cut < area.r1 ? Math.ceil(down.length * (area.r1 - area.r0) / (cut - area.r0)) : down.length);
    for (const [c0, c1] of across) for (const [r0, r1] of down) {
      if (out.length >= limit) return;
      const page = h('div', { class: 'sheetpage', style: { width: W + 'px', height: H + 'px' } }), again = title && r0 > title.r1, beside = side && c0 > side.c1, sideW = beside ? titleW : 0;
      const w = left[c1 + 1] - left[c0], t = topOf(r1 + 1) - topOf(r0), full = (w + head + sideW) * scale, x0 = p.center ? ml + Math.max(0, (room - full) / 2) : ml;
      let y = mt + (p.middle ? Math.max(0, (tall - (t + headTop + (again ? titleH : 0)) * scale) / 2) : 0);
      const strip = (r, x, top) => {
        const clip = place(div('clip'), x0 + (head + x) * scale, top, Math.min(left[r.c1 + 1] - left[r.c0], pw + 1) * scale + 1, (topOf(r.r1 + 1) - topOf(r.r0)) * scale + 1), inner = div('inner'), l = div('lines'), layer = div('cells');
        if (p.gridlines) gridLines(l, r);
        drawCells(layer, r, true);
        inner.append(l, layer);
        for (const { chart: o, data } of info.charts) { const d = place(div('chart'), left[o.c] + o.dx, topOf(o.r) + o.dy, o.w, o.h); drawChart(d, o, data, o.w, o.h); inner.append(d); }
        info.pictures.forEach((o, i) => { const d = place(div('picture'), left[o.c] + o.dx, topOf(o.r) + o.dy, o.w, o.h); d.append(h('img', { src: pictureUrl(s, i, o), alt: '' })); inner.append(d); });
        for (const o of info.shapes) { const d = place(div('shape'), left[o.c] + o.dx, topOf(o.r) + o.dy, o.w, o.h), body = d.appendChild(div('body')); drawShape(body, o); inner.append(d); }
        for (const o of info.slicers) { const d = place(div('slicer'), o.x, o.y, o.w, o.h), body = d.appendChild(div('body')); drawSlicer(body, o); inner.append(d); }
        inner.style.cssText += `transform:scale(${scale}) translate(${-left[r.c0]}px, ${-topOf(r.r0)}px)`;
        clip.append(inner); page.append(clip);
        if (p.headings && !(beside && x)) for (let i = r.r0; i <= r.r1; i++) if (!hiddenSet.has(i)) page.append(Object.assign(place(div('clip'), x0, top + (topOf(i) - topOf(r.r0)) * scale, head * scale, heightOf(i) * scale), { textContent: i + 1, style: `position:absolute;left:${x0}px;top:${top + (topOf(i) - topOf(r.r0)) * scale}px;width:${head * scale}px;font:${11 * scale}px Calibri;text-align:center` }));
      };
      if (p.headings) { for (const [a, b, x] of beside ? [[side.c0, side.c1, 0], [c0, c1, sideW]] : [[c0, c1, 0]]) for (let c = a; c <= b; c++) page.append(h('div', { class: 'clip', style: { left: x0 + (head + x + left[c] - left[a]) * scale + 'px', top: y + 'px', width: (left[c + 1] - left[c]) * scale + 'px', font: `${11 * scale}px Calibri`, textAlign: 'center' } }, colName(c))); y += headTop * scale; }
      if (again) { if (beside) strip({ ...title, c0: side.c0, c1: side.c1 }, 0, y); strip({ ...title, c0, c1 }, sideW, y); y += titleH * scale; }
      if (beside) strip({ r0, r1, c0: side.c0, c1: side.c1 }, 0, y);
      strip({ r0, r1, c0, c1 }, sideW, y);
      const no = out.length + 1, codes = x => x.replace(/&([PNDTAF&])/g, (_, k) => ({ P: no, N: total, D: new Date().toLocaleDateString(), T: new Date().toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' }), A: sheets[s], F: book, '&': '&' })[k]);
      // Excel keeps the three parts of a header in one text, marked &L, &C and &R.
      const parts = x => { const o = { L: '', C: '', R: '' }; let k = 'C'; for (const t of x.split(/(&[LCR])/)) if (/^&[LCR]$/.test(t)) k = t[1]; else o[k] += t; return ['L', 'C', 'R'].map(k => h('span', {}, codes(o[k]))); };
      if (p.header) page.append(h('div', { class: 'hf', style: { top: '28px' } }, parts(p.header)));
      if (p.footer) page.append(h('div', { class: 'hf', style: { bottom: '28px' } }, parts(p.footer)));
      out.push(page);
    }
    out.total = total;
  });
  return out;
}
const pageSheet = new CSSStyleSheet();
document.adoptedStyleSheets = [pageSheet];
async function drawPrint(all) {
  const list = all ? sheets.map((_, i) => i).filter(i => !status.tabs[i].hidden) : [sheet], pages = [];
  for (const s of list) pages.push(...await makePages(s));
  const p = info.page, [size] = PAPER[p.paper] || PAPER[9];
  // The page policy allows no inline style sheets, so this one is built in script.
  pageSheet.replaceSync(`@page { size: ${size} ${p.landscape ? 'landscape' : 'portrait'}; margin: 0; }`);
  $('printout').replaceChildren(...pages);
  await Promise.all([...$('printout').querySelectorAll('img')].map(i => i.decode().catch(() => {})));
  return () => $('printout').replaceChildren();
}
async function sheetPdf(all, path) { try { if (await Kit.savePdf(status.name, () => drawPrint(all), path)) Kit.closeBack(true); } catch (e) { toast(String(e), { error: true }); } }
/** The Print page of the File menu: settings on the left, the real pages on the right. */
function printPage(main) {
  const preview = h('div', { class: 'pages' }), note = h('p', { class: 'k-note' });
  const draw = async () => {
    const pages = await makePages(sheet, 12), total = pages.total ?? pages.length;
    note.textContent = total > pages.length ? `About ${total} pages; the first ${pages.length} are shown` : total === 1 ? '1 page' : `${total} pages`;
    const scale = Math.min(1, (preview.clientWidth - 48) / (parseFloat(pages[0]?.style.width) || 800));
    for (const p of pages) p.style.zoom = scale;
    preview.replaceChildren(...pages);
  };
  const set = patch => task('page', { page: { ...info.page, ...patch } }).then(draw);
  const select = (label, value, options, pick) => { const s = h('select', { class: 'k-field', onchange: () => pick(s.value) }, options.map(([v, t]) => h('option', { value: String(v) }, t))); s.value = String(value); return h('label', { class: 'k-label' }, h('span', {}, label), s); };
  const check = (label, k) => h('label', { class: 'k-check' }, h('input', { type: 'checkbox', checked: !!info.page[k], onchange: e => set({ [k]: e.target.checked }) }), label);
  const all = h('input', { type: 'checkbox' }), p = info.page, m = p.margins.join();
  const out = Kit.printer({ draw: () => drawPrint(all.checked), landscape: () => info.page.landscape });
  main.append(h('h1', {}, 'Print'), h('div', { class: 'k-print' }, h('div', {}, out.go, note, ...out.fields,
    h('label', { class: 'k-check' }, all, 'All sheets'),
    select('Orientation', p.landscape, [[false, 'Portrait'], [true, 'Landscape']], v => set({ landscape: v === 'true' })),
    select('Paper', p.paper, Object.entries(PAPER).map(([k, v]) => [k, v[0]]), v => set({ paper: +v })),
    select('Margins', MARGINS.find(x => x[1].join() === m)?.[1].join() ?? m, [...MARGINS.map(x => [x[1].join(), x[0]]), ...(MARGINS.some(x => x[1].join() === m) ? [] : [[m, 'Custom']])], v => set({ margins: v.split(',').map(Number) })),
    select('Size', p.fit ? p.fit.join() : 'none', [['none', p.scale === 100 ? 'Actual size' : `${p.scale}%`], ['1,1', 'Fit sheet on one page'], ['1,0', 'Fit all columns on one page'], ['0,1', 'Fit all rows on one page']], v => set({ fit: v === 'none' ? null : v.split(',').map(Number) })),
    check('Gridlines', 'gridlines'), check('Row and column headings', 'headings'), check('Centre across the page', 'center'), h('button', { class: 'k-btn', onclick: () => pageDialog().then(draw) }, 'Page setup'),
    h('button', { class: 'k-btn', onclick: () => sheetPdf(all.checked) }, 'Save as PDF'), out.more), preview));
  draw();
}
const MARGINS = [['Normal', [.7, .7, .75, .75]], ['Wide', [1, 1, 1, 1]], ['Narrow', [.25, .25, .75, .75]]];
/** All page settings together, as in Excel's Page setup. */
async function pageDialog(first = 'Page') {
  const p = structuredClone(info.page), inches = navigator.language === 'en-US', unit = inches ? 1 : 2.54, round = x => Math.round(x * unit * 100) / 100, number = (label, value, on, more = {}) => field(label, h('input', { class: 'k-field', type: 'number', min: '0', step: 'any', value: String(value), oninput: e => e.target.value !== '' && on(+e.target.value), ...more }));
  let size = p.fit ? 'fit' : 'scale', fit = p.fit || [1, 1];
  const texts = { area: p.area ? rectName(p.area) : '', rows: p.title_rows ? `${p.title_rows[0] + 1}:${p.title_rows[1] + 1}` : '', cols: p.title_cols ? `${colName(p.title_cols[0])}:${colName(p.title_cols[1])}` : '' };
  const text = (label, k, placeholder) => field(label, h('input', { class: 'k-field', value: texts[k], placeholder, spellcheck: 'false', oninput: e => { texts[k] = e.target.value; } }));
  const pages = {
    Page: () => { const mid = h('div', { class: 'two' }), show = () => mid.replaceChildren(...(size === 'scale' ? [number('Per cent of normal size', p.scale, v => { p.scale = clamp(Math.round(v), 10, 400); }, { min: '10', max: '400' })] : [number('Pages wide, 0 for as many as needed', fit[0], v => { fit = [Math.round(v), fit[1]]; }), number('Pages tall, 0 for as many as needed', fit[1], v => { fit = [fit[0], Math.round(v)]; })])); show();
      return [h('div', { class: 'two' }, field('Orientation', pickOne([['', 'Portrait'], ['1', 'Landscape']], p.landscape ? '1' : '', v => { p.landscape = !!v; })), field('Paper size', pickOne(Object.entries(PAPER).map(([k, v]) => [k, v[0]]), p.paper, v => { p.paper = +v; })), field('Scaling', pickOne([['scale', 'Adjust to a percentage'], ['fit', 'Fit to pages']], size, v => { size = v; show(); }))), mid]; },
    Margins: () => [h('div', { class: 'two' }, ['Left', 'Right', 'Top', 'Bottom'].map((label, i) => number(`${label}, in ${inches ? 'inches' : 'cm'}`, round(p.margins[i]), v => { p.margins[i] = v / unit; }))), tick('Centre across the page', p.center, on => { p.center = on; }), tick('Centre down the page', p.middle, on => { p.middle = on; })],
    Sheet: () => [text('Print area', 'area', 'A1:F40'), h('div', { class: 'two' }, text('Rows to repeat at the top', 'rows', '1:2'), text('Columns to repeat at the left', 'cols', 'A:B')), tick('Gridlines', p.gridlines, on => { p.gridlines = on; }), tick('Row and column headings', p.headings, on => { p.headings = on; })],
  };
  const body = h('div', {}), tabs = h('div', { class: 'dtabs', role: 'tablist' }, Object.keys(pages).map(k => h('button', { type: 'button', role: 'tab', onclick: () => open(k) }, k))), open = k => { for (const b of tabs.children) b.ariaSelected = String(b.textContent === k); body.replaceChildren(h('div', { class: 'page', style: { minHeight: '220px' } }, pages[k]())); };
  open(first);
  const [W, H] = paperSize(p), answer = await dialog({ title: 'Page setup', wide: true, body: h('div', {}, tabs, body), buttons: [{ label: 'OK', value: 'ok', primary: true }, { label: 'Header and footer…', value: 'head' }, { label: 'Cancel', value: null }] });
  if (!answer) return;
  const span = (t, rows) => { if (!t.trim()) return null; const s = rangeFrom(t); return s && (rows ? [s.r0, Math.min(s.r1, s.r0 + 200)] : [s.c0, Math.min(s.c1, s.c0 + 100)]); };
  p.area = texts.area.trim() ? rangeFrom(texts.area) : null; p.title_rows = span(texts.rows, true); p.title_cols = span(texts.cols, false);
  if (texts.area.trim() && !p.area || texts.rows.trim() && !p.title_rows || texts.cols.trim() && !p.title_cols) return;
  if (p.margins[0] + p.margins[1] > Math.min(W, H) / 96 - .5 || p.margins[2] + p.margins[3] > Math.min(W, H) / 96 - .5) return toast('The margins leave no room for the sheet', { error: true });
  p.fit = size === 'fit' ? fit : null;
  const r = await task('page', { page: p });
  if (answer === 'head') await headerDialog();
  return r;
}
