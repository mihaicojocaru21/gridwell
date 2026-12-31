// The slide being edited: selecting, moving, resizing, turning, cropping and drawing objects.
(() => {
const { h, clamp, menu } = Kit, R = Render, { px, EMU } = R;
const stage = h('div', { id: 'stage' }), marks = h('div', { id: 'marks' }), sheet = h('div', { id: 'sheet' }, stage, marks), scroller = h('div', { id: 'scroller', tabindex: '0', 'aria-label': 'Slide' }, sheet);
const S = window.Stage = { el: scroller, zoom: 1, fitted: true, tool: null, grid: false, guides: false, snap: true };
let drawn = null, drawnDeck = null;

S.size = () => {
  const d = App.deck, W = px(d.w), H = px(d.h), room = [scroller.clientWidth - 56, scroller.clientHeight - 56];
  if (S.fitted) S.zoom = clamp(Math.min(room[0] / W, room[1] / H), .1, 4);
  const w = W * S.zoom, hh = H * S.zoom; Object.assign(sheet.style, { width: w + 'px', height: hh + 'px', margin: `${Math.max(28, (scroller.clientHeight - hh) / 2)}px ${Math.max(28, (scroller.clientWidth - w) / 2)}px` });
  stage.style.transform = `scale(${S.zoom})`; S.onzoom?.(Math.round(S.zoom * 100));
};
S.setZoom = (z, at) => {
  const r = scroller.getBoundingClientRect(), c = at || { x: r.left + r.width / 2, y: r.top + r.height / 2 }, b = sheet.getBoundingClientRect(), u = (c.x - b.left) / S.zoom, v = (c.y - b.top) / S.zoom;
  S.fitted = false; S.zoom = clamp(z, .1, 4); S.size(); const n = sheet.getBoundingClientRect(); scroller.scrollLeft += n.left + u * S.zoom - c.x; scroller.scrollTop += n.top + v * S.zoom - c.y; S.marks();
};
S.fit = () => { S.fitted = true; S.size(); S.marks(); };
S.render = () => {
  const p = App.page(); if (!p) { stage.replaceChildren(); marks.replaceChildren(h('button', { class: 'nothing', onclick: () => App.run('newSlide') }, 'Click to add the first slide')); drawn = null; S.size(); return; }
  if (drawn !== p || drawnDeck?.masters !== App.deck.masters || drawnDeck?.w !== App.deck.w || drawnDeck?.h !== App.deck.h || TextEdit.on) { const el = R.page(App.deck, p, { edit: true }); stage.replaceChildren(el); drawn = p; drawnDeck = App.deck; if (TextEdit.on) TextEdit.redraw(); }
  S.size(); S.marks();
};
S.invalidate = () => { drawn = null; };

// ---- Marks: outlines, handles and guides, drawn over the slide at screen size ----
const pos = v => px(v) * S.zoom;
const CUR = ['nwse-resize', 'ns-resize', 'nesw-resize', 'ew-resize'], SPOTS = [[0, 0], [.5, 0], [1, 0], [1, .5], [1, 1], [.5, 1], [0, 1], [0, .5]];
const frame = (x, cls, ...kids) => h('div', { class: 'frame ' + cls, style: { left: pos(x.x) + 'px', top: pos(x.y) + 'px', width: pos(x.w) + 'px', height: pos(x.h) + 'px', transform: x.rot ? `rotate(${x.rot / 6e4}deg)` : '' } }, kids.flat());
const isLine = el => el.kind === 'cxn' || el.kind === 'sp' && Shapes.isLine(el.geom?.name || '');
const lasting = []; // sel with places
S.targets = () => { const p = App.page(); if (!p) return []; const ctx = App.ctx(); return [...App.sel].map(id => { const f = App.find(p, id); return f && { ...f, xf: App.abs(f.el, f.parents, ctx) }; }).filter(Boolean); };
S.marks = (list = S.targets(), extra = []) => {
  const out = []; if (S.grid && App.deck) { const g = 192 * S.zoom / 2; out.push(h('div', { class: 'gridlines', style: { backgroundSize: `${g}px ${g}px` } })); }
  if (S.guides) out.push(h('i', { class: 'mid v' }), h('i', { class: 'mid h' }));
  const one = list.length === 1;
  for (const { el, parents, xf } of list) {
    if (parents.length) { const g = parents.at(-1), f = App.find(App.page(), g.id); out.push(frame(App.abs(g, f?.parents || [], App.ctx()), 'outer')); }
    if (App.points?.id === el.id && one) { const l = App.pointMarks(); if (l) { out.push(...l); continue; } }
    if (S.crop === el.id) { out.push(...cropMarks(el, xf)); continue; }
    if (isLine(el) && one) { const [a, b] = App.lineEnds(xf); out.push(...[a, b].map((p, i) => h('i', { class: 'handle end', 'data-end': String(i), style: { left: pos(p.x) + 'px', top: pos(p.y) + 'px' } }))); if (Shapes.handles(el.geom?.name).length) out.push(frame(xf, 'bare', adjusters(el, xf))); continue; }
    const typing = TextEdit.on?.id === el.id;
    const f = frame(xf, typing ? 'typing' : ''); if (typing) f.append(...['top', 'right', 'bottom', 'left'].map(s => h('i', { class: 'grab ' + s, 'data-grab': '' })));
    if (one) {
      const w = pos(xf.w), hh = pos(xf.h);
      SPOTS.forEach(([u, v], i) => { if ((u === .5 && w < 28) || (v === .5 && hh < 28)) return; f.append(h('i', { class: 'handle', 'data-size': String(i), style: { left: u * 100 + '%', top: v * 100 + '%', cursor: CUR[(i + Math.round((xf.rot || 0) / 6e4 / 45)) % 4] } })); });
      if (!['table', 'chart', 'smart'].includes(el.kind)) f.append(h('i', { class: 'turn', 'data-turn': '', 'data-tip': 'Rotate' }, Kit.icon('turn')));
      f.append(...adjusters(el, xf)); if (el.kind === 'table') f.append(...tableMarks(el, xf));
    }
    out.push(f);
  }
  if (list.length > 1) out.push(frame(App.bounds(list.map(t => t.xf)), 'many', SPOTS.map(([u, v], i) => h('i', { class: 'handle', 'data-size': String(i), style: { left: u * 100 + '%', top: v * 100 + '%', cursor: CUR[i % 4] } }))));
  marks.replaceChildren(...out, ...(App.smartMarks?.(list) || []), ...(App.mathMarks?.() || []), ...(App.commentMarks?.() || []), ...extra);
};
const adjusters = (el, xf) => el.kind === 'sp' || el.kind === 'cxn' || el.kind === 'pic' ? Shapes.handles(el.geom?.name).map((a, i) => { const p = a[1](px(xf.w), px(xf.h), { ...Shapes.defaults(el.geom.name), ...el.geom.adj }); return h('i', { class: 'handle adj', 'data-adj': String(i), 'data-tip': 'Change the shape', style: { left: (xf.fh ? px(xf.w) - p[0] : p[0]) * S.zoom + 'px', top: (xf.fv ? px(xf.h) - p[1] : p[1]) * S.zoom + 'px' } }); }) : [];
function tableMarks(el, xf) {
  const t = el.table, total = t.cols.reduce((a, b) => a + b, 0), out = []; let x = 0, y = 0; const rows = [...stage.querySelectorAll(`.objects .el[data-id="${el.id}"] tr`)].map(r => r.offsetHeight * S.zoom);
  t.cols.forEach((c, i) => { x += c / total * pos(xf.w); out.push(h('i', { class: 'colline', 'data-col': String(i), style: { left: x + 'px' } })); });
  t.rows.forEach((r, i) => { y += rows[i] ?? pos(r.h); out.push(h('i', { class: 'rowline', 'data-row': String(i), style: { top: y + 'px' } })); });
  if (App.cells?.id === el.id) { const { a, b } = App.cells, [r0, r1] = [Math.min(a[0], b[0]), Math.max(a[0], b[0])], [c0, c1] = [Math.min(a[1], b[1]), Math.max(a[1], b[1])], sum = l => l.reduce((p, q) => p + q, 0), W = t.cols.map(c => c / total * pos(xf.w)); out.push(h('div', { class: 'cells', style: { left: sum(W.slice(0, c0)) + 'px', width: sum(W.slice(c0, c1 + 1)) + 'px', top: sum(rows.slice(0, r0)) + 'px', height: sum(rows.slice(r0, r1 + 1)) + 'px' } })); }
  return out;
}
function cropMarks(el, xf) {
  const c = (el.pic.crop?.length ? el.pic.crop : [0, 0, 0, 0]).map(v => v / 1e5), W = xf.w / (1 - c[0] - c[2]), H = xf.h / (1 - c[1] - c[3]), full = { ...xf, x: xf.x - c[0] * W, y: xf.y - c[1] * H, w: W, h: H }, img = h('img', { alt: '', draggable: 'false' });
  R.setMedia(img, 'src', el.pic.media); delete full.rot;
  return [h('div', { class: 'cropback', style: { left: pos(full.x) + 'px', top: pos(full.y) + 'px', width: pos(full.w) + 'px', height: pos(full.h) + 'px' } }, img), frame({ ...xf, rot: 0 }, 'crop', SPOTS.map(([u, v], i) => h('i', { class: 'cropper', 'data-crop': String(i), style: { left: u * 100 + '%', top: v * 100 + '%', cursor: CUR[i % 4] } })))];
}
S.toggleCrop = () => { const t = S.targets()[0]; S.crop = S.crop || t?.el.kind !== 'pic' ? null : t.el.id; S.marks(); };

// ---- Pointer ----
const spot = e => { const b = sheet.getBoundingClientRect(); return { x: (e.clientX - b.left) / S.zoom * EMU, y: (e.clientY - b.top) / S.zoom * EMU }; };
/** Runs a drag. move gets the pointer and the way travelled in slide units; end gets whether it moved at all. */
function drag(e, move, end) {
  const from = spot(e), sx = e.clientX, sy = e.clientY; let moved = false, last = e, frameId = 0;
  const step = () => { frameId = 0; const p = spot(last); move(last, p.x - from.x, p.y - from.y, p); };
  const on = q => { last = q; if (!moved && Math.hypot(q.clientX - sx, q.clientY - sy) < 3) return; moved = true; document.body.classList.add('dragging'); frameId ||= requestAnimationFrame(step); };
  const up = q => { off(); if (moved) { last = q; cancelAnimationFrame(frameId); step(); } end?.(moved, q); };
  const esc = k => { if (k.key === 'Escape') { k.preventDefault(); k.stopPropagation(); off(); S.invalidate(); S.render(); } };
  const off = () => { cancelAnimationFrame(frameId); document.body.classList.remove('dragging'); removeEventListener('pointermove', on, true); removeEventListener('pointerup', up, true); removeEventListener('keydown', esc, true); };
  addEventListener('pointermove', on, true); addEventListener('pointerup', up, true); addEventListener('keydown', esc, true);
}
/** Edges other objects and the slide offer for lining up. */
function lines(skip) {
  const d = App.deck, ctx = App.ctx(), b = App.page().els.filter(e => !skip.has(e.id) && !e.hidden && e.kind !== 'cxn').map(e => App.outer(R.place(e, ctx)));
  return { boxes: b, x: [[0, 'slide'], [d.w / 2, 'slide'], [d.w, 'slide'], ...b.flatMap(q => [[q.x, q], [q.x + q.w / 2, q], [q.x + q.w, q]])], y: [[0, 'slide'], [d.h / 2, 'slide'], [d.h, 'slide'], ...b.flatMap(q => [[q.y, q], [q.y + q.h / 2, q], [q.y + q.h, q]])] };
}
const near = () => 6 / S.zoom * EMU;
/** The nearest line for any of the given edges: how far to move, and the guide to show. */
function snapTo(edges, list) { let best = null; for (const v of edges) for (const [t, q] of list) { const d = t - v; if (Math.abs(d) <= near() && (!best || Math.abs(d) < Math.abs(best.d) - 1)) best = { d, t, q }; } return best; }
/** Lines up equal gaps between three objects in a row. */
function spacing(b, boxes, k) {
  const [p, s, q, t] = k === 'x' ? ['x', 'w', 'y', 'h'] : ['y', 'h', 'x', 'w'], row = boxes.filter(o => o[q] < b[q] + b[t] && o[q] + o[t] > b[q]).sort((m, n) => m[p] - n[p]), tries = [];
  for (let i = 0; i < row.length; i++) for (let j = i + 1; j < row.length; j++) { const A = row[i], B = row[j], gap = B[p] - A[p] - A[s]; if (gap <= 0) continue; tries.push([B[p] + B[s] + gap, [[A, B], [B, null]], gap], [A[p] - gap - b[s], [[null, A], [A, B]], gap]); if (gap > b[s]) tries.push([A[p] + A[s] + (gap - b[s]) / 2, [[A, null], [null, B]], (gap - b[s]) / 2]); }
  let best = null; for (const [at, pairs, gap] of tries) { const d = at - b[p]; if (Math.abs(d) <= near() && (!best || Math.abs(d) < Math.abs(best.d))) best = { d, pairs, gap }; } return best;
}
const guide = (k, t, a, b) => h('i', { class: 'guide ' + k, style: k === 'x' ? { left: pos(t) + 'px', top: pos(Math.min(...a)) + 'px', height: pos(Math.max(...a) - Math.min(...a)) + 'px' } : { top: pos(t) + 'px', left: pos(Math.min(...a)) + 'px', width: pos(Math.max(...a) - Math.min(...a)) + 'px' } });
function guidesFor(k, hit, b) { const d = App.deck, q = hit.q, r = k === 'x' ? (q === 'slide' ? [0, d.h] : [b.y, b.y + b.h, q.y, q.y + q.h]) : (q === 'slide' ? [0, d.w] : [b.x, b.x + b.w, q.x, q.x + q.w]); return guide(k, hit.t, r); }
const gaps = (k, hit, b) => hit.pairs.map(([A, B]) => { A ||= b; B ||= b; const [p, s, q, t] = k === 'x' ? ['x', 'w', 'y', 'h'] : ['y', 'h', 'x', 'w'], m = Math.max(A[q], B[q]) / 2 + Math.min(A[q] + A[t], B[q] + B[t]) / 2; return h('i', { class: 'gap ' + k, style: k === 'x' ? { left: pos(A[p] + A[s]) + 'px', width: pos(B[p] - A[p] - A[s]) + 'px', top: pos(m) + 'px' } : { top: pos(A[p] + A[s]) + 'px', height: pos(B[p] - A[p] - A[s]) + 'px', left: pos(m) + 'px' } }); });

/** A diagram is laid out again for its new size. */
const grown = (el, x, ctx) => { const n = { ...el, xf: x, smart: { ...el.smart } }; Smart.fit(n, ctx); return n; };
function live(list, places) { list.forEach((t, i) => { const d = stage.querySelector(`.objects .el[data-id="${t.el.id}"]`), x = places[i]; if (!d) return; const c = R.context(App.deck, App.page()), n = R.draw(t.parents.length ? t.el : t.el.kind === 'smart' ? grown(t.el, x, c) : { ...t.el, xf: x }, c, { edit: true }, x); if (t.parents.length) Object.assign(n.style, { left: d.style.left, top: d.style.top, translate: `${px(x.x - t.xf.x)}px ${px(x.y - t.xf.y)}px` }); d.replaceWith(n); }); }
function moveDrag(e, copy) {
  const list = S.targets().filter(t => !t.parents.some(p => App.sel.has(p.id))); if (!list.length) return;
  const b0 = App.bounds(list.map(t => t.xf)), L = lines(copy ? new Set() : App.sel), els = list.map(t => stage.querySelector(`.objects .el[data-id="${t.el.id}"]`)); let dx = 0, dy = 0, ghosts = null;
  // While moving, only the drawing shifts; the model changes once, at the end.
  drag(e, (q, x, y) => {
    if (q.shiftKey) { if (Math.abs(x) > Math.abs(y)) y = 0; else x = 0; }
    const b = { ...b0, x: b0.x + x, y: b0.y + y }, extra = [];
    if (S.snap && !q.altKey) {
      const sx = snapTo([b.x, b.x + b.w / 2, b.x + b.w], L.x), sy = snapTo([b.y, b.y + b.h / 2, b.y + b.h], L.y); if (sx) { x += sx.d; b.x += sx.d; } if (sy) { y += sy.d; b.y += sy.d; }
      const gx = !sx && spacing(b, L.boxes, 'x'), gy = !sy && spacing(b, L.boxes, 'y'); if (gx) { x += gx.d; b.x += gx.d; extra.push(...gaps('x', gx, b)); } if (gy) { y += gy.d; b.y += gy.d; extra.push(...gaps('y', gy, b)); }
      if (sx) extra.push(guidesFor('x', sx, b)); if (sy) extra.push(guidesFor('y', sy, b));
    }
    dx = x; dy = y; copy = copy || q.ctrlKey;
    if (copy && !ghosts) ghosts = els.map(d => { const c = d.cloneNode(true); d.parentElement.append(c); d.style.translate = ''; return c; }); if (!q.ctrlKey && ghosts) { ghosts.forEach(g => g.remove()); ghosts = null; copy = false; }
    (ghosts || els).forEach((d, i) => { let kx = 1, ky = 1; d.style.translate = `${px(x) * kx}px ${px(y) * ky}px`; });
    S.marks(list.map(t => ({ ...t, xf: { ...t.xf, x: t.xf.x + x, y: t.xf.y + y } })), extra);
  }, moved => {
    if (!moved || (!dx && !dy)) { S.invalidate(); S.render(); return moved; }
    App.edit(p => {
      if (copy) { const c = App.copies(list.map(t => ({ ...t.el, xf: t.xf })), p, Math.round(dx), Math.round(dy)); p.els.push(...c.els); App.sel = new Set(c.els.map(e => e.id)); return; }
      const ctx = App.ctx(); for (const t of list) { const f = App.find(p, t.el.id); if (isLine(f.el)) { delete f.el.st; delete f.el.en; } App.setAbs(f.el, f.parents, { ...t.xf, x: t.xf.x + dx, y: t.xf.y + dy }); } App.reconnect(p, movedIds(list));
    });
  });
}
const movedIds = list => { const s = new Set(); for (const t of list) { s.add(t.el.id); if (t.el.kids) for (const [k] of App.walk(t.el.kids)) s.add(k.id); } return s; };
function sizeDrag(e, i) {
  const list = S.targets(), [u, v] = SPOTS[i], one = list.length === 1, b0 = one ? list[0].xf : App.bounds(list.map(t => t.xf)), rot = (one ? b0.rot || 0 : 0) / 6e4 * Math.PI / 180, L = lines(App.sel); let places = list.map(t => t.xf);
  const locked = list.some(t => t.el.kind === 'pic' || t.el.lock), corner = u !== .5 && v !== .5, table = one && list[0].el.kind === 'table';
  drag(e, (q, dx, dy) => {
    const c = Math.cos(rot), s = Math.sin(rot), x = dx * c + dy * s, y = -dx * s + dy * c, mid = q.ctrlKey ? 2 : 1, extra = []; let w = b0.w + (u - .5) * 2 * x * mid, H = b0.h + (v - .5) * 2 * y * mid; if (u === .5) w = b0.w; if (v === .5) H = b0.h;
    if (S.snap && !q.altKey && !rot) {
      if (u !== .5) { const edge = u ? b0.x + b0.w + (w - b0.w) / mid : b0.x - (w - b0.w) / mid, hit = snapTo([edge], L.x); if (hit) { w += (u ? 1 : -1) * hit.d * mid; extra.push(guidesFor('x', hit, b0)); } }
      if (v !== .5) { const edge = v ? b0.y + b0.h + (H - b0.h) / mid : b0.y - (H - b0.h) / mid, hit = snapTo([edge], L.y); if (hit) { H += (v ? 1 : -1) * hit.d * mid; extra.push(guidesFor('y', hit, b0)); } }
    }
    if (corner && (locked !== q.shiftKey) && b0.w && b0.h) { const k = Math.max(w / b0.w, H / b0.h); w = b0.w * k; H = b0.h * k; }
    const fx = w < 0, fy = H < 0; w = Math.max(EMU * 2, Math.abs(w)); H = Math.max(b0.h ? EMU * 2 : 0, Math.abs(H));
    // The opposite corner stays put, also when the object is turned.
    const ax = q.ctrlKey ? 0 : .5 - u, ay = q.ctrlKey ? 0 : .5 - v, cx = b0.x + b0.w / 2 + ax * b0.w * c - ay * b0.h * s, cy = b0.y + b0.h / 2 + ax * b0.w * s + ay * b0.h * c, sx = fx ? -1 : 1, sy = fy ? -1 : 1, mx = cx - ax * w * sx * c + ay * H * sy * s, my = cy - ax * w * sx * s - ay * H * sy * c, n = { x: mx - w / 2, y: my - H / 2, w, h: H };
    places = one ? [{ ...b0, ...n, fh: fx !== !!b0.fh, fv: fy !== !!b0.fv }] : list.map(({ xf: t }) => ({ ...t, x: n.x + (t.x - b0.x) * w / b0.w, y: n.y + (t.y - b0.y) * H / b0.h, w: t.w * w / b0.w, h: t.h * H / b0.h }));
    for (const [j, t] of list.entries()) if (t.el.kind === 'smart') { delete places[j].fh; delete places[j].fv; }
    if (table) places[0].h = n.h; else live(list, places); S.marks(list.map((t, j) => ({ ...t, xf: places[j] })), extra);
    S.tip?.(q, `${(w / 360000).toFixed(1)} × ${(H / 360000).toFixed(1)} cm`);
  }, moved => { S.tip?.(); if (!moved) return; App.edit(p => {
    const ctx = App.ctx();
    list.forEach((t, j) => { const f = App.find(p, t.el.id), x = places[j];
      if (f.el.kind === 'table') { const kx = x.w / f.el.table.cols.reduce((a, b) => a + b, 0), ky = x.h / f.el.table.rows.reduce((a, r) => a + r.h, 0); f.el.table.cols = f.el.table.cols.map(c => Math.round(c * kx)); for (const r of f.el.table.rows) r.h = Math.max(EMU * 12, Math.round(r.h * ky)); delete x.fh; delete x.fv; }
      App.setAbs(f.el, f.parents, x); if (['chart', 'smart'].includes(f.el.kind)) { delete f.el.xf.fh; delete f.el.xf.fv; } R.fit(f.el, ctx); });
    App.reconnect(p, movedIds(list)); }); });
}
function turnDrag(e) {
  const [t] = S.targets(), cx = t.xf.x + t.xf.w / 2, cy = t.xf.y + t.xf.h / 2; let x = t.xf;
  drag(e, (q, _, __, p) => { let a = Math.atan2(p.x - cx, cy - p.y) * 180 / Math.PI; a = q.shiftKey ? Math.round(a / 15) * 15 : [0, 90, 180, -90, -180].find(k => Math.abs(k - a) < 3) ?? Math.round(a); x = { ...t.xf, rot: (a + 360) % 360 * 6e4 }; live([t], [x]); S.marks([{ ...t, xf: x }]); S.tip?.(q, `${Math.round((a + 360) % 360)}°`); }, moved => { S.tip?.(); if (moved) App.edit(p => { const f = App.find(p, t.el.id); App.setAbs(f.el, f.parents, x); App.reconnect(p, movedIds([t])); }); });
}
function adjustDrag(e, i) {
  const [t] = S.targets(), a = Shapes.handles(t.el.geom.name)[i], base = { ...Shapes.defaults(t.el.geom.name), ...t.el.geom.adj }, x = t.xf, w = px(x.w), H = px(x.h), cx = x.x + x.w / 2, cy = x.y + x.h / 2, r = -(x.rot || 0) / 6e4 * Math.PI / 180; let adj = base;
  drag(e, (q, _, __, p) => { const dx = p.x - cx, dy = p.y - cy; let u = px(dx * Math.cos(r) - dy * Math.sin(r)) + w / 2, v = px(dx * Math.sin(r) + dy * Math.cos(r)) + H / 2; if (x.fh) u = w - u; if (x.fv) v = H - v; adj = { ...base, [a[0]]: Math.round(a[2](u, v, w, H, base)), ...(a[3] && { [a[3]]: Math.round(a[4](u, v, w, H, base)) }) }; const n = { ...t, el: { ...t.el, geom: { ...t.el.geom, adj } } }; live([n], [x]); S.marks([n]); }, moved => { if (moved) App.edit(p => { App.find(p, t.el.id).el.geom.adj = adj; }); });
}
function cropDrag(e, i) {
  const [t] = S.targets(), [u, v] = SPOTS[i], c0 = (t.el.pic.crop?.length ? t.el.pic.crop : [0, 0, 0, 0]).map(k => k / 1e5), W = t.xf.w / (1 - c0[0] - c0[2]), H = t.xf.h / (1 - c0[1] - c0[3]); let crop = c0, x = t.xf;
  drag(e, (_, dx, dy) => { crop = [...c0]; if (u === 0) crop[0] = clamp(c0[0] + dx / W, 0, .95 - c0[2]); if (u === 1) crop[2] = clamp(c0[2] - dx / W, 0, .95 - c0[0]); if (v === 0) crop[1] = clamp(c0[1] + dy / H, 0, .95 - c0[3]); if (v === 1) crop[3] = clamp(c0[3] - dy / H, 0, .95 - c0[1]); x = { ...t.xf, x: t.xf.x + (crop[0] - c0[0]) * W, y: t.xf.y + (crop[1] - c0[1]) * H, w: W * (1 - crop[0] - crop[2]), h: H * (1 - crop[1] - crop[3]) }; const n = { ...t, xf: x, el: { ...t.el, pic: { ...t.el.pic, crop: crop.map(k => Math.round(k * 1e5)) } } }; live([n], [x]); S.marks([n]); }, moved => { if (moved) App.edit(p => { const f = App.find(p, t.el.id); f.el.pic.crop = crop.map(k => Math.round(k * 1e5)); App.setAbs(f.el, f.parents, x); }); });
}
function siteNear(p, skip) { const ctx = App.ctx(); let best = null; for (const [el, parents] of App.walk(App.page().els)) { if (el.id === skip || ['cxn', 'group'].includes(el.kind) || isLine(el)) continue; App.sites(el, App.abs(el, parents, ctx)).forEach((s, i) => { const d = Math.hypot(s.x - p.x, s.y - p.y); if (d < near() * 2 && (!best || d < best.d)) best = { d, id: el.id, i, x: s.x, y: s.y }; }); } return best; }
const siteMarks = p => { const ctx = App.ctx(), out = []; for (const [el, parents] of App.walk(App.page().els)) { if (['cxn', 'group'].includes(el.kind) || isLine(el)) continue; const x = App.abs(el, parents, ctx), m = near() * 4; if (p.x > x.x - m && p.x < x.x + x.w + m && p.y > x.y - m && p.y < x.y + x.h + m) out.push(...App.sites(el, x).map(s => h('i', { class: 'site', style: { left: pos(s.x) + 'px', top: pos(s.y) + 'px' } }))); } return out; };
const straighten = (a, b) => { const t = Math.round(Math.atan2(b.y - a.y, b.x - a.x) / (Math.PI / 12)) * Math.PI / 12, d = Math.hypot(b.x - a.x, b.y - a.y); return { x: a.x + d * Math.cos(t), y: a.y + d * Math.sin(t) }; };
function endDrag(e, i) {
  const [t] = S.targets(), ends = App.lineEnds(t.xf); let hit = null, x = t.xf;
  drag(e, (q, _, __, p) => { hit = q.altKey ? null : siteNear(p, t.el.id); const n = [...ends]; n[i] = hit || (q.shiftKey ? straighten(ends[1 - i], p) : p); x = App.lineXf(...n); live([t], [x]); S.marks([{ ...t, xf: x }], siteMarks(p)); }, moved => { if (moved) App.edit(p => { const f = App.find(p, t.el.id), k = i ? 'en' : 'st'; if (hit) f.el[k] = [hit.id, hit.i]; else delete f.el[k]; App.setAbs(f.el, f.parents, x); }); });
}
function marquee(e, keep) {
  const r = h('div', { class: 'marquee' }), ctx = App.ctx(), from = spot(e), before = new Set(keep ? App.sel : []);
  drag(e, (_, dx, dy) => { const b = { x: Math.min(from.x, from.x + dx), y: Math.min(from.y, from.y + dy), w: Math.abs(dx), h: Math.abs(dy) }; Object.assign(r.style, { left: pos(b.x) + 'px', top: pos(b.y) + 'px', width: pos(b.w) + 'px', height: pos(b.h) + 'px' }); App.sel = new Set([...before, ...App.page().els.filter(el => { if (el.hidden) return false; const x = App.outer(R.place(el, ctx)); return x.x >= b.x && x.y >= b.y && x.x + x.w <= b.x + b.w && x.y + x.h <= b.y + b.h; }).map(el => el.id)]); S.marks(undefined, [r]); }, () => { S.marks(); App.onselect?.(true); });
}
/** The next drag draws a new object: {kind, make(xf) or ends}. */
S.setTool = t => { S.tool = t; scroller.classList.toggle('drawing', !!t); };
function drawDrag(e) {
  const t = S.tool, from = spot(e), b = h('div', { class: 'marquee' }), line = t.line; let x = null;
  if (t.free) return freeform(e, t);
  const a = line && siteNear(from), start = a || from; let hit = null, ends;
  drag(e, (q, dx, dy, p) => {
    if (line) { hit = siteNear(p); ends = [start, hit || (q.shiftKey ? straighten(start, p) : p)]; x = App.lineXf(...ends); const n = R.draw({ ...t.make(x), id: 0 }, App.ctx(), {}); n.style.transform = `scale(${S.zoom})`; n.style.transformOrigin = '0 0'; n.style.left = pos(x.x) + 'px'; n.style.top = pos(x.y) + 'px'; return S.marks([], [n, ...siteMarks(p)]); }
    let w = dx, H = dy; if (q.shiftKey) { const m = Math.max(Math.abs(dx), Math.abs(dy)); w = Math.sign(dx || 1) * m; H = Math.sign(dy || 1) * m; } x = { x: Math.min(from.x, from.x + w), y: Math.min(from.y, from.y + H), w: Math.abs(w), h: Math.abs(H) };
    Object.assign(b.style, { left: pos(x.x) + 'px', top: pos(x.y) + 'px', width: pos(x.w) + 'px', height: pos(x.h) + 'px' }); S.marks([], [b]);
  }, moved => { if (!t.keep) S.setTool(null); const size = t.size || (line ? [1428750, 0] : [1428750, 1428750]); if (!moved) x = { x: from.x, y: from.y, w: size[0], h: size[1] }; for (const k of 'xywh') x[k] = Math.round(x[k]); const el = t.make(x, moved); if (a) el.st = [a.id, a.i]; if (hit) el.en = [hit.id, hit.i]; App.add(el); t.after?.(moved); });
}
function freeform(e, t) {
  const pts = [spot(e)], prev = R.s('svg', { style: 'position:absolute;inset:0;overflow:visible', width: '100%', height: '100%' }), show = q => { prev.replaceChildren(R.s('path', { d: 'M' + [...pts, q].filter(Boolean).map(p => `${pos(p.x)} ${pos(p.y)}`).join('L'), fill: 'none', stroke: 'var(--accent)', 'stroke-width': 2 })); marks.replaceChildren(prev); };
  let down = true, last = { t: 0 }; // A pointerdown carries no click count, so a double-click is told by time and place.
  const move = q => { const p = spot(q); if (down) { const l = pts.at(-1); if (Math.hypot(p.x - l.x, p.y - l.y) > near() / 2) pts.push(p); show(); } else show(p); }, up = () => { down = false; }, press = q => { q.preventDefault(); q.stopPropagation(); const p = spot(q), f = pts[0], twice = q.timeStamp - last.t < 500 && Math.hypot(q.clientX - last.x, q.clientY - last.y) < 6; last = { t: q.timeStamp, x: q.clientX, y: q.clientY }; if (twice || pts.length > 2 && Math.hypot(p.x - f.x, p.y - f.y) < near() * 1.5) return end(!twice); down = true; pts.push(p); show(); }, key = k => { if (k.key === 'Enter' || k.key === 'Escape') { k.preventDefault(); k.stopPropagation(); end(false, k.key === 'Escape'); } };
  function end(close, cancel) { removeEventListener('pointermove', move, true); removeEventListener('pointerup', up, true); removeEventListener('pointerdown', press, true); removeEventListener('keydown', key, true); S.setTool(null); const f = pts[0], l = pts.at(-1); if (cancel || pts.length < 2) return S.marks(); if (t.done) { S.marks(); const hush = q => { q.preventDefault(); q.stopPropagation(); }; addEventListener('dblclick', hush, true); setTimeout(() => removeEventListener('dblclick', hush, true), 400); return t.done(pts); } close ||= Math.hypot(l.x - f.x, l.y - f.y) < near() * 1.5; const x0 = Math.min(...pts.map(p => p.x)), y0 = Math.min(...pts.map(p => p.y)), w = Math.max(1, Math.max(...pts.map(p => p.x)) - x0), H = Math.max(1, Math.max(...pts.map(p => p.y)) - y0); App.add(t.make({ x: Math.round(x0), y: Math.round(y0), w: Math.round(w), h: Math.round(H) }, pts.map((p, i) => `${i ? 'L' : 'M'}${Math.round(p.x - x0)} ${Math.round(p.y - y0)}`).join('') + (close ? 'Z' : ''), close)); }
  addEventListener('pointermove', move, true); addEventListener('pointerup', up, true); addEventListener('pointerdown', press, true); addEventListener('keydown', key, true); show();
}
function lineDrag(e, i, col) {
  const [t] = S.targets(), tb = t.el.table, total = tb.cols.reduce((a, b) => a + b, 0), k = t.xf.w / total; let v = 0; const m = e.target;
  drag(e, (_, dx, dy) => { v = col ? Math.max(-tb.cols[i] * k + EMU * 20, i < tb.cols.length - 1 ? Math.min(dx, tb.cols[i + 1] * k - EMU * 20) : dx) : Math.max(dy, -tb.rows[i].h + EMU * 12); m.style.translate = col ? `${pos(v)}px 0` : `0 ${pos(v)}px`; }, moved => { if (moved) App.edit(p => { const f = App.find(p, t.el.id), q = f.el.table; if (col) { q.cols[i] = Math.round(q.cols[i] + v / k); if (i < q.cols.length - 1) q.cols[i + 1] = Math.round(q.cols[i + 1] - v / k); else f.el.xf.w = Math.round(f.el.xf.w + v); } else { const real = stage.querySelectorAll(`.objects .el[data-id="${t.el.id}"] tr`)[i]?.offsetHeight * EMU || q.rows[i].h; q.rows[i].h = Math.max(EMU * 12, Math.round(real + v)); } R.fit(f.el, App.ctx()); }); });
}

// What was hit: the topmost object, and which one inside its group.
const hits = e => { const d = e.target.closest?.('#stage .objects .el'); if (!d) return null; const ids = []; for (let n = d; n && n.id !== 'stage'; n = n.parentElement) if (n.classList?.contains('el')) ids.unshift(+n.dataset.id); return ids; };
scroller.addEventListener('pointerdown', e => {
  if (!App.page() || e.target.closest('.nothing')) return;
  if (e.button === 1) return; const m = e.target.closest?.('#marks i')?.dataset;
  if (e.target === scroller && (e.offsetX > scroller.clientWidth || e.offsetY > scroller.clientHeight)) return;
  if (S.tool && e.button === 0) { e.preventDefault(); TextEdit.stop(); return drawDrag(e); }
  if (App.points && App.pointDown(e, m)) return e.preventDefault();
  if (m && e.button === 0) {
    e.preventDefault(); if (m.size !== undefined) { TextEdit.stop(true); return sizeDrag(e, +m.size); } if (m.turn !== undefined) return TextEdit.stop(true), turnDrag(e); if (m.adj !== undefined) return adjustDrag(e, +m.adj); if (m.end !== undefined) return endDrag(e, +m.end); if (m.crop !== undefined) return cropDrag(e, +m.crop); if (m.col !== undefined) return TextEdit.stop(true), lineDrag(e, +m.col, true); if (m.row !== undefined) return TextEdit.stop(true), lineDrag(e, +m.row, false);
    if (m.grab !== undefined) { TextEdit.stop(true); App.onchange(); return moveDrag(e, e.ctrlKey); }
  }
  const add = e.target.closest?.('[data-add]'); if (add) { e.preventDefault(); App.sel = new Set([+add.closest('.el').dataset.id]); App.onselect?.(true); return App.run({ table: 'tableDialog', chart: 'chart', picture: 'picture' }[add.dataset.add]); }
  if (TextEdit.on && TextEdit.on.box.contains(e.target) && e.button !== 2) { if (App.maths.hit(e)) e.preventDefault(); return; } // the browser places the cursor
  if (TextEdit.on && e.button === 2 && TextEdit.on.box.contains(e.target)) return;
  const ids = hits(e), was = new Set(App.sel); if (S.crop && !ids?.includes(S.crop)) S.crop = null;
  const cell = e.target.closest?.('[data-cell]'); if (!(cell && TextEdit.on)) TextEdit.stop(); else TextEdit.stop(true); scroller.focus({ preventScroll: true }); if (e.button === 0) e.preventDefault();
  if (!ids) { if (!e.shiftKey && !e.ctrlKey && e.button === 0 || e.button === 2) App.sel.clear(); App.cells = null; S.marks(); App.onselect?.(true); if (e.button === 0) marquee(e, e.shiftKey || e.ctrlKey); return; }
  // A group is taken first; clicking again inside it takes one of its members.
  const deepest = ids.findIndex(i => was.has(i)); let id = ids[0]; if (deepest >= 0 && deepest < ids.length) id = ids[deepest]; else { const shown = ids.slice(0, -1).findLastIndex(g => [...was].some(w => App.find(App.page(), w)?.parents.some(p => p.id === g))); if (shown >= 0) id = ids[shown + 1]; }
  const inner = ids[ids.indexOf(id) + 1], toggled = (e.shiftKey || e.ctrlKey) && was.has(id), el = App.find(App.page(), id).el;
  if (!was.has(id)) { if (e.shiftKey || e.ctrlKey) App.sel.add(id); else App.sel = new Set([id]); App.cells = null; S.marks(); App.onselect?.(true); }
  if (App.painter && e.button === 0) return App.paint(id); if (App.animPainter && e.button === 0) return App.run('animPaint', id);
  if (e.button !== 0) return; if (cell && el.kind === 'table') return cellDrag(e, el, cell);
  const onText = e.target.closest('.tx') && !e.target.closest('.prompt') || e.target.closest('.prompt'), textHit = e.target.closest('.tb'), ready = el.kind === 'sp' && !e.shiftKey && !e.ctrlKey && (textHit || onText && (el.ph || el.tb));
  const click = moved => { if (moved) return; if (el.kind === 'smart' && !toggled && !e.shiftKey && !e.ctrlKey) { App.sel = new Set([id]); App.onselect?.(true); return App.smartHit(App.find(App.page(), id).el, e.target); } if (toggled) { App.sel.delete(id); S.marks(); return App.onselect?.(true); } if (e.shiftKey || e.ctrlKey) return; if (was.size > 1 && was.has(id)) { App.sel = new Set([id]); S.marks(); App.onselect?.(true); } if (inner && was.has(id)) { App.sel = new Set([inner]); S.marks(); return App.onselect?.(true); } if (ready) TextEdit.begin(id, null, e); };
  const list = S.targets(); if (!list.length) return;
  // Dragging text selects it, dragging the shape moves it: text of a selected shape takes the cursor at once.
  if (textHit && ready && was.has(id) && !textHit.closest('.prompt') && e.detail === 1 && el.tb) { }
  const from = [e.clientX, e.clientY], up = q => { removeEventListener('pointerup', up, true); const moved = Math.hypot(q.clientX - from[0], q.clientY - from[1]) >= 3, twice = !moved && !q.shiftKey && !q.ctrlKey && q.timeStamp - pressed.t < 500 && Math.hypot(q.clientX - pressed.x, q.clientY - pressed.y) < 5; pressed = { t: twice || moved ? 0 : q.timeStamp, x: q.clientX, y: q.clientY }; click(moved); if (twice) open(q); }; addEventListener('pointerup', up, true); moveDrag(e, false);
});
function cellDrag(e, el, cell) {
  const a = cell.dataset.cell.split(',').map(Number); let b = a, sel = false;
  const move = q => { const c = document.elementFromPoint(q.clientX, q.clientY)?.closest?.('[data-cell]'); if (!c || !c.closest(`.el[data-id="${el.id}"]`)) return; b = c.dataset.cell.split(',').map(Number); if (sel || b.join() !== a.join()) { sel = true; TextEdit.stop(true); App.sel = new Set([el.id]); App.cells = { id: el.id, a, b }; S.marks(); } }, up = () => { removeEventListener('pointermove', move, true); removeEventListener('pointerup', up, true); if (sel) App.onselect?.(true); };
  if (e.shiftKey && TextEdit.on) { }
  App.cells = null; TextEdit.begin(el.id, a, e); S.marks(); addEventListener('pointermove', move, true); addEventListener('pointerup', up, true);
}
// Told by time and place as well, because a press that is taken here may give no double-click of its own.
let opened = 0, pressed = { t: 0 }; const open = e => {
  if (e.timeStamp - opened < 600) return; opened = e.timeStamp;
  if (S.tool || App.points || e.target.closest('.nothing')) return; const [t] = S.targets(); if (!t || TextEdit.on) return;
  if (t.el.kind === 'chart') App.run('chartData'); else if (t.el.kind === 'smart') { if (!App.smartPane) App.run('smartPane'); else App.smartWrite(); } else if (t.el.kind === 'sp' && !isLine(t.el)) TextEdit.begin(t.el.id, null, 'all'); else if (t.el.kind === 'pic' && t.el.media) App.run('playMedia'); else if (t.el.kind === 'pic') App.showTab('picture');
}; scroller.addEventListener('dblclick', open);
scroller.addEventListener('wheel', e => { if (!e.ctrlKey) return; e.preventDefault(); S.setZoom(S.zoom * Math.exp(-e.deltaY / 400), { x: e.clientX, y: e.clientY }); }, { passive: false });
scroller.addEventListener('contextmenu', e => { if (App.page()) { e.preventDefault(); if (App.points && App.pointMenu({ x: e.clientX, y: e.clientY })) return; App.menu({ x: e.clientX, y: e.clientY }, e); } });
new ResizeObserver(() => { if (App.deck && scroller.clientWidth) { S.size(); S.marks(); } }).observe(scroller);
let tipEl; S.tip = (e, t) => { if (!t) { tipEl?.remove(); tipEl = null; return; } if (!tipEl) document.body.append(tipEl = h('div', { class: 'k-tip' })); tipEl.textContent = t; tipEl.style.left = e.clientX + 16 + 'px'; tipEl.style.top = e.clientY + 16 + 'px'; };
S.isLine = isLine; S.drag = drag; S.spot = spot; S.live = live; S.node = id => stage.querySelector(`.objects .el[data-id="${id}"]`);
})();
