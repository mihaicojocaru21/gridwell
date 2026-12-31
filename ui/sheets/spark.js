// Sparklines: small charts inside cells.
/** Draws one sparkline in a box of this size. `g` is the look of its group. */
function sparkMark(g, s, w, t, k) {
  const ns = 'http://www.w3.org/2000/svg', svg = document.createElementNS(ns, 'svg'), v = s.values, n = v.length, seen = v.filter(x => x !== null);
  svg.setAttribute('width', w); svg.setAttribute('height', t);
  if (!seen.length) return svg;
  const add = (tag, attrs) => { const e = document.createElementNS(ns, tag); for (const a in attrs) e.setAttribute(a, attrs[a]); svg.append(e); }, ink = c => '#' + g.colors[c];
  const line = g.kind === 'line', wins = g.kind === 'stacked', px = 3 * k, py = (line ? 4 : 2) * k, W = Math.max(1, w - 2 * px), H = Math.max(1, t - 2 * py);
  const least = Math.min(...seen), most = Math.max(...seen);
  let lo = wins ? -1 : s.min ?? least, hi = wins ? 1 : s.max ?? most;
  if (hi <= lo) { if (line) { lo -= 1; hi += 1; } else { lo = Math.min(0, lo); hi = Math.max(0, hi, lo + 1); } }
  const y = x => py + H * (1 - (clamp(x, lo, hi) - lo) / (hi - lo)), place = i => g.back ? n - 1 - i : i;
  const first = v.findIndex(x => x !== null), last = v.findLastIndex(x => x !== null);
  // Later marks win, as in Excel.
  const mark = i => { let c = g.markers && line ? 'markers' : null; if (g.negative && v[i] < 0) c = 'negative'; if (g.first && i === first) c = 'first'; if (g.last && i === last) c = 'last'; if (g.low && v[i] === least) c = 'low'; if (g.high && v[i] === most) c = 'high'; return c; };
  if (g.axis && lo <= 0 && hi >= 0) add('line', { x1: px, x2: w - px, y1: y(0), y2: y(0), stroke: ink('axis'), 'stroke-width': k });
  if (line) {
    const x = i => px + (n > 1 ? W * place(i) / (n - 1) : W / 2), runs = [[]];
    v.forEach((a, i) => { if (a !== null) runs.at(-1).push(`${x(i)},${y(a)}`); else if (g.empty !== 'span') runs.push([]); });
    for (const r of runs) if (r.length > 1) add('polyline', { points: r.join(' '), fill: 'none', stroke: ink('series'), 'stroke-width': g.weight * 4 / 3 * k, 'stroke-linejoin': 'round', 'stroke-linecap': 'round' });
    const size = (1.6 + g.weight * .6) * k;
    v.forEach((a, i) => { const c = a !== null && mark(i); if (c) add('circle', { cx: x(i), cy: y(a), r: size, fill: ink(c) }); });
  } else {
    const step = W / n, wide = Math.max(1, step * .75), base = wins ? y(0) : y(clamp(0, lo, hi));
    v.forEach((a, i) => {
      if (!a) return;
      const end = wins ? y(a > 0 ? .9 : -.9) : y(a), top = Math.min(base, end), tall = Math.max(Math.abs(end - base), 1.5 * k);
      add('rect', { x: px + step * place(i) + (step - wide) / 2, y: end > base || top + tall <= py + H ? top : py + H - tall, width: wide, height: tall, fill: ink(mark(i) || 'series') });
    });
  }
  return svg;
}

// ---- Commands ----
const sparkGroup = () => about.spark && info.sparks[about.spark[0]];
const sparkStyle = set => task('spark_style', { areas: areas(), set });
const sparkKind = kind => sparkGroup() ? sparkStyle({ kind }) : sparkDialog(kind);
async function sparkDialog(kind) {
  const s = selection(), full = [...cells.values()].some(c => inside(s, c.r, c.c) && c.kind !== 'empty');
  const data = h('input', { class: 'k-field', value: full ? rectName(s) : '', placeholder: 'B2:F10', spellcheck: 'false' }), where = h('input', { class: 'k-field', value: full ? '' : rectName(s), placeholder: 'G2:G10', spellcheck: 'false' });
  const ok = await dialog({ title: 'Create sparklines', body: h('div', { style: { display: 'grid', gap: '12px' } }, field('Data range', data), field('Location: one cell for each row or column of the data', where)), buttons: [{ label: 'OK', value: true, primary: true }, { label: 'Cancel', value: false }] });
  if (!ok) return;
  const to = rangeFrom(where.value);
  if (!to) return;
  const r = await task('spark', { data: data.value, at: to, kind });
  if (r.ok) goTo(to);
}
async function sparkData(group) {
  if (!about.spark) return;
  const now = about.spark[group ? 2 : 1], f = await form({ title: group ? 'Edit data of the group' : 'Edit data', fields: [{ id: 'data', label: 'Data range', value: now }] });
  if (f) task('spark_data', { r: at.r, c: at.c, data: f.data, group });
}
async function sparkEmpty() {
  const g = sparkGroup(), f = await form({ title: 'Hidden and empty cells', fields: [{ id: 'empty', label: 'Show empty cells as', type: 'select', value: g.empty, options: [{ value: 'gap', label: 'Gaps' }, { value: 'zero', label: 'Zero' }, ...(g.kind === 'line' ? [{ value: 'span', label: 'A line that connects the points' }] : [])] }, { id: 'hidden', label: 'Show data in hidden rows and columns', type: 'check', value: g.hidden }] });
  if (f) sparkStyle(f);
}
async function sparkLimit(end) {
  const g = sparkGroup(), k = end === 'min' ? 'from' : 'to', f = await form({ title: end === 'min' ? 'Lowest value of the axis' : 'Highest value of the axis', fields: [{ id: 'v', label: 'Value', type: 'number', value: g[k] ?? (end === 'min' ? 0 : 10) }] });
  if (f && f.v !== null) sparkStyle({ [end]: 'custom', [k]: f.v });
}
const sparkAxis = () => {
  const g = sparkGroup(), ends = end => [['individual', 'Automatic for each sparkline'], ['group', 'Same for all sparklines']].map(([v, label]) => ({ label, checked: g[end] === v, run: () => sparkStyle({ [end]: v }) })).concat({ label: 'Custom value…', checked: g[end] === 'custom', run: () => sparkLimit(end) });
  return [{ header: 'Horizontal axis' }, { label: 'Show axis', checked: g.axis, run: () => sparkStyle({ axis: !g.axis }) }, { label: 'Plot data right to left', checked: g.back, run: () => sparkStyle({ back: !g.back }) }, '-', { header: 'Lowest value of the vertical axis' }, ...ends('min'), '-', { header: 'Highest value of the vertical axis' }, ...ends('max')];
};
const sparkMarks = () => [['negative', 'Negative points'], ['markers', 'Markers'], ['high', 'High point'], ['low', 'Low point'], ['first', 'First point'], ['last', 'Last point'], ['axis', 'Axis']].map(([k, label]) => ({ label: label + '…', disabled: k === 'markers' && sparkGroup().kind !== 'line', run: () => Kit.colors(document.querySelector('[data-id=sparkMarks]'), { value: '#' + sparkGroup().colors[k], pick: c => sparkStyle({ colors: { [k]: hex(c) } }) }) }));
const sparkWeights = () => [.25, .5, .75, 1, 1.5, 2.25, 3, 4.5, 6].map(w => ({ label: `${w} pt`, checked: sparkGroup().weight === w, run: () => sparkStyle({ weight: w }) }));
const clearSparks = group => task('clear_spark', { areas: areas(), group });
const SPARK_SHOW = [['high', 'High point'], ['low', 'Low point'], ['negative', 'Negative points'], ['first', 'First point'], ['last', 'Last point'], ['markers', 'Markers']];
const sparkTab = () => ({ id: 'spark', label: 'Sparkline', context: true, groups: [
  { label: 'Data', items: [big('sparkEdit', 'Edit data', 'grid', { menu: () => [{ label: 'Edit data of the group…', run: () => sparkData(true) }, { label: 'Edit data of this sparkline…', run: () => sparkData(false) }, '-', { label: 'Hidden and empty cells…', run: sparkEmpty }] })] },
  { label: 'Type', items: [big('spark:line', 'Line', 'sparkLine', { toggle: true }), big('spark:column', 'Column', 'bars', { toggle: true }), big('spark:stacked', 'Win/loss', 'sparkWins', { toggle: true })] },
  { label: 'Show', items: [0, 2, 4].map(i => ({ rows: SPARK_SHOW.slice(i, i + 2).map(([k, label]) => [small('sparkShow:' + k, label, 'check', { toggle: true })]) })) },
  { label: 'Style', items: [{ rows: [[{ id: 'sparkColor', label: 'Sparkline colour', type: 'color', icon: 'fill', value: '#376092' }, small('sparkMarks', 'Marker colour', 'fill', { menu: sparkMarks })], [small('sparkWeight', 'Weight', 'borders', { menu: sparkWeights })]] }] },
  { label: 'Group', items: [big('sparkAxis', 'Axis', 'chart', { menu: sparkAxis }), { rows: [[small('sparkJoin', 'Group', 'group')], [small('sparkPart', 'Ungroup', 'ungroup')]] }, big('sparkClear', 'Clear', 'clear', { split: true, menu: () => [{ label: 'Clear selected sparklines', run: () => clearSparks(false) }, { label: 'Clear selected sparkline groups', run: () => clearSparks(true) }] })] },
] });
const sparkCommands = {
  'spark:line': () => sparkKind('line'), 'spark:column': () => sparkKind('column'), 'spark:stacked': () => sparkKind('stacked'),
  ...Object.fromEntries(SPARK_SHOW.map(([k]) => ['sparkShow:' + k, () => sparkStyle({ [k]: !sparkGroup()[k] })])),
  sparkColor: v => sparkStyle({ colors: { series: hex(v) } }), sparkClear: () => clearSparks(false), sparkJoin: () => task('group_spark', { areas: areas(), on: true }), sparkPart: () => task('group_spark', { areas: areas(), on: false }),
};
function showSpark() {
  const g = sparkGroup();
  ribbon.context('spark', !!g);
  if (g) ribbon.set({ ...Object.fromEntries(['line', 'column', 'stacked'].map(k => ['spark:' + k, { on: g.kind === k }])), ...Object.fromEntries(SPARK_SHOW.map(([k]) => ['sparkShow:' + k, { on: g[k], disabled: k === 'markers' && g.kind !== 'line' }])), sparkColor: { value: '#' + g.colors.series.toLowerCase() }, sparkWeight: { disabled: g.kind !== 'line' } });
}
