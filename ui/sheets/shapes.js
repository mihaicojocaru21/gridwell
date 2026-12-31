// Shapes, lines and text boxes over the cells. The outlines come from ui/slides/shapes.js.
const chosenShape = () => chosen?.shape !== undefined ? info.shapes[chosen.shape] : null;
const setShape = (patch, i = chosen.shape) => task('set_shape', { index: i, shape: { ...info.shapes[i], ...patch } });
const isLine = o => Shapes.isLine(o.kind);
const plainHex = c => c && c.replace('#', '').toUpperCase();

/** Draws a shape into its box, at the size it has at 100%. */
function drawShape(body, o) {
  const svg = (n, a) => { const e = document.createElementNS('http://www.w3.org/2000/svg', n); for (const [k, v] of Object.entries(a)) e.setAttribute(k, v); return e; };
  const stroke = o.line ? { stroke: '#' + o.line, 'stroke-width': o.weight * 4 / 3 } : { stroke: 'none' }, g = svg('svg', { width: o.w, height: o.h }), flip = `${o.flip_h ? -1 : 1} ${o.flip_v ? -1 : 1}`, paths = svg('g', { transform: `translate(${o.w / 2} ${o.h / 2}) scale(${flip}) translate(${-o.w / 2} ${-o.h / 2})` });
  for (const p of Shapes.paths({ name: o.kind, adj: o.adj }, o.w, o.h)) {
    const line = p.fill === false || isLine(o);
    if (isLine(o)) paths.append(svg('path', { d: p.d, fill: 'none', stroke: 'transparent', 'stroke-width': 12 }));
    paths.append(svg('path', { d: p.d, fill: line || !o.fill ? 'none' : '#' + o.fill, ...stroke }));
  }
  if (o.arrow && o.line) {
    const s = Math.max(2, o.weight * 4 / 3) * 3, a = Math.atan2(o.h, o.w), at = (d, side) => `${o.w - Math.cos(a) * d - Math.sin(a) * side} ${o.h - Math.sin(a) * d + Math.cos(a) * side}`;
    paths.append(svg('path', { d: `M${o.w} ${o.h}L${at(s, s / 2)}L${at(s, -s / 2)}Z`, fill: '#' + o.line }));
  }
  g.append(paths);
  const [x0, y0, x1, y1] = Shapes.textBox({ name: o.kind, adj: o.adj }, o.w, o.h);
  const text = isLine(o) ? null : h('div', { class: 'words', style: { left: x0 * o.w + 'px', top: y0 * o.h + 'px', width: (x1 - x0) * o.w + 'px', height: (y1 - y0) * o.h + 'px', color: '#' + o.color, fontSize: o.size * 4 / 3 + 'px', fontWeight: o.bold ? 700 : 400, fontStyle: o.italic ? 'italic' : 'normal', textAlign: { l: 'left', ctr: 'center', r: 'right' }[o.align], alignContent: { t: 'start', ctr: 'center', b: 'end' }[o.valign] } }, o.text);
  body.replaceChildren(g, ...text ? [text] : []);
  body.style.transform = `rotate(${o.rot}deg)`;
}

/** Typing in a shape; it is saved when the focus leaves. */
function editShape(i, start) {
  const o = info.shapes[i], words = grid.querySelector(`.shape[data-shape="${i}"] .words`);
  if (!o || !words || info.protected && !info.guard.allow.includes('objects')) return;
  Object.assign(words, { contentEditable: 'plaintext-only', textContent: start ?? o.text });
  words.focus({ preventScroll: true });
  getSelection().selectAllChildren(words); if (start !== undefined) getSelection().collapseToEnd();
  let over = false;
  const done = save => { if (over) return; over = true; const text = words.innerText.replace(/\n$/, ''); drawnObjects = ''; if (save && text !== o.text) setShape({ text }, i); else drawObjects(); };
  words.addEventListener('keydown', e => { e.stopPropagation(); if (e.key === 'Escape') { e.preventDefault(); done(true); focusGrid(); } });
  for (const n of ['pointerdown', 'dblclick', 'contextmenu', 'cut', 'copy', 'paste', 'input', 'beforeinput', 'keyup']) words.addEventListener(n, e => e.stopPropagation());
  words.addEventListener('blur', () => done(true));
}

async function addShape(kind, more = {}) {
  const line = Shapes.isLine(kind), x = clamp(left[at.c] + 24, scroll.scrollLeft + frozen().w + 8, scroll.scrollLeft + Math.max(8, scroll.clientWidth - 260 * Z)), y = clamp(topOf(at.r) + 24, scroll.scrollTop + frozen().h + 8, scroll.scrollTop + Math.max(8, scroll.clientHeight - 160 * Z));
  const r = await task('set_shape', { index: null, shape: { kind, w: 160, h: line ? 60 : 90, fill: line ? null : '4472C4', line: line ? '4472C4' : '2F528F', weight: line ? 1.5 : 1, size: 11, color: 'FFFFFF', align: 'ctr', valign: 'ctr', ...more, ...anchor(x, y) } });
  if (r.ok) { const i = info.shapes.length - 1; choose({ shape: i }); if (more.boxed) setTimeout(() => editShape(i)); }
  return r;
}
const tileName = (kind, more) => more ? 'Arrow' : isLine({ kind }) ? 'Line' : Shapes.name(kind);
const shapeTile = (kind, on, more) => h('button', { type: 'button', 'aria-label': tileName(kind, more), 'data-tip': tileName(kind, more), onclick: () => { closePops(); on(kind); } }, (() => { const b = h('div'); drawShape(b, { kind, adj: {}, w: 22, h: 18, fill: null, line: '888888', weight: 1, rot: 0, text: '', ...more }); return b; })());
const shapeFlyout = on => h('div', { class: 'styles shapelist' }, on ? null : [h('h6', {}, 'Lines'), h('div', {}, shapeTile('straightConnector1', k => addShape(k)), shapeTile('straightConnector1', k => addShape(k, { arrow: true }), { arrow: true }))],
  Object.entries(Shapes.GROUPS).flatMap(([name, l]) => [h('h6', {}, name), h('div', {}, l.map(k => shapeTile(k, on || (k => addShape(k)))))]));

const shapeTab = () => ({ id: 'shape', label: 'Shape format', context: true, groups: [
  { label: 'Shape', items: [big('shapeText', 'Edit text', 'edit'), big('shapeKind', 'Change shape', 'shapes', { flyout: () => shapeFlyout(kind => setShape({ kind, adj: {} })) })] },
  { label: 'Shape styles', items: [{ type: 'color', id: 'shapeFill', label: 'Shape fill', icon: 'fill', value: '#4472c4', none: 'No fill' }, { type: 'color', id: 'shapeLine', label: 'Shape outline', icon: 'color', value: '#2f528f', none: 'No outline' }, big('shapeWeight', 'Weight', 'weightI', { menu: () => [.25, .5, .75, 1, 1.5, 2.25, 3, 4.5, 6].map(n => ({ label: `${n} pt`, checked: chosenShape().weight === n, run: () => setShape({ weight: n, line: chosenShape().line || '000000' }) })) })] },
  { label: 'Text', items: [{ rows: [[cmd('shape:bold', 'Bold', 'bold', '', { toggle: true }), cmd('shape:italic', 'Italic', 'italic', '', { toggle: true }), { type: 'color', id: 'shapeColor', label: 'Text colour', icon: 'fontColor', value: '#ffffff', none: '' }, small('shapeSize', 'Text size', 'edit', { menu: () => [8, 9, 10, 11, 12, 14, 16, 18, 20, 24, 28, 36, 48].map(n => ({ label: String(n), checked: chosenShape().size === n, run: () => setShape({ size: n }) })) })],
    [['l', 'Align left', 'alignLeft'], ['ctr', 'Centre', 'alignCenter'], ['r', 'Align right', 'alignRight']].map(([v, l, i]) => cmd('shapeAlign:' + v, l, i, '', { toggle: true })).concat([['t', 'Top', 'top'], ['ctr', 'Middle', 'middle'], ['b', 'Bottom', 'bottom']].map(([v, l, i]) => cmd('shapeV:' + v, l, i, '', { toggle: true })))] }] },
  { label: 'Arrange', items: [big('shapeTurn', 'Rotate', 'redo', { menu: () => [{ label: 'Rotate right 90°', run: () => setShape({ rot: chosenShape().rot + 90 }) }, { label: 'Rotate left 90°', run: () => setShape({ rot: chosenShape().rot - 90 }) }, { label: 'Flip horizontally', run: () => setShape({ flip_h: !chosenShape().flip_h }) }, { label: 'Flip vertically', run: () => setShape({ flip_v: !chosenShape().flip_v }) }, '-', { label: 'Size and rotation…', run: () => shapeSize() }] }), big('deleteObject', 'Delete', 'delete')] },
] });
async function shapeSize() {
  const o = chosenShape(), f = await form({ title: 'Size and rotation', fields: [{ id: 'w', label: 'Width, in pixels', type: 'number', value: o.w, min: 0, max: 4000 }, { id: 'h', label: 'Height, in pixels', type: 'number', value: o.h, min: 0, max: 4000 }, { id: 'rot', label: 'Rotation, in degrees', type: 'number', value: o.rot }] });
  if (f) setShape({ w: Math.max(0, Math.round(+f.w)), h: Math.max(0, Math.round(+f.h)), rot: Math.round(+f.rot) });
}
const shapeCommands = {
  textBox: () => addShape('rect', { boxed: true, fill: 'FFFFFF', line: 'BFBFBF', weight: .75, color: '000000', align: 'l', valign: 't' }),
  shapeText: () => editShape(chosen.shape), shapeFill: c => setShape({ fill: plainHex(c) }), shapeLine: c => setShape({ line: plainHex(c) }), shapeColor: c => setShape({ color: plainHex(c) || '000000' }),
  ...Object.fromEntries(['bold', 'italic'].map(k => ['shape:' + k, () => setShape({ [k]: !chosenShape()[k] })])),
  ...Object.fromEntries(['l', 'ctr', 'r'].map(v => ['shapeAlign:' + v, () => setShape({ align: v })])), ...Object.fromEntries(['t', 'ctr', 'b'].map(v => ['shapeV:' + v, () => setShape({ valign: v })])),
};
/** The Home tab's looks go to the chosen shape, as in Excel. */
function formatShape(p) {
  const set = {}, AL = { left: 'l', center: 'ctr', right: 'r' }, V = { top: 't', middle: 'ctr', bottom: 'b' };
  for (const k of ['bold', 'italic']) if (k in p) set[k] = !chosenShape()[k];
  if (p.size) set.size = p.size / 10;
  if ('color' in p) set.color = plainHex(p.color) || '000000';
  if ('fill' in p) set.fill = plainHex(p.fill) || null;
  if ('align' in p) set.align = AL[p.align] || 'l';
  if ('valign' in p) set.valign = V[p.valign] || 'b';
  return Object.keys(set).length ? setShape(set) : { ok: false };
}
function showShape() {
  const o = chosenShape(), line = o && isLine(o);
  ribbon.context('shape', !!o, !!o);
  if (!o) return;
  const css = c => c && '#' + c.toLowerCase();
  ribbon.set({ shapeFill: { value: css(o.fill), disabled: line }, shapeLine: { value: css(o.line) }, shapeColor: { value: css(o.color), disabled: line }, shapeText: { disabled: line }, shapeKind: { disabled: line }, shapeSize: { disabled: line }, 'shape:bold': { on: o.bold, disabled: line }, 'shape:italic': { on: o.italic, disabled: line }, ...Object.fromEntries(['l', 'ctr', 'r'].map(v => ['shapeAlign:' + v, { on: o.align === v, disabled: line }])), ...Object.fromEntries(['t', 'ctr', 'b'].map(v => ['shapeV:' + v, { on: o.valign === v, disabled: line }])) });
}
const shapeMenu = i => [!isLine(info.shapes[i]) && { label: 'Edit text', icon: 'edit', run: () => editShape(i) }, { label: 'Size and rotation…', run: () => shapeSize() }, { label: 'Duplicate', icon: 'copy', run: () => copyShape(i) }, '-', { label: 'Delete', icon: 'delete', run: deleteChosen }].filter(Boolean);
async function copyShape(i) { const o = info.shapes[i], r = await task('set_shape', { index: null, shape: { ...o, ...anchor(left[o.c] + (o.dx + 16) * Z, topOf(o.r) + (o.dy + 16) * Z) } }); if (r.ok) choose({ shape: info.shapes.length - 1 }); }
