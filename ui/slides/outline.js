// Outlines as points: merging shapes and editing their points.
(() => {
const { h, menu, toast } = Kit, R = Render, C = App.commands, { px, EMU } = R, { clone } = App;
const mid = (a, b, t = .5) => [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t], dist = (a, b) => Math.hypot(a[0] - b[0], a[1] - b[1]);

// ---- Paths: each contour is { closed, segs }, a segment is [a, b] for a line or [a, c, d, b] for a curve ----
/** An arc of an ellipse as curves. */
function arc(p, rx, ry, turn, large, sweep, q) {
  rx = Math.abs(rx); ry = Math.abs(ry); if (!rx || !ry || dist(p, q) < 1e-9) return [[p, q]];
  const f = turn * Math.PI / 180, c = Math.cos(f), s = Math.sin(f), dx = (p[0] - q[0]) / 2, dy = (p[1] - q[1]) / 2, x = c * dx + s * dy, y = c * dy - s * dx, k = x * x / rx / rx + y * y / ry / ry; if (k > 1) { rx *= Math.sqrt(k); ry *= Math.sqrt(k); }
  const m = (large === sweep ? -1 : 1) * Math.sqrt(Math.max(0, rx * rx * ry * ry - rx * rx * y * y - ry * ry * x * x) / (rx * rx * y * y + ry * ry * x * x)), u = m * rx * y / ry, v = -m * ry * x / rx, cx = c * u - s * v + (p[0] + q[0]) / 2, cy = s * u + c * v + (p[1] + q[1]) / 2;
  const a0 = Math.atan2((y - v) / ry, (x - u) / rx); let d = Math.atan2((-y - v) / ry, (-x - u) / rx) - a0; if (sweep && d < 0) d += 2 * Math.PI; if (!sweep && d > 0) d -= 2 * Math.PI;
  const n = Math.ceil(Math.abs(d) / (Math.PI / 2) - 1e-6) || 1, w = d / n, g = 4 / 3 * Math.tan(w / 4), on = (a, t) => { const X = rx * (Math.cos(a) - t * Math.sin(a)), Y = ry * (Math.sin(a) + t * Math.cos(a)); return [cx + c * X - s * Y, cy + s * X + c * Y]; };
  const out = Array.from({ length: n }, (_, i) => { const a = a0 + i * w; return [on(a, 0), on(a, g), on(a + w, -g), on(a + w, 0)]; }); out[0][0] = p; out.at(-1)[3] = q; return out;
}
function parse(d) {
  const out = []; let now, at = [0, 0], first = [0, 0];
  for (const [, k, rest] of d.matchAll(/([a-z])([^a-z]*)/gi)) {
    const n = (rest.match(/-?\d*\.?\d+(?:e[-+]?\d+)?/gi) || []).map(Number), K = k.toUpperCase(), rel = k !== K, step = { M: 2, L: 2, H: 1, V: 1, C: 6, Q: 4, A: 7, Z: 0 }[K]; if (step === undefined) continue;
    if (K === 'Z') { if (now) { if (dist(at, first) > 1e-6) now.segs.push([at, first]); now.closed = true; } now = null; at = first; continue; }
    for (let i = 0; i + step <= n.length; i += step) {
      const v = n.slice(i, i + step), pt = j => rel ? [v[j] + at[0], v[j + 1] + at[1]] : [v[j], v[j + 1]];
      if (K === 'M' && !i) { at = first = pt(0); now = null; continue; }
      if (!now) out.push(now = { closed: false, segs: [] });
      const to = K === 'H' ? [v[0] + (rel ? at[0] : 0), at[1]] : K === 'V' ? [at[0], v[0] + (rel ? at[1] : 0)] : pt(step - 2);
      if (K === 'C') now.segs.push([at, pt(0), pt(2), to]); else if (K === 'Q') { const q = pt(0); now.segs.push([at, mid(at, q, 2 / 3), mid(to, q, 2 / 3), to]); } else if (K === 'A') now.segs.push(...arc(at, v[0], v[1], v[2], !!v[3], !!v[4], to)); else if (dist(at, to) > 1e-9) now.segs.push([at, to]);
      at = to;
    }
  }
  return out.filter(c => c.segs.length);
}
const num = v => String(Math.round(v)), write = list => list.map(c => 'M' + c.segs[0][0].map(num).join(' ') + c.segs.map(s => (s.length === 2 ? 'L' : 'C') + s.slice(1).flat().map(num).join(' ')).join('') + (c.closed ? 'Z' : '')).join('');
const at = (s, t) => { if (s.length === 2) return mid(s[0], s[1], t); const a = mid(s[0], s[1], t), b = mid(s[1], s[2], t), c = mid(s[2], s[3], t); return mid(mid(a, b, t), mid(b, c, t), t); };
/** The two parts of a segment. */
const cut = (s, t) => { if (s.length === 2) { const m = mid(s[0], s[1], t); return [[s[0], m], [m, s[1]]]; } const a = mid(s[0], s[1], t), b = mid(s[1], s[2], t), c = mid(s[2], s[3], t), d = mid(a, b, t), e = mid(b, c, t), m = mid(d, e, t); return [[s[0], a, d, m], [m, e, c, s[3]]]; };
const span = (s, a, b) => { if (a > b) return span([...s].reverse(), 1 - a, 1 - b); const q = b < 1 ? cut(s, b)[0] : s; return a > 0 ? cut(q, a / b)[1] : q; };
const box = list => { let x0 = 1e18, y0 = 1e18, x1 = -1e18, y1 = -1e18; for (const c of list) for (const s of c.segs) for (let i = 0, n = s.length === 2 ? 1 : 48; i <= n; i++) { const p = at(s, i / n); x0 = Math.min(x0, p[0]); y0 = Math.min(y0, p[1]); x1 = Math.max(x1, p[0]); y1 = Math.max(y1, p[1]); } return [x0, y0, x1, y1]; };
/** The paths of an object in EMU, inside a box of its size. */
function outlines(el, xf) {
  const geom = R.pick(R.chain(el, App.ctx()), 'geom');
  return Shapes.paths(geom, px(xf.w), px(xf.h)).map(p => { const k = p.scale || [1, 1]; return { nofill: p.fill === false, nostroke: p.line === false, list: parse(p.d).map(c => ({ ...c, segs: c.segs.map(s => s.map(([x, y]) => [x * k[0] * EMU, y * k[1] * EMU])) })) }; });
}
/** From the object's own box to the slide. */
const toSlide = xf => { const a = (xf.rot || 0) / 6e4 * Math.PI / 180, c = Math.cos(a), s = Math.sin(a), cx = xf.x + xf.w / 2, cy = xf.y + xf.h / 2; return ([x, y]) => { const u = (x - xf.w / 2) * (xf.fh ? -1 : 1), v = (y - xf.h / 2) * (xf.fv ? -1 : 1); return [cx + u * c - v * s, cy + u * s + v * c]; }; };
const fromSlide = xf => { const a = (xf.rot || 0) / 6e4 * Math.PI / 180, c = Math.cos(a), s = Math.sin(a), cx = xf.x + xf.w / 2, cy = xf.y + xf.h / 2; return ([x, y]) => { const u = x - cx, v = y - cy; return [(u * c + v * s) * (xf.fh ? -1 : 1) + xf.w / 2, (v * c - u * s) * (xf.fv ? -1 : 1) + xf.h / 2]; }; };

// ---- Merging ----
/**
 * Cuts the outlines of all shapes where they cross and keeps the pieces that part inside from outside.
 * shapes: for each shape its paths, each a list of contours. keep: from [inside shape 1, inside shape 2, …] to whether that place stays.
 */
function pieces(shapes) {
  const curves = [], flat = []; shapes.forEach((paths, k) => paths.forEach((list, r) => list.forEach(c => { const segs = c.closed || dist(c.segs[0][0], c.segs.at(-1).at(-1)) < 1 ? c.segs : [...c.segs, [c.segs.at(-1).at(-1), c.segs[0][0]]];
    for (const s of segs) { const i = curves.push(s) - 1, n = s.length === 2 ? 1 : 40; for (let j = 0; j < n; j++) { const a = at(s, j / n), b = at(s, (j + 1) / n); if (dist(a, b) > .01) flat.push({ a, b, i, t0: j / n, t1: (j + 1) / n, k, r, cuts: [0, 1] }); } } })));
  for (const f of flat) f.box = [Math.min(f.a[0], f.b[0]) - 20, Math.min(f.a[1], f.b[1]) - 20, Math.max(f.a[0], f.b[0]) + 20, Math.max(f.a[1], f.b[1]) + 20];
  const near = 16, onto = (p, f) => { const dx = f.b[0] - f.a[0], dy = f.b[1] - f.a[1], t = ((p[0] - f.a[0]) * dx + (p[1] - f.a[1]) * dy) / (dx * dx + dy * dy); return t > 0 && t < 1 && dist(p, mid(f.a, f.b, t)) < near ? t : null; };
  for (let m = 0; m < flat.length; m++) for (let n = m + 1; n < flat.length; n++) {
    const p = flat[m], q = flat[n]; if (p.box[2] < q.box[0] || q.box[2] < p.box[0] || p.box[3] < q.box[1] || q.box[3] < p.box[1]) continue;
    for (const [e, f] of [[p.a, q], [p.b, q], [q.a, p], [q.b, p]]) { const t = onto(e, f); if (t !== null) f.cuts.push(t); }
    const ux = p.b[0] - p.a[0], uy = p.b[1] - p.a[1], vx = q.b[0] - q.a[0], vy = q.b[1] - q.a[1], d = ux * vy - uy * vx; if (Math.abs(d) < 1e-9 * Math.hypot(ux, uy) * Math.hypot(vx, vy)) continue;
    const wx = q.a[0] - p.a[0], wy = q.a[1] - p.a[1], t = (wx * vy - wy * vx) / d, u = (wx * uy - wy * ux) / d; if (t > 0 && t < 1 && u >= 0 && u <= 1) p.cuts.push(t); if (u > 0 && u < 1 && t >= 0 && t <= 1) q.cuts.push(u);
  }
  // Ends that lie close together become one point.
  const grid = new Map(), snap = p => { const x = Math.round(p[0] / 32), y = Math.round(p[1] / 32); for (let i = -1; i <= 1; i++) for (let j = -1; j <= 1; j++) for (const q of grid.get(`${x + i},${y + j}`) || []) if (dist(p, q.p) < 24) return q; const q = { p, n: grid.size + Math.random() }; const key = `${x},${y}`; grid.set(key, [...(grid.get(key) || []), q]); q.id = snap.n = (snap.n || 0) + 1; return q; };
  const edges = new Map(); for (const f of flat) { const c = [...new Set(f.cuts)].sort((a, b) => a - b); let last = snap(f.a), t = 0; for (const u of c.slice(1)) { const q = snap(mid(f.a, f.b, u)); if (q === last) continue; const key = last.id < q.id ? `${last.id},${q.id}` : `${q.id},${last.id}`; if (!edges.has(key)) edges.set(key, { a: last, b: q, i: f.i, t0: f.t0 + (f.t1 - f.t0) * t, t1: f.t0 + (f.t1 - f.t0) * u }); last = q; t = u; } }
  const inside = p => shapes.map((paths, k) => { const odd = new Set(); for (const f of flat) if (f.k === k && (f.a[1] > p[1]) !== (f.b[1] > p[1]) && p[0] < f.a[0] + (p[1] - f.a[1]) / (f.b[1] - f.a[1]) * (f.b[0] - f.a[0])) odd.has(f.r) ? odd.delete(f.r) : odd.add(f.r); return odd.size > 0; });
  for (const e of edges.values()) { const m = mid(e.a.p, e.b.p), l = dist(e.a.p, e.b.p), k = 6 / l, x = (e.b.p[0] - e.a.p[0]) * k, y = (e.b.p[1] - e.a.p[1]) * k; e.left = inside([m[0] - y, m[1] + x]); e.right = inside([m[0] + y, m[1] - x]); }
  return { edges: [...edges.values()], curves };
}
function loops({ edges, curves }, keep) {
  const out = new Map(), open = new Set(); for (const e of edges) { const l = keep(e.left), r = keep(e.right); if (l === r) continue; const d = l ? { a: e.a, b: e.b, i: e.i, t0: e.t0, t1: e.t1 } : { a: e.b, b: e.a, i: e.i, t0: e.t1, t1: e.t0 }; d.dir = Math.atan2(d.b.p[1] - d.a.p[1], d.b.p[0] - d.a.p[0]); out.set(d.a, [...(out.get(d.a) || []), d]); open.add(d); }
  const res = [], T = 2 * Math.PI;
  for (const s of open) {
    const l = []; let e = s; while (e && open.has(e)) { open.delete(e); l.push(e); const back = e.dir + Math.PI; e = (out.get(e.b) || []).filter(q => open.has(q)).sort((p, q) => ((back - p.dir) % T + T + T - 1e-9) % T - ((back - q.dir) % T + T + T - 1e-9) % T)[0]; }
    if (l.length < 2 || l[0].a !== l.at(-1).b) continue;
    // Pieces of one curve that follow each other become that curve again.
    const goes = (p, q) => p.i === q.i && Math.abs(p.t1 - q.t0) < 1e-6 && (p.t1 > p.t0) === (q.t1 > q.t0), turn = l.findIndex((e, i) => !goes(l.at(i - 1), e)), r = turn > 0 ? [...l.slice(turn), ...l.slice(0, turn)] : l, runs = [];
    for (const e of r) { const q = runs.at(-1); if (q && goes(q, e)) { q.b = e.b; q.t1 = e.t1; } else runs.push({ ...e }); }
    let segs = runs.map(e => { const c = curves[e.i]; if (c.length === 2) return [e.a.p, e.b.p]; const q = span(c, e.t0, e.t1).map(p => [...p]); q[0] = e.a.p; q[3] = e.b.p; return q; });
    const straight = (p, q) => p.length === 2 && q.length === 2 && Math.abs((p[1][0] - p[0][0]) * (q[1][1] - q[0][1]) - (p[1][1] - p[0][1]) * (q[1][0] - q[0][0])) < 40 * Math.max(dist(...p), dist(...q)) && (p[1][0] - p[0][0]) * (q[1][0] - q[0][0]) + (p[1][1] - p[0][1]) * (q[1][1] - q[0][1]) > 0;
    segs = segs.reduce((v, s) => { const p = v.at(-1); if (p && straight(p, s)) p[1] = s[1]; else v.push(s); return v; }, []); if (segs.length > 2 && straight(segs.at(-1), segs[0])) segs[0][0] = segs.pop()[0];
    const pts = segs.flatMap(s => Array.from({ length: 12 }, (_, i) => at(s, i / 12))), area = pts.reduce((a, p, i) => { const q = pts[(i + 1) % pts.length]; return a + p[0] * q[1] - q[0] * p[1]; }, 0) / 2;
    if (Math.abs(area) > 4e6) res.push({ closed: true, segs, area, pts });
  }
  return res;
}
const holds = (c, p) => { let on = false; c.pts.forEach((a, i) => { const b = c.pts[(i + 1) % c.pts.length]; if ((a[1] > p[1]) !== (b[1] > p[1]) && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0])) on = !on; }); return on; };
const RULES = { union: i => i.some(Boolean), combine: i => i.filter(Boolean).length % 2 === 1, intersect: i => i.every(Boolean), subtract: i => i[0] && !i.slice(1).some(Boolean) };
/** The shapes a merge gives, each a list of contours in slide units. */
function merged(shapes, kind) {
  const p = pieces(shapes); if (kind !== 'fragment') { const l = loops(p, RULES[kind]); return l.length ? [l] : []; }
  const kinds = new Set(p.edges.flatMap(e => [e.left, e.right]).filter(i => i.some(Boolean)).map(String)), out = [];
  for (const k of kinds) { const l = loops(p, i => String(i) === k), outer = l.filter(c => c.area > 0).map(c => [c]); for (const c of l) if (c.area < 0) { const o = outer.filter(o => holds(o[0], c.pts[0])).sort((a, b) => a[0].area - b[0].area)[0]; o?.push(c); } out.push(...outer); }
  return out;
}
const fits = e => e.kind === 'sp' && !Stage.isLine(e); App.canMerge = () => App.selected().length > 1 && App.selected().every(fits);
const placed = list => { const [x0, y0, x1, y1] = box(list), xf = { x: Math.round(x0), y: Math.round(y0), w: Math.max(1, Math.round(x1 - x0)), h: Math.max(1, Math.round(y1 - y0)) }; return { xf, geom: { name: 'custom', paths: [{ w: xf.w, h: xf.h, d: write(list.map(c => ({ ...c, segs: c.segs.map(s => s.map(([x, y]) => [x - x0, y - y0])) }))) }] } }; };
C.mergeShapes = kind => {
  if (!App.canMerge()) return toast('Select two or more shapes to merge'); TextEdit.stop(true); const ctx = App.ctx(), list = Stage.targets();
  const got = merged(list.map(t => { const to = toSlide(t.xf); return outlines(t.el, t.xf).filter(p => !p.nofill).map(p => p.list.map(c => ({ ...c, segs: c.segs.map(s => s.map(to)) }))); }), kind);
  if (!got.length) return toast(kind === 'intersect' ? 'These shapes have no part in common' : 'Nothing would be left of these shapes');
  App.edit(p => {
    const f = App.find(p, list[0].el.id), ch = R.chain(f.el, ctx), home = f.parents.at(-1)?.kids || p.els; let at = home.indexOf(f.el), id = App.newId(p); const made = got.map((l, i) => {
      const e = i ? clone(f.el) : f.el, q = placed(l); for (const k of ['fill', 'line']) if (e[k] === undefined && R.pick(ch, k)) e[k] = clone(R.pick(ch, k)); delete e.ph; delete e.tb; if (i) { e.id = id++; delete e.raw; delete e.text; e.name = `${f.el.name} ${i + 1}`; } e.geom = q.geom; App.setAbs(e, f.parents, q.xf); return e; });
    home.splice(at, 1, ...made); for (const t of list.slice(1)) TextEdit.drop(p.els, t.el.id);
    const gone = new Set(list.slice(1).map(t => t.el.id)); if (p.anims) p.anims = p.anims.filter(a => !gone.has(a.el)); for (const [e] of App.walk(p.els)) for (const k of ['st', 'en']) if (gone.has(e[k]?.[0])) delete e[k];
    App.reconnect(p, new Set([made[0].id])); App.sel = new Set(made.map(e => e.id));
  });
};

// ---- Editing points ----
const target = () => { const t = Stage.targets()[0]; return App.points && t?.el.id === App.points.id && App.sel.size === 1 ? t : null; };
/** Every point of the outline: which contour and segment it starts, its place and its two handles. */
function nodes(paths) {
  const out = []; paths.forEach((p, a) => p.list.forEach((c, b) => { const n = c.segs.length, last = c.closed ? n : n + 1; for (let i = 0; i < last; i++) { const s = c.segs[i], q = i ? c.segs[i - 1] : c.closed ? c.segs[n - 1] : null; out.push({ a, b, i, p: s ? s[0] : q.at(-1), s, q, out: s?.length === 4 ? s[1] : null, in: q?.length === 4 ? q[2] : null }); } })); return out;
}
const setPoint = (n, p) => { const dx = p[0] - n.p[0], dy = p[1] - n.p[1], by = q => [q[0] + dx, q[1] + dy]; if (n.s) { n.s[0] = p; if (n.s.length === 4) n.s[1] = by(n.s[1]); } if (n.q) { n.q[n.q.length - 1] = p; if (n.q.length === 4) n.q[2] = by(n.q[2]); } };
const curved = s => { if (s.length === 2) s.splice(1, 0, mid(s[0], s[1], 1 / 3), mid(s[0], s[1], 2 / 3)); };
const smooth = n => { if (!n.in || !n.out) return false; const a = [n.p[0] - n.in[0], n.p[1] - n.in[1]], b = [n.out[0] - n.p[0], n.out[1] - n.p[1]], l = Math.hypot(...a) * Math.hypot(...b); return l > 0 && (a[0] * b[0] + a[1] * b[1]) / l > .999; };
/** The object with a changed outline: its box follows the points, and the rest stays where it was. */
function reshape(el, xf, paths) {
  const [x0, y0, x1, y1] = box(paths.flatMap(p => p.list)), w = Math.max(1, Math.round(x1 - x0)), H = Math.max(1, Math.round(y1 - y0)), [cx, cy] = toSlide(xf)([(x0 + x1) / 2, (y0 + y1) / 2]);
  return { xf: { ...xf, x: cx - w / 2, y: cy - H / 2, w, h: H }, geom: { name: 'custom', paths: paths.map(p => ({ w, h: H, d: write(p.list.map(c => ({ ...c, segs: c.segs.map(s => s.map(([x, y]) => [x - x0, y - y0])) }))), ...(p.nofill && { nofill: true }), ...(p.nostroke && { nostroke: true }) })) } };
}
const put = (t, paths) => { const l = paths.map(p => ({ ...p, list: p.list.filter(c => c.segs.length) })).filter(p => p.list.length); if (!l.length) return; const q = reshape(t.el, t.xf, l); App.edit(p => { const f = App.find(p, t.el.id); f.el.geom = q.geom; App.setAbs(f.el, f.parents, q.xf); App.reconnect(p, new Set([t.el.id])); }); };
C.editPoints = () => { const t = Stage.targets()[0]; if (App.points) App.points = null; else { if (App.sel.size !== 1 || !t || !fits(t.el)) return toast('Select one shape to edit its points'); TextEdit.stop(true); App.points = { id: t.el.id, at: null }; } App.onselect(true); };
App.pointMarks = () => {
  const t = target(); if (!t) { App.points = null; return null; } const z = v => px(v) * Stage.zoom, paths = App.points.live || outlines(t.el, t.xf), xf = t.xf, to = toSlide(xf), spot = p => to(p).map(z), l = nodes(paths), d = paths.flatMap(p => p.list).map(c => ({ ...c, segs: c.segs.map(s => s.map(spot)) })), P = c => 'M' + c.segs[0][0].join(' ') + c.segs.map(s => (s.length === 2 ? 'L' : 'C') + s.slice(1).flat().join(' ')).join('') + (c.closed ? 'Z' : '');
  const g = R.s('svg', { class: 'outline', width: '100%', height: '100%' }); for (const c of d) g.append(R.s('path', { d: P(c), fill: 'none' })); paths.forEach((p, a) => p.list.forEach((c, b) => c.segs.forEach((s, i) => { const q = s.map(spot); g.append(R.s('path', { class: 'way', d: 'M' + q[0].join(' ') + (q.length === 2 ? 'L' : 'C') + q.slice(1).flat().join(' '), 'data-way': `${a},${b},${i}` })); }))); const out = [g];
  l.forEach((n, i) => { const [x, y] = spot(n.p); if (App.points.at === i) for (const k of ['in', 'out']) if (n[k]) { const [u, v] = spot(n[k]); g.append(R.s('path', { d: `M${x} ${y}L${u} ${v}`, class: 'arm' })); out.push(h('i', { class: 'handle ctl', 'data-ctl': `${i},${k}`, style: { left: u + 'px', top: v + 'px' } })); } out.push(h('i', { class: 'handle pt' + (App.points.at === i ? ' on' : ''), 'data-pt': String(i), style: { left: x + 'px', top: y + 'px' } })); });
  return out;
};
/** Splits the segment nearest to a place on the slide. */
function addAt(t, paths, where, way) { const p = fromSlide(t.xf)([where.x, where.y]), [a, b, i] = way, segs = paths[a].list[b].segs; let best = [1e18, .5]; for (let k = 1; k < 100; k++) { const d = dist(at(segs[i], k / 100), p); if (d < best[0]) best = [d, k / 100]; } segs.splice(i, 1, ...cut(segs[i], best[1])); return nodes(paths).findIndex(n => n.a === a && n.b === b && n.i === i + 1); }
const remove = (paths, n) => { const c = paths[n.a].list[n.b], k = c.segs.length; if (k < 3) return false; if (!n.q) c.segs.shift(); else if (!n.s) c.segs.pop(); else { const q = n.q, s = n.s, one = q.length === 2 && s.length === 2 ? [q[0], s[1]] : [q[0], q.length === 4 ? q[1] : mid(q[0], n.p, 1 / 3), s.length === 4 ? s[2] : mid(n.p, s.at(-1), 2 / 3), s.at(-1)]; const j = c.segs.indexOf(q); c.segs[j] = one; c.segs.splice(c.segs.indexOf(s), 1); } return true; };
/** A press while points are edited. Says whether it was taken. */
App.pointDown = (e, m) => {
  const t = target(); if (!t) { App.points = null; return false; } const paths = outlines(t.el, t.xf), way = e.target.closest?.('[data-way]')?.dataset.way?.split(',').map(Number), back = fromSlide(t.xf);
  if (e.button === 2) { if (m?.pt === undefined && !way) return false; const i = m?.pt !== undefined ? +m.pt : null, where = Stage.spot(e); App.points.at = i; Stage.marks(); App.points.menu = { i, way, where }; return true; }
  if (e.button !== 0) return false;
  if (m?.pt === undefined && !m?.ctl && !way) { App.points = null; App.onselect(true); return false; }
  let i, k; if (m?.ctl) { [i, k] = m.ctl.split(','); i = +i; } else if (m?.pt !== undefined) { i = +m.pt; if (e.ctrlKey) { if (remove(paths, nodes(paths)[i])) { App.points.at = null; put(t, paths); } return true; } } else i = addAt(t, paths, Stage.spot(e), way);
  App.points.at = i; Stage.marks(); const start = nodes(paths)[i], soft = k && smooth(start), old = JSON.stringify(paths);
  Stage.drag(e, (q, _, __, p) => {
    const now = JSON.parse(old), n = nodes(now)[i]; let v = back([p.x, p.y]); if (q.shiftKey) { const from = k ? n.p : start.p; v = Math.abs(v[0] - from[0]) > Math.abs(v[1] - from[1]) ? [v[0], from[1]] : [from[0], v[1]]; }
    if (!k) setPoint(n, v); else { (k === 'in' ? n.q : n.s)[k === 'in' ? 2 : 1] = v; const other = k === 'in' ? 'out' : 'in', o = n[other]; if (soft && o && !q.altKey) { const l = dist(o, n.p), r = dist(v, n.p) || 1, w = [n.p[0] - (v[0] - n.p[0]) / r * l, n.p[1] - (v[1] - n.p[1]) / r * l]; (other === 'in' ? n.q : n.s)[other === 'in' ? 2 : 1] = w; } }
    App.points.live = now; const s = reshape(t.el, t.xf, now); Stage.live([{ ...t, el: { ...t.el, geom: s.geom } }], [s.xf]); Stage.marks();
  }, moved => { const l = App.points?.live; if (App.points) App.points.live = null; if (moved && l) put(t, l); });
  return true;
};
/** The menu of a point or of the line between two. */
App.pointMenu = at => {
  const q = App.points?.menu, t = target(); if (!q || !t) return false; App.points.menu = null; const paths = outlines(t.el, t.xf), l = nodes(paths), n = q.i !== null ? l[q.i] : null, done = () => put(t, paths), way = q.way || (n?.s ? [n.a, n.b, n.i] : null), seg = way && paths[way[0]].list[way[1]].segs, c = paths[(n || { a: way[0] }).a].list[n ? n.b : way[1]];
  const arms = (n, even) => { if (n.q) curved(n.q); if (n.s) curved(n.s); if (!n.q || !n.s) return; const a = n.q[2], b = n.s[1], d = [b[0] - a[0], b[1] - a[1]], len = Math.hypot(...d) || 1, x = dist(a, n.p), y = dist(b, n.p), m = (x + y) / 2; n.q[2] = [n.p[0] - d[0] / len * (even ? m : x), n.p[1] - d[1] / len * (even ? m : x)]; n.s[1] = [n.p[0] + d[0] / len * (even ? m : y), n.p[1] + d[1] / len * (even ? m : y)]; };
  menu(at, [...(n ? [{ label: 'Delete point', icon: 'delete', disabled: c.segs.length < 3, run: () => { if (remove(paths, n)) { App.points.at = null; done(); } } }] : [{ label: 'Add point', icon: 'add', run: () => { App.points.at = addAt(t, paths, q.where, way); done(); } }]),
    ...(c.closed ? n ? [{ label: 'Open path', run: () => { c.segs = [...c.segs.slice(n.i), ...c.segs.slice(0, n.i)]; c.closed = false; App.points.at = null; done(); } }] : [] : [{ label: 'Close path', run: () => { const a = c.segs.at(-1).at(-1), b = c.segs[0][0]; if (dist(a, b) > 1) c.segs.push([a, b]); c.closed = true; App.points.at = null; done(); } }]), '-',
    ...(n ? [{ label: 'Smooth point', disabled: !n.q || !n.s, run: () => { arms(n, true); done(); } }, { label: 'Straight point', disabled: !n.q || !n.s, run: () => { arms(n, false); done(); } }, { label: 'Corner point', disabled: !n.in && !n.out, run: () => { if (n.q?.length === 4) n.q[2] = mid(n.p, n.q[1], .25); if (n.s?.length === 4) n.s[1] = mid(n.p, n.s[2], .25); done(); } }] : [{ label: 'Straight segment', checked: seg[way[2]].length === 2, run: () => { const s = seg[way[2]]; if (s.length === 4) s.splice(1, 2); done(); } }, { label: 'Curved segment', checked: seg[way[2]].length === 4, run: () => { curved(seg[way[2]]); done(); } }]), '-',
    { label: 'Finish editing points', keys: 'Esc', run: () => App.run('editPoints') }]); return true;
};
App.pointDelete = () => { const t = target(); if (!t || App.points.at === null) return false; const paths = outlines(t.el, t.xf); if (remove(paths, nodes(paths)[App.points.at])) { App.points.at = null; put(t, paths); } return true; };
window.Outline = { parse, write, merged, outlines };
})();
