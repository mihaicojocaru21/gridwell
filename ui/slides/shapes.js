// Outlines of the preset shapes. Each entry: [default adjustments, (w, h, a) => path or [{d, fill: false}], handles, text box].
// Adjustments are 100000ths, as in the file. A handle is [name, (w, h, a) => [x, y], (x, y, w, h, a) => value].
(() => {
const P = (...pts) => 'M' + pts.map(p => p.map(n => +n.toFixed(2)).join(' ')).join('L') + 'Z', { sin, cos, PI, min, max, abs } = Math, K = 1e5;
const clamp = (v, a, b) => max(a, min(b, v));
const arc = (cx, cy, rx, ry, a0, a1, move = true) => { // degrees, clockwise, in two halves so that whole turns work
  let d = move ? `M${cx + rx * cos(a0 * PI / 180)} ${cy + ry * sin(a0 * PI / 180)}` : '';
  for (const t of [(a0 + a1) / 2, a1]) d += `A${rx} ${ry} 0 0 ${a1 > a0 ? 1 : 0} ${cx + rx * cos(t * PI / 180)} ${cy + ry * sin(t * PI / 180)}`;
  return d;
};
const ell = (cx, cy, rx, ry) => arc(cx, cy, rx, ry, 0, 360) + 'Z';
const round = (w, h, tl, tr = tl, br = tl, bl = tl) => `M${tl} 0H${w - tr}${tr ? `A${tr} ${tr} 0 0 1 ${w} ${tr}` : ''}V${h - br}${br ? `A${br} ${br} 0 0 1 ${w - br} ${h}` : ''}H${bl}${bl ? `A${bl} ${bl} 0 0 1 0 ${h - bl}` : ''}V${tl}${tl ? `A${tl} ${tl} 0 0 1 ${tl} 0` : ''}Z`;
const star = n => [{ 4: { adj: 12500 }, 5: { adj: 19098 }, 6: { adj: 28868 }, 7: { adj: 34601 }, 8: { adj: 37500 }, 10: { adj: 42533 }, 12: { adj: 37500 } }[n] || { adj: 37500 },
  (w, h, a) => P(...Array.from({ length: n * 2 }, (_, i) => { const r = i % 2 ? clamp(a.adj, 0, 5e4) / 5e4 : 1, t = -PI / 2 + i * PI / n; return [w / 2 + w / 2 * r * cos(t), h / 2 + h / 2 * r * sin(t)]; })),
  [['adj', (w, h, a) => [w / 2 + w / 2 * a.adj / 5e4 * cos(-PI / 2 + PI / n), h / 2 + h / 2 * a.adj / 5e4 * sin(-PI / 2 + PI / n)], (x, y, w, h) => clamp(Math.hypot((x - w / 2) / w, (y - h / 2) / h) * K, 0, 5e4)]], [.25, .25, .75, .75]];
const poly = n => (w, h) => P(...Array.from({ length: n }, (_, i) => { const t = -PI / 2 + i * 2 * PI / n; return [w / 2 + w / 2 * cos(t), h / 2 + h / 2 * sin(t)]; }));
const H = { x: (k = 'adj', base = 'ss', top = 5e4) => [k, (w, h, a) => [(base === 'w' ? w : min(w, h)) * a[k] / K, 0], (x, y, w, h) => clamp(x / (base === 'w' ? w : min(w, h)) * K, 0, top)] };
const arrowHandles = vertical => [['adj1', (w, h, a) => { const hd = min(w, h) * a.adj2 / K; return vertical ? [w / 2 - w * a.adj1 / 2e5, hd] : [w - hd, h / 2 - h * a.adj1 / 2e5]; }, (x, y, w, h) => clamp(vertical ? (w / 2 - x) / w * 2e5 : (h / 2 - y) / h * 2e5, 0, K)],
  ['adj2', (w, h, a) => { const hd = min(w, h) * a.adj2 / K; return vertical ? [w, hd] : [w - hd, 0]; }, (x, y, w, h) => clamp((vertical ? y : w - x) / min(w, h) * K, 0, (vertical ? h : w) / min(w, h) * K)]];
const flipX = f => (w, h, a) => mirror(f(w, h, a), w), mirror = (d, w) => d.replace(/([ML])(-?[\d.]+) /g, (_, c, x) => `${c}${w - x} `);
const right = (w, h, a) => { const d = min(w, h) * a.adj2 / K, t = h * a.adj1 / 2e5, m = h / 2; return P([0, m - t], [w - d, m - t], [w - d, 0], [w, m], [w - d, h], [w - d, m + t], [0, m + t]); };
const up = (w, h, a) => { const d = min(w, h) * a.adj2 / K, t = w * a.adj1 / 2e5, m = w / 2; return P([m, 0], [w, d], [m + t, d], [m + t, h], [m - t, h], [m - t, d], [0, d]); };
const flipY = f => (w, h, a) => f(w, h, a).replace(/([ML])(-?[\d.]+) (-?[\d.]+)/g, (_, c, x, y) => `${c}${x} ${h - y}`);
const callout = [['adj1', (w, h, a) => [w / 2 + w * a.adj1 / K, h / 2 + h * a.adj2 / K], (x, y, w) => (x - w / 2) / w * K, 'adj2', (x, y, w, h) => (y - h / 2) / h * K]];
const wedge = r => (w, h, a) => { // the tail leaves from the side nearest its tip
  const tx = w / 2 + w * a.adj1 / K, ty = h / 2 + h * a.adj2 / K, dx = a.adj1, dy = a.adj2, q = min(w, h) * (r ? a.adj3 / K : 0);
  const side = abs(dx) > abs(dy) ? (dx > 0 ? 'r' : 'l') : dy > 0 ? 'b' : 't', lo = v => v * (side === 'r' || side === 'l' ? (dy > 0 ? 7 : 2) : (dx > 0 ? 7 : 2)) / 12, hi = v => v * (side === 'r' || side === 'l' ? (dy > 0 ? 10 : 5) : (dx > 0 ? 10 : 5)) / 12, c = (x, y) => q ? `A${q} ${q} 0 0 1 ${x} ${y}` : '';
  return `M${q} 0${side === 't' ? `H${lo(w)}L${tx} ${ty}L${hi(w)} 0` : ''}H${w - q}${c(w, q)}${side === 'r' ? `V${lo(h)}L${tx} ${ty}L${w} ${hi(h)}` : ''}V${h - q}${c(w - q, h)}${side === 'b' ? `H${hi(w)}L${tx} ${ty}L${lo(w)} ${h}` : ''}H${q}${c(0, h - q)}${side === 'l' ? `V${hi(h)}L${tx} ${ty}L0 ${lo(h)}` : ''}V${q}${c(q, 0)}Z`;
};
const cloud = (w, h) => { const s = (x, y) => `${x * w} ${y * h}`; return `M${s(.09, .35)}C${s(.07, .12)} ${s(.26, .03)} ${s(.33, .13)}C${s(.38, .01)} ${s(.5, 0)} ${s(.54, .08)}C${s(.6, -.02)} ${s(.73, -.02)} ${s(.77, .09)}C${s(.88, .03)} ${s(.96, .18)} ${s(.92, .32)}C${s(1.02, .4)} ${s(1.01, .64)} ${s(.88, .68)}C${s(.88, .86)} ${s(.73, .92)} ${s(.66, .83)}C${s(.61, 1)} ${s(.44, 1.02)} ${s(.38, .9)}C${s(.28, .99)} ${s(.14, .94)} ${s(.13, .8)}C${s(.03, .8)} ${s(-.01, .66)} ${s(.05, .57)}C${s(-.03, .49)} ${s(-.01, .36)} ${s(.09, .35)}Z`; };
const rect = (w, h) => P([0, 0], [w, 0], [w, h], [0, h]), open = d => ({ d, fill: false });
const brace = (w, h, a, l) => { const r = min(w, h) * a.adj1 / K, m = h * a.adj2 / K, x = v => l ? v : w - v, s = l ? 0 : 1; return open(`M${x(w)} ${h}A${w / 2} ${r} 0 0 ${1 - s} ${x(w / 2)} ${h - r}V${m + r}A${w / 2} ${r} 0 0 ${s} ${x(0)} ${m}A${w / 2} ${r} 0 0 ${s} ${x(w / 2)} ${m - r}V${r}A${w / 2} ${r} 0 0 ${1 - s} ${x(w)} 0`); };
const S = {
  rect: [{}, rect],
  roundRect: [{ adj: 16667 }, (w, h, a) => round(w, h, min(w, h) * clamp(a.adj, 0, 5e4) / K), [H.x()], (w, h, a) => { const i = min(w, h) * a.adj / K * .29; return [i / w, i / h, 1 - i / w, 1 - i / h]; }],
  snip1Rect: [{ adj: 16667 }, (w, h, a) => { const d = min(w, h) * a.adj / K; return P([0, 0], [w - d, 0], [w, d], [w, h], [0, h]); }, [['adj', (w, h, a) => [w - min(w, h) * a.adj / K, 0], (x, y, w, h) => clamp((w - x) / min(w, h) * K, 0, 5e4)]]],
  snip2DiagRect: [{ adj1: 0, adj2: 16667 }, (w, h, a) => { const d = min(w, h) * a.adj2 / K; return P([0, 0], [w - d, 0], [w, d], [w, h], [d, h], [0, h - d]); }],
  round1Rect: [{ adj: 16667 }, (w, h, a) => round(w, h, 0, min(w, h) * a.adj / K, 0, 0), [['adj', (w, h, a) => [w - min(w, h) * a.adj / K, 0], (x, y, w, h) => clamp((w - x) / min(w, h) * K, 0, 5e4)]]],
  round2SameRect: [{ adj1: 16667, adj2: 0 }, (w, h, a) => { const r = min(w, h) * a.adj1 / K, q = min(w, h) * a.adj2 / K; return round(w, h, r, r, q, q); }, [H.x('adj1')]],
  round2DiagRect: [{ adj1: 16667, adj2: 0 }, (w, h, a) => { const r = min(w, h) * a.adj1 / K, q = min(w, h) * a.adj2 / K; return round(w, h, r, q, r, q); }, [H.x('adj1')]],
  ellipse: [{}, (w, h) => ell(w / 2, h / 2, w / 2, h / 2), , [.146, .146, .854, .854]],
  triangle: [{ adj: 50000 }, (w, h, a) => P([w * a.adj / K, 0], [w, h], [0, h]), [H.x('adj', 'w', K)], [.25, .5, .75, 1]],
  rtTriangle: [{}, (w, h) => P([0, 0], [w, h], [0, h]), , [.08, .58, .58, .92]],
  parallelogram: [{ adj: 25000 }, (w, h, a) => { const d = min(w, h) * a.adj / K; return P([d, 0], [w, 0], [w - d, h], [0, h]); }, [H.x('adj', 'ss', 2e5)], [.15, .1, .85, .9]],
  trapezoid: [{ adj: 25000 }, (w, h, a) => { const d = min(w, h) * a.adj / K; return P([d, 0], [w - d, 0], [w, h], [0, h]); }, [H.x('adj', 'ss', 2e5)], [.15, .15, .85, 1]],
  diamond: [{}, (w, h) => P([w / 2, 0], [w, h / 2], [w / 2, h], [0, h / 2]), , [.25, .25, .75, .75]],
  pentagon: [{}, poly(5), , [.18, .25, .82, 1]], heptagon: [{}, poly(7), , [.15, .15, .85, .85]],
  hexagon: [{ adj: 25000, vf: 115470 }, (w, h, a) => { const d = min(w, h) * a.adj / K; return P([d, 0], [w - d, 0], [w, h / 2], [w - d, h], [d, h], [0, h / 2]); }, [H.x()], [.12, .12, .88, .88]],
  octagon: [{ adj: 29289 }, (w, h, a) => { const d = min(w, h) * a.adj / K; return P([d, 0], [w - d, 0], [w, d], [w, h - d], [w - d, h], [d, h], [0, h - d], [0, d]); }, [H.x()], [.1, .1, .9, .9]],
  plus: [{ adj: 25000 }, (w, h, a) => { const d = min(w, h) * a.adj / K; return P([d, 0], [w - d, 0], [w - d, d], [w, d], [w, h - d], [w - d, h - d], [w - d, h], [d, h], [d, h - d], [0, h - d], [0, d], [d, d]); }, [H.x()]],
  teardrop: [{ adj: 100000 }, (w, h) => `M0 ${h / 2}A${w / 2} ${h / 2} 0 0 1 ${w / 2} 0H${w}V${h / 2}A${w / 2} ${h / 2} 0 0 1 0 ${h / 2}Z`, , [.15, .15, .85, .85]],
  pie: [{ adj1: 0, adj2: 16200000 }, (w, h, a) => { const s = a.adj1 / 6e4, e = a.adj2 / 6e4; return arc(w / 2, h / 2, w / 2, h / 2, s, e > s ? e : e + 360) + `L${w / 2} ${h / 2}Z`; }],
  chord: [{ adj1: 2700000, adj2: 16200000 }, (w, h, a) => { const s = a.adj1 / 6e4, e = a.adj2 / 6e4; return arc(w / 2, h / 2, w / 2, h / 2, s, e > s ? e : e + 360) + 'Z'; }],
  arc: [{ adj1: 16200000, adj2: 0 }, (w, h, a) => { const s = a.adj1 / 6e4, e = a.adj2 / 6e4; return open(arc(w / 2, h / 2, w / 2, h / 2, s, e > s ? e : e + 360)); }],
  donut: [{ adj: 25000 }, (w, h, a) => { const d = min(w, h) * a.adj / K; return ell(w / 2, h / 2, w / 2, h / 2) + arc(w / 2, h / 2, max(.1, w / 2 - d), max(.1, h / 2 - d), 360, 0) + 'Z'; }, [['adj', (w, h, a) => [min(w, h) * a.adj / K, h / 2], (x, y, w, h) => clamp(x / min(w, h) * K, 0, 5e4)]], [.15, .15, .85, .85]],
  blockArc: [{ adj1: 10800000, adj2: 0, adj3: 25000 }, (w, h, a) => { const d = min(w, h) * a.adj3 / K, s = a.adj1 / 6e4, e = a.adj2 / 6e4 > s ? a.adj2 / 6e4 : a.adj2 / 6e4 + 360, t = e * PI / 180; return arc(w / 2, h / 2, w / 2, h / 2, s, e) + `L${w / 2 + (w / 2 - d) * cos(t)} ${h / 2 + (h / 2 - d) * sin(t)}` + arc(w / 2, h / 2, w / 2 - d, h / 2 - d, e, s, false) + 'Z'; }],
  noSmoking: [{ adj: 18750 }, (w, h, a) => { const d = min(w, h) * a.adj / K, rx = w / 2 - d, ry = h / 2 - d, t = Math.asin(min(.95, d / 2 / min(rx, ry))) * 180 / PI; return ell(w / 2, h / 2, w / 2, h / 2) + arc(w / 2, h / 2, rx, ry, 225 - t, 45 + t) + 'Z' + arc(w / 2, h / 2, rx, ry, 45 - t, -135 + t) + 'Z'; }],
  heart: [{}, (w, h) => `M${w / 2} ${h / 4}C${w * .7} ${-h * .33} ${w * 1.47} ${h / 4} ${w / 2} ${h}C${-w * .47} ${h / 4} ${w * .3} ${-h * .33} ${w / 2} ${h / 4}Z`, , [.17, .25, .83, .66]],
  lightningBolt: [{}, (w, h) => P(...[[.392, 0], [.594, .281], [.512, .315], [.768, .573], [.675, .607], [1, 1], [.461, .68], [.563, .617], [.232, .438], [.352, .384], [0, .18]].map(([x, y]) => [x * w, y * h]))],
  sun: [{ adj: 25000 }, (w, h) => { let d = ell(w / 2, h / 2, w / 4, h / 4); for (let i = 0; i < 8; i++) { const t = i * PI / 4, p = (r, o) => [w / 2 + w * r * cos(t + o), h / 2 + h * r * sin(t + o)]; d += P(p(.5, 0), p(.31, .28), p(.31, -.28)); } return d; }],
  moon: [{ adj: 50000 }, (w, h, a) => `M${w} 0A${w} ${h / 2} 0 0 0 ${w} ${h}A${w * 1.05 - w * a.adj / K * .5} ${h * .56} 0 0 1 ${w} 0Z`, , [.15, .25, .5, .75]],
  cloud: [{}, cloud, , [.14, .17, .82, .8]],
  smileyFace: [{ adj: 4653 }, (w, h) => [{ d: ell(w / 2, h / 2, w / 2, h / 2) }, open(ell(w * .35, h * .37, w * .035, h * .045) + ell(w * .65, h * .37, w * .035, h * .045) + `M${w * .25} ${h * .68}Q${w / 2} ${h * .92} ${w * .75} ${h * .68}`)]],
  frame: [{ adj1: 12500 }, (w, h, a) => { const d = min(w, h) * a.adj1 / K; return rect(w, h) + P([d, d], [d, h - d], [w - d, h - d], [w - d, d]); }, [H.x('adj1')]],
  halfFrame: [{ adj1: 33333, adj2: 33333 }, (w, h, a) => { const s = min(w, h), y = s * a.adj1 / K, x = s * a.adj2 / K; return P([0, 0], [w, 0], [w - y * w / h, y], [x, y], [x, h - x * h / w], [0, h]); }],
  corner: [{ adj1: 50000, adj2: 50000 }, (w, h, a) => { const s = min(w, h), y = s * a.adj1 / K, x = s * a.adj2 / K; return P([0, 0], [x, 0], [x, h - y], [w, h - y], [w, h], [0, h]); }],
  diagStripe: [{ adj: 50000 }, (w, h, a) => P([0, h * a.adj / K], [w * a.adj / K, 0], [w, 0], [0, h])],
  cube: [{ adj: 25000 }, (w, h, a) => { const d = min(w, h) * a.adj / K; return [{ d: P([0, d], [w - d, d], [w - d, h], [0, h]) }, { d: P([0, d], [d, 0], [w, 0], [w - d, d]), light: .2 }, { d: P([w - d, d], [w, 0], [w, h - d], [w - d, h]), light: -.2 }]; }, [['adj', (w, h, a) => [0, min(w, h) * a.adj / K], (x, y, w, h) => clamp(y / min(w, h) * K, 0, K)]], [0, .25, .75, 1]],
  can: [{ adj: 25000 }, (w, h, a) => { const r = min(w, h) * a.adj / 2e5; return [{ d: `M0 ${r}A${w / 2} ${r} 0 0 0 ${w} ${r}V${h - r}A${w / 2} ${r} 0 0 1 0 ${h - r}Z` }, { d: ell(w / 2, r, w / 2, r), light: .2 }]; }, [['adj', (w, h, a) => [w / 2, min(w, h) * a.adj / K], (x, y, w, h) => clamp(y / min(w, h) * K, 0, 5e4)]], [0, .25, 1, .9]],
  bevel: [{ adj: 12500 }, (w, h, a) => { const d = min(w, h) * a.adj / K; return [{ d: P([d, d], [w - d, d], [w - d, h - d], [d, h - d]) }, { d: P([0, 0], [w, 0], [w - d, d], [d, d]), light: .2 }, { d: P([w, 0], [w, h], [w - d, h - d], [w - d, d]), light: -.2 }, { d: P([0, h], [w, h], [w - d, h - d], [d, h - d]), light: -.35 }, { d: P([0, 0], [d, d], [d, h - d], [0, h]), light: .35 }]; }, [H.x()]],
  plaque: [{ adj: 16667 }, (w, h, a) => { const r = min(w, h) * a.adj / K; return `M0 ${r}A${r} ${r} 0 0 0 ${r} 0H${w - r}A${r} ${r} 0 0 0 ${w} ${r}V${h - r}A${r} ${r} 0 0 0 ${w - r} ${h}H${r}A${r} ${r} 0 0 0 0 ${h - r}Z`; }, [H.x()]],
  foldedCorner: [{ adj: 16667 }, (w, h, a) => { const d = min(w, h) * a.adj / K; return [{ d: P([0, 0], [w, 0], [w, h - d], [w - d, h], [0, h]) }, { d: P([w - d, h], [w - d * .8, h - d * .8], [w, h - d]), light: -.2 }]; }],
  leftBracket: [{ adj: 8333 }, (w, h, a) => { const r = min(w, h) * a.adj / K; return open(`M${w} ${h}A${w} ${r} 0 0 1 0 ${h - r}V${r}A${w} ${r} 0 0 1 ${w} 0`); }],
  rightBracket: [{ adj: 8333 }, (w, h, a) => { const r = min(w, h) * a.adj / K; return open(`M0 0A${w} ${r} 0 0 1 ${w} ${r}V${h - r}A${w} ${r} 0 0 1 0 ${h}`); }],
  leftBrace: [{ adj1: 8333, adj2: 50000 }, (w, h, a) => brace(w, h, a, true)], rightBrace: [{ adj1: 8333, adj2: 50000 }, (w, h, a) => brace(w, h, a, false)],
  bracketPair: [{ adj: 16667 }, (w, h, a) => { const r = min(w, h) * a.adj / K; return open(`M${r} ${h}A${r} ${r} 0 0 1 0 ${h - r}V${r}A${r} ${r} 0 0 1 ${r} 0M${w - r} 0A${r} ${r} 0 0 1 ${w} ${r}V${h - r}A${r} ${r} 0 0 1 ${w - r} ${h}`); }],
  rightArrow: [{ adj1: 50000, adj2: 50000 }, right, arrowHandles(false), [0, .25, .85, .75]], leftArrow: [{ adj1: 50000, adj2: 50000 }, flipX(right), , [.15, .25, 1, .75]],
  upArrow: [{ adj1: 50000, adj2: 50000 }, up, arrowHandles(true), [.25, .15, .75, 1]], downArrow: [{ adj1: 50000, adj2: 50000 }, flipY(up), , [.25, 0, .75, .85]],
  leftRightArrow: [{ adj1: 50000, adj2: 50000 }, (w, h, a) => { const d = min(w / 2, min(w, h) * a.adj2 / K), t = h * a.adj1 / 2e5, m = h / 2; return P([0, m], [d, 0], [d, m - t], [w - d, m - t], [w - d, 0], [w, m], [w - d, h], [w - d, m + t], [d, m + t], [d, h]); }, arrowHandles(false), [.1, .25, .9, .75]],
  upDownArrow: [{ adj1: 50000, adj2: 50000 }, (w, h, a) => { const d = min(h / 2, min(w, h) * a.adj2 / K), t = w * a.adj1 / 2e5, m = w / 2; return P([m, 0], [w, d], [m + t, d], [m + t, h - d], [w, h - d], [m, h], [0, h - d], [m - t, h - d], [m - t, d], [0, d]); }, arrowHandles(true), [.25, .1, .75, .9]],
  quadArrow: [{ adj1: 22500, adj2: 22500, adj3: 22500 }, (w, h, a) => { const s = min(w, h), t = s * a.adj1 / 2e5, e = s * a.adj2 / K, d = s * a.adj3 / K, x = w / 2, y = h / 2; return P([x, 0], [x + e, d], [x + t, d], [x + t, y - t], [w - d, y - t], [w - d, y - e], [w, y], [w - d, y + e], [w - d, y + t], [x + t, y + t], [x + t, h - d], [x + e, h - d], [x, h], [x - e, h - d], [x - t, h - d], [x - t, y + t], [d, y + t], [d, y + e], [0, y], [d, y - e], [d, y - t], [x - t, y - t], [x - t, d], [x - e, d]); }],
  notchedRightArrow: [{ adj1: 50000, adj2: 50000 }, (w, h, a) => { const d = min(w, h) * a.adj2 / K, t = h * a.adj1 / 2e5, m = h / 2; return P([0, m - t], [w - d, m - t], [w - d, 0], [w, m], [w - d, h], [w - d, m + t], [0, m + t], [t * d / (h / 2), m]); }, arrowHandles(false), [.12, .25, .85, .75]],
  stripedRightArrow: [{ adj1: 50000, adj2: 50000 }, (w, h, a) => { const d = min(w, h) * a.adj2 / K, t = h * a.adj1 / 2e5, m = h / 2, s = min(w, h) / 32; return P([0, m - t], [s, m - t], [s, m + t], [0, m + t]) + P([s * 2, m - t], [s * 4, m - t], [s * 4, m + t], [s * 2, m + t]) + P([s * 5, m - t], [w - d, m - t], [w - d, 0], [w, m], [w - d, h], [w - d, m + t], [s * 5, m + t]); }, arrowHandles(false), [.2, .25, .85, .75]],
  bentUpArrow: [{ adj1: 25000, adj2: 25000, adj3: 25000 }, (w, h, a) => { const s = min(w, h), t = s * a.adj1 / K, e = s * a.adj2 / K, d = s * a.adj3 / K, x = w - e; return P([0, h - t], [x - t / 2, h - t], [x - t / 2, d], [w - 2 * e, d], [x, 0], [w, d], [x + t / 2, d], [x + t / 2, h], [0, h]); }],
  bentArrow: [{ adj1: 25000, adj2: 25000, adj3: 25000, adj4: 43750 }, (w, h, a) => { const s = min(w, h), t = s * a.adj1 / K, e = s * a.adj2 / K, d = s * a.adj3 / K, r = s * a.adj4 / K, q = max(0, r - t); return `M0 ${h}V${e - t / 2 + r}A${r} ${r} 0 0 1 ${r} ${e - t / 2}H${w - d}V0L${w} ${e}L${w - d} ${e * 2}V${e + t / 2}H${r}A${q} ${q} 0 0 0 ${t} ${e + t / 2 + q}V${h}Z`; }],
  uturnArrow: [{ adj1: 25000, adj2: 25000, adj3: 25000, adj4: 43750, adj5: 75000 }, (w, h, a) => { const s = min(w, h), t = s * a.adj1 / K, e = s * a.adj2 / K, d = s * a.adj3 / K, r = s * a.adj4 / K, y = h * a.adj5 / K, q = max(0, r - t), x = w - e; return `M0 ${h}V${r}A${r} ${r} 0 0 1 ${r} 0H${x + t / 2 - r}A${r} ${r} 0 0 1 ${x + t / 2} ${r}V${y - d}H${w}L${x} ${y}L${x - e} ${y - d}H${x - t / 2}V${t + q}A${q} ${q} 0 0 0 ${x - t / 2 - q} ${t}H${t + q}A${q} ${q} 0 0 0 ${t} ${t + q}V${h}Z`; }],
  homePlate: [{ adj: 50000 }, (w, h, a) => { const d = min(w, h) * a.adj / K; return P([0, 0], [w - d, 0], [w, h / 2], [w - d, h], [0, h]); }, [['adj', (w, h, a) => [w - min(w, h) * a.adj / K, 0], (x, y, w, h) => clamp((w - x) / min(w, h) * K, 0, w / min(w, h) * K)]], [0, 0, .88, 1]],
  chevron: [{ adj: 50000 }, (w, h, a) => { const d = min(w, h) * a.adj / K; return P([0, 0], [w - d, 0], [w, h / 2], [w - d, h], [0, h], [d, h / 2]); }, [['adj', (w, h, a) => [w - min(w, h) * a.adj / K, 0], (x, y, w, h) => clamp((w - x) / min(w, h) * K, 0, w / min(w, h) * K)]], [.2, 0, .8, 1]],
  star4: star(4), star5: star(5), star6: star(6), star7: star(7), star8: star(8), star10: star(10), star12: star(12), star16: star(16), star24: star(24), star32: star(32), irregularSeal1: [{}, star(10)[1], , [.25, .25, .75, .75]], irregularSeal2: [{}, star(12)[1], , [.25, .25, .75, .75]],
  wave: [{ adj1: 12500, adj2: 0 }, (w, h, a) => { const d = h * a.adj1 / K; return `M0 ${d}C${w / 3} ${-d * 2.3} ${w * 2 / 3} ${d * 4.3} ${w} ${d}V${h - d}C${w * 2 / 3} ${h + d * 2.3} ${w / 3} ${h - d * 4.3} 0 ${h - d}Z`; }, , [0, .2, 1, .8]],
  flowChartProcess: [{}, rect], flowChartAlternateProcess: [{}, (w, h) => round(w, h, min(w, h) / 6)], flowChartDecision: [{}, (w, h) => P([w / 2, 0], [w, h / 2], [w / 2, h], [0, h / 2]), , [.25, .25, .75, .75]],
  flowChartInputOutput: [{}, (w, h) => P([w / 5, 0], [w, 0], [w * .8, h], [0, h]), , [.2, 0, .8, 1]],
  flowChartPredefinedProcess: [{}, (w, h) => [{ d: rect(w, h) }, open(`M${w / 8} 0V${h}M${w * 7 / 8} 0V${h}`)], , [.125, 0, .875, 1]], flowChartInternalStorage: [{}, (w, h) => [{ d: rect(w, h) }, open(`M${w / 8} 0V${h}M0 ${h / 8}H${w}`)], , [.125, .125, 1, 1]],
  flowChartDocument: [{}, (w, h) => `M0 0H${w}V${h * .8}C${w / 2} ${h * .8} ${w / 2} ${h * 1.13} 0 ${h * .93}Z`, , [0, 0, 1, .8]],
  flowChartMultidocument: [{}, (w, h) => [{ d: `M${w * .14} ${h * .08}V0H${w}V${h * .7}L${w * .93} ${h * .7}V${h * .08}Z` }, { d: `M${w * .07} ${h * .16}V${h * .08}H${w * .93}V${h * .78}L${w * .86} ${h * .78}V${h * .16}Z` }, { d: `M0 ${h * .16}H${w * .86}V${h * .85}C${w * .43} ${h * .85} ${w * .43} ${h * 1.1} 0 ${h * .95}Z` }], , [0, .16, .86, .82]],
  flowChartTerminator: [{}, (w, h) => round(w, h, min(w, h) / 2), , [.05, .1, .95, .9]], flowChartPreparation: [{}, (w, h) => P([w / 5, 0], [w * .8, 0], [w, h / 2], [w * .8, h], [w / 5, h], [0, h / 2]), , [.2, 0, .8, 1]],
  flowChartManualInput: [{}, (w, h) => P([0, h / 5], [w, 0], [w, h], [0, h]), , [0, .2, 1, 1]], flowChartManualOperation: [{}, (w, h) => P([0, 0], [w, 0], [w * .8, h], [w / 5, h]), , [.2, 0, .8, 1]],
  flowChartConnector: [{}, (w, h) => ell(w / 2, h / 2, w / 2, h / 2), , [.146, .146, .854, .854]], flowChartOffpageConnector: [{}, (w, h) => P([0, 0], [w, 0], [w, h * .8], [w / 2, h], [0, h * .8]), , [0, 0, 1, .8]],
  flowChartPunchedCard: [{}, (w, h) => P([0, h / 5], [w / 5, 0], [w, 0], [w, h], [0, h])], flowChartPunchedTape: [{}, (w, h) => S.wave[1](w, h, { adj1: 10000 }), , [0, .2, 1, .8]],
  flowChartSummingJunction: [{}, (w, h) => [{ d: ell(w / 2, h / 2, w / 2, h / 2) }, open(`M${w * .146} ${h * .146}L${w * .854} ${h * .854}M${w * .854} ${h * .146}L${w * .146} ${h * .854}`)]], flowChartOr: [{}, (w, h) => [{ d: ell(w / 2, h / 2, w / 2, h / 2) }, open(`M${w / 2} 0V${h}M0 ${h / 2}H${w}`)]],
  flowChartCollate: [{}, (w, h) => P([0, 0], [w, 0], [0, h], [w, h])], flowChartSort: [{}, (w, h) => [{ d: P([w / 2, 0], [w, h / 2], [w / 2, h], [0, h / 2]) }, open(`M0 ${h / 2}H${w}`)]],
  flowChartExtract: [{}, (w, h) => P([w / 2, 0], [w, h], [0, h]), , [.25, .5, .75, 1]], flowChartMerge: [{}, (w, h) => P([0, 0], [w, 0], [w / 2, h]), , [.25, 0, .75, .5]],
  flowChartDelay: [{}, (w, h) => `M0 0H${w / 2}A${w / 2} ${h / 2} 0 0 1 ${w / 2} ${h}H0Z`], flowChartMagneticDisk: [{}, (w, h) => { const r = h / 6; return [{ d: `M0 ${r}A${w / 2} ${r} 0 0 1 ${w} ${r}V${h - r}A${w / 2} ${r} 0 0 1 0 ${h - r}Z` }, open(`M${w} ${r}A${w / 2} ${r} 0 0 1 0 ${r}`)]; }, , [0, .33, 1, .83]],
  flowChartDisplay: [{}, (w, h) => `M0 ${h / 2}L${w / 6} 0H${w * .83}A${w / 6} ${h / 2} 0 0 1 ${w * .83} ${h}H${w / 6}Z`, , [.17, 0, .83, 1]],
  wedgeRectCallout: [{ adj1: -20833, adj2: 62500 }, wedge(false), callout], wedgeRoundRectCallout: [{ adj1: -20833, adj2: 62500, adj3: 16667 }, wedge(true), callout],
  wedgeEllipseCallout: [{ adj1: -20833, adj2: 62500 }, (w, h, a) => { const t = Math.atan2(a.adj2, a.adj1) * 180 / PI; return arc(w / 2, h / 2, w / 2, h / 2, t + 11, t + 349) + `L${w / 2 + w * a.adj1 / K} ${h / 2 + h * a.adj2 / K}Z`; }, callout, [.146, .146, .854, .854]],
  cloudCallout: [{ adj1: -20833, adj2: 62500 }, (w, h, a) => { const x = w * a.adj1 / K, y = h * a.adj2 / K, s = min(w, h); return cloud(w, h) + ell(w / 2 + x, h / 2 + y, s * .028, s * .028) + ell(w / 2 + x * .88, h / 2 + y * .88, s * .055, s * .055); }, callout, [.14, .17, .82, .8]],
  borderCallout1: [{ adj1: 18750, adj2: -8333, adj3: 112500, adj4: -38333 }, (w, h, a) => [{ d: rect(w, h) }, open(`M${w * a.adj2 / K} ${h * a.adj1 / K}L${w * a.adj4 / K} ${h * a.adj3 / K}`)], [['adj4', (w, h, a) => [w * a.adj4 / K, h * a.adj3 / K], (x, y, w) => x / w * K, 'adj3', (x, y, w, h) => y / h * K]]],
  mathPlus: [{ adj1: 23520 }, (w, h, a) => { const s = min(w, h), t = s * a.adj1 / 2e5, x = w / 2, y = h / 2, l = w * .3675, m = h * .3675; return P([x - t, y - m], [x + t, y - m], [x + t, y - t], [x + l, y - t], [x + l, y + t], [x + t, y + t], [x + t, y + m], [x - t, y + m], [x - t, y + t], [x - l, y + t], [x - l, y - t], [x - t, y - t]); }],
  mathMinus: [{ adj1: 23520 }, (w, h, a) => { const t = h * a.adj1 / 2e5; return P([w * .1325, h / 2 - t], [w * .8675, h / 2 - t], [w * .8675, h / 2 + t], [w * .1325, h / 2 + t]); }],
  mathMultiply: [{ adj1: 23520 }, (w, h, a) => { const t = min(w, h) * a.adj1 / K * .354, x = w / 2, y = h / 2, m = min(w, h) * .3; return P([x - m - t, y - m + t], [x - m + t, y - m - t], [x, y - t * 2], [x + m - t, y - m - t], [x + m + t, y - m + t], [x + t * 2, y], [x + m + t, y + m - t], [x + m - t, y + m + t], [x, y + t * 2], [x - m + t, y + m + t], [x - m - t, y + m - t], [x - t * 2, y]); }],
  mathEqual: [{ adj1: 23520, adj2: 11760 }, (w, h, a) => { const t = h * a.adj1 / K, g = h * a.adj2 / 2e5, l = w * .1325, r = w * .8675; return P([l, h / 2 - g - t], [r, h / 2 - g - t], [r, h / 2 - g], [l, h / 2 - g]) + P([l, h / 2 + g], [r, h / 2 + g], [r, h / 2 + g + t], [l, h / 2 + g + t]); }],
  line: [{}, (w, h) => open(`M0 0L${w} ${h}`)], straightConnector1: [{}, (w, h) => open(`M0 0L${w} ${h}`)], bentConnector2: [{}, (w, h) => open(`M0 0H${w}V${h}`)],
  bentConnector3: [{ adj1: 50000 }, (w, h, a) => open(`M0 0H${w * a.adj1 / K}V${h}H${w}`), [['adj1', (w, h, a) => [w * a.adj1 / K, h / 2], (x, y, w) => x / (w || 1) * K]]],
  curvedConnector3: [{ adj1: 50000 }, (w, h, a) => { const x = w * a.adj1 / K; return open(`M0 0C${x / 2} 0 ${x} ${h / 4} ${x} ${h / 2}C${x} ${h * .75} ${(x + w) / 2} ${h} ${w} ${h}`); }, [['adj1', (w, h, a) => [w * a.adj1 / K, h / 2], (x, y, w) => x / (w || 1) * K]]],
  curvedConnector2: [{}, (w, h) => open(`M0 0C${w / 2} 0 ${w} ${h / 2} ${w} ${h}`)],
};
const LABEL = { rect: 'Rectangle', roundRect: 'Rounded rectangle', snip1Rect: 'Rectangle, one corner cut', snip2DiagRect: 'Rectangle, two corners cut', round1Rect: 'Rectangle, one corner rounded', round2SameRect: 'Rectangle, top corners rounded', round2DiagRect: 'Rectangle, diagonal corners rounded', ellipse: 'Ellipse', triangle: 'Triangle', rtTriangle: 'Right triangle', plus: 'Cross', noSmoking: 'Not allowed', can: 'Cylinder', homePlate: 'Pentagon arrow', bentUpArrow: 'Bent up arrow', uturnArrow: 'U-turn arrow', wedgeRectCallout: 'Speech bubble, rectangle', wedgeRoundRectCallout: 'Speech bubble, rounded', wedgeEllipseCallout: 'Speech bubble, oval', cloudCallout: 'Thought bubble', borderCallout1: 'Line callout', line: 'Line', bentConnector3: 'Elbow connector', curvedConnector3: 'Curved connector' };
const GROUPS = {
  Rectangles: ['rect', 'roundRect', 'snip1Rect', 'snip2DiagRect', 'round1Rect', 'round2SameRect', 'round2DiagRect'],
  'Basic shapes': ['ellipse', 'triangle', 'rtTriangle', 'parallelogram', 'trapezoid', 'diamond', 'pentagon', 'hexagon', 'heptagon', 'octagon', 'pie', 'chord', 'teardrop', 'frame', 'halfFrame', 'corner', 'diagStripe', 'plus', 'plaque', 'can', 'cube', 'bevel', 'donut', 'noSmoking', 'blockArc', 'foldedCorner', 'smileyFace', 'heart', 'lightningBolt', 'sun', 'moon', 'cloud', 'arc', 'bracketPair', 'leftBracket', 'rightBracket', 'leftBrace', 'rightBrace'],
  'Block arrows': ['rightArrow', 'leftArrow', 'upArrow', 'downArrow', 'leftRightArrow', 'upDownArrow', 'quadArrow', 'bentArrow', 'uturnArrow', 'bentUpArrow', 'stripedRightArrow', 'notchedRightArrow', 'homePlate', 'chevron'],
  'Equation shapes': ['mathPlus', 'mathMinus', 'mathMultiply', 'mathEqual'],
  Flowchart: Object.keys(S).filter(k => k.startsWith('flowChart')),
  'Stars and banners': ['star4', 'star5', 'star6', 'star7', 'star8', 'star10', 'star12', 'star16', 'star24', 'star32', 'wave'],
  Callouts: ['wedgeRectCallout', 'wedgeRoundRectCallout', 'wedgeEllipseCallout', 'cloudCallout', 'borderCallout1'],
};
const name = k => LABEL[k] || k.replace(/^flowChart/, 'Flowchart ').replace(/^math/, '').replace(/([a-z])([A-Z0-9])/g, '$1 $2').toLowerCase().replace(/^\w/, c => c.toUpperCase());
/** Paths of a shape at a size, in the units of w and h. */
const paths = (geom, w, h) => {
  if (geom?.name === 'custom') return geom.paths?.length ? geom.paths.map(p => ({ d: p.d, fill: !p.nofill, line: !p.nostroke, scale: [w / (p.w || 1), h / (p.h || 1)] })) : [{ d: rect(w, h) }];
  const s = S[geom?.name] || S.rect, r = s[1](w, h, { ...s[0], ...geom?.adj });
  return typeof r === 'string' ? [{ d: r }] : Array.isArray(r) ? r : [r];
};
const textBox = (geom, w, h) => { const t = S[geom?.name]?.[3]; return typeof t === 'function' ? t(w || 1, h || 1, { ...S[geom.name][0], ...geom.adj }) : t || [0, 0, 1, 1]; };
window.Shapes = { S, GROUPS, name, paths, textBox, known: k => k in S, defaults: k => S[k]?.[0] || {}, handles: k => S[k]?.[2] || [], isLine: k => /^(line|.*Connector\d)$/.test(k) && !k.startsWith('flow') };
})();
