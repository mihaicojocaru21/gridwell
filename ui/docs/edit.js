// Editing: the caret, the keyboard, the mouse and the commands that change the document.
'use strict';
const settings = Object.assign({ author: 'Author', spell: true, quotes: true, lists: true, links: true, capitals: true, dashes: true, typos: true }, JSON.parse(localStorage.getItem('pagewell') || '{}'));
const keepSettings = () => localStorage.setItem('pagewell', JSON.stringify(settings));
let onSelect = () => {}, changed = () => {}, composing = null, painter = null;

// ---- The caret ----
const host = id => View.els.get(id)?.el.closest('[contenteditable=true]');
function setSel(s, reveal = true) {
  if (!s || !para(s.a.id) || !para(s.b.id)) { const f = index().list[0]; s = { a: { id: f.id, o: 0 }, b: { id: f.id, o: 0 } }; }
  sel = { a: { id: s.a.id, o: Math.min(s.a.o, size(para(s.a.id).c)) }, b: { id: s.b.id, o: Math.min(s.b.o, size(para(s.b.id).c)) } };
  if (at(sel.a.id).path[0] === 'hf' && !View.hfEdit) sel = { a: { id: index().list[0].id, o: 0 }, b: { id: index().list[0].id, o: 0 } };
  const hst = host(sel.b.id), a = View.toDom(sel.a.id, sel.a.o, sel.a.o !== sel.b.o || sel.a.id !== sel.b.id), b = View.toDom(sel.b.id, sel.b.o);
  if (a && b && !document.querySelector('.k-veil, .k-back') && !document.activeElement?.closest?.('.k-pane, .k-pop, .bar')) { if (hst && document.activeElement !== hst) hst.focus({ preventScroll: true }); getSelection().setBaseAndExtent(a[0], a[1], b[0], b[1]); }
  if (reveal) showCaret();
  selected_();
}
function selected_() { View.showCells(); showMulti(); onSelect(); }
function caretRect(p = sel?.b) {
  const d = p && View.toDom(p.id, p.o); if (!d) return null; const r = document.createRange(); r.setStart(d[0], d[1]); r.collapse(true);
  let q = r.getClientRects()[0]; if (!q) { const e = d[0].nodeType === 1 ? d[0].childNodes[d[1]] || d[0].childNodes[d[1] - 1] || d[0] : d[0].parentNode; q = e.getBoundingClientRect?.() || View.els.get(p.id).el.getBoundingClientRect(); } return q;
}
function showCaret() { const r = caretRect(), d = View.desk.getBoundingClientRect(); if (!r) return; if (r.top < d.top + 24) View.desk.scrollTop -= d.top + 60 - r.top; else if (r.bottom > d.bottom - 24) View.desk.scrollTop += r.bottom - d.bottom + 60; if (r.left < d.left) View.desk.scrollLeft -= d.left + 40 - r.left; else if (r.left > d.right - 8) View.desk.scrollLeft += r.left - d.right + 40; }
document.addEventListener('selectionchange', () => {
  if (composing || !D) return; const s = getSelection(); if (!s.anchorNode || !(View.flow.contains(s.anchorNode) || View.furn.contains(s.anchorNode))) return;
  const a = View.toModel(s.anchorNode, s.anchorOffset), b = View.toModel(s.focusNode, s.focusOffset); if (!a || !b || !para(a.id) || !para(b.id)) return;
  if (sel && a.id === sel.a.id && b.id === sel.b.id && a.o === sel.a.o && b.o === sel.b.o) return;
  sel = { a, b }; pending = null; breakTyping(); selected_();
});
const focusDoc = () => { if (sel) setSel(sel, false); };
/** The object that is selected on its own, such as a picture. */
function picked() { if (!sel || sel.a.id !== sel.b.id || Math.abs(sel.a.o - sel.b.o) !== 1) return null; const p = para(sel.a.id), o = Math.min(sel.a.o, sel.b.o), i = p && slice(p.c, o, o + 1)[0]; return i && i.s === undefined && (i.k === 'img' || i.k === 'shp' || i.k === 'chart' || i.k === 'x' && i.v) ? { p, o, i } : null; }
const pickAt = (id, o) => setSel({ a: { id, o }, b: { id, o: o + 1 } }, false);
/** The text box that the caret is in, or the shape that is selected. */
function shapeHere() {
  const k = picked(); if (k) return k.i.k === 'shp' ? k : null;
  const e = sel && at(sel.b.id); if (e?.path[0] !== 'box') return null;
  const p = para(index().boxes.get(e.path[1])); let o = 0; for (const i of p?.c || []) { if (i.box === e.path[1]) return { p, o, i, inside: true }; o += len(i); } return null;
}
const objectHere = () => { const k = picked(); return k && k.i.k !== 'x' ? k : shapeHere(); };
function changePicked(patch) { const k = objectHere(); if (!k) return; again = () => changePicked(patch); const i = { ...k.i, ...patch }; for (const n in i) if (i[n] === undefined) delete i[n]; commit(setBlock(D, { ...k.p, c: [...slice(k.p.c, 0, k.o), i, ...slice(k.p.c, k.o + 1)] }), sel); }

// ---- Deleting ----
const letters = new Intl.Segmenter(undefined, { granularity: 'grapheme' }), words = new Intl.Segmenter(undefined, { granularity: 'word' });
const hiddenAt = (p, o) => { const i = slice(p.c, o, o + 1)[0]; return i && i.k === 'x' && !i.v; };
/** One string with a character for every place in the paragraph. */
const flat = p => p.c.map(i => i.s !== undefined ? i.s : i.k === 'x' && !i.v ? '\u200b' : '\ufffc').join('');
function reach(p, o, back, word) {
  const t = flat(p); let to = o;
  if (back) {
    while (to > 0 && hiddenAt(p, to - 1)) to--; if (to === 0) return null;
    if (!word) return to - [...letters.segment(t.slice(Math.max(0, to - 40), to))].pop().segment.length;
    while (to > 0 && /[ \u00a0\u200b]/.test(t[to - 1])) to--; const s = [...words.segment(t.slice(0, to))].pop(); return s ? s.index : 0;
  }
  while (to < t.length && hiddenAt(p, to)) to++; if (to >= t.length) return null;
  if (!word) return to + [...letters.segment(t.slice(to, to + 40))][0].segment.length;
  to += [...words.segment(t.slice(to))][0].segment.length; while (/[ \u00a0]/.test(t[to] || '')) to++; return to;
}
function remove(back, word) {
  if (!sel) return;
  const cells = View.cells(); if (cells) { let d = D; for (const { e } of selected()) d = setIn(d, e.path, { ...e.p, c: tracking() ? removed(e.p.c) : [] }); return commit(d, { a: sel.a, b: sel.a }); }
  if (multiOn()) { let d = D; for (const r of multi.list.slice().reverse()) [d] = cut(d, { id: r.id, o: r.a }, { id: r.id, o: r.b }); return commit(d, { a: sel.a, b: sel.a }); }
  if (!collapsed()) { const [a, b] = ends(), [d, to] = cut(D, a, b); return commit(d, { a: to, b: to }); }
  const { id, o } = sel.a, e = at(id), p = e.p, to = reach(p, o, back, word), list = getIn(D, e.path.slice(0, -1)), n = e.path[e.path.length - 1];
  if (to !== null) {
    const [d, a] = cut(D, { id, o: Math.min(o, to) }, { id, o: Math.max(o, to) }), here = tracking() && !back ? { id, o: to } : a;
    if (tracking() && d === D) return setSel({ a: here, b: here }); return commit(d, { a: here, b: here }, back ? 'back' : 'del');
  }
  if (back) {
    const eff = effective(p, e);
    if (eff.pp.num) return commit(setBlock(D, { ...p, pp: { ...listOff(p), left: eff.pp.left || undefined } }), sel);
    if ((p.pp.first || 0) > 0 || (p.pp.left || 0) > 0) { const pp = { ...p.pp }; if (pp.first > 0) delete pp.first; else { delete pp.left; delete pp.first; } return commit(setBlock(D, { ...p, pp }), sel); }
    const q = list[n - 1]; if (!q) return;
    if (q.t === 't') { const last = index().list[e.n - 1]; return setSel({ a: { id: last.id, o: size(last.p.c) }, b: { id: last.id, o: size(last.p.c) } }); }
    if (q.t === 'x') return toast('This part comes from another program. Select it together with the text around it to delete it');
    const [d, a] = cut(D, { id: q.id, o: size(q.c) }, { id, o: 0 }); return commit(d, { a, b: a });
  }
  const q = list[n + 1]; if (!q || q.t !== 'p') return;
  const [d, a] = cut(D, { id, o }, { id: q.id, o: 0 }); commit(d, { a, b: a });
}

// ---- Typing ----
const lineText = () => { const p = para(sel.b.id); return flat(p).slice(0, sel.b.o); };
function replaceBefore(n, text) { const { id, o } = sel.b, p = para(id), f = formatAt(p, o), c = tidy([...slice(p.c, 0, o - n), T(text, f), ...slice(p.c, o)]), to = { id, o: o - n + text.length }; breakTyping(); commit(setBlock(D, { ...p, c }), { a: to, b: to }); }
function typed(text) {
  // Typing goes after a selected picture: replacing it is too easy to do by accident.
  if (picked()?.i.k === 'shp' && picked().i.box && !Shapes.isLine(picked().i.geo)) enterBox(picked().i.box); else if (['img', 'shp', 'chart'].includes(picked()?.i.k)) { const p = { id: sel.a.id, o: ends()[1].o }; sel = { a: p, b: p }; }
  const p = para(ends()[0].id), code = p.pp.style === 'Code', t = lineText();
  if (!code) {
    if (settings.quotes && (text === '"' || text === "'")) { const open = !t.length || /[\s([{\u2018\u201c\u2013\u2014-]$/.test(t); text = text === '"' ? open ? '“' : '”' : open ? '‘' : '’'; }
    if (settings.capitals && /^\p{Ll}$/u.test(text) && collapsed() && (/^$/.test(t.replace(/\u200b/g, '')) && !at(p.id).cell && p.c.length === 0 && !pending?.lang || /[\p{L}\d)"”’][.!?]["”’)]? $/u.test(t) && !/\b(e\.g|i\.e|etc|vs|Mr|Mrs|Dr|St|No|nr|dl|dna|ex)\. $/i.test(t))) { insertText(text); replaceBefore(1, text.toUpperCase()); return; }
  }
  insertText(text);
  if (code || !collapsed()) return; if (/^[\s.,;:!?)"”]$/.test(text) && autoCorrect(1)) return;
  const now = lineText();
  if (text === ' ') {
    if (settings.lists && !effective(para(sel.b.id), at(sel.b.id)).pp.num) {
      const m = /^([-*•>]|1[.)]|\(1\)|a[.)]|i[.)]) $/.exec(now);
      if (m) { const k = m[1]; breakTyping(); const p = para(sel.b.id); D_drop(2 + k.length - 1); return listOn(/[-*•>]/.test(k) ? bulletLevels(k === '-' ? '–' : k === '>' ? '➢' : '•', k === '-' ? 'Calibri' : k === '>' ? undefined : 'Arial') : numberLevels(k.includes('a') ? ['lowerLetter', 'lowerRoman', 'decimal'] : k.includes('i') ? ['lowerRoman', 'lowerLetter', 'decimal'] : undefined, k[0] === '(' ? '()' : k.slice(-1)), p.id); }
    }
    if (settings.links) autoLink(1);
    const f = /(^|\s)(1\/2|1\/4|3\/4) $/.exec(now); if (f) return replaceBefore(4, { '1/2': '½', '1/4': '¼', '3/4': '¾' }[f[2]] + ' ');
    if (/(^|\s)i $/.test(now) && settings.capitals && /^en/i.test(lang())) return replaceBefore(2, 'I ');
    if (settings.dashes && / -{1,2} $/.test(now) && /\S -{1,2} $/.test(now)) return replaceBefore(now.endsWith('-- ') ? 3 : 2, '– ');
  }
  if (settings.dashes) { const m = /[^\s-](--)([^\s-])$/.exec(now); if (m) return replaceBefore(3, '—' + m[2]); if (now.endsWith('...')) return replaceBefore(3, '…'); if (now.endsWith('-->')) return replaceBefore(3, '→'); if (now.endsWith('->')) return replaceBefore(2, '→'); const s = /\((c|r|tm)\)$/i.exec(now); if (s) return replaceBefore(s[0].length, { c: '©', r: '®', tm: '™' }[s[1].toLowerCase()]); }
}
/** Removes n characters before the caret without a step of its own. */
function D_drop(n) { const { id, o } = sel.b, p = para(id); undoList.push({ d: D, sel }); redoList.length = 0; D = setBlock(D, { ...p, c: [...slice(p.c, 0, o - n), ...slice(p.c, o)] }); sel = { a: { id, o: o - n }, b: { id, o: o - n } }; joinNext = true; }
let joinNext = false;
function autoLink(skipLast) {
  const { id, o } = sel.b, p = para(id), t = flat(p).slice(0, o - skipLast), m = /(?:^|\s)((?:https?:\/\/|www\.)[^\s\ufffc]+[^\s\ufffc.,;:!?)"'”’]|[\w.+-]+@[\w-]+(?:\.[\w-]+)+)$/i.exec(t); if (!m) return;
  const a = t.length - m[1].length, to = /^www/i.test(m[1]) ? 'https://' + m[1] : /@/.test(m[1]) && !/^http/i.test(m[1]) ? 'mailto:' + m[1] : m[1], items = slice(p.c, a, t.length); if (items.some(i => i.f.link)) return;
  breakTyping(); commit(setBlock(D, { ...p, c: tidy([...slice(p.c, 0, a), ...items.map(i => ({ ...i, f: fmt({ ...i.f, link: { to, tip: '' }, style: 'Hyperlink' }) })), ...slice(p.c, t.length)]) }), sel);
}
function enter() {
  if (settings.links && collapsed()) autoLink(0); if (collapsed() && para(sel.b.id).pp.style !== 'Code') autoCorrect(0);
  if (collapsed() && settings.lists) { const p = para(sel.b.id), t = textOf(p.c); if (/^(---|___|===)$/.test(t)) { const b = { v: t[0] === '=' ? 'double' : 'single', s: t[0] === '_' ? 1.5 : .75, c: '#7f8a8c', p: 1 }; const q = P(), to = { id: q.id, o: 0 }; return commit(swap(D, p.id, [{ ...p, c: [], pp: { ...p.pp, bdr: { bottom: b } } }, q]), { a: to, b: to }); } }
  splitPara();
}

function onBeforeInput(e) {
  if (composing) return; const k = e.inputType;
  if (k === 'insertCompositionText') return;
  e.preventDefault();
  if (k === 'insertText' && e.data) return typed(e.data);
  if (k === 'insertReplacementText') { const r = e.getTargetRanges()[0], t = e.data ?? e.dataTransfer?.getData('text/plain'); if (r && t) { const a = View.toModel(r.startContainer, r.startOffset), b = View.toModel(r.endContainer, r.endOffset); if (a && b) { sel = { a, b }; insertText(t, ''); } } return; }
  if (k === 'insertParagraph') return enter(); if (k === 'insertLineBreak') return insertText('\n');
  if (k.startsWith('delete')) { const back = !/Forward/.test(k); if (/SoftLine|HardLine/.test(k)) { const r = e.getTargetRanges()[0], a = r && View.toModel(r.startContainer, r.startOffset), b = r && View.toModel(r.endContainer, r.endOffset); if (a && b) sel = { a, b }; } return remove(back, /Word/.test(k)); }
  if (k === 'historyUndo') undo(); if (k === 'historyRedo') redo();
}
// An input method writes on screen by itself; its result is then taken as typed text.
addEventListener('compositionstart', e => { if (!e.target.closest?.('#paper')) return; if (!collapsed()) remove(true); composing = { sel }; });
addEventListener('compositionend', e => { if (!composing) return; const s = composing.sel; composing = null; const r = View.els.get(s.a.id); r.el.replaceChildren(); const p = r.p; r.p = { ...p, c: [] }; D = setBlock(D, { ...p }); View.update(); setSel(s, false); if (e.data) insertText(e.data); });

// ---- Character formatting ----
const lookAt = (e, f) => runLook(effective(e.p, e).rp, f);
/** Formatting with some keys changed. A value the style gives anyway is left to the style. */
function withLook(f, base, patch) { const n = { ...f }; for (const k in patch) { const v = patch[k], b = f.style ? fullStyle(f.style).rp[k] ?? base[k] : base[k]; if (v === null || (b ?? false) === (v ?? false) || v === 'none' && (b === undefined || b === 'none')) delete n[k]; else n[k] = v; } return fmt(n); }
function wordAt(p, o) { const t = flat(p); if (!/[\p{L}\p{N}]/u.test(t[o - 1] || '') || !/[\p{L}\p{N}]/u.test(t[o] || '')) return null; for (const s of words.segment(t)) if (s.index < o && s.index + s.segment.length > o) return [s.index, s.index + s.segment.length]; return null; }
/** Changes the formatting of the selected text with fn(formatting, inherited look). At a caret it is kept for what is typed next, or used on the word around it. */
function reformat(fn) {
  if (!sel) return; again = () => reformat(fn); let list = selected();
  if (collapsed()) {
    const e = at(sel.a.id), w = pending ? null : wordAt(e.p, sel.a.o);
    if (!w) { pending = fn(formatAt(e.p, sel.a.o), effective(e.p, e).rp); if (!size(e.p.c)) { const keep = pending; commit(setBlock(D, { ...e.p, m: looks(pending) }), sel); pending = keep; } onSelect(); return; }
    list = [{ e, a: w[0], b: w[1] }];
  }
  let d = D;
  for (const { e, a, b, mark } of list) {
    const base = effective(e.p, e).rp, change = i => { const f = fn(i.f, base); if (f === i.f) return i; const n = { ...i, f }; if (i.k === 'fld') delete n.raw; return n; };
    const p = { ...e.p, c: tidy([...slice(e.p.c, 0, a), ...slice(e.p.c, a, b).map(change), ...slice(e.p.c, b)]) }; if (mark || b === size(e.p.c) && a === 0) p.m = looks(fn(fmt(e.p.m || {}), base)); d = setIn(d, e.path, p);
  }
  commit(d, sel);
}
const setFormat = patch => reformat((f, base) => withLook(f, base, patch));
/** How the selection looks: each key has a value, or undefined when it differs. */
function lookNow() {
  if (!sel || !para(sel.a.id)) return null; const e0 = at(ends()[0].id);
  if (collapsed()) return { rp: runLook(effective(e0.p, e0).rp, formatAt(e0.p, sel.a.o)), e: e0, pp: effective(e0.p, e0).pp, f: formatAt(e0.p, sel.a.o) };
  let out = null; let f0 = null, n = 0;
  for (const { e, a, b } of selected()) { const base = effective(e.p, e).rp, items = slice(e.p.c, a, b); for (const i of items.length ? items : [{ f: fmt(e.p.m || {}) }]) { if (i.k === 'x' && !i.v) continue; const l = runLook(base, i.f); f0 ||= i.f; if (!out) out = { ...l }; else for (const k of ['font', 'size', 'b', 'i', 'u', 'strike', 'va', 'color', 'hl', 'caps', 'smallCaps', 'lang']) if ((out[k] || false) !== (l[k] || false)) out[k] = undefined; if (n++ > 3000) break; } }
  return { rp: out || {}, e: e0, pp: effective(e0.p, e0).pp, f: f0 || PLAIN };
}
const lang = () => lookNow()?.rp.lang || D.defaults.rp.lang || 'en-GB';
function toggle(k, on = true, off = k === 'u' ? 'none' : false) { const l = lookNow().rp, is = k === 'va' ? l.va === on : k === 'u' ? l.u && l.u !== 'none' && (on === true || l.u === on) : !!l[k]; setFormat({ [k]: is ? k === 'va' ? null : off : k === 'u' && on === true ? 'single' : on }); }
const SIZES = [8, 9, 10, 10.5, 11, 12, 14, 16, 18, 20, 22, 24, 26, 28, 36, 48, 72];
function resize(up) { reformat((f, base) => { const s = runLook(base, f).size || 10, n = up ? SIZES.find(x => x > s) || Math.min(1638, Math.floor(s / 10) * 10 + 10) : [...SIZES].reverse().find(x => x < s) || Math.max(1, s - 1); return withLook(f, base, { size: s > 72 && !up ? Math.max(72, Math.ceil(s / 10) * 10 - 10) : n }); }); }
const clearFormat = () => { if (collapsed()) pending = null; reformat(f => fmt(Object.fromEntries(WHERE.filter(k => f[k]).map(k => [k, f[k]]).concat(f.link ? [['style', 'Hyperlink']] : [])))); };
const CASES = { sentence: s => s.toLowerCase().replace(/(^|[.!?]\s+)(\p{L})/gu, (_, a, b) => a + b.toUpperCase()), lower: s => s.toLowerCase(), upper: s => s.toUpperCase(), title: s => s.toLowerCase().replace(/(^|[^\p{L}\p{N}'’])(\p{L})/gu, (_, a, b) => a + b.toUpperCase()), toggle: s => [...s].map(c => c === c.toUpperCase() ? c.toLowerCase() : c.toUpperCase()).join('') };
function changeCase(kind) {
  let list = selected(); if (collapsed()) { const e = at(sel.a.id), w = wordAt(e.p, sel.a.o); if (!w) return; list = [{ e, a: w[0], b: w[1] }]; }
  if (!kind) { const t = list.map(({ e, a, b }) => textOf(slice(e.p.c, a, b))).join(' '); kind = t === t.toUpperCase() ? 'lower' : t === t.toLowerCase() ? 'title' : 'upper'; }
  let d = D; for (const { e, a, b } of list) { const items = slice(e.p.c, a, b), t = CASES[kind](items.map(i => i.s ?? '\ufffc').join('')); let n = 0; const same = t.length === size(items); const c = same ? items.map(i => { const l = len(i), s = t.slice(n, n + l); n += l; return i.s === undefined ? i : { ...i, s }; }) : items.map(i => i.s === undefined ? i : { ...i, s: CASES[kind](i.s) }); d = setIn(d, e.path, { ...e.p, c: tidy([...slice(e.p.c, 0, a), ...c, ...slice(e.p.c, b)]) }); }
  commit(d, sel);
}

// ---- Paragraph formatting ----
function eachPara(fn) { again = () => eachPara(fn); let d = D; for (const { e } of selected()) { const p = fn(e.p, effective(e.p, e), e); if (p && p !== e.p) d = setIn(d, e.path, p); } commit(d, sel); }
/** Sets paragraph properties; undefined goes back to the style's. */
const setPara = patch => eachPara(p => { const pp = { ...p.pp, ...patch }; for (const k in pp) if (pp[k] === undefined) delete pp[k]; return { ...p, pp }; });
function indent(by) { const { pp } = lookNow(); if (pp.num) return listLevel(Math.sign(by)); eachPara((p, eff) => { const left = Math.max(0, Math.round(((eff.pp.left || 0) + by) / by * Math.sign(by)) * Math.abs(by)); return { ...p, pp: { ...p.pp, left: Math.max(0, (eff.pp.left || 0) + by < 0 ? 0 : left) } }; }); }
function setStyle(id) {
  const s = styleOf(id) || addBuiltin(id); if (!s) return;
  if (s.type === 'c') { reformat(f => fmt({ ...f, style: f.style === id ? undefined : id })); return; }
  eachPara((p, eff, e) => { const { num, lvl, left, first, right, ...rest } = p.pp, keep = {}; if (p.pp.num && !/^Heading/.test(id)) Object.assign(keep, { num, lvl }, left !== undefined && { left }, first !== undefined && { first }); void rest; const pp = { ...pick(p.pp, ['pageBreak', 'mi', 'md', 'bidi', 'align']), ...keep, style: id }; if (id === defaultStyle()) delete pp.style;
    // Direct formatting over most of the paragraph gives way to the new style, as in Word.
    const n = size(p.c), counts = {}; p.c.forEach(i => { for (const k of ['font', 'size', 'color', 'b', 'i']) if (i.f[k] !== undefined) counts[k] = (counts[k] || 0) + len(i); }); const drop = Object.keys(counts).filter(k => counts[k] > n / 2);
    return { ...p, pp, raw: undefined, m: undefined, c: drop.length ? tidy(p.c.map(i => ({ ...i, f: fmt({ ...i.f, ...Object.fromEntries(drop.map(k => [k, undefined])), raw: undefined }) }))) : p.c }; });
}
const clearPara = () => eachPara(p => ({ ...p, raw: undefined, pp: pick(p.pp, ['style', 'pageBreak', 'mi', 'md']) }));

// ---- Lists ----
/** Puts the selected paragraphs in a list. Goes on with the list just above when it is of the same kind. */
function listOn(levels, only) {
  const list = only ? [at(only)] : selected().map(s => s.e); let d = D, num = null; const first = list[0], prev = index().list[first.n - 1], pe = prev && effective(prev.p, prev);
  if (pe?.pp.num && JSON.stringify(D.nums[pe.pp.num]?.levels[0]) === JSON.stringify(levels[0])) num = pe.pp.num;
  if (!num) [d, num] = addList(d, levels);
  d = mapBlocks(d, list.filter(e => list.length === 1 || size(e.p.c)).map(e => e.id), p => { const { left, first, ...pp } = p.pp; return { ...p, pp: { ...pp, num, lvl: p.pp.lvl || 0, ...(!pp.style && styleOf('ListParagraph') ? { style: 'ListParagraph' } : null) } }; });
  if (joinNext) { joinNext = false; const s = sel; D = d; View.update(); setSel(s); lastKind = ''; changed(); } else commit(d, sel);
}
const kindOf = pp => pp.num ? levelOf(pp.num, pp.lvl)?.fmt === 'bullet' ? 'bullet' : 'number' : null;
function toggleList(kind) { const now = kindOf(lookNow().pp); if (now === kind) return eachPara(p => { const pp = listOff(p); if (pp.style === 'ListParagraph') delete pp.style; return { ...p, pp }; }); listOn(kind === 'bullet' ? bulletLevels() : numberLevels()); }
function listLevel(by) { eachPara((p, eff) => { if (!eff.pp.num) return p; const { left, first, ...pp } = p.pp; return { ...p, pp: { ...pp, num: eff.pp.num, lvl: clamp((eff.pp.lvl || 0) + by, 0, 8) } }; }); }
/** Starts the numbering again at the caret, or goes on from the list before. */
function restart(start) {
  const e = lookNow().e, pp = effective(e.p, e).pp; if (!pp.num) return; const old = D.nums[pp.num], x = index().list; let d = { ...D }, id;
  if (start === null) { const p = x.slice(0, e.n).reverse().find(q => { const k = effective(q.p, q).pp.num; return k && k !== pp.num && kindOf(effective(q.p, q).pp) === kindOf(pp); }); if (!p) return toast('There is no list before this one'); id = effective(p.p, p).pp.num; }
  else { [d, id] = addList(d, old.levels); d = { ...d, nums: { ...d.nums, [id]: { ...d.nums[id], over: { [pp.lvl || 0]: start } } } }; }
  for (const q of x.slice(e.n)) { const k = effective(q.p, q).pp; if (k.num !== pp.num) continue; d = setIn(d, q.path, { ...q.p, pp: { ...q.p.pp, num: id, lvl: k.lvl } }); }
  commit(d, sel);
}

// ---- Tables ----
const cellHere = () => sel && at(sel.b.id)?.cell;
/** The table around the caret and the rectangle of grid places selected in it. */
function tableHere() { const c = cellHere(); if (!c) return null; const s = View.cells(); if (s) return { ...s, id: s.t.id }; const m = cellMap(c.t).find(m => m.r === c.r && m.c === c.c); return { t: c.t, id: c.t.id, r0: m.r, r1: m.r + m.down - 1, c0: m.col, c1: m.col + m.span - 1, list: [{ t: c.t.id, r: c.r, c: c.c }] }; }
const cellStart = (t, r, c) => { const p = t.rows[r]?.cells[c]?.c.find(b => b.t === 'p'); return p && { id: p.id, o: 0 }; };
// A cell can hold only a table, or be covered by a merged one, so look further when it has no text of its own.
const firstText = t => { for (const r of t.rows) for (const c of r.cells) for (const b of c.c) { const p = b.t === "p" ? { id: b.id, o: 0 } : b.t === "t" ? firstText(b) : null; if (p) return p; } };
function putTable(t, s) { let to = s; if (!to?.a || !index(setBlock(D, t)).at.has(to.a.id)) { const f = cellStart(t, 0, 0) || firstText(t); to = { a: f, b: f }; } commit(setBlock(D, t), to); }
function tableDo(what, v) {
  const x = tableHere(); if (!x) return; if (what !== 'select') again = () => tableDo(what, v); const { t, r0, r1, c0, c1 } = x, caret = { a: sel.b, b: sel.b }, n = r1 - r0 + 1, many = (k, f) => { let q = t; for (let i = 0; i < k; i++) q = f(q); return q; };
  switch (what) {
    case 'rowAbove': return putTable(many(n, q => Table.insertRow(q, r0, false)), caret);
    case 'rowBelow': return putTable(many(n, q => Table.insertRow(q, r1, true)), caret);
    case 'colLeft': return putTable(many(c1 - c0 + 1, q => Table.insertCol(q, c0, false)), caret);
    case 'colRight': return putTable(many(c1 - c0 + 1, q => Table.insertCol(q, c1, true)), caret);
    case 'delRow': { const q = Table.deleteRows(t, r0, r1); if (!q.rows.length) return tableDo('delTable'); const s = cellStart(q, Math.min(r0, q.rows.length - 1), 0); return putTable(q, { a: s, b: s }); }
    case 'delCol': { const q = Table.deleteCols(t, c0, c1); if (!q.rows.length || !q.grid.length) return tableDo('delTable'); return putTable(q); }
    case 'delTable': { const p = P(), path = index().at.get(t.id).path, i = path[path.length - 1], list = getIn(D, path.slice(0, -1)), next = list[i + 1] || list[i - 1], f = next?.t === 'p' ? next : p; const s = { id: f.id, o: 0 }; return commit(swap(D, t.id, f === p ? [p] : []), { a: s, b: s }); }
    case 'merge': { const q = Table.merge(t, x), m = cellMap(q).find(m => m.r === r0 && m.col === c0), s = cellStart(q, r0, m.c); return putTable(q, { a: s, b: s }); }
    case 'split': return putTable(Table.split(t, x.list[0].r, x.list[0].c, clamp(v.cols, 1, 20), clamp(v.rows, 1, 20)), caret);
    case 'select': { const l = x.t.rows, a = cellStart(t, v === 'col' ? 0 : v === 'table' ? 0 : r0, v === 'col' ? x.list[0].c : 0), last = v === 'row' ? r1 : l.length - 1, cc = v === 'col' ? x.list[0].c : l[last].cells.length - 1; const e = l[last].cells[Math.min(cc, l[last].cells.length - 1)].c, p = e.filter(b => b.t === 'p').pop(); return setSel({ a, b: { id: p.id, o: size(p.c) } }, false); }
    case 'even': { const w = t.grid.reduce((a, b) => a + b, 0) / t.grid.length; return putTable(Table.widths({ ...t, grid: t.grid.map(() => w) }), caret); }
    case 'fit': { const k = pageWidth() / t.grid.reduce((a, b) => a + b, 0); return putTable(Table.widths({ ...t, grid: t.grid.map(g => g * k), tp: { ...t.tp, ind: undefined } }), caret); }
    case 'cell': return putTable({ ...t, rows: t.rows.map((r, ri) => ({ ...r, cells: r.cells.map((c, ci) => x.list.some(q => q.r === ri && q.c === ci) ? { ...c, cp: strip({ ...c.cp, ...(typeof v === 'function' ? v(c.cp, ri, ci) : v) }) } : c) })) }, sel);
    case 'row': return putTable({ ...t, rows: t.rows.map((r, ri) => ri >= r0 && ri <= r1 ? { ...r, rp: strip({ ...r.rp, ...v }) } : r) }, sel);
    case 'table': return putTable({ ...t, tp: strip({ ...t.tp, ...v }) }, sel);
    case 'sort': { const h0 = t.tp.look?.fr ? 1 : 0, col = x.list[0].c, key = r => (r.cells[col]?.c || []).map(b => textOf(b.c || [])).join(' ').trim(), num = s => { const v = parseFloat(s.replace(/[^\d.,-]/g, '').replace(/,(?=\d{3}\b)/g, '').replace(',', '.')); return Number.isNaN(v) ? null : v; }; if (t.rows.some(r => r.cells.some(c => c.cp.vm))) return toast('A table with cells merged across rows cannot be sorted'); const body = t.rows.slice(h0).sort((a, b) => { const p = key(a), q = key(b), i = num(p), j = num(q); return (i !== null && j !== null ? i - j : p.localeCompare(q)) * (v ? 1 : -1); }); return putTable({ ...t, rows: [...t.rows.slice(0, h0), ...body] }, caret); }
  }
}
const strip = o => { for (const k in o) if (o[k] === undefined) delete o[k]; return o; };
function borders(which, b = { v: 'single', s: .5, c: '#1b1b1b', p: 0 }) {
  const x = tableHere(), none = { v: 'nil', s: 0, c: null, p: 0 };
  if (!x) { const sides = { none: [], all: ['top', 'bottom', 'left', 'right'], box: ['top', 'bottom', 'left', 'right'], top: ['top'], bottom: ['bottom'], left: ['left'], right: ['right'] }[which]; if (!sides) return; return eachPara(p => { const pp = { ...p.pp }; if (!sides.length) delete pp.bdr; else pp.bdr = { ...pp.bdr, ...Object.fromEntries(sides.map(s => [s, { ...b, p: s === 'left' || s === 'right' ? 4 : 1 }])) }; return { ...p, pp }; }); }
  const map = cellMap(x.t);
  tableDo('cell', (cp, r, c) => { const m = map.find(m => m.r === r && m.c === c), on = {}, T_ = m.r === x.r0, B = m.r + m.down - 1 === x.r1, L = m.col === x.c0, R = m.col + m.span - 1 === x.c1, set = (s, v) => { on[s] = v; };
    for (const [s, edge_] of [['top', T_], ['bottom', B], ['left', L], ['right', R]]) { if (which === 'none') set(s, none); else if (which === 'all' || which === 'box' && edge_ || which === 'inside' && !edge_ || which === s && edge_ || which === 'insideH' && !edge_ && /top|bottom/.test(s) || which === 'insideV' && !edge_ && /left|right/.test(s)) set(s, b); }
    return { bdr: { ...cp.bdr, ...on } }; }); again = () => borders(which, b);
}
function tab(back) {
  const c = cellHere(), p = para(sel.b.id), pp = lookNow().pp;
  if (c && !(pp.num && sel.b.o === 0)) {
    const x = index().list.filter(e => e.cell && e.cell.t.id === c.t.id), seen = []; for (const e of x) { const k = e.cell.r + ':' + e.cell.c; if (!seen.some(s => s.k === k)) seen.push({ k, e }); }
    const i = seen.findIndex(s => s.k === c.r + ':' + c.c), n = seen[i + (back ? -1 : 1)];
    if (n) { const all = x.filter(e => e.cell.r === n.e.cell.r && e.cell.c === n.e.cell.c), l = all[all.length - 1]; return setSel({ a: { id: all[0].id, o: 0 }, b: { id: l.id, o: size(l.p.c) } }); }
    if (!back) { const t = Table.insertRow(c.t, c.t.rows.length - 1, true), s = cellStart(t, t.rows.length - 1, 0); return putTable(t, { a: s, b: s }); }
    return;
  }
  const many = sel.a.id !== sel.b.id; if (pp.num && (many || sel.b.o === 0 || back)) return listLevel(back ? -1 : 1);
  if (many) return indent(back ? -36 : 36);
  if (back) return indent(-36);
  if (collapsed() && sel.b.o === 0 && size(p.c)) return setPara({ first: (pp.first || 0) + 36 });
  insertText('\t', '');
}
const pageWidth = (id = sel?.b.id) => { const e = at(id), s = (e?.path[0] === 'body' ? View.secs.find(s => e.path[1] < s.to) : View.secs[0]).s, l = colsOf(s); return (l[View.els.get(id)?.el.closest('.col')?.k || 0] || l[0]).w; };
function insertTable(rows, cols, style) { styleOf(style || 'TableGrid') || addBuiltin(style || 'TableGrid'); const c = cellHere(), t = Table.make(rows, cols, c ? gridWidth(c.t, 0, 1) - 12 : pageWidth(), style); insertBlocks([t], { whole: true }); const s = cellStart(at(t.id).p, 0, 0); setSel({ a: s, b: s }); }

// ---- Things to insert ----
async function insertPicture(data) {
  try {
    const img = new Image(); await new Promise((ok, no) => { img.onload = ok; img.onerror = () => no('This picture could not be read. Try PNG or JPEG.'); img.src = data; });
    const src = await invoke('add_picture', { data }); pictures.set(src, data);
    let w = (img.naturalWidth || 300) / PX, hh = (img.naturalHeight || 200) / PX; const max = pageWidth(), k = Math.min(1, max / w, 560 / hh);
    if (!sel) setSel(null); insertItems([{ k: 'img', src, w: w * k, h: hh * k, alt: '', wrap: 'inline', f: PLAIN }]); pickAt(sel.b.id, sel.b.o - 1);
  } catch (e) { toast(String(e), { error: true }); }
}
/** Puts the caret in a text box, after what is there. */
function enterBox(id) { const l = (D.box[id] || []).filter(b => b.t === 'p'), p = l[l.length - 1]; if (p) setSel({ a: { id: p.id, o: size(p.c) }, b: { id: p.id, o: size(p.c) } }, false); }
function insertShape(geo, more = {}) {
  if (View.hfEdit || !sel || at(sel.b.id).path[0] !== 'body') return toast('Shapes and text boxes can be put in the text of the document only');
  const line = Shapes.isLine(geo), id = 'n' + uid(), c = D.theme?.colors?.[4] || '#0b6370', arrow = /Arrow|homePlate|chevron/.test(geo), i = { k: 'shp', box: id, geo, w: line ? 150 : arrow ? 130 : 110, h: line ? 0 : arrow ? 65 : 90, wrap: line ? 'front' : 'left', x: 0, y: line ? 6 : 0, hf: 'column', vf: 'paragraph', bc: c, bw: 1, ...(line ? {} : { fill: Kit.mix(c, '#ffffff', .8), va: 'ctr' }), f: PLAIN, ...more };
  // It stands at the start of the paragraph, so that its place counts from there.
  let e = at(sel.b.id); const p = { ...e.p, c: [i, ...e.p.c] }; commit(setIn({ ...D, box: { ...D.box, [id]: [P([], line ? {} : { align: more.text ? undefined : 'center', after: 0 })] } }, e.path, p)); if (line) pickAt(p.id, 0); else enterBox(id);
}
const readFile = f => new Promise((ok, no) => { const r = new FileReader(); r.onload = () => ok(r.result); r.onerror = no; r.readAsDataURL(f); });
function insertNote(kind) {
  if (View.hfEdit || at(sel.b.id).path[0] !== 'body') return toast('Notes can be added to the text of the document only');
  const id = String(Math.max(0, ...Object.keys(D[kind]).map(Number)) + 1), st = kind === 'fn' ? ['FootnoteText', 'FootnoteReference'] : ['EndnoteText', 'EndnoteReference']; st.forEach(s => styleOf(s) || addBuiltin(s, true));
  const p = P([{ k: 'x', v: 0, r: 1, xml: kind === 'fn' ? '<w:footnoteRef/>' : '<w:endnoteRef/>', f: fmt({ style: st[1] }) }, T(' ')], { style: st[0] });
  const { id: pid, o } = ends()[1], q = para(pid); breakTyping();
  const d = setBlock({ ...D, [kind]: { ...D[kind], [id]: [p] } }, { ...q, c: [...slice(q.c, 0, o), { k: 'note', v: kind, id, f: fmt({ style: st[1] }) }, ...slice(q.c, o)] }); const to = { id: p.id, o: 2 }; commit(d, { a: to, b: to });
}
const newId = (list, k = 'id') => String(Math.max(-1, ...list.map(c => +c[k] || 0)) + 1);
function addComment(text) {
  let list = selected().filter(s => s.b > s.a); if (collapsed()) { const e = at(sel.a.id), w = wordAt(e.p, sel.a.o) || (size(e.p.c) ? [0, size(e.p.c)] : null); if (!w) return toast('Select the text that the comment is about'); list = [{ e, a: w[0], b: w[1] }]; }
  if (!list.length || list[0].e.path[0] !== 'body') return toast('Comments can be added to the text of the document only');
  const id = newId(D.comments); let d = { ...D, comments: [...D.comments, { id, a: settings.author, i: initials(settings.author), d: me().d, text }] };
  for (const { e, a, b } of list) d = setIn(d, e.path, { ...e.p, c: [...slice(e.p.c, 0, a), ...slice(e.p.c, a, b).map(i => ({ ...i, f: fmt({ ...i.f, cm: [...(i.f.cm || []), id] }) })), ...slice(e.p.c, b)] });
  commit(d, sel); return id;
}
const initials = n => n.split(/\s+/).map(w => w[0] || '').join('').slice(0, 3).toUpperCase();
function reply(parent, text) { const id = newId(D.comments); let d = { ...D, comments: [...D.comments, { id, a: settings.author, i: initials(settings.author), d: me().d, text, parent }] }; for (const e of index().list) if (e.p.c.some(i => i.f.cm?.includes(parent))) d = setIn(d, e.path, { ...e.p, c: e.p.c.map(i => i.f.cm?.includes(parent) ? { ...i, f: fmt({ ...i.f, cm: [...i.f.cm, id] }) } : i) }); commit(d, sel); }
function dropComment(id) { const gone = new Set([id, ...D.comments.filter(c => c.parent === id).map(c => c.id)]); let d = { ...D, comments: D.comments.filter(c => !gone.has(c.id)) }; for (const e of index().list) if (e.p.c.some(i => i.f.cm?.some(c => gone.has(c)) || gone.has(i.cref))) d = setIn(d, e.path, { ...e.p, c: tidy(e.p.c.filter(i => !gone.has(i.cref)).map(i => i.f.cm ? { ...i, f: fmt({ ...i.f, cm: i.f.cm.filter(c => !gone.has(c)) }) } : i)) }); commit(d, sel); }

// ---- Tracked changes ----
const tracked = i => i.f.ins || i.f.del;
/** Every change in reading order: {id, a, b, kind, who}. Neighbours by the same person are one change. */
function changes(d = D) { const out = []; let row = null; for (const e of index(d).list) { let o = 0, last = null; const m = markedRow(e); if (m) { if (row && row.row.t === m.t.id && row.kind === m.kind && row.who.a === m.who.a && m.r <= row.row.r + row.row.n) { row.row.n = Math.max(row.row.n, m.r - row.row.r + 1); continue; } out.push(row = { id: e.id, a: 0, b: size(e.p.c), row: { t: m.t.id, r: m.r, n: 1 }, kind: m.kind, who: m.who }); continue; } for (const i of e.p.c) { const t = tracked(i), l = len(i); if (t) { const kind = i.f.del ? 'del' : 'ins'; if (last && last.b === o && last.kind === kind && last.who.a === t.a) last.b += l; else out.push(last = { id: e.id, a: o, b: o + l, kind, who: t }); } o += l; } for (const k of ['mi', 'md']) if (e.p.pp[k]) out.push({ id: e.id, a: o, b: o, mark: k, kind: k === 'mi' ? 'ins' : 'del', who: e.p.pp[k] }); } return out; }
/** The inserted or deleted table row that a paragraph is in. */
function markedRow(e) { let out = null; for (let c = e.cell; c; c = c.up) { const rp = c.t.rows[c.r].rp; if (rp.ins || rp.del) out = { t: c.t, r: c.r, kind: rp.del ? 'del' : 'ins', who: rp.del || rp.ins }; } return out; }
/** Accepts or rejects changes: ranges is [{id, a, b, mark, row}], or null for all. */
function settle(accept, ranges) {
  if (limit()) return guarded();
  const d = settled(D, accept, ranges), f = index(d).list[0], s = sel && index(d).at.has(sel.a.id) && index(d).at.has(sel.b.id) ? sel : { a: { id: f.id, o: 0 }, b: { id: f.id, o: 0 } }; commit(d, s);
}
function settled(d, accept, ranges) {
  const joins = [];
  // Rows go or stay with everything in them.
  for (const id of [...index(d).tables.keys()].reverse()) {
    const t = index(d).at.get(id)?.p; if (!t || !t.rows.some(r => r.rp.ins || r.rp.del)) continue; let q = t;
    for (let r = t.rows.length - 1; r >= 0; r--) { const { ins, del, ...rp } = t.rows[r].rp, inside = !ranges || ranges.some(x => x.row?.t === id && r >= x.row.r && r < x.row.r + x.row.n); if (!inside || !ins && !del) continue; if (ranges) for (const e of index(d).list) if (e.cell?.t.id === id && e.cell.r === r) ranges = [...ranges, { id: e.id, a: 0, b: size(e.p.c) }, { id: e.id, mark: 'mi' }, { id: e.id, mark: 'md' }]; q = (accept ? del : ins) ? Table.deleteRows(q, r, r) : { ...q, rows: q.rows.map((x, i) => i === r ? { ...x, rp } : x) }; }
    if (q !== t) d = q.rows.length ? setBlock(d, q) : swap(d, id, []);
  }
  for (const e of index(d).list) {
    const rs = ranges?.filter(r => r.id === e.id && !r.row); if (rs && !rs.length) continue; let o = 0, hit = false; const out = [];
    for (const i of e.p.c) {
      const l = len(i), cuts = rs && i.s !== undefined ? [...new Set(rs.flatMap(r => [r.a - o, r.b - o]).filter(x => x > 0 && x < l))].sort((a, b) => a - b) : []; let from = 0;
      for (const to of [...cuts, l]) {
        const q = cuts.length ? { ...i, s: i.s.slice(from, to) } : i, inside = !rs || rs.some(r => !r.mark && o + from >= r.a && o + to <= r.b); from = to;
        if (!inside || !tracked(q)) { out.push(q); continue; } hit = true; if (accept ? q.f.del : q.f.ins) continue;
        const { ins, del, ...f } = q.f; out.push({ ...q, f: fmt(f) });
      }
      o += l;
    }
    const pp = { ...e.p.pp }, marks = k => pp[k] && (!rs || rs.some(r => r.mark === k));
    if (marks('mi')) { hit = true; if (!accept) joins.push(e.id); delete pp.mi; } if (marks('md')) { hit = true; if (accept) joins.push(e.id); delete pp.md; }
    if (hit) d = setIn(d, e.path, { ...e.p, pp, c: tidy(out) });
  }
  // A paragraph whose end is gone runs on into the next one.
  for (const id of joins.reverse()) { const e = index(d).at.get(id); if (!e) continue; const list = getIn(d, e.path.slice(0, -1)), n = e.path[e.path.length - 1], q = list[n + 1]; if (q?.t !== 'p') { if (!e.p.c.length && list.length > 1) d = swap(d, id, []); continue; } const l = list.slice(); l.splice(n, 2, { ...(e.p.c.length ? e.p : { ...q, id }), sect: q.sect, c: tidy([...e.p.c, ...q.c]) }); d = setIn(d, e.path.slice(0, -1), l); }
  return d;
}

// ---- Clipboard ----
/** The selected content as blocks of its own. */
function copied() {
  if (multiOn()) { const keep = sel, m = multi; multi = null; const out = m.list.filter(r => para(r.id)).flatMap(r => { sel = { a: { id: r.id, o: r.a }, b: { id: r.id, o: r.b } }; return copied(); }); sel = keep; multi = m; return out; }
  const cells = View.cells();
  if (cells) { const map = cellMap(cells.t), rows = []; for (let r = cells.r0; r <= cells.r1; r++) rows.push({ rp: {}, cells: map.filter(m => m.r === r && m.col >= cells.c0 && m.col <= cells.c1).map(m => m.x) }); return [{ ...cells.t, raw: undefined, tp: { ...cells.t.tp, w: undefined }, grid: cells.t.grid.slice(cells.c0, cells.c1 + 1), rows }]; }
  if (collapsed()) return []; const [a, b] = ends(), ea = at(a.id), eb = at(b.id), live = c => c.filter(i => !i.f.del && !(i.k === 'x' && !i.v)).map(i => ({ ...i, f: fmt({ ...i.f, cm: undefined, ins: undefined, w: undefined }) }));
  if (a.id === b.id) return [{ ...ea.p, sect: undefined, pp: a.o === 0 && b.o === size(ea.p.c) ? ea.p.pp : {}, raw: undefined, at: undefined, c: live(slice(ea.p.c, a.o, b.o)) }];
  const part = (e, x, y) => ({ ...e.p, sect: undefined, raw: undefined, at: undefined, c: live(slice(e.p.c, x, y)) }), same = ea.path.slice(0, -1).join() === eb.path.slice(0, -1).join();
  const list = same ? getIn(D, ea.path.slice(0, -1)) : D.body, i = same ? ea.path[ea.path.length - 1] : ea.path[1], j = same ? eb.path[eb.path.length - 1] : eb.path[1];
  return list.slice(i, j + 1).map(q => q.id === a.id ? part(ea, a.o) : q.id === b.id ? part(eb, 0, b.o) : q.t === 'p' ? { ...q, sect: undefined, raw: undefined, at: undefined, c: live(q.c) } : q);
}
let docToken = Math.random().toString(36).slice(2);
/** What was copied here last, for the Paste button. */
let lastCopy = null;
function onCopy(e, cutToo) {
  if (!sel || !D || !inDoc()) return; const blocks = copied(); if (!blocks.length) return; e.preventDefault();
  const { text, own } = packed(blocks); lastCopy = { text, own }; e.clipboardData.setData('text/plain', text); e.clipboardData.setData('text/html', Convert.toHtml(blocks)); e.clipboardData.setData('application/x-pagewell', own);
  if (cutToo) remove(true);
}
/** Blocks with the pictures, lists and boxes they need. */
function packed(blocks) {
  const used = {}, nums = {}, boxes = {}; const scan = b => { if (b.t === 't') return b.rows.forEach(r => r.cells.forEach(c => c.c.forEach(scan))); if (b.t !== 'p') return; if (b.pp.num) nums[b.pp.num] = D.nums[b.pp.num]?.levels; b.c.forEach(i => { if (i.k === 'shp' && D.box?.[i.box]) { boxes[i.box] = D.box[i.box]; D.box[i.box].forEach(scan); } if (i.src && typeof pictures.get(i.src) === 'string') used[i.src] = pictures.get(i.src); }); }; blocks.forEach(scan);
  return { text: Convert.toText(blocks), own: JSON.stringify({ token: docToken, blocks, used, nums, boxes }) };
}
async function onPaste(e) { if (!D || !inDoc()) return; e.preventDefault(); await pasteFrom(e.clipboardData); }
async function pasteFrom(data, plain = false) {
  breakTyping(); const how = plain, put = b => pasteBlocks(how === 'merge' ? merged(b) : b), done = () => { again = () => paste(how); }; plain = how === true; done(); const own = !plain && data.getData('application/x-pagewell'), html = !plain && data.getData('text/html'), text = data.getData('text/plain'), files = [...data.files || []].filter(f => f.type.startsWith('image/'));
  if (own) { try { put(await foreign(JSON.parse(own))); return done(); } catch { /* fall through to the other forms */ } }
  if (html && !(files.length && !text)) { const blocks = await Convert.fromHtml(html); if (blocks.length) { put(blocks); return done(); } }
  if (files.length) { for (const f of files) await insertPicture(await readFile(f)); return; }
  if (text) { pasteText(text); done(); }
}
function pasteText(text) { const f = formatAt(para(ends()[0].id), ends()[0].o), lines = text.replace(/\r\n?/g, '\n').replace(/\n$/, '').split('\n'), pp = para(ends()[0].id).pp; if (lines.length === 1) insertText(lines[0], ''); else insertBlocks(lines.map(l => P(l ? [T(l, f)] : [], pick(pp, ['style', 'align', 'num', 'lvl', 'left', 'first'])))); }
function pasteBlocks(blocks) {
  const c = cellHere(), one = blocks.length === 1 && blocks[0].t === 't' ? blocks[0] : null;
  if (one && c) { // cells into cells
    let t = c.t; const m = cellMap(t).find(m => m.r === c.r && m.c === c.c); one.rows.forEach((row, i) => { while (t.rows.length <= m.r + i) t = Table.insertRow(t, t.rows.length - 1, true); const map = cellMap(t); row.cells.forEach((x, j) => { const to = map.find(q => q.r === m.r + i && q.col === m.col + j && !q.under); if (to) t = { ...t, rows: t.rows.map((r, ri) => ri !== to.r ? r : { ...r, cells: r.cells.map((y, yi) => yi !== to.c ? y : { ...y, c: adopt(x.c) }) }) }; }); }); return putTable(t, null);
  }
  insertBlocks(blocks, { whole: blocks.some(b => b.t !== 'p') });
}
/** Blocks from another document: their pictures and lists come along, what only that file understood does not. */
async function foreign({ token, blocks, used, nums, boxes = {} }) {
  const mine = token === docToken, map = {}, ids = {}; let d = D;
  if (!mine) { for (const k in used) { map[k] = await invoke('add_picture', { data: used[k] }); pictures.set(map[k], used[k]); } for (const k in nums) if (nums[k]) [d, ids[k]] = addList(d, nums[k]); D = d; }
  const fix = b => { if (b.t === 't') return { ...b, raw: mine ? b.raw : undefined, rows: b.rows.map(r => ({ ...r, cells: r.cells.map(c => ({ ...c, raw: mine ? c.raw : undefined, c: c.c.map(fix) })) })) }; if (b.t !== 'p') return b; if (mine) return b; const pp = { ...b.pp }; if (pp.num) pp.num = ids[pp.num]; if (pp.style && !styleOf(pp.style)) delete pp.style; return { ...b, pp, raw: undefined, m: undefined, c: b.c.filter(i => i.k !== 'note').flatMap(i => i.k === 'x' ? i.text ? [T(i.text)] : [] : i.k === 'img' ? map[i.src] ? [{ ...i, src: map[i.src], raw: undefined }] : [] : i.k === 'chart' ? [{ ...i, raw: undefined, part: undefined, chart: { ...i.chart, part: undefined, series: i.chart.series.map(s => ({ ...s, o: undefined })) } }] : [{ ...i, f: { ...i.f, raw: undefined, style: styleOf(i.f.style) ? i.f.style : undefined } }]) }; };
  // A copied text box has its own text from now on.
  const own = b => { if (b.t === 't') return { ...b, rows: b.rows.map(r => ({ ...r, cells: r.cells.map(c => ({ ...c, c: c.c.map(own) })) })) }; if (b.t !== 'p') return b; return { ...b, c: b.c.map(i => { if (i.k !== 'shp') return i; const id = 'n' + uid(); D = { ...D, box: { ...D.box, [id]: adopt((boxes[i.box] || [P()]).map(fix)) } }; return { ...i, box: id, raw: mine ? i.raw : undefined }; }) }; };
  // Notes copied within the document keep their number only once.
  return adopt(blocks.filter(b => b.t !== 'x' || mine).map(fix).map(own));
}
const inDoc = () => { const e = document.activeElement; return !!e?.closest?.('#paper') || e === document.body && !Kit.backOpen && !document.querySelector('.k-veil'); };

// ---- Mouse ----
function pointAt(x, y) { const c = document.caretPositionFromPoint(x, y); return c && (View.flow.contains(c.offsetNode) || View.furn.contains(c.offsetNode)) ? View.toModel(c.offsetNode, c.offset) : null; }
/** The place nearest to a point in a margin or between blocks. */
function nearest(x, y) {
  let best = null, d = Infinity; for (const r of View.recs.values()) { const q = r.el.getBoundingClientRect(), k = y < q.top ? q.top - y : y > q.bottom ? y - q.bottom : 0; if (k < d) { d = k; best = { r, q }; } } if (!best) return null;
  const q = best.q, yy = clamp(y, q.top + 3, q.bottom - 3), xx = clamp(x, q.left + 1, q.right - 2); return pointAt(xx, yy) || (() => { const all = [...(best.r.el.pid ? [best.r.el] : best.r.el.querySelectorAll('.p'))], p = y < q.top ? all[0] : all[all.length - 1]; return p && { id: p.pid, o: y < q.top || x < q.left ? 0 : size(para(p.pid).c) }; })();
}
let drag = null;
function onDown(e) {
  if (e.button || !D) return; const t = e.target;
  if (t.closest('.handle, .strip, .bar')) return;
  if (e.ctrlKey && t.closest('.link')) { e.preventDefault(); const p = pointAt(e.clientX, e.clientY); if (p) followLink(p); return; }
  const more_ = e.ctrlKey && !collapsed() && t.closest('.p') ? ranges() : null; if (more_) addEventListener('pointerup', () => setTimeout(() => { if (!collapsed()) setMulti([...more_, ...ranges()].sort((x, y) => at(x.id).n - at(y.id).n || x.a - y.a)); }), { once: true });
  const edge_ = nearEdge(e); if (edge_) { e.preventDefault(); return startEdge(e, edge_); }
  if (t.closest('.sbox')) { if (painter) addEventListener('pointerup', () => setTimeout(paint), { once: true }); return; }
  const a = t.closest('.img, .obj'); if (a && a.closest('.p')?.pid !== undefined) { e.preventDefault(); const p = placeOf(a); pickAt(p.id, p.o); startDrag(a, e); return; }
  if (t.closest('.p, .fnote, .live')) { if (painter) addEventListener('pointerup', () => setTimeout(paint), { once: true }); return; }
  if (t.closest('.hdr, .ftr') && !View.hfEdit) { /* a double click opens it */ }
  if (!t.closest('#desk') || View.hfEdit) return; const box = View.desk.getBoundingClientRect(); if (e.clientX > box.left + View.desk.clientWidth || e.clientY > box.top + View.desk.clientHeight) return;
  e.preventDefault(); const p = nearest(e.clientX, e.clientY); if (!p) return; const r = View.els.get(p.id)?.el.getBoundingClientRect();
  if (r && e.clientX < r.left - 4) { setSel({ a: p, b: p }, false); const s = getSelection(); s.modify('move', 'backward', 'lineboundary'); s.modify('extend', 'forward', 'lineboundary'); const n = e.detail; if (n > 1) setSel({ a: { id: p.id, o: 0 }, b: { id: p.id, o: size(para(p.id).c) } }, false); drag = { lines: { id: p.id, o: 0 } }; return; }
  setSel(e.shiftKey && sel ? { a: sel.a, b: p } : { a: p, b: p }, false); drag = { from: e.shiftKey && sel ? sel.a : p };
}
function startDrag(a, e) { drag = { pic: a, x: e.clientX, y: e.clientY, free: ['left', 'right', 'front', 'behind'].some(c => a.classList.contains(c)) }; }
const placeOf = a => { const p = a.closest('.p'); let n = 0, o = 0; View.walk(p, (x, l) => { if (x === a) { o = n; return true; } n += l; return false; }); return { id: p.pid, o }; };
function onMove(e) {
  if (!drag) { if (e.target.closest?.('#flow table') || document.body.style.cursor) { const n = nearEdge(e); document.body.style.cursor = n ? n.col !== undefined ? 'col-resize' : 'row-resize' : ''; View.flow.classList.toggle('edge', !!n); } return; }
  if (drag.edge) return moveEdge(e);
  if (drag.pic) { if (Math.hypot(e.clientX - drag.x, e.clientY - drag.y) > 6) { drag.moving = true; document.body.style.cursor = 'move'; if (drag.free) return slide(e); dropMark(pointAt(e.clientX, e.clientY) || nearest(e.clientX, e.clientY)); } return; }
  const p = pointAt(e.clientX, e.clientY) || nearest(e.clientX, e.clientY); if (p) setSel(drag.lines ? { a: drag.lines, b: { id: p.id, o: size(para(p.id).c) } } : { a: drag.from, b: p }, false);
}
function onUp(e) {
  if (!drag) return; const d = drag; drag = null; document.body.style.cursor = ''; if (d.edge) return endEdge(d); dropMark(null);
  if (d.moving && d.free) return dropFree(d);
  if (d.moving) { const to = pointAt(e.clientX, e.clientY) || nearest(e.clientX, e.clientY); if (to) movePicked(to); }
}
let mark_ = null;
/** Moves what is dragged along with the pointer. */
function slide(e) { drag.pic.style.translate = `${(e.clientX - drag.x) / View.zoom}px ${(e.clientY - drag.y) / View.zoom}px`; drag.pic.classList.add('moving'); handles(); }
/** Leaves it there: it now belongs to the paragraph at its top, and keeps its place beside that. */
function dropFree(d) {
  const k = picked(), q = View.rect(d.pic), host = at(k.p.id), w = k.i.w * PX, mid = (q.left + q.right) / 2, top = (q.top + q.bottom) / 2 - d.pic.offsetHeight / 2, left = mid - w / 2; let best = View.els.get(host.id);
  if (host.path[0] === 'body' && host.path.length === 2) for (const b of D.body) { const r = b.t === 'p' && View.els.get(b.id); if (!r) continue; const y = View.rect(r.el).top; if (y <= top + 2) best = r; else break; }
  const z = View.rect(best.el), pp = best.look.pp, col = z.left - (pp.left || 0) * PX, width = z.width + ((pp.left || 0) + (pp.right || 0)) * PX, beside = k.i.wrap === 'left' || k.i.wrap === 'right';
  let x = (left - col) / PX, y = (top - z.top) / PX; if (beside) { x = clamp(x, 0, Math.max(0, (width - w) / PX)); y = Math.max(0, y); }
  const i = { ...k.i, x: Math.round(x * 10) / 10, y: Math.round(y * 10) / 10, hf: 'column', vf: 'paragraph' }; delete i.ha; if (beside) i.wrap = x * PX + w / 2 > width / 2 ? 'right' : 'left';
  let n = setBlock(D, { ...k.p, c: tidy([...slice(k.p.c, 0, k.o), ...slice(k.p.c, k.o + 1)]) }); const p = index(n).at.get(best.p.id).p; n = setBlock(n, { ...p, c: [i, ...p.c] });
  d.pic.style.translate = ''; d.pic.classList.remove('moving'); commit(n, { a: { id: p.id, o: 0 }, b: { id: p.id, o: 1 } });
}
function dropMark(p) { mark_?.remove(); mark_ = null; const r = p && caretRect(p); if (!r) return; mark_ = h('div', { class: 'dropmark', style: { left: r.left + 'px', top: r.top + 'px', height: r.height + 'px' } }); document.body.append(mark_); }
function movePicked(to) { const k = picked(); if (!k || to.id === k.p.id && (to.o === k.o || to.o === k.o + 1)) return; let d = setBlock(D, { ...k.p, c: tidy([...slice(k.p.c, 0, k.o), ...slice(k.p.c, k.o + 1)]) }); const q = index(d).at.get(to.id).p, o = to.id === k.p.id && to.o > k.o ? to.o - 1 : to.o; d = setBlock(d, { ...q, c: [...slice(q.c, 0, o), k.i, ...slice(q.c, o)] }); commit(d, { a: { id: to.id, o }, b: { id: to.id, o: o + 1 } }); }

// Dragging the lines of a table
function nearEdge(e) {
  if (View.hfEdit) return null; const el = document.elementFromPoint(e.clientX, e.clientY), td = el?.closest?.('#flow td'); if (!td?.cell) return null; const r = td.getBoundingClientRect(), m = td.cell.m, t = td.closest('table');
  if (Math.abs(e.clientX - r.right) < 4) return { t, col: m.col + m.span - 1 }; if (Math.abs(e.clientX - r.left) < 4 && m.col > 0) return { t, col: m.col - 1 }; if (Math.abs(e.clientY - r.bottom) < 3) return { t, row: m.r + m.down - 1 }; return null;
}
function startEdge(e, n) { const col = n.col !== undefined, box = n.t.getBoundingClientRect(), g = h('div', { class: 'guide ' + (col ? 'v' : 'h'), style: col ? { left: e.clientX + 'px', top: box.top + 'px', height: box.height + 'px' } : { top: e.clientY + 'px', left: box.left + 'px', width: box.width + 'px' } }); document.body.append(g); drag = { edge: n, x: e.clientX, y: e.clientY, dx: 0, dy: 0, g, col }; }
function moveEdge(e) { drag.dx = e.clientX - drag.x; drag.dy = e.clientY - drag.y; if (drag.col) drag.g.style.left = e.clientX + 'px'; else drag.g.style.top = e.clientY + 'px'; }
function endEdge(d) {
  d.g.remove(); const t = at(d.edge.t.tid)?.p; if (!t) return; const k = View.scale * PX, s = sel;
  if (d.col) { if (Math.abs(d.dx) < 2) return; const real = View.rect(d.edge.t).width / PX, sum = t.grid.reduce((a, b) => a + b, 0), grid = t.grid.map(g => g * real / sum), c = d.edge.col, next = c + 1 < grid.length; const by = clamp(d.dx / k, 14 - grid[c], next ? grid[c + 1] - 14 : 2000); grid[c] += by; if (next) grid[c + 1] -= by; commit(setBlock(D, Table.widths({ ...t, grid, tp: { ...t.tp, w: { pt: 1 } } })), s); }
  else { if (Math.abs(d.dy) < 2) return; const row = d.edge.row, tr = [...d.edge.t.rows].filter(r => !r.skip)[row], hh = Math.max(8, tr.getBoundingClientRect().height / k + d.dy / k); commit(setBlock(D, { ...t, rows: t.rows.map((r, i) => i === row ? { ...r, rp: { ...r.rp, h: hh, hr: undefined } } : r) }), s); }
}

function followLink(p) { const i = slice(para(p.id).c, Math.max(0, p.o - 1), p.o + 1).find(i => i.f.link); if (!i) return; const to = i.f.link.to; if (to[0] === '#') return goMark(to.slice(1)); invoke('open_link', { url: to }).catch(e => toast(String(e), { error: true })); }
function goMark(name) { for (const e of index().list) { let o = 0; for (const i of e.p.c) { if (i.bm === name) return goTo({ id: e.id, o }); o += len(i); } } toast('The place this link points to is no longer in the document'); }
/** Moves the caret somewhere and brings it near the top. */
function goTo(p, end) { if (View.hfEdit && at(p.id)?.path[0] !== 'hf') closeHf(); setSel({ a: p, b: end || p }, false); const r = caretRect(p), d = View.desk.getBoundingClientRect(); if (r) View.desk.scrollTo({ top: View.desk.scrollTop + r.top - d.top - Math.min(140, d.height / 4) }); }

// ---- Headers and footers ----
function openHf(kind, page = 0) {
  if (View.mode !== 'print') setView('print');
  if (View.mode !== 'print') { toast('Headers and footers are shown in the print layout'); return; }
  const p = View.pages[page]; if (!p) return; let key = p[kind];
  if (!key) { const name = kind === 'hdr' ? 'header' : 'footer'; key = `new-${name}-${uid()}`; const st = kind === 'hdr' ? 'Header' : 'Footer', sec = p.sec; styleOf(st) || addBuiltin(st, true);
    // One that belongs to every section goes on the first of them, so that the others follow it.
    const own = p.kind === 'default' && !Object.keys(sec.own[kind] || {}).length ? View.secs[0] : sec; let d = { ...D, hf: { ...D.hf, [key]: [P([], { style: st })] } }; d = setSection(d, own, { [kind]: { ...own.own[kind], [p.kind]: key } }); commit(d, sel); }
  View.setHf({ kind, page, key }); const b = D.hf[key].find(b => b.t === 'p'); setSel({ a: { id: b.id, o: size(b.c) }, b: { id: b.id, o: size(b.c) } }); onSelect(true);
}
function closeHf() { if (!View.hfEdit) return; const page = View.hfEdit.page; View.setHf(null); const e = index().list.find(e => e.path[0] === 'body' && View.pageAt(View.els.get(e.id)?.el || View.flow) >= page) || index().list[0]; setSel({ a: { id: e.id, o: 0 }, b: { id: e.id, o: 0 } }, false); onSelect(); }
