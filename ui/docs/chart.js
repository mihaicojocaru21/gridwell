// Charts: drawing them, their data sheet and the changes the Chart tab makes.
'use strict';
const CHARTS = [['column', 'Column', 'chart', [['clustered', 'Clustered column'], ['stacked', 'Stacked column'], ['percent', '100% stacked column']]], ['bar', 'Bar', 'chart', [['clustered', 'Clustered bar'], ['stacked', 'Stacked bar'], ['percent', '100% stacked bar']]], ['line', 'Line', 'chartLine', [['clustered', 'Line'], ['stacked', 'Stacked line'], ['percent', '100% stacked line']]], ['area', 'Area', 'chartLine', [['clustered', 'Area'], ['stacked', 'Stacked area'], ['percent', '100% stacked area']]], ['pie', 'Pie', 'chartPie', [['clustered', 'Pie']]], ['doughnut', 'Doughnut', 'chartPie', [['clustered', 'Doughnut']]]];
const roundChart = c => (c.kind === 'other' ? c.group : c.kind) === 'pie' || c.kind === 'doughnut';
const ChartArt = (() => {
  const NS = 'http://www.w3.org/2000/svg', s = (tag, a) => { const e = document.createElementNS(NS, tag); for (const k in a) e.setAttribute(k, a[k]); return e; };
  const nice = (lo, hi) => { if (lo === hi) hi = lo + 1; const raw = (hi - lo) / 6, p = 10 ** Math.floor(Math.log10(raw)), step = [1, 2, 5, 10].map(m => m * p).find(v => v >= raw) || p * 10, a = Math.floor(lo / step + 1e-9) * step, b = Math.ceil(hi / step - 1e-9) * step; return { a, b, step, n: Math.round((b - a) / step) }; };
  function format(v, f) {
    if (v === null || v === undefined || Number.isNaN(v)) return ''; const d = f?.match(/\.(0+)/)?.[1].length;
    if (f && /%/.test(f)) return (v * 100).toLocaleString(undefined, { maximumFractionDigits: d ?? 0 }) + '%';
    return (f?.match(/[$€£]/)?.[0] || '') + v.toLocaleString(undefined, { useGrouping: !!f && /,/.test(f), ...(d !== undefined ? { minimumFractionDigits: d, maximumFractionDigits: d } : { maximumFractionDigits: 6 }) });
  }
  /** The accents in turn, then darker ones, as Word does. */
  const accent = i => { const c = D.theme?.colors?.[4 + i % 6] || '#0b6370'; return i < 6 ? c : Kit.mix(c, '#000000', .4); };
  const colorOf = (c, i) => { const p = roundChart(c); return (p ? c.series[0]?.pts?.[i] : c.series[i]?.c) || accent(i); };

  function draw(c, W, H) {
    const g = s('svg', { class: 'chart', width: Math.max(W, 1), height: Math.max(H, 1), viewBox: `0 0 ${Math.max(W, 1)} ${Math.max(H, 1)}`, role: 'img', 'aria-label': c.title || 'Chart' });
    const black = D.theme?.colors?.[1] || '#000000', ink = Kit.mix(black, '#ffffff', .35), grid = Kit.mix(black, '#ffffff', .85), axis = Kit.mix(black, '#ffffff', .75), z = clamp(Math.min(W, H) / 14, 6, 12), font = `"${D.theme?.minor || 'Calibri'}", "Segoe UI", sans-serif`;
    const pen = document.createElement('canvas').getContext('2d'); pen.font = `${z}px ${font}`;
    const wide = t => pen.measureText(t).width, text = (t, x, y, a = {}) => { const e = s('text', { x, y, 'font-size': z, 'font-family': font, fill: ink, 'dominant-baseline': 'central', ...a }); e.textContent = t; return e; };
    const cut = (t, m) => { if (wide(t) <= m) return t; let k = t.length; while (k > 1 && wide(t.slice(0, k) + '…') > m) k--; return t.slice(0, k) + '…'; };
    const kind = c.kind === 'other' ? c.group || 'line' : c.kind, S = c.series || [], as = q => q.as || kind, N = Math.max(c.cats?.length || 0, ...S.map(q => q.vals?.length || 0), 0), cats = Array.from({ length: N }, (_, i) => c.cats?.[i] ?? ''), round = roundChart(c);
    let x0 = 6, y0 = 6, x1 = W - 6, y1 = H - 6; const name = c.auto && S.length === 1 ? S[0].name : c.title, over = c.lc || (round || c.kind !== 'line' && c.group !== 'clustered' ? '#ffffff' : ink);
    if (c.fill || c.edge) g.append(s('rect', { x: .5, y: .5, width: Math.max(W - 1, 1), height: Math.max(H - 1, 1), fill: c.fill || 'none', stroke: c.edge || 'none' }));
    if (name) { g.append(text(name, W / 2, y0 + z, { 'font-size': z * 1.55, 'text-anchor': 'middle' })); y0 += z * 2.6; }
    const keys = round ? cats.map((t, i) => [t, colorOf(c, i), kind]) : S.map((q, i) => [q.name || `Series ${i + 1}`, colorOf(c, i), as(q)]);
    if (c.legend && keys.length) {
      const mark = (x, y, f, k) => k === 'line' ? s('path', { d: `M${x} ${y}h${z}`, stroke: f, 'stroke-width': 2.4, 'stroke-linecap': 'round' }) : s('rect', { x: x + z * .2, y: y - z * .3, width: z * .6, height: z * .6, fill: f });
      if (c.legend === 'b' || c.legend === 't') {
        const rows = [[]]; let w = 0; for (const k of keys) { const n = wide(k[0]) + z * 2.4; if (w + n > W - z && w) { rows.push([]); w = 0; } rows[rows.length - 1].push(k); w += n; } rows.length = Math.min(rows.length, 3);
        rows.forEach((r, n) => { const y = c.legend === 'b' ? y1 - z * .7 - (rows.length - 1 - n) * z * 1.5 : y0 + z * .7 + n * z * 1.5; let x = (W - r.reduce((a, [t]) => a + wide(t) + z * 2.4, -z)) / 2; for (const [t, f, k] of r) { g.append(mark(x, y, f, k), text(t, x + z * 1.3, y)); x += wide(t) + z * 2.4; } });
        const tall = z * (.6 + rows.length * 1.5); if (c.legend === 'b') y1 -= tall; else y0 += tall;
      } else {
        const w = Math.min(W * .35, Math.max(...keys.map(([t]) => wide(t))) + z * 2), x = c.legend === 'l' ? x0 : x1 - w, top = c.legend === 'tr' ? y0 + z : (y0 + y1) / 2 - (keys.length - 1) * z * .85;
        keys.forEach(([t, f, k], i) => { const y = top + i * z * 1.7; if (y < y1) g.append(mark(x, y, f, k), text(cut(t, w - z * 1.4), x + z * 1.4, y)); }); if (c.legend === 'l') x0 += w + z; else x1 -= w + z;
      }
    }
    const val = (q, i) => typeof q.vals?.[i] === 'number' ? q.vals[i] : null;
    if (round) {
      const rings = kind === 'doughnut' ? S : S.slice(0, 1), cx = (x0 + x1) / 2, cy = (y0 + y1) / 2, R = Math.max(1, Math.min(x1 - x0, y1 - y0) / 2 - 2), hole = kind === 'doughnut' ? R * (c.hole || 60) / 100 : 0;
      rings.forEach((q, k) => {
        const v = cats.map((_, i) => Math.max(0, val(q, i) || 0)), sum = v.reduce((a, b) => a + b, 0) || 1, r = hole + (R - hole) * k / rings.length, o = hole + (R - hole) * (k + 1) / rings.length; let a = -Math.PI / 2;
        v.forEach((n, i) => {
          const f = q.pts?.[i] || accent(i), b = a + n / sum * Math.PI * 2, m = (a + b) / 2, P_ = (q, t) => `${cx + q * Math.cos(t)} ${cy + q * Math.sin(t)}`, e = Math.min(b, a + Math.PI * 2 - 1e-4), big = e - a > Math.PI ? 1 : 0;
          if (n) g.append(s('path', { d: `M${P_(o, a)}A${o} ${o} 0 ${big} 1 ${P_(o, e)}` + (r ? `L${P_(r, e)}A${r} ${r} 0 ${big} 0 ${P_(r, a)}Z` : `L${cx} ${cy}Z`), fill: f, stroke: '#ffffff', 'stroke-width': 1.5 }));
          if (c.labels && n) { const at = r ? (o + r) / 2 : o * .7; g.append(text(c.labels === 'p' ? Math.round(n / sum * 100) + '%' : format(n, c.fmt), cx + at * Math.cos(m), cy + at * Math.sin(m), { 'text-anchor': 'middle', fill: over })); }
          a = b;
        });
      });
      return g;
    }
    const scatter = kind === 'scatter', mode = c.kind === 'other' ? c.stack : c.group, stack = !!mode && mode !== 'clustered', pct = stack && mode === 'percent', piled = q => stack && (c.kind !== 'other' || as(q) === as(S[0])), sums = cats.map((_, i) => S.reduce((a, q) => a + Math.abs(val(q, i) || 0), 0) || 1), V = (q, i) => { const v = val(q, i); return v === null ? null : pct ? v / sums[i] : v; }, flat = kind === 'bar', fmt = pct ? '0%' : c.fmt;
    const scale = list => {
      let lo = 0, hi = 0; for (let i = 0; i < N; i++) { let up = 0, dn = 0; for (const q of list) { const v = V(q, i) ?? 0; if (piled(q)) v >= 0 ? up += v : dn += v; else { hi = Math.max(hi, v); lo = Math.min(lo, v); } } if (stack) { hi = Math.max(hi, up); lo = Math.min(lo, dn); } }
      const n = pct ? { a: lo < 0 ? -1 : 0, b: 1, step: .1, n: lo < 0 ? 20 : 10 } : nice(lo, hi * 1.04); return n;
    };
    const first = S.filter(q => !q.ax2), second = S.filter(q => q.ax2), ax = scale(first.length ? first : S), ax2 = second.length ? scale(second) : null, tick = a => Array.from({ length: a.n + 1 }, (_, i) => +(a.a + i * a.step).toPrecision(12)), ticks = tick(ax), names = ticks.map(t => format(t, fmt)), tw = Math.max(...names.map(wide), 0);
    const side = t => text(t, 0, 0, { 'text-anchor': 'middle', transform: `translate(${x0 + z * .6} ${(y0 + y1) / 2}) rotate(-90)` }), under = t => text(t, (x0 + x1) / 2, y1 - z * .6, { 'text-anchor': 'middle' });
    const [left, low] = flat ? [c.xtitle, c.ytitle] : [c.ytitle, c.xtitle]; if (left) { g.append(side(left)); x0 += z * 1.8; } if (low) { g.append(under(low)); y1 -= z * 1.8; }
    const tn = ax2 ? tick(ax2) : [], tm = tn.map(t => format(t, '')); if (ax2) x1 -= Math.max(...tm.map(wide)) + z * .7; if (kind === 'area' && N) { x0 = Math.max(x0, wide(cats[0]) / 2 + 4 - tw); x1 = Math.min(x1, W - 6 - wide(cats[N - 1]) / 2); }
    if (flat) { x0 += Math.min(W * .32, Math.max(...cats.map(wide), 0)) + z * .8; y1 -= z * 1.6; x1 -= tw / 2; } else { x0 += tw + z * .7; y1 -= z * 1.7; y0 += z * .6; }
    if (c.labels && !stack) { if (flat) x1 -= z * 2; else y0 += z * .8; }
    const xs = scatter ? nice(Math.min(0, ...S.flatMap(q => q.x || []).filter(v => v !== null)), Math.max(...S.flatMap(q => q.x || []).filter(v => v !== null), 1)) : null;
    const at = (v, a = ax) => flat ? x0 + (v - a.a) / (a.b - a.a) * (x1 - x0) : y1 - (v - a.a) / (a.b - a.a) * (y1 - y0), zero = at(clamp(0, ax.a, ax.b)), edge = kind === 'area', slot = (flat ? y1 - y0 : x1 - x0) / Math.max(1, edge ? N - 1 : N);
    // Word draws the first row of a bar chart at the bottom.
    const place = i => flat ? c.flip ? i : N - 1 - i : c.flip ? N - 1 - i : i, mid = i => (flat ? y0 : x0) + slot * (edge ? place(i) : place(i) + .5);
    ticks.forEach((t, i) => { const p = at(t); if (c.grid) g.append(s('path', { d: flat ? `M${p} ${y0}V${y1}` : `M${x0} ${p}H${x1}`, stroke: grid, 'stroke-width': 1, fill: 'none' })); g.append(flat ? text(names[i], p, y1 + z, { 'text-anchor': 'middle' }) : text(names[i], x0 - z * .6, p, { 'text-anchor': 'end' })); });
    tn.forEach((t, i) => g.append(text(tm[i], x1 + z * .6, at(t, ax2))));
    if (scatter) tick(xs).forEach(t => g.append(text(format(t, ''), x0 + (t - xs.a) / (xs.b - xs.a) * (x1 - x0), y1 + z, { 'text-anchor': 'middle' })));
    else { const every = flat ? Math.ceil(z * 1.2 / slot) : Math.max(1, Math.ceil(Math.min(z * 7, Math.max(...cats.map(wide), 1)) / Math.max(1, slot - 6))); cats.forEach((t, i) => { if (i % every) return; g.append(flat ? text(cut(t, W * .32), x0 - z * .6, mid(i), { 'text-anchor': 'end' }) : text(cut(t, Math.max(slot * every - 6, z * 2)), mid(i), y1 + z, { 'text-anchor': 'middle' })); }); }
    const label = (t, x, y, a) => g.append(text(t, x, y, { 'text-anchor': 'middle', fill: over, ...a })), bars = S.filter(q => as(q) === 'column' || as(q) === 'bar');
    const area = S.filter(q => as(q) === 'area'), lines = S.filter(q => !bars.includes(q) && !area.includes(q)), late = [];
    const run = list => { const base = cats.map(() => 0); list.forEach(q => { const stack = piled(q);
      const j = S.indexOf(q), a = q.ax2 ? ax2 : ax, tint = colorOf(c, j), solid = as(q) === 'area', X = i => scatter ? x0 + (((q.x?.[i] ?? i + 1) - xs.a) / (xs.b - xs.a)) * (x1 - x0) : mid(i);
      const pts = cats.map((_, i) => { const v = V(q, i); return v === null && !stack ? null : [X(i), at(stack ? base[i] + (v || 0) : v, a)]; }), floor = cats.map((_, i) => [X(i), at(stack ? base[i] : Math.max(a.a, 0), a)]); if (stack) cats.forEach((_, i) => { base[i] += V(q, i) || 0; });
      let d = '', on = false; for (const p of pts) { d += p ? `${on ? 'L' : 'M'}${p[0]} ${p[1]}` : ''; on = !!p; }
      if (solid) { const live = pts.map((p, i) => p || floor[i]); g.append(s('path', { d: 'M' + live.concat(floor.reverse()).map(p => p.join(' ')).join('L') + 'Z', fill: tint })); }
      else { if (!q.dots) g.append(s('path', { d, fill: 'none', stroke: tint, 'stroke-width': 2.6, 'stroke-linejoin': 'round', 'stroke-linecap': 'round' })); if (scatter) pts.forEach(p => p && g.append(s('circle', { cx: p[0], cy: p[1], r: 3.2, fill: tint }))); }
      if (c.labels) pts.forEach((p, i) => p && val(q, i) !== null && late.push([format(q.vals[i], c.fmt), p[0], solid ? (p[1] + floor[N - 1 - i][1]) / 2 : p[1] - z * .8]));
    }); };
    run(area);
    if (bars.length) {
      const n = stack ? 1 : bars.length, band = slot * (stack || n === 1 ? .4 : .27 * n / (.27 * n + .2) + .05), bw = band / n;
      for (let i = 0; i < N; i++) { let up = 0, dn = 0; bars.forEach((q, j) => {
        const v = V(q, i); if (v === null) return; const a = q.ax2 ? ax2 : ax, from = stack ? v >= 0 ? up : dn : clamp(0, a.a, a.b), to = stack ? from + v : v; if (stack) v >= 0 ? up = to : dn = to;
        const p = at(from, a), b = at(to, a), pos = mid(i) - band / 2 + (stack ? 0 : (flat && !c.flip ? n - 1 - j : j) * bw), gap = n > 1 ? bw * .06 : 0, w = Math.max(1, bw - gap * 2), box = flat ? { x: Math.min(p, b), y: pos + gap, width: Math.abs(b - p), height: w } : { x: pos + gap, y: Math.min(p, b), width: w, height: Math.abs(b - p) };
        g.append(s('rect', { ...box, fill: q.pts?.[i] || colorOf(c, S.indexOf(q)) }));
        if (c.labels) { const t = format(q.vals[i], c.fmt), m = pos + bw / 2, sg = v < 0 ? -1 : 1; if (stack) late.push([t, flat ? (p + b) / 2 : m, flat ? m : (p + b) / 2]); else late.push(flat ? [t, b + sg * z * .4, m, { 'text-anchor': sg > 0 ? 'start' : 'end' }] : [t, m, b - sg * z * .7]); }
      }); }
    }
    run(lines); g.append(s('path', { d: flat ? `M${zero} ${y0}V${y1}` : `M${x0} ${zero}H${x1}`, stroke: axis, fill: 'none' })); late.forEach(l => label(...l));
    return g;
  }
  return { draw, colorOf };
})();

const chartHere = () => { const k = picked(); return k?.i.k === 'chart' ? k : null; };
/** The chart that is picked, if its data can be changed here. */
function openChart() { const k = chartHere(); if (!k) return null; if (k.i.chart.kind === 'other') { toast('This kind of chart can be moved, resized and given a title here. Edit its data in Word'); return null; } return k; }
const changeChart = patch => { const k = chartHere(); if (!k) return; const c = { ...k.i.chart, ...patch }; for (const n in c) if (c[n] === undefined || c[n] === null) delete c[n]; changePicked({ chart: c }); };
function insertChart(kind, group) {
  if (sel && !['body', 'hf'].includes(at(sel.b.id)?.path[0])) return toast('Charts can be put in the text of the document only');
  const round = kind === 'pie' || kind === 'doughnut', cats = round ? ['1st Qtr', '2nd Qtr', '3rd Qtr', '4th Qtr'] : [1, 2, 3, 4].map(n => 'Category ' + n), c = { kind, group, fill: '#ffffff', edge: '#d9d9d9', title: round ? 'Sales' : 'Chart title', legend: 'b', grid: !round, cats, series: round ? [{ name: 'Sales', vals: [8.2, 3.2, 1.4, 1.2] }] : [{ name: 'Series 1', vals: [4.3, 2.5, 3.5, 4.5] }, { name: 'Series 2', vals: [2.4, 4.4, 1.8, 2.8] }, { name: 'Series 3', vals: [2, 2, 3, 5] }] };
  const w = Math.min(432, pageWidth()); if (!sel) setSel(null); insertItems([{ k: 'chart', chart: c, w, h: w * 252 / 432, alt: '', wrap: 'inline', f: PLAIN }]); pickAt(sel.b.id, sel.b.o - 1); chartData();
}
const chartMenu = pick => CHARTS.map(([kind, label, ic, kinds]) => ({ label, icon: ic, ...(kinds.length > 1 ? { items: kinds.map(([g, l]) => ({ label: l, run: () => pick(kind, g) })) } : { run: () => pick(kind, 'clustered') }) }));
function chartKind(kind, group) {
  const k = openChart(); if (!k) return; const round = kind === 'pie' || kind === 'doughnut', was = roundChart(k.i.chart);
  // Colours of slices mean nothing to columns, and the other way round.
  changeChart({ kind, group, lc: undefined, ...(round !== was ? { series: k.i.chart.series.map(({ pts, ...s }) => { void pts; return s; }), grid: !round, legend: k.i.chart.legend || (round ? 'b' : undefined), labels: k.i.chart.labels === 'p' && !round ? 'v' : k.i.chart.labels } : {}) });
}
const chartNumber = s => { s = String(s).trim().replace(/[\s\u00a0€$£]/g, ''); const pct = /%$/.test(s); if (pct) s = s.slice(0, -1); if (/^-?\d{1,3}(,\d{3})+(\.\d+)?$/.test(s)) s = s.replace(/,/g, ''); s = s.replace(',', '.'); return s === '' || Number.isNaN(+s) ? null : pct ? +s / 100 : +s; };
/** The data of the chart in a small sheet, with names in the first row and column. */
async function chartData() {
  const k = openChart(); if (!k) return; const c = k.i.chart, own = c.series.map(s => s), n = Math.max(c.cats.length, ...c.series.map(s => s.vals.length)), grid = [['', ...c.series.map(s => s.name)], ...Array.from({ length: n }, (_, i) => [c.cats[i] ?? '', ...c.series.map(s => s.vals[i] ?? '')])], box = h('table', { class: 'cells' }), from = grid.slice(1).map((_, i) => i);
  const need = (r, q) => { while (grid.length <= r) { grid.push(Array(grid[0].length).fill('')); from.push(-1); } while (grid[0].length <= q) { grid.forEach(x => x.push('')); own.push({}); } };
  const draw = (r = 1, q = 1) => { box.replaceChildren(...grid.map((row, i) => h('tr', {}, row.map((v, j) => h('td', {}, i || j ? h('input', { value: String(v), 'data-at': `${i},${j}`, 'aria-label': i ? j ? `${grid[i][0]}, ${grid[0][j]}` : `Name of row ${i}` : `Name of series ${j}`, class: j && i ? 'n' : '' }) : null))))); const f = box.querySelector(`[data-at="${r},${q}"]`); if (f && box.isConnected) { f.focus(); f.select(); } }; draw();
  const spot = e => e.target.dataset.at.split(',').map(Number); let pos = [1, 1]; box.addEventListener('focusin', e => { pos = spot(e); });
  box.oninput = e => { const [i, j] = spot(e); grid[i][j] = e.target.value; e.target.classList.toggle('bad', !!(i && j && e.target.value.trim() && chartNumber(e.target.value) === null)); };
  box.onkeydown = e => { const [i, j] = spot(e), go = (a, b) => { e.preventDefault(); const f = box.querySelector(`[data-at="${a},${b}"]`); f?.focus(); f?.select(); }; if (e.key === 'Enter') { e.stopPropagation(); if (i === grid.length - 1) { need(i + 1, 0); draw(i + 1, j); e.preventDefault(); } else go(i + 1, j); } else if (e.key === 'ArrowDown') go(i + 1, j); else if (e.key === 'ArrowUp') go(i - 1, j); };
  box.onpaste = e => { const t = e.clipboardData.getData('text/plain'); if (!/[\t\n]/.test(t.trim())) return; e.preventDefault(); const [i, j] = spot(e); t.replace(/\r/g, '').replace(/\n$/, '').split('\n').forEach((l, a) => l.split('\t').forEach((v, b) => { need(i + a, j + b); if (i + a || j + b) grid[i + a][j + b] = v; })); draw(i, j); };
  const tool = (label, run) => h('button', { type: 'button', class: 'k-btn', onclick: run }, label);
  const tools = [tool('Add row', () => { need(grid.length, 0); draw(grid.length - 1, 0); }), tool('Add series', () => { const q = grid[0].length; need(0, q); grid[0][q] = `Series ${q}`; draw(0, q); }), tool('Delete row', () => { const r = pos[0]; if (grid.length > 2 && r) { grid.splice(r, 1); from.splice(r - 1, 1); draw(Math.min(r, grid.length - 1), pos[1]); } }), tool('Delete series', () => { const q = pos[1]; if (grid[0].length > 2 && q) { grid.forEach(r => r.splice(q, 1)); own.splice(q - 1, 1); draw(pos[0], Math.min(q, grid[0].length - 1)); } }), tool('Swap rows and series', () => { const t = grid[0].map((_, j) => grid.map(r => r[j])); grid.splice(0, grid.length, ...t); own.splice(0, own.length, ...grid[0].slice(1).map(() => ({}))); from.splice(0, from.length, ...grid.slice(1).map(() => -1)); draw(); })];
  const ok = await dialog({ title: 'Chart data', wide: true, body: h('div', {}, h('div', { class: 'cells-tools' }, tools), h('div', { class: 'cells-scroll' }, box)), buttons: [{ label: 'Done', value: true, primary: true }, { label: 'Cancel' }] });
  if (!ok) return focusDoc(); let end = grid.length; while (end > 2 && grid[end - 1].every(v => !String(v).trim())) end--; const rows = grid.slice(1, end);
  const series = own.map((s, j) => { const pts = s.pts && Object.fromEntries(from.slice(0, rows.length).flatMap((o, i) => o >= 0 && s.pts[o] ? [[i, s.pts[o]]] : [])), r = { ...s, name: String(grid[0][j + 1]), vals: rows.map(r => chartNumber(r[j + 1])) }; if (pts) if (Object.keys(pts).length) r.pts = pts; else delete r.pts; return r; }), cats = rows.map(r => String(r[0]));
  if (JSON.stringify([cats, series]) !== JSON.stringify([c.cats, c.series])) changeChart({ cats, series }); focusDoc();
}
async function chartWords() {
  const k = chartHere(); if (!k) return; const c = k.i.chart, plain = roundChart(c) || c.kind === 'other', v = await form({ title: 'Chart titles', fields: [{ id: 't', label: 'Chart title', value: c.title || '' }, ...(plain ? [] : [{ id: 'x', label: c.kind === 'bar' ? 'Title of the side axis' : 'Title of the bottom axis', value: c.xtitle || '' }, { id: 'y', label: c.kind === 'bar' ? 'Title of the bottom axis' : 'Title of the side axis', value: c.ytitle || '' }])] });
  if (v) changeChart({ title: v.t.trim() || undefined, ...(v.t.trim() !== c.title ? { auto: undefined } : {}), ...(plain ? {} : { xtitle: v.x.trim() || undefined, ytitle: v.y.trim() || undefined }) });
}
/** The parts of a chart that have a colour of their own: slices, or else series. */
function chartColors() {
  const k = chartHere(); if (!k || k.i.chart.kind === 'other') return [{ label: 'Change the colours of this kind of chart in Word', disabled: true }]; const c = k.i.chart, round = roundChart(c), names = round ? c.cats : c.series.map(s => s.name);
  const set = (n, v) => changeChart({ series: c.series.map((s, i) => round ? { ...s, pts: { ...s.pts, [n]: v } } : i === n ? { ...s, c: v } : s) });
  return names.slice(0, 24).map((t, n) => ({ label: t || (round ? `Slice ${n + 1}` : `Series ${n + 1}`), run: () => Kit.colors($('[data-id=chartColor]'), { value: ChartArt.colorOf(c, n), none: null, pick: v => set(n, v) }) }));
}
