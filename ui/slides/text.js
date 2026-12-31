// Typing inside shapes and table cells. The model is always the truth: each key changes the model, then the text is drawn again.
// A position is a number counting characters through all paragraphs, with one for each paragraph's end.
(() => {
const R = Render, { clone, same } = App;
const rl = r => r.fld || r.x ? 1 : r.t.length, pl = p => (p.runs || []).reduce((a, r) => a + rl(r), 0), total = ps => ps.reduce((a, p) => a + pl(p) + 1, -1);
const at = (ps, o) => { for (let i = 0; i < ps.length; i++) { const n = pl(ps[i]); if (o <= n || i === ps.length - 1) return [i, Math.min(o, n)]; o -= n + 1; } return [0, 0]; };
const start = (ps, i) => ps.slice(0, i).reduce((a, p) => a + pl(p) + 1, 0);
/** Splits runs so that a run begins at o, and returns its index. */
function cut(p, o) { p.runs ||= []; for (let i = 0; i < p.runs.length; i++) { const r = p.runs[i], n = rl(r); if (o <= 0) return i; if (o < n) { p.runs.splice(i, 1, { ...r, t: r.t.slice(0, o) }, { ...clone(r), t: r.t.slice(o) }); return i + 1; } o -= n; } return p.runs.length; }
function tidy(p) { const out = []; for (const r of p.runs || []) { const q = out.at(-1); if (!r.fld && !r.x && !r.t) continue; if (q && !q.fld && !q.x && !r.fld && !r.x && same(q.p || {}, r.p || {})) q.t += r.t; else out.push(r); } if (!out.length && p.runs?.length && !p.end) p.end = clone(p.runs[0].p); p.runs = out; return p; }
const propsAt = (ps, o) => { const [i, n] = at(ps, o), p = ps[i]; let k = n; for (const r of p.runs || []) { if (k <= rl(r) && (k > 0 || n === 0)) return clone(r.p || {}); k -= rl(r); } return clone(p.runs?.at(-1)?.p || p.end || {}); };
/** Replaces a..b by paragraphs; the first joins what is before it and the last what is after. */
function splice(ps, a, b, add) {
  const [i, m] = at(ps, a), [j, n] = at(ps, b), P = ps[i], Q = i === j ? { ...clone(P) } : ps[j], head = { ...P, runs: [...(P.runs || [])] }, tail = { ...Q, runs: clone(Q.runs || []) };
  head.runs = head.runs.slice(0, cut(head, m)); tail.runs = tail.runs.slice(cut(tail, n));
  if (add.length === 1) ps.splice(i, j - i + 1, tidy({ ...head, ...(a === b || pl(head) || !add[0].p ? {} : { p: head.p }), runs: [...head.runs, ...add[0].runs, ...tail.runs] }));
  else ps.splice(i, j - i + 1, tidy({ ...head, runs: [...head.runs, ...add[0].runs] }), ...add.slice(1, -1).map(tidy), tidy({ ...tail, p: add.at(-1).p || clone(head.p), runs: [...add.at(-1).runs, ...tail.runs] }));
}
const plain = (ps, a, b) => { let s = ''; ps.forEach((p, i) => { s += (i ? '\n' : '') + (p.runs || []).map(r => r.fld || r.x ? '\uFFFC' : r.t.replace(/\v/g, '\n')).join(''); }); return s.slice(a, b).replace(/\uFFFC/g, ''); };
/** Formats characters a..b, or whole paragraphs with their empty ends when `all`. */
const strip = (o, patch, p) => { if (typeof patch === 'function') patch = patch(o, p); for (const k in patch) if (patch[k] === null || patch[k] === undefined) delete o[k]; else o[k] = clone(patch[k]); return o; };
function format(ps, a, b, patch) { let o = 0; for (const p of ps) { const n = pl(p), x = Math.max(0, a - o), y = Math.min(n, b - o); if (y > x) { const i = cut(p, x), j = cut(p, y); for (let k = i; k < j; k++) p.runs[k].p = strip({ ...p.runs[k].p }, patch, p); tidy(p); } if (a <= o + n && b > o + n || !n && a <= o && b >= o) p.end = strip({ ...p.end }, patch, p); o += n + 1; } }
function formatAll(text, patch) { text.paras = text.paras?.length ? text.paras : [{ runs: [] }]; for (const p of text.paras) { for (const r of p.runs || []) r.p = strip({ ...r.p }, patch, p); p.end = strip({ ...p.end }, patch, p); } }

let ed = null; // {id, cell, box, a, b, pending}
const model = page => { const f = App.find(page, ed.id); if (!f) return null; const o = ed.cell ? f.el.table.rows[ed.cell[0]].cells[ed.cell[1]] : f.el; o.text ||= {}; o.text.paras = o.text.paras?.length ? o.text.paras : [{ runs: [] }]; return o.text; };
const now = () => model(App.page());
/** Offsets from and to places in the drawn text. */
function offset(node, o) {
  const box = ed.box, ps = now().paras; let d = node.nodeType === 1 ? node : node.parentElement; const p = d.closest?.('[data-p]');
  if (!p) return node === box ? (o >= box.children.length ? total(ps) : start(ps, o)) : 0;
  let n = start(ps, +p.dataset.p); const sp = d.closest('[data-r]');
  if (d.closest('.bu')) return n;
  if (sp) { for (const s of p.querySelectorAll('[data-r]')) { if (s === sp) break; n += rl(ps[+p.dataset.p].runs[+s.dataset.r]); } return n + (sp.dataset.fld !== undefined ? (o ? 1 : 0) : node.nodeType === 3 ? o : o ? sp.textContent.length : 0); }
  [...p.childNodes].slice(0, o).forEach(c => { if (c.dataset?.r !== undefined) n += rl(ps[+p.dataset.p].runs[+c.dataset.r]); }); return n;
}
function point(o) {
  const [i, n] = at(now().paras, o), p = ed.box.children[i]; if (!p) return [ed.box, 0]; let k = n;
  for (const s of p.querySelectorAll('[data-r]')) { const t = s.firstChild, len = s.dataset.fld !== undefined ? 1 : t?.length || 0; if (k <= len && t) return s.dataset.fld !== undefined ? [p, [...p.childNodes].indexOf(s) + k] : [t, k]; k -= len; }
  return [p, p.querySelector(':scope > .bu') ? 1 : 0];
}
function select(a, b = a) { if (a !== ed.a || b !== ed.b) ed.pending = null; ed.a = a; ed.b = b; const s = getSelection(), x = point(a), y = point(b); s.setBaseAndExtent(x[0], x[1], y[0], y[1]); }
const range = () => [Math.min(ed.a, ed.b), Math.max(ed.a, ed.b)];
document.addEventListener('selectionchange', () => { if (!ed || ed.busy) return; const s = getSelection(); if (!s.anchorNode || !ed.box.contains(s.anchorNode) || !ed.box.contains(s.focusNode)) return; const a = offset(s.anchorNode, s.anchorOffset), b = offset(s.focusNode, s.focusOffset); if (a !== ed.a || b !== ed.b) { ed.a = a; ed.b = b; ed.pending = null; App.breakUndo(); App.onselect?.(); } });

// The browser hides the selection while a field such as the font size has the keyboard, so it is painted here.
document.addEventListener('focusin', e => { CSS.highlights?.delete('kept'); if (!ed || ed.a === ed.b || ed.box.contains(e.target) || !e.target.matches?.('input')) return; const [a, b] = range(), r = new Range(); r.setStart(...point(a)); r.setEnd(...point(b)); CSS.highlights?.set('kept', new Highlight(r)); });

/** Changes the text of the shape being edited, then puts the cursor back. */
function change(fn, key, a, b) {
  App.edit((page, deck) => { const t = model(page); if (fn(t.paras, t) === false) return false; App.maths?.fix(t.paras); const f = App.find(page, ed.id); R.fit(f.el, R.context(deck, page)); }, { key: key && `${key}-${ed.id}` });
  if (ed) { attach(); if (a !== undefined) select(a, b); ed.box.scrollIntoView?.({ block: 'nearest', inline: 'nearest' }); App.onselect?.(); }
}
/** Finds the freshly drawn text and makes it editable. */
function attach() {
  const d = document.querySelector(`#stage .objects .el[data-id="${ed.id}"]`); if (!d) return false;
  let box;
  if (ed.cell) box = d.querySelector(`[data-cell="${ed.cell}"] .tb`);
  else { const f = App.find(App.page(), ed.id), old = [...d.querySelectorAll(':scope > .tx, :scope > .ph-add')]; if (old[0] && !old[0].classList.contains('prompt')) box = old[0].querySelector('.tb'); else { const e = R.draw({ ...f.el, text: f.el.text || {}, link: null }, App.ctx(), { edit: 'all' }), t = e.querySelector(':scope > .tx:not(.prompt)') || blank(f.el); old.forEach(o => o.remove()); d.append(t); box = t.querySelector('.tb'); } }
  if (!box) return false;
  ed.box = box; box.contentEditable = 'true'; box.spellcheck = true; box.classList.add('editing'); d.classList.add('typing'); ed.busy = true; box.focus({ preventScroll: true }); ed.busy = false; return true;
}
// An empty placeholder draws its prompt; while typing it needs a real, empty text area instead.
function blank(el) { const e = R.draw({ ...el, ph: el.ph, text: { ...el.text, paras: [{ ...el.text?.paras?.[0], runs: [{ t: '\u200b' }] }] } }, App.ctx(), {}), t = e.querySelector(':scope > .tx'); R.paragraphs(t.querySelector('.tb'), el, App.ctx(), { ...el.text, paras: el.text?.paras?.length ? el.text.paras : [{ runs: [] }] }); return t; }

function insert(t) {
  const [a, b] = range(), ps = now().paras, p = ed.pending ? strip(propsAt(ps, a === b ? a : a + 1), ed.pending) : propsAt(ps, a === b ? a : a + 1); if (p.link && a === b) { const n = propsAt(ps, a + 1); if (!n.link) delete p.link; }
  const lines = t.replace(/\r\n?/g, '\n').split('\n'), pend = ed.pending;
  change(ps => splice(ps, a, b, lines.map(s => ({ runs: s ? [{ t: s, p: clone(p) }] : [] }))), lines.length > 1 ? null : 'type', a + t.replace(/\r\n?/g, '\n').length);
  if (!t && pend) ed.pending = pend;
  if (t === ' ' && !ed.cell) auto();
}
/** "- " and "1. " at the start of a paragraph become a list, as people expect. */
function auto() { const ps = now().paras, [i, n] = at(ps, ed.a), s = plain([ps[i]], 0, n), m = /^([-*•]|1[.)])\s$/.exec(s); if (!m) return; const bullet = R.para(App.find(App.page(), ed.id).el, App.ctx(), ps[i]).bu; if (bullet && bullet.t !== 'none') return; App.breakUndo(); const from = start(ps, i); change(ps => { splice(ps, from, from + n, [{ runs: [] }]); Object.assign(ps[i].p ||= {}, m[1][0] === '1' ? LIST.auto : LIST.char); }, null, from); }
const LIST = { char: { bu: { t: 'char', ch: '•', font: 'Arial' }, ml: 285750, ind: -285750 }, auto: { bu: { t: 'auto', num: 'arabicPeriod', font: '+mj-lt' }, ml: 342900, ind: -342900 } };

const seg = new Intl.Segmenter(undefined, { granularity: 'grapheme' });
function remove(e, back) {
  let [a, b] = range(); const ps = now().paras;
  if (a === b) {
    const [i, n] = at(ps, a), plainKey = /^deleteContent(Backward|Forward)$/.test(e?.inputType || 'deleteContentBackward');
    if (back && n === 0 && plainKey) { // the bullet goes first, then the paragraph joins the one above
      const f = App.find(App.page(), ed.id), q = R.para(f.el, App.ctx(), ps[i]);
      if (!ed.cell && q.bu && q.bu.t !== 'none' && (ps[i].p?.bu || i)) return change(ps => { Object.assign(ps[i].p ||= {}, { bu: { t: 'none' }, ind: 0 }); }, null, a);
    }
    if (!plainKey && e?.getTargetRanges) { const r = e.getTargetRanges()[0]; if (r) { a = offset(r.startContainer, r.startOffset); b = offset(r.endContainer, r.endOffset); } }
    if (a === b) { const s = plain([ps[i]]); if (back) a -= n ? [...seg.segment(s.slice(0, n))].at(-1)?.segment.length || 1 : 1; else b += n < pl(ps[i]) ? seg.segment(s.slice(n))[Symbol.iterator]().next().value?.segment.length || 1 : 1; }
  }
  a = Math.max(0, a); b = Math.min(total(ps), b); if (a !== b) change(ps => splice(ps, a, b, [{ runs: [] }]), 'delete', a);
}
function paragraph() {
  const [a, b] = range(), ps = now().paras, [i] = at(ps, a), f = App.find(App.page(), ed.id), q = R.para(f.el, App.ctx(), ps[i]);
  if (a === b && !pl(ps[i]) && q.bu && q.bu.t !== 'none' && ((ps[i].p?.lvl || 0) > 0 || ps[i].p?.bu)) return change(ps => { const p = ps[i].p ||= {}; if (p.lvl) p.lvl--; else Object.assign(p, { bu: { t: 'none' }, ind: 0, ml: 0 }); }, null, a); // Enter in an empty item leaves the list
  const run = propsAt(ps, a); change(ps => { splice(ps, a, b, [{ runs: [] }, { runs: [] }]); const [j] = at(ps, a + 1); if (!pl(ps[j])) ps[j].end = run; }, null, a + 1);
}
function onInput(e) {
  if (App.maths?.on && !e.isComposing) { e.preventDefault(); return App.maths.input(e); }
  if (e.isComposing || /Composition/.test(e.inputType)) return;
  e.preventDefault(); const k = e.inputType;
  if (k === 'insertText') insert(e.data || ''); else if (k === 'insertReplacementText') { const r = e.getTargetRanges()[0]; if (r) { ed.a = offset(r.startContainer, r.startOffset); ed.b = offset(r.endContainer, r.endOffset); } insert(e.data || e.dataTransfer?.getData('text/plain') || ''); }
  else if (k === 'insertParagraph') paragraph(); else if (k === 'insertLineBreak') insert('\v'); else if (k.startsWith('delete')) remove(e, /Backward/.test(k)); else if (k === 'historyUndo') App.undo(); else if (k === 'historyRedo') App.redo();
}
function onKey(e) {
  if (!ed || e.isComposing) return; const ctrl = e.ctrlKey || e.metaKey; if (App.maths?.key(e)) return;
  if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); return stop(); }
  if (e.key === 'Enter' && ctrl) { e.preventDefault(); e.stopPropagation(); return App.nextPlaceholder?.(ed.id); }
  if (e.key === 'Tab') {
    e.preventDefault(); e.stopPropagation(); if (ed.cell) return cellStep(e.shiftKey ? -1 : 1);
    const ps = now().paras, [i, n] = at(ps, range()[0]), f = App.find(App.page(), ed.id), bu = R.para(f.el, App.ctx(), ps[i]).bu;
    if (ed.a !== ed.b || n === 0 || bu && bu.t !== 'none' && n === 0 || e.shiftKey) indent(e.shiftKey ? -1 : 1); else insert('\t'); return;
  }
  if (ed.cell && ['ArrowUp', 'ArrowDown'].includes(e.key) && !e.shiftKey) { const sel = getSelection(), r = sel.getRangeAt(0).getClientRects()[0] || ed.box.getBoundingClientRect(), b = ed.box.getBoundingClientRect(), z = 6; if (e.key === 'ArrowUp' ? r.top - b.top < z : b.bottom - r.bottom < z) { const t = App.find(App.page(), ed.id).el.table, i = ed.cell[0] + (e.key === 'ArrowUp' ? -1 : 1); if (i >= 0 && i < t.rows.length && !t.rows[i].cells[ed.cell[1]].vm) { e.preventDefault(); begin(ed.id, [i, ed.cell[1]]); } } }
}
function indent(d) { const [a, b] = range(); change(ps => { const i = at(ps, a)[0], j = at(ps, b)[0]; for (let k = i; k <= j; k++) { const p = ps[k].p ||= {}, l = p.lvl || 0; p.lvl = Kit.clamp(l + d, 0, 8); if (!p.lvl) delete p.lvl; if (p.ml !== undefined && !App.find(App.page(), ed.id).el.ph) p.ml = Math.max(0, p.ml + d * 342900 * (l === (p.lvl || 0) ? 0 : 1)); } }, null, ed.a, ed.b); }
function cellStep(d) {
  const t = App.find(App.page(), ed.id).el.table, C = t.cols.length; let n = ed.cell[0] * C + ed.cell[1] + d;
  while (n >= 0 && n < t.rows.length * C && (t.rows[Math.floor(n / C)].cells[n % C].hm || t.rows[Math.floor(n / C)].cells[n % C].vm)) n += d;
  if (n < 0) return; if (n >= t.rows.length * C) App.run('rowBelow'); begin(ed.id, [Math.floor(n / C), n % C], 'all');
}
/** Starts editing. `where`: 'all', 'end', a pair of positions or a pointer event. */
function begin(id, cell, where = 'end') {
  stop(true); const f = App.find(App.page(), id); if (!f || !(cell || f.el.kind === 'sp')) return false;
  App.sel = new Set([id]); ed = { id, cell, a: 0, b: 0 }; App.onselect?.(true); App.cells = null; if (!attach()) { ed = null; return false; }
  const box = ed.box; let done = false;
  if (where?.clientX !== undefined) { const c = document.caretPositionFromPoint?.(where.clientX, where.clientY); if (c && box.contains(c.offsetNode)) { const o = offset(c.offsetNode, c.offset); select(o); done = true; } }
  if (where?.clientX !== undefined && App.maths) { const t = document.elementFromPoint(where.clientX, where.clientY); if (t && App.maths.hit({ target: t, clientX: where.clientX, clientY: where.clientY })) return true; }
  if (!done) { const n = total(now().paras); if (Array.isArray(where)) select(...where); else select(where === 'all' ? 0 : n, n); }
  App.onselect?.(); return true;
}
/** Ends editing. An empty text box that was never filled is removed, as in PowerPoint. */
function stop(quiet) {
  if (!ed) return; App.maths?.close(undefined, quiet); const { id, cell } = ed, f = App.find(App.page(), id); ed = null; CSS.highlights?.delete('kept'); getSelection().removeAllRanges(); document.activeElement?.blur?.();
  if (quiet) return; if (f && !cell && f.el.tb && !f.el.ph && R.isEmpty(f.el.text)) { App.sel.delete(id); App.edit(p => { drop(p.els, id); }, { key: `type-${id}` }); } else App.onchange();
}
const drop = (els, id) => { const i = els.findIndex(e => e.id === id); if (i >= 0) els.splice(i, 1); else for (const e of els) if (e.kids) drop(e.kids, id); };

for (const [n, f] of [['beforeinput', onInput], ['keydown', onKey]]) document.addEventListener(n, e => { if (ed && ed.box.contains(e.target)) f(e); }, true);
document.addEventListener('compositionstart', () => { if (ed) { const [a, b] = range(); ed.compose = [a, b]; } }, true);
document.addEventListener('compositionend', e => { if (ed?.compose) { [ed.a, ed.b] = ed.compose; ed.compose = null; insert(e.data || ''); } }, true);
/** Copies a..b with its formatting. */
function pieces() { const [a, b] = range(), ps = clone(now().paras), n = total(ps); splice(ps, b, n, [{ runs: [] }]); splice(ps, 0, a, [{ runs: [] }]); return ps; }
window.TextEdit = {
  begin, stop, get on() { return ed; }, range: () => ed && range(), format, formatAll, plain, total, LIST, propsAt, paras: () => now()?.paras, pieces, indent, drop, len: pl, spliceText: splice,
  mark: () => ed && { id: ed.id, cell: ed.cell, a: ed.a, b: ed.b }, restore: m => { if (App.find(App.page(), m.id)) { begin(m.id, m.cell, 'end'); const n = total(now().paras); select(Math.min(m.a, n), Math.min(m.b, n)); if (m.b === m.a + 1 && App.maths?.all(now().paras).includes(m.a)) App.maths.open(m.a); } },
  redraw() { if (ed) { const { a, b } = ed; if (attach()) select(a, b); else ed = null; } },
  /** Formats the selected characters; with only a cursor, what is typed next. */
  apply(patch, before) { const [a, b] = range(); if (a === b) { if (typeof patch === 'function') patch = patch(this.state().run, this.state().para); if (before) change((ps, t) => before(t), null, a); ed.pending = { ...ed.pending, ...patch }; if (!total(now().paras)) change(ps => { ps[0].end = strip({ ...ps[0].end }, patch); }, null, 0); App.onselect?.(); } else change((ps, t) => { before?.(t); format(ps, a, b, patch); }, null, ed.a, ed.b); },
  applyPara(patch) { const [a, b] = range(); change(ps => { const i = at(ps, a)[0], j = at(ps, b)[0]; for (let k = i; k <= j; k++) ps[k].p = strip({ ...ps[k].p }, patch); }, null, ed.a, ed.b); },
  change, insert, remove: () => { const [a, b] = range(); if (a !== b) change(ps => splice(ps, a, b, [{ runs: [] }]), null, a); },
  insertParas(ps) { const [a, b] = range(), n = total(ps); change(q => splice(q, a, b, ps.length === 1 ? [{ runs: ps[0].runs }] : ps), null, a + n); },
  insertField(fld) { const [a, b] = range(); change(ps => splice(ps, a, b, [{ runs: [{ t: '', fld, p: propsAt(ps, a) }] }]), null, a + 1); },
  state() { if (!ed) return null; const ps = now().paras, [a, b] = range(), [i] = at(ps, a); return { run: { ...propsAt(ps, a === b ? a : a + 1), ...ed.pending }, para: ps[i], i }; }, selectText: select, start: i => start(now().paras, i),
};
})();
