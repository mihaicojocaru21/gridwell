// Editing diagrams: the commands, the text pane beside the diagram, the gallery and the ribbon tab.
(() => {
const { h, icon, clamp } = Kit, R = Render, C = App.commands, { clone } = App;
const cur = () => { const s = App.selected(); return s.length === 1 && s[0].kind === 'smart' ? s[0] : null; };
App.node = null; App.smartPane = true;
const at = s => s.nodes.findIndex(n => n.id === App.node), end = (l, i) => { let j = i + 1; while (j < l.length && l[j].lvl > l[i].lvl) j++; return j; };
/** No item more than one level below the one before it. */
const tidy = s => { let was = -1; for (const n of s.nodes) { n.lvl = clamp(n.lvl, 0, was + 1); was = n.lvl; if (!n.lvl) n.asst = false; } };
const shape = s => JSON.stringify([s.layout, s.color, s.style, s.rev, s.nodes.map(n => [n.id, n.lvl, n.asst])]);
function edit(fn, key) {
  const e = cur(); if (!e) return;
  App.edit(p => { const x = App.find(p, e.id).el, was = shape(x.smart), said = new Map(x.smart.nodes.map(n => [n.id, n.t])); if (fn(x.smart, x) === false) return false; tidy(x.smart); if (shape(x.smart) === was && (x.smart.own || !Smart.known(x.smart))) Smart.retype(x, said); else Smart.layout(x, App.ctx(p)); }, { key: key && key + e.id });
}
const moved = fn => edit(s => { const i = at(s); return i < 0 ? false : fn(s.nodes, i, s); });

// ---- Making one ----
const room = () => { const W = Math.round(App.deck.w * 2 / 3), H = Math.round(App.deck.h * .7); return { x: Math.round((App.deck.w - W) / 2), y: Math.round(App.deck.h * .2), w: W, h: H }; };
const start = el => ({ kind: 'smart', name: 'SmartArt', xf: room(), smart: el.smart });
C.smart = id => { const el = start(Smart.sample(id)); App.node = el.smart.nodes[0].id; App.smartPane = true; App.fillRoom(el, ['obj', 'dgm']); App.showTab('smart'); write(); };
/** The text of a shape or placeholder becomes a diagram in its place. */
C.toSmart = id => {
  const src = App.leaves().find(e => e.kind === 'sp' && e.text && !R.isEmpty(e.text)); if (!src) return C.smart(id); TextEdit.stop(true);
  const nodes = src.text.paras.map(p => Smart.node((p.runs || []).map(r => r.t).join('').trim(), p.p?.lvl || 0)).filter(n => n.t), smart = { ...Smart.sample(id).smart, nodes }; tidy(smart);
  App.edit(p => { const f = App.find(p, src.id), l = f.parents.at(-1)?.kids || p.els, xf = clone(App.abs(f.el, [], App.ctx(p))); delete xf.rot; const big = xf.h > 9e5 ? xf : { ...xf, h: Math.round(xf.w * .5) }; const n = { id: src.id, name: 'SmartArt ' + src.id, kind: 'smart', xf: big, smart, ...(f.el.ph && !f.parents.length && { ph: f.el.ph }) }; Smart.layout(n, App.ctx(p)); l[l.indexOf(f.el)] = n; p.anims = p.anims?.filter(a => a.el !== src.id || a.para === undefined); App.sel = new Set([src.id]); App.node = null; }); App.onselect(true);
};
C.smartDialog = async convert => {
  let pick = 'default', group = 'All'; const ctx = App.ctx(), groups = ['All', ...new Set(Smart.LAYOUTS.map(l => l.group))], side = h('div', { class: 'smart-groups' }), list = h('div', { class: 'smart-list' }), view = h('div', { class: 'smart-view' });
  const draw = () => {
    side.replaceChildren(...groups.map(g => h('button', { type: 'button', class: 'k-item', 'aria-pressed': String(g === group), onclick: () => { group = g; if (g !== 'All' && Smart.info(pick).group !== g) pick = Smart.LAYOUTS.find(l => l.group === g).id; draw(); } }, g)));
    list.replaceChildren(...Smart.LAYOUTS.filter(l => group === 'All' || l.group === group).map(l => h('button', { type: 'button', class: 'k-tile', 'data-id': l.id, 'data-tip': l.label, 'aria-label': l.label, 'aria-pressed': String(l.id === pick), onclick: () => { pick = l.id; draw(); list.querySelector('[aria-pressed=true]').focus(); }, ondblclick: () => side.closest('form').requestSubmit() }, picture(l.id, ctx))));
    const l = Smart.info(pick); view.replaceChildren(picture(pick, ctx, 224), h('h3', {}, l.label), h('p', {}, l.about));
  };
  draw(); const ok = await Kit.dialog({ title: convert ? 'Convert to SmartArt' : 'Choose a SmartArt graphic', wide: true, body: h('div', { class: 'smart-dialog' }, side, list, view), buttons: [{ label: 'OK', value: () => pick, primary: true }, { label: 'Cancel' }] });
  if (ok) convert ? C.toSmart(ok) : C.smart(ok);
};
const blank = id => Smart.starter(id).map(n => ({ ...n, t: ' ' })), picture = (id, ctx, w = 88, color, style, nodes) => Smart.tile(Smart.sample(id, color, style, nodes || blank(id), 3840000, 2400000), ctx, w);

// ---- Changing it ----
C.smartLayout = id => edit(s => { s.layout = id; }); C.smartColor = id => edit(s => { s.color = id; }); C.smartStyle = id => edit(s => { s.style = id; }); C.smartRev = v => edit(s => { s.rev = !!v; });
C.smartAdd = where => { const n = Smart.node(); edit(s => {
  const l = s.nodes; let i = at(s); if (i < 0) { if (!l.length) { l.push(n); return; } i = l.length - 1; while (i > 0 && l[i].lvl > (where === 'below' || where === 'asst' ? 0 : l.at(-1).lvl)) i--; } const c = l[i];
  if (where === 'before') l.splice(i, 0, Object.assign(n, { lvl: c.lvl })); else if (where === 'above') { for (let j = i, e = end(l, i); j < e; j++) l[j].lvl++; l.splice(i, 0, Object.assign(n, { lvl: c.lvl - 1 })); }
  else if (where === 'below') l.splice(end(l, i), 0, Object.assign(n, { lvl: c.lvl + 1 })); else if (where === 'asst') l.splice(i + 1, 0, Object.assign(n, { lvl: c.lvl + 1, asst: true })); else l.splice(end(l, i), 0, Object.assign(n, { lvl: c.lvl }));
}); App.node = n.id; Stage.marks(); App.state(); write(); };
C.smartDemote = () => moved((l, i) => { if (!i || l[i].lvl > l[i - 1].lvl) return false; for (let j = i, e = end(l, i); j < e; j++) l[j].lvl++; });
C.smartPromote = () => moved((l, i) => { if (!l[i].lvl) return false; l[i].asst = false; for (let j = i, e = end(l, i); j < e; j++) l[j].lvl--; });
const before = (l, i) => { for (let j = i - 1; j >= 0 && l[j].lvl >= l[i].lvl; j--) if (l[j].lvl === l[i].lvl) return j; return -1; };
C.smartUp = () => moved((l, i) => { const j = before(l, i); if (j < 0) return false; l.splice(j, 0, ...l.splice(i, end(l, i) - i)); });
C.smartDown = () => moved((l, i) => { const e = end(l, i); if (e >= l.length || l[e].lvl !== l[i].lvl) return false; const m = l.splice(i, e - i); l.splice(end(l, i), 0, ...m); });
C.smartDelete = () => { let next; moved((l, i, s) => { if (l.length < 2) { l[0].t = ''; return; } l.splice(i, 1); if (l[i]?.lvl > 0 && !i) l[0].lvl = 0; next = l[Math.max(0, i - 1)].id; }); if (next) App.node = next; Stage.marks(); };
C.smartPane = () => { App.smartPane = !App.smartPane; Stage.marks(); App.state(); if (App.smartPane) write(); };
/** A drawn shape with its colours written out, so that it no longer needs the diagram's style. */
function plain(k, ctx) {
  const { ids, raw, style: s, ...e } = clone(k); if (!s) return e;
  const mix = (f, c) => { const put = q => q?.c === 'phClr' ? { c: c.c, m: [...(c.m || []), ...(q.m || [])] } : q; return f && { ...f, ...(f.c && { c: put(f.c) }), ...(f.stops && { stops: f.stops.map(g => ({ ...g, c: put(g.c) })) }) }; };
  e.fill ||= s.fill > 0 && s.fillc ? mix(ctx.theme.fills?.[s.fill % 1000 - 1] || { t: 'solid', c: { c: 'phClr' } }, s.fillc) : { t: 'none' };
  if (!e.line?.fill) e.line = s.line > 0 && s.linec ? { ...e.line, w: e.line?.w ?? ctx.theme.lines?.[s.line - 1]?.w ?? 12700, fill: { t: 'solid', c: s.linec } } : { ...e.line, fill: { t: 'none' } };
  if (e.text && s.fontc) for (const p of e.text.paras || []) { for (const r of p.runs || []) r.p = { fill: { t: 'solid', c: s.fontc }, ...r.p }; p.end = { fill: { t: 'solid', c: s.fontc }, ...p.end }; }
  e.name = Shapes.name(e.geom?.name === 'custom' ? 'line' : e.geom?.name || 'rect'); return e;
}
C.smartShapes = () => { const e = cur(); if (!e) return; App.edit(p => { const f = App.find(p, e.id), l = f.parents.at(-1)?.kids || p.els, ctx = App.ctx(p); let id = App.newId(p); const kids = f.el.kids.map(k => { const x = plain(k, ctx); x.id = id; x.name += ' ' + id++; return x; }); l[l.indexOf(f.el)] = { id: e.id, name: 'Group ' + e.id, kind: 'group', xf: { ...R.place(f.el, ctx) }, ch: { ...f.el.ch }, kids }; }); App.node = null; App.onselect(true); };
C.smartText = () => { const e = cur(); if (!e) return; App.edit(p => { const f = App.find(p, e.id), l = f.parents.at(-1)?.kids || p.els; l[l.indexOf(f.el)] = { id: e.id, name: 'Text ' + e.id, kind: 'sp', ...(f.el.ph ? { ph: f.el.ph } : { tb: true, geom: { name: 'rect' }, fill: { t: 'none' } }), xf: { ...R.place(f.el, App.ctx(p)) }, text: { body: { wrap: 'square', fit: 'shrink' }, paras: e.smart.nodes.map(n => ({ p: { ...(n.lvl && { lvl: Math.min(8, n.lvl) }), ...(!f.el.ph && { ...TextEdit.LIST.char, ml: 285750 * (n.lvl + 1) }) }, runs: n.t ? [{ t: n.t }] : [] })) } }; R.fit(l.find(x => x.id === e.id), App.ctx(p)); }); App.node = null; App.onselect(true); };
const gone = C.delete; C.delete = () => { const e = cur(); return e && App.node && App.smartOk(e) && !TextEdit.on ? C.smartDelete() : gone(); };
App.smartOk = e => !!e && Smart.known(e.smart);

// ---- The text pane ----
const list = h('div', { class: 'rows', role: 'list' }), foot = h('div', { class: 'what' }), box = h('div', { class: 'smart-pane', role: 'dialog', 'aria-label': 'Text pane' }, h('header', {}, 'Type your text here', h('button', { class: 'k-cmd', 'aria-label': 'Close', 'data-tip': 'Close', onclick: () => { C.smartPane(); Stage.el.focus(); } }, icon('close'))), list, foot); box.hidden = true; document.body.append(box);
const rows = new Map(), grow = t => { t.style.height = 'auto'; t.style.height = t.scrollHeight + 'px'; };
const write = (caret, now) => (now ? f => f() : requestAnimationFrame)(() => { const r = rows.get(App.node) || rows.get(cur()?.smart.nodes[0]?.id); if (!r || box.hidden) return; r.t.focus(); if (caret !== undefined) r.t.setSelectionRange(caret, caret); else if (now) r.t.select(); }); App.smartWrite = write;
function row(id) {
  const t = h('textarea', { rows: 1, placeholder: '[Text]', 'aria-label': 'Item text', spellcheck: 'false' }), el = h('div', { class: 'item', role: 'listitem' }, h('i', { class: 'dot' }), t), r = { t, el };
  t.oninput = () => { const v = t.value.replace(/\n/g, '\v'); edit(s => { const n = s.nodes.find(n => n.id === id); if (n) n.t = v; }, 'smart' + id); };
  t.onfocus = () => { if (App.node === id && App.focus !== 'slides') return; App.focus = 'stage'; App.node = id; Stage.marks(); App.state(); };
  t.onpaste = e => { const l = e.clipboardData.getData('text/plain').replace(/\r/g, '').replace(/\n+$/, '').split('\n'), el = cur(); if (l.length < 2 || !App.smartOk(el)) return; e.preventDefault(); const a = t.selectionStart, z = t.selectionEnd; let last; edit(s => { const i = s.nodes.findIndex(n => n.id === id), n = s.nodes[i], tail = n.t.slice(z), more = l.slice(1).filter(x => x.trim()).map(x => Smart.node(x.trim(), n.lvl + /^\t*/.exec(x)[0].length)); n.t = n.t.slice(0, a) + l[0].trim(); if (more.length) more.at(-1).t += tail; s.nodes.splice(i + 1, 0, ...more); last = more.at(-1) || n; }); App.node = last.id; Stage.marks(); write(last.t.length); };
  t.onkeydown = e => {
    const el = cur(); if (!el) return; const l = el.smart.nodes, i = l.findIndex(n => n.id === id), a = t.selectionStart, z = t.selectionEnd, ok = App.smartOk(el), done = () => { e.preventDefault(); e.stopPropagation(); }, ctrl = e.ctrlKey || e.metaKey, to = (n, c) => { if (l[n]) { App.node = l[n].id; Stage.marks(); write(c); } };
    if (ctrl && /^[zy]$/i.test(e.key)) { done(); const back = id; e.key.toLowerCase() === 'z' && !e.shiftKey ? App.undo() : App.redo(); if (cur()) { App.node = cur().smart.nodes.some(n => n.id === back) ? back : cur().smart.nodes.at(-1)?.id; Stage.marks(); write(); } return; }
    if (e.key === 'Escape') { done(); return Stage.el.focus(); }
    if (e.key === 'Enter' && !e.shiftKey) { done(); if (!ok) return; App.breakUndo(); const n = Smart.node(t.value.slice(z).replace(/\n/g, '\v'), l[i].lvl); edit(s => { const q = s.nodes[i]; q.t = q.t.slice(0, a); s.nodes.splice(i + 1, 0, n); }); App.node = n.id; Stage.marks(); return write(0); }
    if (e.key === 'Tab') { done(); if (ok) { C[e.shiftKey ? 'smartPromote' : 'smartDemote'](); write(a); } return; }
    if (e.key === 'Backspace' && !a && !z && ok) { if (!i) { if (l[0].t || l.length < 2) return; done(); edit(s => { s.nodes.shift(); }); return to(1, 0); } done(); const was = l[i - 1].t.length; edit(s => { s.nodes[i - 1].t += s.nodes[i].t; s.nodes.splice(i, 1); }); App.node = l[i - 1].id; Stage.marks(); return write(was); }
    if (e.key === 'Delete' && a === z && a === t.value.length && l[i + 1] && ok) { done(); edit(s => { s.nodes[i].t += s.nodes[i + 1].t; s.nodes.splice(i + 1, 1); }); return write(a); }
    if (e.altKey && e.shiftKey && /^Arrow(Up|Down)$/.test(e.key)) { done(); C[e.key === 'ArrowUp' ? 'smartUp' : 'smartDown'](); return write(a); }
    if (e.key === 'ArrowUp' && !t.value.slice(0, a).includes('\n') && i) { done(); return to(i - 1, Math.min(a, l[i - 1].t.length)); }
    if (e.key === 'ArrowDown' && !t.value.slice(z).includes('\n') && l[i + 1]) { done(); return to(i + 1, Math.min(a, l[i + 1].t.length)); }
  };
  return r;
}
/** Brings the pane in line with the diagram, and puts it beside its frame. Returns the marks to draw on the slide. */
App.smartMarks = targets => {
  const t = targets.length === 1 && targets[0].el.kind === 'smart' ? targets[0] : null, s = t?.el.smart; if (!t) { box.hidden = true; if (!targets.length || targets.length > 1) App.node = null; rows.clear(); return []; }
  if (!s.nodes.some(n => n.id === App.node)) App.node = null; const b = document.querySelector('#sheet').getBoundingClientRect(), v = Stage.el.getBoundingClientRect(), z = Stage.zoom, x = b.left + R.px(t.xf.x) * z, y = b.top + R.px(t.xf.y) * z, hh = R.px(t.xf.h) * z;
  box.hidden = !App.smartPane || App.view === 'sorter' || App.view === 'notes' || document.body.classList.contains('dragging') || !!Show.on;
  if (!box.hidden) {
    const had = document.activeElement, focus = box.contains(had) && had, c = focus && [had.selectionStart, had.selectionEnd]; if (list.key !== t.el.id) { rows.clear(); list.key = t.el.id; }
    const max = Smart.info(s.layout)?.max || Infinity, on = []; let tops = 0; for (const n of s.nodes) { let r = rows.get(n.id); if (!r) rows.set(n.id, r = row(n.id)); if (!n.lvl) tops++; r.el.style.paddingLeft = 8 + n.lvl * 20 + 'px'; r.el.className = 'item' + (n.id === App.node ? ' on' : '') + (tops > max ? ' off' : '') + (n.asst ? ' asst' : ''); const w = n.t.replace(/\v/g, '\n'); if (r.t.value !== w) r.t.value = w; on.push(r); }
    for (const id of [...rows.keys()]) if (!s.nodes.some(n => n.id === id)) rows.delete(id);
    if (on.length !== list.children.length || on.some((r, i) => list.children[i] !== r.el)) { list.replaceChildren(...on.map(r => r.el)); if (focus?.isConnected) { focus.focus(); focus.setSelectionRange(...c); } } on.forEach(r => grow(r.t));
    foot.textContent = !Smart.known(s) ? 'Only the words of this layout can be changed here. Choose another layout to change its items' : tops > max ? `This layout shows the first ${max} items` : Smart.info(s.layout).label;
    const w = box.offsetWidth, H = Math.min(Math.max(hh, 220), v.height - 16); box.style.height = H + 'px'; box.style.left = clamp(x - w - 24 > 8 ? x - w - 24 : 8, 8, innerWidth - w - 8) + 'px'; box.style.top = clamp(y, v.top + 8, Math.max(v.top + 8, v.bottom - H - 8)) + 'px';
  }
  const kx = t.xf.w / (t.el.ch?.w || t.xf.w), ky = t.xf.h / (t.el.ch?.h || t.xf.h), out = [];
  if (App.node) t.el.kids?.forEach((k, i) => { if (!out.length && k.xf && Smart.idsOf(t.el, i).includes(App.node)) out.push(h('div', { class: 'frame node', style: { left: R.px(t.xf.x + k.xf.x * kx) * z + 'px', top: R.px(t.xf.y + k.xf.y * ky) * z + 'px', width: R.px(k.xf.w * kx) * z + 'px', height: R.px(k.xf.h * ky) * z + 'px', transform: k.xf.rot ? `rotate(${k.xf.rot / 6e4}deg)` : '' } })); });
  return out;
};
Stage.el.addEventListener('scroll', () => { if (!box.hidden) Stage.marks(); });
/** Clicking a drawn shape takes the item it shows. */
App.smartHit = (el, target) => { const part = target?.closest('.part'), i = part ? +part.dataset.part : -1, ids = i < 0 ? [] : Smart.idsOf(el, i), p = +(target.closest('[data-p]')?.dataset.p || 0); App.node = ids[p] || ids[0] || null; Stage.marks(); App.state(); };

// ---- The ribbon ----
const now = () => cur()?.smart, words = s => s?.nodes.slice(0, 12);
Smart.tab = ({ big, small, toggle, run, arrangeGroup, sizeGroup }) => ({ id: 'smart', label: 'SmartArt', context: true, groups: [
  { label: 'Create graphic', items: [big('smartAdd', 'Add shape', 'add', { split: true, run: run('smartAdd'), menu: () => addMenu(run) }), { rows: [[toggle('smartPane', 'Text pane', 'bullets', run('smartPane')), small('smartPromote', 'Promote', 'outdent', { keys: 'Shift+Tab' }), small('smartUp', 'Move up', 'up')], [toggle('smartRev', 'Right to left', 'swap', v => App.run('smartRev', v)), small('smartDemote', 'Demote', 'indent', { keys: 'Tab' }), small('smartDown', 'Move down', 'down')]] }] },
  { label: 'Layouts', items: [{ type: 'gallery', id: 'smartLayout', label: 'Layouts', show: 3, cols: 4, items: () => { const s = now(); return s ? Smart.LAYOUTS.map(l => ({ value: l.id, label: l.label, tile: () => picture(l.id, App.ctx(), 80, s.color, s.style) })) : []; } }] },
  { label: 'SmartArt styles', items: [big('smartColor', 'Change colours', 'color', { flyout: () => { const s = now(), tile = c => h('button', { class: 'k-tile', 'data-tip': c.label, 'aria-label': c.label, 'aria-pressed': String(c.id === s.color), onclick: () => { Kit.closePops(); App.run('smartColor', c.id); } }, picture(Smart.known(s) ? s.layout : 'default', App.ctx(), 72, c.id, s.style, words(Smart.known(s) ? s : null))); return h('div', { class: 'smart-colors' }, h('h6', {}, 'Colourful'), h('div', { class: 'k-tiles', style: { '--cols': 3 } }, tile(Smart.COLORS[0])), h('h6', {}, 'Theme colours'), h('div', { class: 'k-tiles', style: { '--cols': 6 } }, Smart.COLORS.slice(1).map(tile))); } }),
    { type: 'gallery', id: 'smartStyle', label: 'SmartArt styles', show: 3, cols: 3, items: () => { const s = now(); return s ? Smart.STYLES.map(q => ({ value: q.id, label: q.label, tile: () => picture(Smart.known(s) ? s.layout : 'default', App.ctx(), 80, s.color, q.id) })) : []; } }] },
  { label: 'Convert', items: [big('smartConvert', 'Convert', 'shapes', { menu: [{ label: 'Convert to shapes', run: run('smartShapes') }, { label: 'Convert to text', run: run('smartText') }] })] }, { label: 'Accessibility', items: [big('altText', 'Alt text', 'comment')] }, arrangeGroup, sizeGroup()] });
const addMenu = run => { const s = now(), i = s ? at(s) : -1; return [{ label: 'Add shape after', run: run('smartAdd', 'after') }, { label: 'Add shape before', run: run('smartAdd', 'before') }, { label: 'Add shape above', disabled: i < 0 || !s.nodes[i].lvl, run: run('smartAdd', 'above') }, { label: 'Add shape below', run: run('smartAdd', 'below') }, { label: 'Add assistant', disabled: s?.layout !== 'orgChart1', run: run('smartAdd', 'asst') }]; };
Smart.menu = run => { const ok = App.smartOk(cur()); return [{ label: 'Edit text', icon: 'edit', run: () => { App.smartPane = true; Stage.marks(); write(); } }, { label: 'Add shape', disabled: !ok, items: ok ? addMenu(run) : [] }, { label: 'Change layout', items: Smart.LAYOUTS.map(l => ({ label: l.label, checked: l.id === now().layout, run: run('smartLayout', l.id) })) }, { label: 'Convert to shapes', run: run('smartShapes') }, { label: 'Convert to text', run: run('smartText') }, '-']; };
Smart.convertMenu = run => [...Smart.LAYOUTS.map(l => ({ label: l.label, run: run('toSmart', l.id) })), '-', { label: 'More SmartArt graphics…', run: run('smartDialog', true) }, { label: 'Timeline made of shapes', run: run('graphic', 'timeline') }];
Smart.state = set => {
  const e = cur(), s = e?.smart; if (!s) return; const ok = App.smartOk(e), i = at(s), l = s.nodes, off = v => ({ disabled: !ok || v });
  Object.assign(set, { smartAdd: off(false), smartPane: { on: App.smartPane }, smartRev: { on: s.rev, ...off(!Smart.turns(s.layout)) }, smartPromote: off(i < 0 || !l[i].lvl), smartDemote: off(i < 1 || l[i].lvl > l[i - 1].lvl), smartUp: off(i < 0 || before(l, i) < 0), smartDown: off(i < 0 || end(l, i) >= l.length || l[end(l, i)].lvl !== l[i].lvl), smartConvert: { disabled: !e.kids?.length }, smartLayout: { value: s.layout, key: s.color + s.style + JSON.stringify(App.ctx().theme.colors) }, smartStyle: { value: s.style, key: s.layout + s.color + JSON.stringify(App.ctx().theme.colors) } });
};
})();
