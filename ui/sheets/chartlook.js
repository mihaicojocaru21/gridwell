// How the chosen chart looks: styles, colours, axes, labels and trendlines.
const isRound = c => c.kind === 'pie' || c.kind === 'doughnut';
const partsOf = c => c.parts.length ? c.parts : [{ kind: c.kind, stacked: c.stacked }];
/** The series of a chart, or the slices of a pie: their number, name and colour. */
const chartKeys = i => { const { chart, data } = info.charts[i]; return isRound(chart) ? data.labels.map((name, k) => ({ at: k, name })) : data.series.map(s => ({ at: s.at, name: s.name })); };
const hexOf = c => c ? c.slice(1).toUpperCase() : null;
const paletteOf = (list, n) => Object.fromEntries(Array.from({ length: n }, (_, k) => [k, hexOf(list[k % list.length])]));
const shadesOf = c => [Kit.mix(c, '#000000', .35), c, Kit.mix(c, '#ffffff', .35), Kit.mix(c, '#ffffff', .6), Kit.mix(c, '#000000', .55), Kit.mix(c, '#ffffff', .75)];
const chartPalettes = () => [['Gridwell colours', HUES], ['Theme colours', ACCENTS], ['Greys', shadesOf('#7f7f7f')], ...ACCENTS.map((c, i) => [`Shades of accent ${i + 1}`, shadesOf(c)])];
const chartColoursFlyout = () => { const i = chosen.chart, n = Math.max(1, ...chartKeys(i).map(k => k.at + 1)), g = gallery(chartPalettes().map(([name, l]) => [name, h('span', { class: 'huetile' }, l.slice(0, 6).map(c => h('i', { style: { background: c } }))), () => saveChart(i, { colors: paletteOf(l, n) })]), 2); g.style.setProperty('--cols', 2); return g; };
/** Ready-made looks, as patches of the chart they are used on. */
function chartStyles(c) {
  const none = { back: null, labels: false, labelled: [], label: {}, gap: null, markers: false, smooth: false }, y = p => ({ y_axis: { ...c.y_axis, hide: false, ...p } });
  const line = partsOf(c).some(p => p.kind === 'line');
  return [['Simple', { ...none, ...y({ grid: null, fine: false }) }], ['With data labels', { ...none, labels: true, ...y({ grid: false, fine: false, hide: !isRound(c) && !partsOf(c).some(p => p.second) }) }], ['Detailed grid', { ...none, ...y({ grid: null, fine: true }), x_axis: { ...c.x_axis, grid: true } }], ['Grey background', { ...none, back: 'F2F2F2', ...y({ grid: null, fine: false }) }],
    ['Dark background', { ...none, back: '262626', ...y({ grid: null, fine: false }) }], line ? ['Smooth lines with markers', { ...none, smooth: true, markers: true, ...y({ grid: null, fine: false }) }] : ['Wide columns', { ...none, gap: 25, ...y({ grid: null, fine: false }) }], ['Dark with data labels', { ...none, back: '262626', labels: true, ...y({ grid: false, fine: false }) }], ['Theme background', { ...none, back: hexOf(Kit.mix(ACCENTS[0], '#ffffff', .85)), ...y({ grid: null, fine: false }) }]];
}
const chartStylesFlyout = () => {
  const i = chosen.chart, { chart, data } = info.charts[i];
  const g = gallery(chartStyles(chart).map(([name, p]) => { const tile = h('span', { class: 'charttile' }); drawChart(tile, { ...chart, ...p }, data, 440, 280); return [name, tile, () => saveChart(i, p)]; }), 4);
  g.style.setProperty('--cols', 4); return g;
};

// ---- Axes and gridlines ----
const AXES = { x_axis: 'Horizontal', y_axis: 'Vertical', y2_axis: 'Secondary' };
const axisNames = c => isRound(c) ? [] : Object.entries(AXES).filter(([k]) => k !== 'y2_axis' || c.parts.some(p => p.second)).map(([k, name]) => [k, c.kind === 'bar' ? { x_axis: 'Vertical', y_axis: 'Horizontal' }[k] : name]);
const setAxis = (i, k, patch) => saveChart(i, { [k]: { ...info.charts[i].chart[k], ...patch } });
const gridShown = (c, k) => c[k].grid ?? k === 'y_axis';
const gridItems = () => { const i = chosen.chart, c = chosenChart(); return axisNames(c).filter(a => a[0] !== 'y2_axis').flatMap(([k]) => { const across = (k === 'y_axis') !== (c.kind === 'bar') ? 'horizontal' : 'vertical'; return [{ label: `Primary major ${across}`, checked: gridShown(c, k), run: () => setAxis(i, k, { grid: !gridShown(c, k) }) }, { label: `Primary minor ${across}`, checked: c[k].fine, run: () => setAxis(i, k, { fine: !c[k].fine }) }]; }); };
const axisItems = () => { const i = chosen.chart, c = chosenChart(), l = axisNames(c); return [...l.map(([k, name]) => ({ label: `${name} axis`, checked: !c[k].hide, run: () => setAxis(i, k, { hide: !c[k].hide }) })), '-', ...l.map(([k, name]) => ({ label: `Format ${name.toLowerCase()} axis…`, run: () => formatAxis(k) }))]; };
const AXIS_CODES = [['', 'As in the cells'], ['0', '0'], ['0.00', '0.00'], ['#,##0', '#,##0'], ['#,##0.00', '#,##0.00'], ['0%', '0%'], ['0.0%', '0.0%'], ['$#,##0', '$#,##0'], ['[$€] #,##0', '€ #,##0'], ['#,##0,"K"', 'Thousands (K)'], ['#,##0.0,,"M"', 'Millions (M)'], ['0.00E+00', '0.00E+00'], ['own', 'Custom code']];
async function formatAxis(k) {
  const i = chosen.chart, c = chosenChart(), a = c[k], values = k !== 'x_axis' || c.kind === 'scatter', name = axisNames(c).find(x => x[0] === k)[1], known = AXIS_CODES.some(x => x[0] === (a.num || ''));
  const f = await form({ title: `Format ${name.toLowerCase()} axis`, fields: [
    ...(values ? [{ id: 'min', label: 'Minimum', type: 'number', placeholder: 'Automatic', value: a.min }, { id: 'max', label: 'Maximum', type: 'number', placeholder: 'Automatic', value: a.max }, { id: 'step', label: 'Major unit', type: 'number', placeholder: 'Automatic', value: a.step },
      { id: 'pick', label: 'Number format', type: 'select', options: AXIS_CODES.map(([value, label]) => ({ value, label })), value: known ? a.num || '' : 'own' }, { id: 'num', label: 'Custom code', placeholder: '#,##0.0', value: known ? '' : a.num }, { id: 'log', label: 'Logarithmic scale', type: 'check', value: a.log }] : []),
    { id: 'back', label: values ? 'Values in reverse order' : 'Categories in reverse order', type: 'check', value: a.back }, { id: 'grid', label: 'Major gridlines', type: 'check', value: gridShown(c, k) }, { id: 'fine', label: 'Minor gridlines', type: 'check', value: a.fine }, { id: 'show', label: 'Show the axis', type: 'check', value: !a.hide }] });
  if (!f) return;
  const { pick, show, num, ...rest } = f;
  return setAxis(i, k, { ...rest, hide: !show, grid: f.grid === (k === 'y_axis') ? null : f.grid, ...(values ? { num: (pick === 'own' ? num.trim() : pick) || null } : {}) });
}

// ---- Data labels ----
const PLACES = { outEnd: 'Outside end', inEnd: 'Inside end', ctr: 'Centre', inBase: 'Inside base', t: 'Above', b: 'Below', l: 'Left', r: 'Right' };
/** The places that every series of the chart allows. */
function placesOf(c) {
  const of = p => ({ column: p.stacked ? ['ctr', 'inEnd', 'inBase'] : ['ctr', 'inEnd', 'inBase', 'outEnd'], line: ['ctr', 'l', 'r', 't', 'b'], pie: ['ctr', 'inEnd', 'outEnd'], area: [], doughnut: [] })[{ bar: 'column', scatter: 'line' }[p.kind] || p.kind], all = partsOf(c).map(of);
  return all[0].filter(p => all.every(l => l.includes(p)));
}
const labelItems = () => { const i = chosen.chart, c = chosenChart(); return [{ label: 'None', checked: !c.labels, run: () => saveChart(i, { labels: false }) }, { label: 'Automatic', checked: c.labels && !c.label.place, run: () => saveChart(i, { labels: true, label: { ...c.label, place: '' } }) }, ...placesOf(c).map(p => ({ label: PLACES[p], checked: c.labels && c.label.place === p, run: () => saveChart(i, { labels: true, label: { ...c.label, place: p } }) })), '-', { label: 'More data label options…', run: () => run('labelOptions') }]; };
async function labelOptions() {
  const i = chosen.chart, c = chosenChart(), l = c.label, round = isRound(c), usual = !l.value && !l.percent && !l.name && !l.series, known = AXIS_CODES.some(x => x[0] === (l.num || '')), keys = round ? [] : chartKeys(i);
  const says = [['value', 'Value', l.value || usual && !round], round && ['percent', 'Percentage', l.percent || usual], ['name', 'Category name', l.name], ['series', 'Series name', l.series]].filter(Boolean).map(([k, label, on]) => Object.assign(tick(label, on), { k }));
  const on = keys.map(k => Object.assign(tick(k.name, c.labels && (!c.labelled.length || c.labelled.includes(k.at))), { at: k.at }));
  if (!c.labels) on.forEach(t => { t.box.checked = true; });
  const place = pickOne([['', 'Automatic'], ...placesOf(c).map(p => [p, PLACES[p]])], l.place), code = pickOne(AXIS_CODES, known ? l.num || '' : 'own', v => { own.hidden = v !== 'own'; }), custom = h('input', { class: 'k-field', value: known ? '' : l.num, placeholder: '#,##0.0' }), own = h('label', { class: 'k-label', hidden: known }, h('span', {}, 'Custom code'), custom);
  const field = (label, x) => h('label', { class: 'k-label' }, h('span', {}, label), x), body = h('div', { style: { display: 'grid', gap: '12px' } }, h('div', { role: 'group', 'aria-label': 'Labels show', style: { display: 'grid', gap: '4px' } }, h('span', {}, 'Labels show'), says), field('Position', place), field('Number format', code), own, on.length > 1 && h('div', { role: 'group', 'aria-label': 'Labels on', style: { display: 'grid', gap: '4px', maxHeight: '160px', overflow: 'auto' } }, h('span', {}, 'Labels on'), on));
  if (!await dialog({ title: 'Data labels', body, buttons: [{ label: 'OK', value: true, primary: true }, { label: 'Cancel', value: false }] })) return;
  const label = { ...Object.fromEntries(says.map(t => [t.k, t.box.checked])), place: place.value, num: (code.value === 'own' ? custom.value.trim() : code.value) || null }, which = on.filter(t => t.box.checked).map(t => t.at);
  if (!says.some(t => t.box.checked) || on.length && !which.length) return saveChart(i, { labels: false });
  return saveChart(i, { labels: true, labelled: which.length === on.length ? [] : which, label });
}

// ---- Trendlines ----
const canTrend = c => !isRound(c) && partsOf(c).some(p => !p.stacked);
const trendItems = () => {
  const i = chosen.chart, c = chosenChart(), keys = chartKeys(i).filter(k => !(c.parts[k.at] || c).stacked);
  const add = kind => { const each = keys.length > 1 ? keys.map(k => ({ label: k.name, run: () => go_(k.at) })) : null, go_ = at => saveChart(i, { trends: [...c.trends, { series: at, kind, order: 2, equation: false, r2: false, ahead: 0 }] }); return { label: TRENDS[kind], ...(each ? { items: each } : { run: () => go_(keys[0].at) }) }; };
  return [...['linear', 'exp', 'movingAvg'].map(add), '-', { label: 'More trendline options…', run: () => run('trendOptions') }, c.trends.length > 0 && { label: 'Remove all trendlines', run: () => saveChart(i, { trends: [] }) }].filter(Boolean);
};
async function trendOptions(at = 0) {
  const i = chosen.chart, c = chosenChart(), keys = chartKeys(i).filter(k => !(c.parts[k.at] || c).stacked), old = c.trends[at], t = old || { series: keys[0].at, kind: 'linear', order: 2, equation: false, r2: false, ahead: 0 };
  const f = await form({ title: old ? 'Format trendline' : 'Add trendline', ok: old ? 'OK' : 'Add', fields: [
    { id: 'series', label: 'Series', type: 'select', options: keys.map(k => ({ value: k.at, label: k.name })), value: t.series }, { id: 'kind', label: 'Type', type: 'select', options: Object.entries(TRENDS).map(([value, label]) => ({ value, label })), value: t.kind },
    { id: 'order', label: 'Order of the polynomial, or periods of the moving average', type: 'number', min: 2, max: 255, step: 1, value: t.order }, { id: 'ahead', label: 'Forecast forward, in periods', type: 'number', min: 0, value: t.ahead }, { id: 'equation', label: 'Show equation on chart', type: 'check', value: t.equation }, { id: 'r2', label: 'Show R-squared value on chart', type: 'check', value: t.r2 }] });
  if (!f) return;
  const now = { ...f, series: +f.series, order: f.order || 2, ahead: f.ahead || 0 };
  return saveChart(i, { trends: old ? c.trends.map((x, k) => k === at ? now : x) : [...c.trends, now] });
}

// ---- Series ----
/** Colours of the series or slices, the space between columns, and markers. */
async function formatSeries(at) {
  const i = chosen.chart, c = chosenChart(), keys = chartKeys(i).slice(0, 100), colours = { ...c.colors }, list = h('div', { class: 'huelist' }), has = k => partsOf(c).some(p => p.kind === k);
  const rows = keys.map(k => { const b = h('button', { class: 'k-btn', type: 'button', 'aria-label': `Colour of ${k.name}`, onclick: () => Kit.colors(b, { value: hueOf({ colors: colours }, k.at), none: 'Automatic', pick: v => { if (v) colours[k.at] = hexOf(v); else delete colours[k.at]; paint_(); } }) }, h('i', {}), 'Colour'), paint_ = () => { b.firstChild.style.background = hueOf({ colors: colours }, k.at); }; paint_(); return [h('span', {}, k.name), b]; });
  list.append(...rows.flat());
  const gap = h('input', { class: 'k-field', type: 'number', min: 0, max: 500, step: 1, value: c.gap ?? 80 }), marks = tick('Markers', c.markers), smooth = tick('Smoothed line', c.smooth);
  const body = h('div', { style: { display: 'grid', gap: '12px' } }, list, has('column') || has('bar') ? h('label', { class: 'k-label' }, h('span', {}, 'Gap width, in percent of a column'), gap) : null, has('line') ? [marks, smooth] : null), done = dialog({ title: isRound(c) ? 'Format slices' : 'Format data series', body, buttons: [{ label: 'OK', value: true, primary: true, check: () => gap.reportValidity() }, { label: 'Cancel', value: false }] });
  rows[keys.findIndex(k => k.at === at)]?.[1].focus();
  if (await done) return saveChart(i, { colors: colours, gap: +gap.value === 80 || gap.value === '' ? null : +gap.value, markers: marks.box.checked, smooth: smooth.box.checked });
}
const chartBack = c => saveChart(chosen.chart, { back: hexOf(c) });

/** Double-clicking a part of a chart opens what changes it. */
function openPart(part) {
  if (!chosenChart()) return;
  if (part?.startsWith('series:')) return formatSeries(+part.slice(7));
  return ({ x: () => formatAxis('x_axis'), y: () => formatAxis('y_axis'), y2: () => formatAxis('y2_axis'), titles: () => run('axisTitles'), trend: () => trendOptions(0) })[part]?.() ?? run('chartTitle');
}
const legendItems = () => { const now = chosenChart(), at = now.legend || (isRound(now) ? 'right' : info.charts[chosen.chart].data.series.length > 1 ? 'bottom' : 'none'); return [['none', 'None'], ['right', 'Right'], ['top', 'Top'], ['left', 'Left'], ['bottom', 'Bottom']].map(([v, label]) => ({ label, checked: at === v, run: () => saveChart(chosen.chart, { legend: v }) })); };
const chartTab = () => ({ id: 'chart', label: 'Chart design', context: true, groups: [
  { label: 'Chart elements', items: [big('chartTitle', 'Chart title', 'edit'), big('axisTitles', 'Axis titles', 'textbox'), { rows: [[small('axes', 'Axes', 'scatter', { menu: axisItems })], [small('gridlines_', 'Gridlines', 'grid', { menu: gridItems })]] }, { rows: [[small('legend', 'Legend', 'bullets', { menu: legendItems })], [small('trendline', 'Trendline', 'chartLine', { menu: trendItems })]] }, big('dataLabels', 'Data labels', 'hash', { menu: labelItems })] },
  { label: 'Chart styles', items: [big('chartStyles', 'Chart styles', 'styles', { flyout: chartStylesFlyout }), big('chartColours', 'Change colours', 'color', { flyout: chartColoursFlyout }), { rows: [[small('formatSeries', 'Format series', 'bars')], [{ type: 'color', id: 'chartBack', label: 'Chart background', icon: 'fill', value: '#f2f2f2', none: 'White' }]] }] },
  { label: 'Data', items: [big('chartData', 'Select data', 'grid')] },
  { label: 'Type', items: [big('chartType', 'Change chart type', 'chart', { menu: () => typeItems(chosen.chart) }), big('seriesType', 'Type of each series', 'combo')] },
  { label: 'Arrange', items: [big('deleteObject', 'Delete', 'delete')] },
] });
const chartCommands = { chartTitle: () => chartTitle(), seriesType: () => seriesType(), axisTitles: () => axisTitles(), chartData: () => chartData(), labelOptions: () => labelOptions(), trendOptions: () => trendOptions(chosenChart().trends.length), formatSeries: () => formatSeries(), chartBack: c => chartBack(c) };
const chartMenu = (i, part) => { const c = info.charts[i].chart, axis = { x: 'x_axis', y: 'y_axis', y2: 'y2_axis' }[part]; return [axis && { label: 'Format axis…', icon: 'edit', run: () => formatAxis(axis) }, part?.startsWith('series:') && { label: isRound(c) ? 'Format slices…' : 'Format data series…', icon: 'bars', run: () => formatSeries(+part.slice(7)) }, part === 'trend' && { label: 'Format trendline…', icon: 'chartLine', run: () => trendOptions(0) }, (axis || part?.startsWith('series:') || part === 'trend') && '-',
  { label: 'Change chart type', icon: 'chart', items: typeItems(i) }, { label: 'Chart title…', icon: 'edit', run: () => run('chartTitle') }, { label: 'Data labels', icon: 'hash', items: labelItems() }, canTrend(c) && { label: 'Add trendline…', icon: 'chartLine', run: () => run('trendOptions') }, { label: 'Select data…', icon: 'grid', run: () => run('chartData') }, '-', { label: 'Delete', icon: 'delete', run: deleteChosen }].filter(Boolean); };
function showChart() {
  const c = chosenChart(), round = !c || isRound(c);
  ribbon.set({ axisTitles: { disabled: round }, axes: { disabled: round }, gridlines_: { disabled: round }, trendline: { disabled: !c || !canTrend(c) }, seriesType: { disabled: info.charts[chosen?.chart]?.data.series.length < 2 }, chartBack: { value: c?.back ? '#' + c.back.toLowerCase() : null } });
}
