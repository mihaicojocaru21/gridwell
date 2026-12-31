// Draws a chart as SVG. The colours are the ones written to the file, always used in this order.
const HUES = ['#a3205f', '#2e75b6', '#e08a1e', '#3a8f5c', '#7a5bb5', '#c8463c', '#3b9aa8', '#8a8a8a'];
const CHART_KINDS = { column: 'Column', bar: 'Bar', line: 'Line', area: 'Area', pie: 'Pie', doughnut: 'Doughnut', scatter: 'Scatter', combo: 'Combined' };
const TRENDS = { linear: 'Linear', exp: 'Exponential', log: 'Logarithmic', power: 'Power', poly: 'Polynomial', movingAvg: 'Moving average' };
const hueOf = (chart, k) => chart.colors?.[k] ? '#' + chart.colors[k].toLowerCase() : HUES[k % HUES.length];
const isDark = c => [1, 3, 5].reduce((s, i, k) => s + parseInt(c.slice(i, i + 2), 16) * [.299, .587, .114][k], 0) < 128;

function svg(tag, attrs, text) {
  const e = document.createElementNS('http://www.w3.org/2000/svg', tag);
  for (const k in attrs) if (attrs[k] !== undefined) e.setAttribute(k, attrs[k]);
  if (text !== undefined) e.textContent = text;
  return e;
}
const ruler = document.createElement('canvas').getContext('2d');
function lengthOf(s) { ruler.font = '12px "Segoe UI Variable Text", "Segoe UI", sans-serif'; return ruler.measureText(s).width; }
function shorten(s, room) {
  if (lengthOf(s) <= room) return s;
  while (s && lengthOf(s + '…') > room) s = s.slice(0, -1);
  return s + '…';
}
/** Round axis values around the data. */
function ticks(lo, hi, count) {
  if (lo === hi) { if (lo) { lo = Math.min(0, lo); hi = Math.max(0, hi); } else hi = 1; }
  const rough = (hi - lo) / count, p = 10 ** Math.floor(Math.log10(rough)), step = [1, 2, 2.5, 5, 10].map(m => m * p).find(s => s >= rough * 0.999), out = [];
  for (let i = Math.floor(lo / step + 1e-9); ; i++) { out.push(+(i * step).toPrecision(12)); if (i * step >= hi - step * 1e-9) return out; }
}
/** An axis with the limits that were set for it: its marks, and where a value stands on it from 0 to 1. */
function scaleOf(set, [lo, hi], count) {
  if (set.log) {
    const a = Math.log10(set.min > 0 ? set.min : 10 ** Math.floor(Math.log10(Math.max(lo > 0 ? lo : 1, 1e-300)))), b = Math.max(a + 1e-9, Math.log10(set.max > 0 ? set.max : 10 ** Math.ceil(Math.log10(Math.max(hi, 10)))));
    const marks = []; for (let i = Math.ceil(a - 1e-9); i <= b + 1e-9; i++) marks.push(+(10 ** i).toPrecision(12));
    return { marks, fine: marks.flatMap(m => [2, 3, 4, 5, 6, 7, 8, 9].map(k => m * k)).filter(m => Math.log10(m) < b), at: v => (set.back ? 1 - (Math.log10(v) - a) / (b - a) : (Math.log10(v) - a) / (b - a)), low: 10 ** a, back: set.back };
  }
  const t = ticks(Math.min(lo, set.min ?? lo, set.max ?? lo), Math.max(hi, set.max ?? hi, set.min ?? hi), count), own = t[1] - t[0], a = set.min ?? t[0], most = set.max ?? t.at(-1);
  const step = set.step && (most - a) / set.step <= 200 ? set.step : ticks(a, Math.max(most, a + 1e-12), count)[1] - ticks(a, Math.max(most, a + 1e-12), count)[0] || own, b = set.max ?? a + Math.ceil((most - a) / step - 1e-9) * step, marks = [], fine = [];
  for (let i = 0; a + i * step <= b + step * 1e-9; i++) { const m = +(a + i * step).toPrecision(12); marks.push(m); for (let k = 1; k < 5; k++) if (m + step * k / 5 < b) fine.push(m + step * k / 5); }
  return { marks, fine, at: v => set.back ? 1 - (v - a) / (b - a) : (v - a) / (b - a), low: Math.min(Math.max(a, 0), b), back: set.back };
}
function axisText(all) {
  const top = Math.max(...all.map(Math.abs)), compact = new Intl.NumberFormat('en', { notation: 'compact', maximumFractionDigits: 1 }), full = new Intl.NumberFormat('en', { maximumFractionDigits: 6 });
  return v => (top >= 1e7 ? compact : full).format(v);
}
/** Writes numbers by one of Excel's codes. Null for those it does not know, such as dates. */
function codeText(code) {
  if (!code || /^general$/i.test(code)) return null;
  const sections = (code.match(/("[^"]*"|\\.|\[[^\]]*\]|[^;])+/g) || []).map(s => {
    const l = s.match(/"[^"]*"|\\.|_.|\*.|\[[^\]]*\]|[0#?][0#?.,]*|\.[0#?]+|E[+-]0+|[\s\S]/gi) || [];
    if (l.some(t => /^([ymdhsg@/]|E[+-])/i.test(t))) return null;
    let n = 0;
    const out = l.map(t => t[0] === '"' ? t.slice(1, -1) : t[0] === '\\' ? t[1] : t[0] === '_' ? ' ' : t[0] === '*' ? '' : t[0] === '[' ? (t.match(/^\[\$([^-\]]*)/)?.[1] || '') : /^[.0#?]/.test(t) && !n++ ? { t } : t);
    return { out, percent: l.filter(t => t === '%').length };
  });
  if (!sections.length || sections.some(s => !s)) return null;
  const write = ({ out, percent }, v) => out.map(p => {
    if (typeof p === 'string') return p;
    const tail = p.t.match(/,+$/)?.[0].length || 0, t = p.t.replace(/,+$/, ''), [whole, part = ''] = t.split('.'), must = (part.match(/0/g) || []).length;
    let [a, b = ''] = Math.min(Math.abs(v) * 100 ** percent / 1000 ** tail, 1e20).toFixed(part.length).split('.');
    while (b.length > must && b.endsWith('0')) b = b.slice(0, -1);
    a = a.padStart((whole.match(/0/g) || []).length, '0'); if (a === '0' && !whole.includes('0')) a = '';
    if (whole.includes(',')) a = a.replace(/\B(?=(\d{3})+$)/g, ',');
    return a + (b ? '.' + b : '');
  }).join('');
  return v => v < 0 ? sections[1] ? write(sections[1], v) : '-' + write(sections[0], v) : write(v === 0 && sections[2] || sections[0], v);
}
/** Excel's trendlines: the value at x, the equation and how well it fits. Null when these points allow none. */
function fitTrend({ kind, order }, points) {
  if (kind === 'movingAvg') { const l = points.flatMap((p, i) => i < order - 1 ? [] : [[p[0], points.slice(i - order + 1, i + 1).reduce((s, q) => s + q[1], 0) / order]]); return l.length ? { points: l } : null; }
  const lx = kind === 'log' || kind === 'power', ly = kind === 'exp' || kind === 'power', n = kind === 'poly' ? order : 1;
  if (points.some(p => lx && p[0] <= 0 || ly && p[1] <= 0) || new Set(points.map(p => p[0])).size <= n) return null;
  const P = points.map(([x, y]) => [lx ? Math.log(x) : x, ly ? Math.log(y) : y]), A = Array.from({ length: n + 1 }, (_, i) => [...Array.from({ length: n + 1 }, (_, j) => P.reduce((s, p) => s + p[0] ** (i + j), 0)), P.reduce((s, p) => s + p[1] * p[0] ** i, 0)]);
  for (let i = 0; i <= n; i++) {
    let k = i; for (let r = i; r <= n; r++) if (Math.abs(A[r][i]) > Math.abs(A[k][i])) k = r;
    [A[i], A[k]] = [A[k], A[i]]; if (!A[i][i]) return null;
    for (let r = 0; r <= n; r++) if (r !== i) { const f = A[r][i] / A[i][i]; for (let c = i; c <= n + 1; c++) A[r][c] -= f * A[i][c]; }
  }
  const c = A.map((r, i) => r[n + 1] / r[i]), line = x => c.reduce((s, k, i) => s + k * x ** i, 0), mean = P.reduce((s, p) => s + p[1], 0) / P.length, all = P.reduce((s, p) => s + (p[1] - mean) ** 2, 0);
  const num = v => { const a = Math.abs(v); return a && (a < .001 || a >= 1e7) ? v.toExponential(2).replace('e', 'E') : String(+v.toFixed(a < 1 ? 4 : a < 100 ? 3 : 2)); }, up = '⁰¹²³⁴⁵⁶', k0 = ly ? Math.exp(c[0]) : c[0];
  const sum = l => l.reduce((s, [v, t]) => s + (s ? (v < 0 ? ' - ' : ' + ') + num(Math.abs(v)) : num(v)) + t, '');
  return {
    at: x => ly ? Math.exp(line(lx ? Math.log(x) : x)) : line(lx ? Math.log(x) : x), r2: all ? 1 - P.reduce((s, p) => s + (p[1] - line(p[0])) ** 2, 0) / all : 1,
    text: 'y = ' + (kind === 'exp' ? `${num(k0)}e^(${num(c[1])}x)` : kind === 'power' ? `${num(k0)}x^${num(c[1])}` : kind === 'log' ? sum([[c[1], 'ln(x)'], [c[0], '']]) : sum(c.map((v, i) => [v, i ? 'x' + (i > 1 ? up[i] : '') : '']).reverse())),
  };
}

let clips = 0;
/** `tip(event, heading, rows)` shows the values under the pointer; without rows it hides them. */
function drawChart(host, chart, data, W, H, tip) {
  const { kind } = chart, root = svg('svg', { viewBox: `0 0 ${W} ${H}`, role: 'img', 'aria-label': `${CHART_KINDS[kind]} chart${chart.title ? ': ' + chart.title : ''}` });
  const paper = chart.back ? '#' + chart.back : '#ffffff', night = isDark(paper), [INK, QUIET, HAIR, BASE] = night ? ['#f2f2f2', '#d0d3d3', Kit.mix(paper, '#ffffff', .18), Kit.mix(paper, '#ffffff', .45)] : ['#1b1b1b', '#5c5f60', chart.back ? Kit.mix(paper, '#000000', .1) : '#e6e8e8', '#a9adad'], FAINT = Kit.mix(paper, HAIR, .5);
  host.replaceChildren(root);
  const put = (t, a, s) => root.appendChild(svg(t, a, s));
  const text = (x, y, s, anchor = 'start', fill = QUIET, more) => put('text', { x, y, 'text-anchor': anchor, fill, 'font-size': 12, ...more }, s);
  if (chart.back) put('rect', { width: W, height: H, fill: paper });
  // A column of text among the numbers has nothing to draw.
  const series = data.series.map(s => ({ ...s, color: hueOf(chart, s.at) })).filter((s, k, l) => s.values.some(v => v !== null) || !l.some(o => o.values.some(v => v !== null))), n = data.labels.length, round = kind === 'pie' || kind === 'doughnut';
  const row = (i, k) => ({ color: series[k].color, value: series[k].texts[i] || '', name: series[k].name });
  const none = s => text(W / 2, H / 2, s, 'middle');
  if (tip) root.addEventListener('pointerleave', () => tip());
  let T = 12, B = H - 10, L = 14, R = W - 14;
  const title = chart.title || (series.length === 1 && !/^Series ?\d*$/.test(series[0].name) ? series[0].name : '');
  if (title) { put('text', { x: W / 2, y: 26, 'text-anchor': 'middle', fill: INK, 'font-size': 16, 'font-weight': 600, 'data-part': 'title' }, title.length * 8 > W - 24 ? title.slice(0, Math.floor((W - 24) / 8)) + '…' : title); T = 42; }
  if (!series.length || !n) return none('There are no numbers to draw');

  const lines_ = round ? [] : (chart.trends || []).map(t => ({ ...t, on: series.findIndex(s => s.at === t.series) })).filter(t => t.on >= 0);
  const keysOf = () => round ? parts().map(p => [p.name, p.color]) : [...series.map(s => [s.name, s.color]), ...lines_.map(t => [t.kind === 'movingAvg' ? `${t.order} per. mov. avg. (${series[t.on].name})` : `${TRENDS[t.kind]} (${series[t.on].name})`, series[t.on].color, true])];
  const keyMark = (x, y, color, line) => line ? put('path', { d: `M${x - 2} ${y + 5}h14`, stroke: color, 'stroke-width': 2, 'stroke-dasharray': '2 3', 'data-part': 'legend' }) : put('rect', { x, y, width: 10, height: 10, rx: 2, fill: color, 'data-part': 'legend' });
  const where = chart.legend || (round ? 'right' : series.length > 1 ? 'bottom' : 'none');
  if (where === 'right' || where === 'left') {
    const list = keysOf().slice(0, Math.max(1, Math.floor((B - T) / 20))), wide = Math.min(W * .32, Math.max(0, ...list.map(x => lengthOf(x[0]))) + 22), x = where === 'right' ? R - wide : L;
    let y = (T + B) / 2 - list.length * 10;
    for (const [s, color, line] of list) { keyMark(x, y, color, line); text(x + 16, y + 9.5, shorten(s, wide - 18), 'start', QUIET, { 'data-part': 'legend' }); y += 20; }
    if (where === 'right') R -= wide + 12; else L += wide + 12;
  } else if (where === 'top' || where === 'bottom') {
    let lines = [[]], x = 0;
    for (const [s, color, line] of keysOf()) { const t = shorten(s, 160), w = lengthOf(t) + 32; if (x + w > R - L && x) { lines.push([]); x = 0; } lines.at(-1).push([t, color, x, w, line]); x += w; }
    lines = lines.slice(0, Math.max(1, Math.floor((B - T) * .4 / 18)));
    let y = where === 'top' ? T : B - lines.length * 18 + 6;
    if (where === 'top') T += lines.length * 18 + 6; else B -= lines.length * 18 + 6;
    for (const l of lines) { const off = (W - l.reduce((s, i) => s + i[3], 0) + 16) / 2; for (const [t, color, lx, , line] of l) { keyMark(off + lx, y, color, line); text(off + lx + 16, y + 9.5, t, 'start', QUIET, { 'data-part': 'legend' }); } y += 18; }
  }
  const small = { 'font-size': 11 }, inkOn = c => isDark(c) ? '#ffffff' : '#1b1b1b';
  const label = chart.label || {}, code = codeText(label.num), usual = !label.value && !label.percent && !label.name && !label.series;
  if (round) return drawPie();

  const flat = kind === 'bar', scatter = kind === 'scatter', full = chart.percent && !scatter, ax = chart.x_axis || {}, ay = chart.y_axis || {}, az = chart.y2_axis || {};
  if (!series.some(s => s.values.some(v => v !== null))) return none('There are no numbers to draw');
  const labelOf = (k, i) => !chart.labels || series[k].values[i] === null || chart.labelled?.length && !chart.labelled.includes(series[k].at) ? '' : [label.series && series[k].name, label.name && data.labels[i], (label.value || usual) && (code ? code(series[k].values[i]) : series[k].texts[i])].filter(Boolean).join(', ');
  // Every series has its own look in a combined chart. Those of one kind on one axis stand on each other when stacked.
  const looks = series.map(s => s.part || { kind, stacked: chart.stacked && !scatter, second: false }), base = series.map(() => Array(n).fill(0)), piles = {};
  const whole = data.labels.map((_, i) => series.reduce((t, s) => t + Math.abs(s.values[i] || 0), 0)), size_ = series.map(s => full ? s.values.map((v, i) => v && v / whole[i] * 100) : s.values);
  looks.forEach((p, k) => {
    if (!p.stacked) return;
    const { up, down } = piles[p.kind + p.second] ??= { up: Array(n).fill(0), down: Array(n).fill(0) };
    size_[k].forEach((v, i) => { const side = v < 0 && p.kind !== 'line' && p.kind !== 'area' ? down : up; base[k][i] = side[i]; side[i] += v || 0; });
  });
  /** The values an axis has to show. Like Excel, it leaves out zero when the values lie close together far from it. */
  const span = second => {
    const ends = looks.flatMap((p, k) => !!p.second === second ? size_[k].flatMap((v, i) => v === null ? [] : [base[k][i] + v]) : []), lo = Math.min(...ends), hi = Math.max(...ends);
    if (!ends.length) return null;
    const near = !full && !looks.some(p => p.stacked || p.kind === 'area') && lo * hi > 0 && (hi - lo) < Math.max(Math.abs(lo), Math.abs(hi)) / 6;
    return near ? [lo - (lo > 0 ? (hi - lo) / 2 : 0), hi + (hi < 0 ? (hi - lo) / 2 : 0)] : [Math.min(0, lo), Math.max(0, hi)];
  };
  const one = span(false) || span(true), two = looks.some(p => p.second) && span(true);
  if (chart.x_title) { if (flat) { const y = (T + B) / 2; put('text', { x: L + 8, y, 'text-anchor': 'middle', fill: INK, 'font-size': 12, transform: `rotate(-90 ${L + 8} ${y})`, 'data-part': 'titles' }, shorten(chart.x_title, B - T)); L += 20; } else { B -= 18; text((L + R) / 2, B + 14, shorten(chart.x_title, R - L), 'middle', INK, { 'data-part': 'titles' }); } }
  if (chart.y_title) { if (flat) { B -= 18; text((L + R) / 2, B + 14, shorten(chart.y_title, R - L), 'middle', INK, { 'data-part': 'titles' }); } else { const y = (T + B) / 2; put('text', { x: L + 8, y, 'text-anchor': 'middle', fill: INK, 'font-size': 12, transform: `rotate(-90 ${L + 8} ${y})`, 'data-part': 'titles' }, shorten(chart.y_title, B - T)); L += 20; } }
  if (two && chart.y2_title) { const y = (T + B) / 2; put('text', { x: R - 4, y, 'text-anchor': 'middle', fill: INK, 'font-size': 12, transform: `rotate(-90 ${R - 4} ${y})`, 'data-part': 'titles' }, shorten(chart.y2_title, B - T)); R -= 20; }
  // An axis stands at the start of the other one, so it changes sides when that is reversed.
  const under = flat ? ay : ax, beside = flat ? ax : ay, high = !!beside.back, far = !!under.back;
  if (!under.hide) { if (high) T += 22; else B -= 22; }
  T += 4;
  const percent = full ? { ...ay, min: ay.min === null || ay.min === undefined ? ay.min : ay.min * 100, max: ay.max === null || ay.max === undefined ? ay.max : ay.max * 100, step: ay.step && ay.step * 100 } : ay;
  const main = scaleOf(percent, one, Math.max(2, Math.floor(flat ? (R - L) / 90 : (B - T) / 44))), told = codeText(ay.num || (full ? null : data.num)), number = axisText(main.marks), show = told ? v => told(full ? v / 100 : v) : full ? v => number(v) + '%' : number;
  const room = beside.hide ? 4 : flat ? Math.min(W * .35, Math.max(...data.labels.map(lengthOf)) + 10) : Math.max(...main.marks.map(m => lengthOf(show(m)))) + 10;
  if (far) R -= room; else L += room;
  let other;
  if (two) {
    other = scaleOf(az, two, Math.max(2, Math.floor((B - T) / 44)));
    const show = codeText(az.num || data.num) || axisText(other.marks);
    if (!az.hide) { R -= Math.max(...other.marks.map(m => lengthOf(show(m)))) + 10; for (const m of other.marks) text(R + 8, B - other.at(m) * (B - T) + 4, show(m), 'start', QUIET, { 'data-part': 'y2' }); }
  }
  const keep = f => Math.max(0, Math.min(1, Number.isFinite(f) ? f : 0)), free = (v, k) => { const f = two && looks[k]?.second ? other.at(v) : main.at(v); return flat ? L + f * (R - L) : B - f * (B - T); };
  const val = (v, k) => { const f = keep(two && looks[k]?.second ? other.at(v) : main.at(v)); return flat ? L + f * (R - L) : B - f * (B - T); };
  const rule = (p, stroke, up, part) => { p = Math.round(p) + .5; put('line', up ? { x1: p, x2: p, y1: T, y2: B, stroke, 'data-part': part } : { x1: L, x2: R, y1: p, y2: p, stroke, 'data-part': part }); };
  if (ay.fine) for (const m of main.fine) rule(val(m), FAINT, flat, 'y');
  for (const m of main.marks) {
    if (ay.grid ?? true) rule(val(m), HAIR, flat, 'y');
    if (ay.hide) continue;
    if (flat) text(val(m), high ? T - 10 : B + 16, show(m), 'middle', QUIET, { 'data-part': 'y' }); else text(far ? R + 8 : L - 8, val(m) + 4, show(m), far ? 'start' : 'end', QUIET, { 'data-part': 'y' });
  }
  const hot = (el, i, k, target = el) => { el.dataset.part = 'series:' + series[k].at; if (!tip) return; target.addEventListener('pointermove', ev => { el.classList.add('lit'); tip(ev, data.labels[i], [row(i, k)]); }); target.addEventListener('pointerleave', () => { el.classList.remove('lit'); tip(); }); };
  const clip = 'plot' + ++clips; root.appendChild(svg('clipPath', { id: clip })).append(svg('rect', { x: L, y: T - 2, width: Math.max(0, R - L), height: Math.max(0, B - T + 4) }));
  /** The label of a point: above it unless another side was chosen. */
  const pointLabel = (x, y, k, i) => { const s = labelOf(k, i); if (!s) return; const p = label.place; text(x + (p === 'r' ? 8 : p === 'l' ? -8 : 0), y + (p === 'b' ? 18 : ['r', 'l', 'ctr'].includes(p) ? 4 : -9), s, p === 'r' ? 'start' : p === 'l' ? 'end' : 'middle', INK, small); };
  const trends = (place, xs, lo, hi) => {
    for (const t of lines_) {
      const s = series[t.on], f = fitTrend(t, s.values.flatMap((v, i) => v === null || xs[i] === null ? [] : [[xs[i], v]])); if (!f) continue;
      const end = hi + (t.ahead || 0), dots = f.points || Array.from({ length: 61 }, (_, i) => { const x = lo + (end - lo) * i / 60; return [x, f.at(x)]; });
      const p = dots.map(([x, y]) => [place(x), free(y, t.on)]).filter(q => q.every(Number.isFinite)); if (!p.length) continue;
      put('path', { d: 'M' + p.map(q => q.map(v => v.toFixed(1)).join(' ')).join('L'), fill: 'none', stroke: s.color, 'stroke-width': 2, 'stroke-dasharray': '2 4', 'stroke-linecap': 'round', 'clip-path': `url(#${clip})`, 'data-part': 'trend' });
      const said = [t.equation && f.text, t.r2 && `R² = ${+f.r2?.toFixed(4)}`].filter(x => x && !f.points);
      if (said.length) { const last = p.filter(q => q[0] <= R).at(-1) || p[0]; said.forEach((x, i) => text(Math.min(R, last[0]) - 4, Math.max(T + 12, Math.min(B - 16, last[1] - 10)) + i * 14 - (said.length - 1) * 14, x, 'end', INK, { ...small, 'data-part': 'trend' })); }
    }
  };

  if (scatter) {
    const some = data.xs?.some(x => x !== null), xs = some ? data.xs : data.labels.map((_, i) => i + 1), real = xs.filter(x => x !== null), lo = Math.min(...real), hi = Math.max(...real), near = lo * hi > 0 && hi - lo < Math.max(Math.abs(lo), Math.abs(hi)) / 6;
    const s = scaleOf(ax, near ? [lo, hi] : [Math.min(0, lo), Math.max(0, hi)], Math.max(2, Math.floor((R - L) / 80))), sx = codeText(ax.num) || axisText(s.marks), at = v => L + s.at(v) * (R - L);
    if (ax.fine) for (const m of s.fine) rule(at(m), FAINT, true, 'x');
    for (const m of s.marks) { if (ax.grid) rule(at(m), HAIR, true, 'x'); if (!ax.hide) text(at(m), high ? T - 10 : B + 16, sx(m), 'middle', QUIET, { 'data-part': 'x' }); }
    rule(val(main.low), BASE, false, 'x');
    series.forEach((o, k) => o.values.forEach((v, i) => { if (v === null || xs[i] === null) return; const x = at(xs[i]), y = free(v, k); if (!(x >= L - 1 && x <= R + 1 && y >= T - 1 && y <= B + 1)) return; hot(put('circle', { cx: x, cy: y, r: 4.5, fill: o.color, 'fill-opacity': .85, class: 'mark' }), i, k); pointLabel(x, y, k, i); }));
    return trends(at, xs, lo, hi);
  }

  // The first bar stands at the bottom, as in Excel.
  const band = (flat ? B - T : R - L) / n, turn = flat ? !ax.back : ax.back, mid = i => (flat ? T : L) + band * ((turn ? n - 1 - i : i) + .5);
  if (ax.grid) for (let i = 0; i <= n; i++) rule((flat ? T : L) + band * i, HAIR, !flat, 'x');
  if (ax.fine) for (let i = 0; i < n; i++) rule(mid(i), FAINT, !flat, 'x');
  // Labels are thinned out rather than allowed to touch.
  const every = flat ? Math.ceil(15 / band) : Math.max(1, Math.ceil((Math.min(110, Math.max(...data.labels.map(lengthOf))) + 8) / band));
  if (!ax.hide) data.labels.forEach((s, i) => { if (i % every) return; if (flat) text(far ? R + 8 : L - 8, mid(i) + 4, shorten(s, W * .35), far ? 'start' : 'end', QUIET, { 'data-part': 'x' }); else text(mid(i), high ? T - 10 : B + 16, shorten(s, Math.max(band * every - 6, 20)), 'middle', QUIET, { 'data-part': 'x' }); });

  // Areas lie at the back and lines in front, as in Excel.
  const of = kind => series.map((s, k) => k).filter(k => looks[k].kind === kind), curves = kind => {
    for (const k of of(kind)) {
      const s = series[k], runs = [[]], floor = two && looks[k].second ? other.low : main.low, part = 'series:' + s.at;
      size_[k].forEach((v, i) => { if (v === null) runs.push([]); else runs.at(-1).push([mid(i), free(v + base[k][i], k), free(looks[k].stacked ? base[k][i] || floor : floor, k), i]); });
      for (const r of runs) {
        if (!r.length || r.some(p => !Number.isFinite(p[1]))) continue;
        const xy = p => `${p[0].toFixed(1)} ${p[1].toFixed(1)}`, smooth = chart.smooth && kind === 'line' && r.length > 2;
        // A smooth line passes every point in the direction of its neighbours.
        const d = 'M' + (smooth ? xy(r[0]) + r.slice(1).map((p, i) => { const a = r[Math.max(0, i - 1)], b = r[i], c = r[Math.min(r.length - 1, i + 2)]; return `C${xy([b[0] + (p[0] - a[0]) / 6, b[1] + (p[1] - a[1]) / 6])} ${xy([p[0] - (c[0] - b[0]) / 6, p[1] - (c[1] - b[1]) / 6])} ${xy(p)}`; }).join('') : r.map(xy).join('L'));
        if (kind === 'area') put('path', { d: `${d}L${[...r].reverse().map(p => `${p[0].toFixed(1)} ${p[2].toFixed(1)}`).join('L')}Z`, fill: s.color, opacity: .85, 'clip-path': `url(#${clip})`, 'data-part': part });
        else put('path', { d, fill: 'none', stroke: s.color, 'stroke-width': 2.25, 'stroke-linejoin': 'round', 'stroke-linecap': 'round', 'clip-path': `url(#${clip})`, 'data-part': part });
        if (kind === 'line' && (r.length === 1 || chart.markers)) for (const p of r) if (p[1] >= T - 2 && p[1] <= B + 2) put('circle', { cx: p[0], cy: p[1], r: 3.5, fill: s.color, 'data-part': part });
        for (const p of r) if (p[3] % every === 0 && p[1] >= T - 2 && p[1] <= B + 2) kind === 'area' ? pointLabel(p[0], (p[1] + Math.min(p[2], B)) / 2 + 13, k, p[3]) : pointLabel(p[0], p[1], k, p[3]);
      }
    }
  };
  curves('area');
  for (const second of [false, true]) columns(of(flat ? 'bar' : 'column').filter(k => !!looks[k].second === second));
  if (!beside.hide || !under.hide) rule(val(main.low), BASE, flat, 'x');
  curves('line');
  trends(x => mid(x - 1), data.labels.map((_, i) => i + 1), 1, n);
  if (!['column', 'bar'].includes(kind)) {
    if (!tip) return;
    const cross = put('line', { y1: T, y2: B, stroke: QUIET, visibility: 'hidden' });
    root.addEventListener('pointermove', e => {
      const b = root.getBoundingClientRect(), x = (e.clientX - b.left) * W / b.width, k = Math.max(0, Math.min(n - 1, Math.floor((x - L) / band))), i = turn ? n - 1 - k : k;
      if (x < L - 10 || x > R + 10) { cross.setAttribute('visibility', 'hidden'); return tip(); }
      cross.setAttribute('x1', mid(i)); cross.setAttribute('x2', mid(i)); cross.setAttribute('visibility', 'visible');
      tip(e, data.labels[i], series.map((_, k) => row(i, k)));
    });
    root.addEventListener('pointerleave', () => cross.setAttribute('visibility', 'hidden'));
  }

  function columns(list) {
    if (!list.length) return;
    // The gap is a part of the width of one column.
    const stacked = looks[list[0]].stacked, lanes = stacked ? 1 : list.length, size = Math.max(1, band / (lanes + (chart.gap ?? 80) / 100)), group = size * lanes, air = !stacked && size > 6 ? 1 : 0, after = [];
    for (let i = 0; i < n; i++) list.forEach((k, order) => {
      const s = series[k], v = size_[k][i], lane = turn ? lanes - 1 - order : order;
      if (v === null) return;
      const second = two && looks[k].second, a = mid(i) - group / 2 + (stacked ? 0 : lane * size) + air / 2, wide = size - air, z = val(stacked && base[k][i] ? base[k][i] : (second ? other : main).low, k), e = val(base[k][i] + v, k), from = Math.min(z, e), len = Math.max(.5, Math.abs(e - z)), way = Math.sign(e - z) || (flat ? 1 : -1);
      hot(put('rect', { ...(flat ? { x: from, y: a, width: len, height: wide } : { x: a, y: from, width: wide, height: len }), fill: s.color, class: 'mark' }), i, k);
      const t = labelOf(k, i); if (!t || (flat ? size < 11 : band < 20)) return;
      const place = label.place || (stacked ? 'ctr' : 'outEnd'), out = place === 'outEnd', fill = out ? INK : inkOn(s.color);
      if (!out && len < 14) return;
      const p = place === 'ctr' ? (z + e) / 2 : place === 'inBase' ? z + way * (flat ? 5 : 12) : e + (out ? way : -way) * (flat ? 5 : 12), side = place === 'ctr' ? 'middle' : (way > 0) === (out || place === 'inBase') ? 'start' : 'end';
      // Over all the columns, or the next one would cover it.
      after.push(flat ? [p, a + wide / 2 + 4, t, side, fill, small] : [a + wide / 2, p + 4, t, 'middle', fill, small]);
    });
    after.forEach(l => text(...l));
  }

  function parts() { return (series[0]?.values || []).map((v, i) => ({ v, i, name: data.labels[i], text: series[0].texts[i], color: hueOf(chart, i) })).filter(p => p.v > 0); }
  function drawPie() {
    const list = parts(), total = list.reduce((s, p) => s + p.v, 0), ring = kind === 'doughnut', out = chart.labels && !ring && label.place === 'outEnd', cx = (L + R) / 2, cy = (T + B) / 2, r = Math.max(10, Math.min((B - T) / 2 - 4, (R - L) / 2 - 4) - (out ? 18 : 0)), r0 = ring ? r * .55 : 0;
    if (!list.length) return none('This chart needs numbers above zero');
    let a = -Math.PI / 2;
    for (const p of list) {
      const b = a + p.v / total * Math.PI * 2 - (list.length === 1 ? 1e-4 : 0), xy = (t, d) => `${cx + d * Math.cos(t)} ${cy + d * Math.sin(t)}`, big = b - a > Math.PI ? 1 : 0, pc = p.v / total;
      const d = r0 ? `M${xy(a, r)}A${r} ${r} 0 ${big} 1 ${xy(b, r)}L${xy(b, r0)}A${r0} ${r0} 0 ${big} 0 ${xy(a, r0)}Z` : `M${cx} ${cy}L${xy(a, r)}A${r} ${r} 0 ${big} 1 ${xy(b, r)}Z`;
      const el = put('path', { d, fill: p.color, stroke: paper, 'stroke-width': 1.5, class: 'mark', 'data-part': 'series:' + p.i }), share = (pc * 100).toFixed(pc < .1 ? 1 : 0) + '%';
      if (tip) { el.addEventListener('pointermove', e => { el.classList.add('lit'); tip(e, p.name, [{ color: p.color, value: `${p.text} (${share})`, name: series[0].name }]); }); el.addEventListener('pointerleave', () => { el.classList.remove('lit'); tip(); }); }
      if (chart.labels && (out || pc > .04)) {
        const m = (a + b) / 2, q = out ? r + 8 : ring ? (r + r0) / 2 : r * (label.place === 'inEnd' ? .8 : label.place === 'ctr' ? .5 : .68), c = Math.cos(m);
        const s = [label.series && series[0].name, label.name && p.name, label.value && (code && !label.percent ? code(p.v) : p.text), (label.percent || usual) && (code ? code(pc) : Math.round(pc * 100) + '%')].filter(Boolean).join(', ');
        text(cx + q * c, cy + q * Math.sin(m) + 4, s, !out || Math.abs(c) < .2 ? 'middle' : c > 0 ? 'start' : 'end', out ? INK : inkOn(p.color), { 'font-weight': out ? undefined : 600, ...(out ? small : {}) });
      }
      a = b;
    }
  }
}
