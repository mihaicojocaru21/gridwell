// Draws charts. Series take the theme's accents in order unless they have their own colour.
(() => {
const { s, color, css, family } = Render;
const nice = (lo, hi) => { if (lo === hi) hi = lo + 1; const raw = (hi - lo) / 5, p = 10 ** Math.floor(Math.log10(raw)), step = [1, 2, 2.5, 5, 10].map(m => m * p).find(v => v >= raw) || p * 10, a = Math.floor(lo / step + 1e-9) * step, b = Math.ceil(hi / step - 1e-9) * step; return { a, b, step, n: Math.round((b - a) / step) }; };
function format(v, f, compact) {
  if (v === null || v === undefined || Number.isNaN(v)) return '';
  if (f && /%/.test(f)) return (v * 100).toLocaleString(undefined, { maximumFractionDigits: (f.match(/\.(0+)/)?.[1].length) ?? 0 }) + '%';
  const money = f?.match(/[$€£]/)?.[0] || '', d = f?.match(/\.(0+)/)?.[1].length;
  if (compact && Math.abs(v) >= 1e4) return money + Intl.NumberFormat(undefined, { notation: 'compact', maximumFractionDigits: 1 }).format(v);
  return money + v.toLocaleString(undefined, d !== undefined ? { minimumFractionDigits: d, maximumFractionDigits: d } : { maximumFractionDigits: 2 });
}
const accent = i => ({ c: `accent${i % 6 + 1}` });
function draw(c, W, H, ctx) {
  const g = s('svg', { width: Math.max(W, 1), height: Math.max(H, 1), style: 'position:absolute;left:0;top:0', 'pointer-events': 'all', role: 'img', 'aria-label': c.title || 'Chart' });
  const ink = css(color({ c: 'tx1' }, ctx)), soft = css(color({ c: 'tx1', m: [['alpha', 72000]] }, ctx)), grid = css(color({ c: 'tx1', m: [['alpha', 12000]] }, ctx)), bg = css(color({ c: 'bg1' }, ctx)), z = Math.max(9, Math.min(16, Math.sqrt(W * H) / 30)), font = family(ctx.theme.minor);
  const pen = document.createElement('canvas').getContext('2d'); pen.font = `${z}px ${font}`;
  const wide = t => pen.measureText(t).width, text = (t, x, y, a = {}) => { const e = s('text', { x, y, 'font-size': z, 'font-family': font, fill: soft, 'dominant-baseline': 'central', ...a }); e.textContent = t; return e; };
  const kind = c.kind === 'other' ? (c.group || 'line') : c.kind, group = c.kind === 'other' ? 'clustered' : c.group || 'clustered', round = kind === 'pie' || kind === 'doughnut', S = c.series || [], N = Math.max(c.cats?.length || 0, ...S.map(q => q.vals?.length || 0), 0), cats = Array.from({ length: N }, (_, i) => c.cats?.[i] ?? '');
  const tint = (q, i) => css(color(q.c || accent(i), ctx)), slice = i => css(color(S[0]?.pts?.[i] || accent(i), ctx));
  g.append(s('rect', { width: W, height: H, fill: 'transparent' }));
  let x0 = 4, y0 = 4, x1 = W - 4, y1 = H - 4;
  if (c.title) { g.append(text(c.title, W / 2, y0 + z * .9, { 'font-size': z * 1.35, 'text-anchor': 'middle', fill: ink })); y0 += z * 2.2; }
  const keys = round ? cats.map((t, i) => [t, slice(i)]) : S.map((q, i) => [q.name || `Series ${i + 1}`, tint(q, i)]);
  if (c.legend && keys.length) {
    const line = kind === 'line', mark = (x, y, f) => line ? s('path', { d: `M${x} ${y}h${z}`, stroke: f, 'stroke-width': 3, 'stroke-linecap': 'round' }) : s('rect', { x, y: y - z * .4, width: z * .8, height: z * .8, rx: 2, fill: f });
    if (c.legend === 'b' || c.legend === 't') {
      const total = keys.reduce((a, [t]) => a + wide(t) + z * 2.6, -z), y = c.legend === 'b' ? y1 - z * .7 : y0 + z * .7; let x = Math.max(4, (W - total) / 2);
      for (const [t, f] of keys) { if (x > W - z * 3) break; g.append(mark(x, y, f), text(t, x + z * 1.3, y)); x += wide(t) + z * 2.6; }
      if (c.legend === 'b') y1 -= z * 2; else y0 += z * 2;
    } else {
      const w = Math.min(W * .35, Math.max(...keys.map(([t]) => wide(t))) + z * 2), x = c.legend === 'l' ? x0 : x1 - w, top = (y0 + y1) / 2 - (keys.length - 1) * z * .85;
      keys.forEach(([t, f], i) => { const y = top + i * z * 1.7; if (y < y1) g.append(mark(x, y, f), text(t, x + z * 1.4, y)); });
      if (c.legend === 'l') x0 += w + z; else x1 -= w + z;
    }
  }
  const val = (q, i) => typeof q.vals?.[i] === 'number' ? q.vals[i] : null;
  if (round) {
    const v = cats.map((_, i) => Math.max(0, val(S[0] || {}, i) || 0)), sum = v.reduce((a, b) => a + b, 0) || 1, cx = (x0 + x1) / 2, cy = (y0 + y1) / 2, R = Math.max(1, Math.min(x1 - x0, y1 - y0) / 2 - 2), r = kind === 'doughnut' ? R * .6 : 0;
    let a = -Math.PI / 2;
    v.forEach((n, i) => {
      const b = a + n / sum * Math.PI * 2, m = (a + b) / 2, P = (q, t) => `${cx + q * Math.cos(t)} ${cy + q * Math.sin(t)}`, e = Math.min(b, a + Math.PI * 2 - 1e-4), big = e - a > Math.PI ? 1 : 0;
      if (n) g.append(s('path', { 'data-v': `${cats[i]}: ${format(n, c.fmt)}`, d: `M${P(R, a)}A${R} ${R} 0 ${big} 1 ${P(R, e)}` + (r ? `L${P(r, e)}A${r} ${r} 0 ${big} 0 ${P(r, a)}Z` : `L${cx} ${cy}Z`), fill: slice(i), stroke: bg, 'stroke-width': 2 }));
      if (c.labels && n / sum > .04) { const t = Math.round(n / sum * 100) + '%', q = r ? (R + r) / 2 : R * .68, f = color(S[0]?.pts?.[i] || accent(i), ctx), L = Render.rgb(f.hex); g.append(text(t, cx + q * Math.cos(m), cy + q * Math.sin(m), { 'text-anchor': 'middle', fill: L[0] * .299 + L[1] * .587 + L[2] * .114 > 150 ? '#1b1b1b' : '#fff' })); }
      a = b;
    });
    return g;
  }
  const stack = group !== 'clustered', sums = cats.map((_, i) => S.reduce((a, q) => a + Math.abs(val(q, i) || 0), 0) || 1), pct = group === 'percent', V = (q, i) => { const v = val(q, i); return v === null ? null : pct ? v / sums[i] : v; };
  let lo = 0, hi = 0;
  for (let i = 0; i < N; i++) { let up = 0, dn = 0; for (const q of S) { const v = V(q, i) ?? 0; if (stack) v >= 0 ? up += v : dn += v; else { hi = Math.max(hi, v); lo = Math.min(lo, v); } } if (stack) { hi = Math.max(hi, up); lo = Math.min(lo, dn); } }
  if (kind === 'line' && !stack) { const all = S.flatMap((q, i) => cats.map((_, j) => val(q, j))).filter(v => v !== null), m = Math.min(...all); if (m > 0 && m > hi * .84) lo = m - (hi - m) * .5; }
  const ax = pct ? { a: 0, b: 1, step: .25, n: 4 } : nice(lo, hi), flat = kind === 'bar', fmt = pct ? '0%' : c.fmt, compact = Math.max(Math.abs(ax.a), Math.abs(ax.b)) >= 1e4, ticks = Array.from({ length: ax.n + 1 }, (_, i) => ax.a + i * ax.step), tl = ticks.map(t => format(+t.toPrecision(12), fmt, compact)), tw = Math.max(...tl.map(wide), 0);
  if (c.ytitle) { const t = flat ? text(c.ytitle, (x0 + x1) / 2, y1 - z * .6, { 'text-anchor': 'middle' }) : text(c.ytitle, 0, 0, { 'text-anchor': 'middle', transform: `translate(${x0 + z * .6} ${(y0 + y1) / 2}) rotate(-90)` }); g.append(t); if (flat) y1 -= z * 1.8; else x0 += z * 1.8; }
  if (c.xtitle) { const t = flat ? text(c.xtitle, 0, 0, { 'text-anchor': 'middle', transform: `translate(${x0 + z * .6} ${(y0 + y1) / 2}) rotate(-90)` }) : text(c.xtitle, (x0 + x1) / 2, y1 - z * .6, { 'text-anchor': 'middle' }); g.append(t); if (flat) x0 += z * 1.8; else y1 -= z * 1.8; }
  const cut = (t, m) => { if (wide(t) <= m) return t; let k = t.length; while (k > 1 && wide(t.slice(0, k) + '…') > m) k--; return t.slice(0, k) + '…'; };
  if (flat) { x0 += Math.min(W * .32, Math.max(...cats.map(t => wide(t)), 0)) + z * .8; y1 -= z * 1.6; x1 -= tw / 2; } else { x0 += tw + z * .7; y1 -= z * 1.7; y0 += z * .6; }
  if (c.labels) { if (flat) x1 -= z * 3; else y0 += z * .8; }
  const at = v => flat ? x0 + (v - ax.a) / (ax.b - ax.a) * (x1 - x0) : y1 - (v - ax.a) / (ax.b - ax.a) * (y1 - y0), zero = at(Math.max(ax.a, 0)), edge = kind === 'area', slot = (flat ? y1 - y0 : x1 - x0) / Math.max(1, edge ? N - 1 : N), mid = i => (flat ? y0 : x0) + slot * (edge ? i : i + .5);
  ticks.forEach((t, i) => { const p = at(t); if (c.grid !== false && c.grid !== undefined) g.append(s('path', { d: flat ? `M${p} ${y0}V${y1}` : `M${x0} ${p}H${x1}`, stroke: grid, 'stroke-width': 1 })); g.append(flat ? text(tl[i], p, y1 + z, { 'text-anchor': 'middle' }) : text(tl[i], x0 - z * .6, p, { 'text-anchor': 'end' })); });
  const every = flat ? Math.ceil(z * 1.2 / slot) : Math.max(1, Math.ceil(Math.min(z * 7, Math.max(...cats.map(wide), 1)) / Math.max(1, slot - 6)));
  cats.forEach((t, i) => { if (i % every) return; g.append(flat ? text(cut(t, W * .32), x0 - z * .6, mid(i), { 'text-anchor': 'end' }) : text(cut(t, Math.max(slot * every - 6, z * 2)), mid(i), y1 + z, { 'text-anchor': edge && i === 0 ? 'start' : edge && i === N - 1 ? 'end' : 'middle' })); });
  if (kind === 'column' || flat) {
    const n = stack ? 1 : S.length, gap = S.length > 1 && !stack ? 2 : 0, band = slot * (n > 1 ? .72 : .6), bw = Math.min(n > 1 ? 56 : 72, (band - gap * (n - 1)) / n), all = bw * n + gap * (n - 1);
    for (let i = 0; i < N; i++) { let up = 0, dn = 0; S.forEach((q, j) => {
      const v = V(q, i); if (v === null) return;
      const from = stack ? (v >= 0 ? up : dn) : Math.max(ax.a, 0), to = from + (stack ? v : v - from); if (stack) v >= 0 ? up = to : dn = to;
      const a = at(from), b0 = at(to), pos = mid(i) - all / 2 + (stack ? 0 : j * (bw + gap)), last = !stack || !S.slice(j + 1).some(o => (V(o, i) || 0) * v > 0), cutBy = stack && !last ? 2 : 0, b = b0 + (b0 > a ? -1 : 1) * Math.min(cutBy, Math.abs(b0 - a) / 2), R = last ? Math.min(4, Math.abs(b - a), bw / 2) : 0, sg = b >= a ? 1 : -1;
      const d = flat ? `M${a} ${pos}H${b - sg * R}Q${b} ${pos} ${b} ${pos + R}V${pos + bw - R}Q${b} ${pos + bw} ${b - sg * R} ${pos + bw}H${a}Z` : `M${pos} ${a}V${b - sg * R}Q${pos} ${b} ${pos + R} ${b}H${pos + bw - R}Q${pos + bw} ${b} ${pos + bw} ${b - sg * R}V${a}Z`;
      g.append(s('path', { d, fill: q.pts?.[i] ? css(color(q.pts[i], ctx)) : tint(q, j), 'data-v': `${q.name ? q.name + ', ' : ''}${cats[i]}: ${format(q.vals[i], c.fmt)}` }));
      if (c.labels && (!stack || last || pct)) { const t = format(pct ? v : stack ? to : v, fmt, compact); if (!stack || last) g.append(flat ? text(t, b + sg * z * .5, pos + bw / 2, { 'text-anchor': sg > 0 ? 'start' : 'end', fill: ink }) : wide(t) < slot / n + 6 || n === 1 ? text(t, pos + bw / 2, b + sg * z * .75, { 'text-anchor': 'middle', fill: ink }) : ''); }
    }); }
    g.append(s('path', { d: flat ? `M${zero} ${y0}V${y1}` : `M${x0} ${zero}H${x1}`, stroke: css(color({ c: 'tx1', m: [['alpha', 25000]] }, ctx)) }));
  } else {
    const base = cats.map(() => 0);
    S.forEach((q, j) => {
      const pts = cats.map((_, i) => { const v = V(q, i); return v === null && !stack ? null : [mid(i), at(stack ? base[i] + (v || 0) : v)]; }), under = cats.map((_, i) => [mid(i), at(stack ? base[i] : Math.max(ax.a, 0))]); if (stack) cats.forEach((_, i) => { base[i] += V(q, i) || 0; });
      let d = '', on = false; for (const p of pts) { d += p ? `${on ? 'L' : 'M'}${p[0]} ${p[1]}` : ''; on = !!p; }
      if (edge && pts.every(Boolean) && pts.length) g.append(s('path', { d: d + under.reverse().map(p => `L${p[0]} ${p[1]}`).join('') + 'Z', fill: tint(q, j), 'fill-opacity': stack ? .85 : .35 }));
      g.append(s('path', { d, fill: 'none', stroke: stack && edge ? bg : tint(q, j), 'stroke-width': stack && edge ? 2 : 3, 'stroke-linejoin': 'round', 'stroke-linecap': 'round' }));
      pts.forEach((p, i) => { if (!p) return; if (i === N - 1 && !edge) g.append(s('circle', { cx: p[0], cy: p[1], r: 5, fill: tint(q, j), stroke: bg, 'stroke-width': 2 })); g.append(s('circle', { cx: p[0], cy: p[1], r: 9, fill: 'transparent', 'data-v': `${q.name ? q.name + ', ' : ''}${cats[i]}: ${format(q.vals[i], c.fmt)}` })); if (c.labels) g.append(text(format(q.vals[i], fmt, compact), p[0], p[1] - z * .9, { 'text-anchor': 'middle', fill: ink })); });
    });
    if (!edge) g.append(s('path', { d: `M${x0} ${y1}H${x1}`, stroke: css(color({ c: 'tx1', m: [['alpha', 25000]] }, ctx)) }));
  }
  return g;
}
window.Charts = { draw, format };
})();
