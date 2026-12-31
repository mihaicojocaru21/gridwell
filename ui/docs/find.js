// Find and replace, with formatting, special characters and wildcards; and Go to.
'use strict';
const find = { text: '', hits: [], at: -1, look: {}, put: {} };
// Characters that stand for things in a paragraph while it is searched: each keeps the length of what it stands for.
const THINGS = { g: '\uf8f0', f: '\uf8f1', e: '\uf8f2', m: '\uf8f3', n: '\uf8f4', d: '\uf8f5' }, BREAK = '\u2029', WORD = '[\\p{L}\\p{N}_]';
const SIGN = { p: BREAK, t: '\t', l: '\n', s: '\u00a0', '~': '\u2011', '-': '\u00ad', '=': '–', '+': '—', '^': '^' };
const thing = i => i.k === 'img' || i.k === 'shp' || i.k === 'chart' ? 'g' : i.k === 'note' ? i.v === 'en' ? 'e' : 'f' : i.k === 'br' ? i.v === 'column' ? 'n' : 'm' : i.k === 'fld' ? 'd' : null;
const sought = p => p.c.map(i => i.s !== undefined ? i.s : i.k === 'x' && !i.v ? '\u200b' : THINGS[thing(i)] || '\ufffc').join('');
const plainRe = s => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&').replace(/["“”]/g, '["“”]').replace(/['‘’]/g, "['‘’]");
/** What a search text means as a pattern. Throws when it is not finished, as in "[a". */
function pattern(t, { wild, kase, word } = find) {
  let out = '';
  for (let n = 0; n < t.length; n++) {
    const c = t[n], d = t[n + 1];
    if (c === '^' && d !== undefined) { n++; const k = d.toLowerCase(); out += d === '#' ? '\\d' : d === '$' ? '\\p{L}' : d === '?' ? `[^${BREAK}]` : k === 'w' ? '[ \\t\\u00a0]+' : THINGS[k] || (SIGN[k] ? plainRe(SIGN[k]) : plainRe('^' + d)); continue; }
    if (!wild) { out += plainRe(c); continue; }
    if (c === '\\' && d !== undefined) { n++; out += plainRe(d); } else if (c === '?') out += `[^${BREAK}]`; else if (c === '*') out += `[^${BREAK}]*?`; else if (c === '@') out += '+'; else if (c === '<') out += `(?<!${WORD})(?=${WORD})`; else if (c === '>') out += `(?<=${WORD})(?!${WORD})`;
    else if (c === '[') { const z = t.indexOf(']', n + 2); if (z < 0) throw 0; let s = t.slice(n + 1, z); n = z; const not = s[0] === '!'; if (not) s = s.slice(1); out += `[${not ? '^' : ''}${s.replace(/[\\[\]^|]/g, '\\$&')}]`; }
    else if (c === '{') { const m = /^\{(\d+)(?:([,;])(\d*))?\}/.exec(t.slice(n)); if (!m) throw 0; n += m[0].length - 1; out += `{${m[1]}${m[2] ? ',' + m[3] : ''}}`; } else out += c === '(' || c === ')' ? c : plainRe(c);
  }
  return new RegExp(!wild && word ? `(?<!${WORD})(?:${out})(?!${WORD})` : out, kase || wild ? 'gu' : 'giu');
}
const LOOK_NAMES = { b: 'Bold', i: 'Italic', u: 'Underline', strike: 'Strikethrough', hl: 'Highlight', smallCaps: 'Small capitals', caps: 'All capitals', hide: 'Hidden' };
const sayLook = l => Object.entries(l).map(([k, v]) => k === 'style' ? titleCase(styleOf(v)?.name || v) : k === 'font' ? v : k === 'size' ? v + ' pt' : k === 'color' ? 'Colour ' + v : v ? LOOK_NAMES[k] : 'Not ' + LOOK_NAMES[k].toLowerCase()).join(', ');
const wanted = () => Object.keys(find.look).length > 0;
function looksRight(e, base, i) { return Object.entries(find.look).every(([k, v]) => { if (k === 'style') return (e.p.pp.style || defaultStyle()) === v || i.f.style === v; const l = runLook(base, i.f)[k]; return typeof v === 'boolean' ? v === !!(l && l !== 'none') : l === v; }); }
function findAll() {
  const hits = [], t = find.text; find.wrong = false; if (!t && !wanted()) return hits;
  const fits = (e, a, b) => { if (!wanted()) return true; const base = effective(e.p, e).rp, l = slice(e.p.c, a, b).filter(i => !(i.k === 'x' && !i.v)); return l.length > 0 && l.every(i => looksRight(e, base, i)); };
  if (!t) { for (const e of index().list) { const base = effective(e.p, e).rp; let o = 0, last = null; for (const i of e.p.c) { const n = len(i); if (looksRight(e, base, i)) { if (last && last.b === o) last.b += n; else hits.push(last = { id: e.id, a: o, b: o + n }); } o += n; } } return hits; }
  let re; try { re = pattern(t); } catch { find.wrong = true; return hits; }
  if (!/\^p/i.test(t)) { for (const e of index().list) { if (hits.length > 20000) break; for (const m of sought(e.p).matchAll(re)) if (m[0] && fits(e, m.index, m.index + m[0].length)) hits.push({ id: e.id, a: m.index, b: m.index + m[0].length, m }); } return hits; }
  // A paragraph mark in the pattern: paragraphs next to each other are read as one text.
  const list = index().list; let run_ = [];
  const flush = () => { if (run_.length) { const text = run_.map(e => sought(e.p)).join(BREAK), starts = []; let o = 0; for (const e of run_) { starts.push(o); o += size(e.p.c) + 1; } const where = q => { let k = starts.findLastIndex(s => s <= q); return { e: run_[k], o: q - starts[k] }; }; for (const m of text.matchAll(re)) { if (!m[0]) continue; const a = where(m.index), z = where(m.index + m[0].length); if (fits(a.e, a.o, a.e === z.e ? z.o : Infinity)) hits.push({ id: a.e.id, a: a.o, b: a.e === z.e ? z.o : size(a.e.p.c), end: a.e === z.e ? undefined : { id: z.e.id, o: z.o }, m }); } } run_ = []; };
  for (const e of list) { const l = run_[run_.length - 1]; if (l && !(l.path.length === e.path.length && l.path.slice(0, -1).join() === e.path.slice(0, -1).join() && l.path.at(-1) + 1 === e.path.at(-1))) flush(); run_.push(e); } flush();
  return hits;
}
const tailOf = x => x.end || { id: x.id, o: x.b };
function search(jump) {
  if (openPane.left?.id !== 'find') return; const hits = findAll();
  find.hits = hits; if (jump) { const s = sel ? ends()[0] : null; find.at = s ? hits.findIndex(x => !before(tailOf(x), s)) : 0; if (find.at < 0) find.at = 0; if (hits.length) goHit(); else CSS.highlights.delete('current'); } else if (find.at >= hits.length) find.at = 0;
  showHits();
}
function rangeOf(x) { const z = tailOf(x), a = View.toDom(x.id, x.a, true), b = View.toDom(z.id, z.o); if (!a || !b) return null; const r = new Range(); r.setStart(a[0], a[1]); r.setEnd(b[0], b[1]); return r; }
function showHits() {
  const { hits } = find, box = openPane.left.body; CSS.highlights.set('found', new Highlight(...hits.slice(0, 3000).map(rangeOf).filter(Boolean))); const cur = hits[find.at] && rangeOf(hits[find.at]); if (cur) { const l = new Highlight(cur); l.priority = 1; CSS.highlights.set('current', l); }
  box.querySelector('.count').textContent = find.wrong ? 'This pattern is not finished' : !find.text && !wanted() ? '' : hits.length ? `${find.at + 1} of ${hits.length}` : 'No matches';
  const from = clamp(find.at - 20, 0, Math.max(0, hits.length - 60)); box.querySelector('.found').replaceChildren(...hits.slice(from, from + 60).map((x, i) => { const t = flat(para(x.id)).replace(/[\u200b\ufffc\n\t]/g, ' '); const b = h('button', { class: from + i === find.at ? 'on' : '', onclick: () => { find.at = from + i; goHit(); showHits(); } }, (x.a > 28 ? '…' : '') + t.slice(Math.max(0, x.a - 28), x.a), h('mark', {}, t.slice(x.a, x.b) + (x.end ? '¶' : '')), t.slice(x.b, x.b + 40)); return b; }));
}
function goHit() { const x = find.hits[find.at]; if (x) goTo({ id: x.id, o: x.a }, tailOf(x)); }
function nextHit(d) { if (!find.hits.length) return; find.at = (find.at + d + find.hits.length) % find.hits.length; goHit(); showHits(); }
/** Writes a word in place of another, just as it is. */
function replaceIn(d, x, text) { const e = index(d).at.get(x.id), old = slice(e.p.c, x.a, x.b), f = old.find(i => i.s !== undefined)?.f || PLAIN, stays = tracking() ? removed(old) : [], add = text ? [T(text, tracking() ? fmt({ ...f, ins: me() }) : f)] : []; return setIn(d, e.path, { ...e.p, c: tidy([...slice(e.p.c, 0, x.a), ...stays, ...add, ...slice(e.p.c, x.b)]) }); }
/** Puts the replacement for one match in the document, with its special characters and formatting. */
function replaceHit(d, x, text) {
  const e = index(d).at.get(x.id), put = Object.keys(find.put).length, base = effective(e.p, e).rp, { style, ...run_ } = find.put, cs = style && styleOf(style)?.type === 'c', dress = f => put ? withLook(cs ? fmt({ ...f, style }) : f, base, Object.fromEntries(Object.entries(run_).map(([k, v]) => [k, k === 'u' ? v ? 'single' : 'none' : k === 'hl' ? v ? 'yellow' : 'none' : v]))) : f;
  const old = slice(e.p.c, x.a, x.b), f = old.find(i => i.s !== undefined)?.f || e.p.c.find(i => i.s !== undefined)?.f || PLAIN, onP = p => style && !cs ? { ...p, pp: { ...p.pp, style: style === defaultStyle() ? undefined : style } } : p;
  // With no text but a look, only the look changes.
  if (!text && put) return setIn(d, e.path, onP({ ...e.p, c: tidy([...slice(e.p.c, 0, x.a), ...old.map(i => ({ ...i, f: dress(i.f) })), ...slice(e.p.c, x.b)]) }));
  const parts = [[]], say = s => s.split(BREAK).forEach((t, n) => { if (n) parts.push([]); if (t) parts[parts.length - 1].push(T(t, dress(f))); });
  for (let n = 0; n < text.length; n++) { const c = text[n], k = (text[n + 1] || '').toLowerCase(); if (c === '^' && k) { n++; if (k === '&') { if (x.end) say(x.m[0]); else parts[parts.length - 1].push(...old.map(i => ({ ...i, f: dress(i.f) }))); } else if (k === 'm' || k === 'n') parts[parts.length - 1].push({ k: 'br', v: k === 'm' ? 'page' : 'column', f: PLAIN }); else say(SIGN[k] ?? '^' + text[n]); } else if (find.wild && c === '\\' && /\d/.test(k)) { n++; say(x.m[+k] || ''); } else if (find.wild && c === '\\' && k) { n++; say(text[n]); } else say(c); }
  const t = tracking(), mark = l => t ? l.map(i => ({ ...i, f: fmt({ ...i.f, ins: me(), del: undefined }) })) : l; let p, tail;
  if (x.end) { [d] = cut(d, { id: x.id, o: x.a }, tailOf(x)); p = index(d).at.get(x.id).p; tail = slice(p.c, x.a); } else { p = e.p; tail = [...t ? removed(old) : [], ...slice(p.c, x.b)]; }
  p = onP(p); const head = slice(p.c, 0, x.a), n = parts.length - 1; if (!n) return setBlock(d, { ...p, c: tidy([...head, ...mark(parts[0]), ...tail]) });
  return swap(d, p.id, parts.map((l, i) => ({ ...p, ...(i ? { id: uid(), at: undefined } : {}), pp: i < n && t ? { ...p.pp, mi: me() } : i ? omit(p.pp, ['pageBreak']) : p.pp, sect: i === n ? p.sect : undefined, c: tidy([...(i ? [] : head), ...mark(l), ...(i === n ? tail : [])]) })));
}
function replaceOne(text) { const x = find.hits[find.at]; if (!x) return toast('Nothing to replace'); const d = replaceHit(D, x, text), to = { id: x.id, o: Math.min(x.a + text.length, size(index(d).at.get(x.id).p.c)) }; commit(d, { a: to, b: to }); search(false); if (find.hits.length) { if (tracking() || !text) { const k = find.hits.findIndex(q => before(to, { id: q.id, o: q.a }) && (q.id !== x.id || q.a > x.a)); find.at = k < 0 ? 0 : k; } goHit(); showHits(); } }
function replaceAll(text) { const n = find.hits.length; if (!n) return toast('Nothing to replace'); let d = D; for (const x of find.hits.slice().reverse()) d = replaceHit(d, x, text); const s = index(d).at; commit(d, s.has(sel.a.id) && s.has(sel.b.id) ? sel : null); search(false); toast(`Replaced ${n} ${n === 1 ? 'match' : 'matches'}`, { action: 'Undo', run: undo }); }

function showFind(withReplace) {
  const word = !collapsed() && sel.a.id === sel.b.id ? textOf(slice(para(sel.a.id).c, ends()[0].o, ends()[1].o)) : '';
  if (openPane.left?.id === 'find') { if (withReplace) openPane.left.body.querySelector('.with').hidden = false; const i = openPane.left.body.querySelector('input'); if (word) { i.value = word; find.text = word; search(true); } i.focus(); i.select(); return; }
  const go = () => { clearTimeout(find.timer); find.text = q.value; search(true); };
  const key = e => { e.stopPropagation(); if (e.key === 'Enter') { e.preventDefault(); if (find.text !== q.value) go(); else nextHit(e.shiftKey ? -1 : 1); } if (e.key === 'Escape') { setPane('left'); focusDoc(); } if (e.ctrlKey && e.key.toLowerCase() === 'h') { e.preventDefault(); rep.hidden = false; r.focus(); } };
  let last = null; const q = h('input', { class: 'k-field', placeholder: 'Find', 'aria-label': 'Find', style: { flex: 1 }, onkeydown: key, onfocus: () => { last = q; }, oninput: () => { clearTimeout(find.timer); find.timer = setTimeout(go, 150); } }), r = h('input', { class: 'k-field', placeholder: 'Replace with', 'aria-label': 'Replace with', onfocus: () => { last = r; }, onkeydown: e => { e.stopPropagation(); if (e.key === 'Enter') replaceOne(r.value); if (e.key === 'Escape') { setPane('left'); focusDoc(); } } }); q.value = word || find.text;
  const check = (id, label) => { const i = h('input', { type: 'checkbox', checked: !!find[id], onchange: () => { find[id] = i.checked; still_(); search(true); } }); boxes[id] = i; return h('label', { class: 'k-check' }, i, label); }, boxes = {}, still_ = () => { boxes.kase.disabled = boxes.word.disabled = !!find.wild; };
  const says = { look: h('small', { class: 'none' }), put: h('small', { class: 'none' }) }, sayAll = () => { for (const k in says) { const t = sayLook(find[k]); says[k].textContent = t && 'With: ' + t; says[k].hidden = !t; } };
  const which = () => last === r && !rep.hidden ? 'put' : 'look', set = p => { const k = which(); find[k] = { ...find[k] }; for (const n in p) if (p[n] === undefined || JSON.stringify(find[k][n]) === JSON.stringify(p[n])) delete find[k][n]; else find[k][n] = p[n]; sayAll(); if (k === 'look') search(true); };
  const formats_ = e => menu(e.currentTarget, [{ header: which() === 'put' ? 'Look of the replacement' : 'Look to find' }, ...['b', 'i', 'u', 'strike', 'hl', 'smallCaps', 'caps', 'hide'].map(k => ({ label: LOOK_NAMES[k], checked: find[which()][k] === true, run: () => set({ [k]: true }) })), { label: 'Not', items: ['b', 'i', 'u', 'strike', 'hl'].map(k => ({ label: LOOK_NAMES[k], checked: find[which()][k] === false, run: () => set({ [k]: false }) })) }, '-', { label: 'Font and size…', run: async () => { const k = which(), l = find[k], v = await form({ title: 'Font', fields: [{ id: 'font', label: 'Font', type: 'select', value: l.font || '', options: [{ value: '', label: 'Any' }, ...fonts().filter(f => f.value).map(f => f.value)] }, { id: 'size', label: 'Size, pt (empty for any)', type: 'number', min: 1, max: 1638, step: .5, value: l.size ?? '' }, { id: 'color', label: 'Colour, as #rrggbb (empty for any)', value: l.color || '' }] }); if (!v) return; find[k] = { ...l }; for (const n of ['font', 'size', 'color']) if (v[n]) find[k][n] = n === 'color' ? v[n].toLowerCase() : v[n]; else delete find[k][n]; sayAll(); if (k === 'look') search(true); } }, { label: 'Style', items: quickStyles().map(s => ({ label: titleCase(styleOf(s.value)?.name || BUILTIN[s.value]?.name || s.value), checked: find[which()].style === s.value, run: () => { styleOf(s.value) || addBuiltin(s.value); set({ style: s.value }); } })) }, '-', { label: 'Any formatting', disabled: !Object.keys(find[which()]).length, run: () => { find[which()] = {}; sayAll(); search(true); } }]);
  const put = s => { const i = last || q, a = i.selectionStart, z = i.selectionEnd; i.setRangeText(s, a, z, 'end'); i.focus(); if (i === q) go(); };
  const specials = e => { const rep_ = which() === 'put', l = [['^p', 'Paragraph mark'], ['^t', 'Tab'], ['^l', 'Line break'], ['^s', 'Fixed space'], ['^~', 'Fixed hyphen'], ['^-', 'Optional hyphen'], ['^=', 'En dash'], ['^+', 'Em dash'], ['^m', 'Page break'], ['^n', 'Column break'], ...(rep_ ? [['^&', 'The text that was found']] : [['^?', 'Any character'], ['^#', 'Any digit'], ['^$', 'Any letter'], ['^w', 'Any space'], ['^g', 'Picture or shape'], ['^f', 'Footnote mark'], ['^e', 'Endnote mark'], ['^d', 'Field']])], w = rep_ ? [['\\1', 'First group in brackets']] : [['?', 'Any character'], ['*', 'Any characters'], ['@', 'One or more of the one before'], ['<', 'Start of a word'], ['>', 'End of a word'], ['[a-z]', 'One of these'], ['[!a-z]', 'None of these'], ['{2,4}', 'This many times'], ['()', 'Group']]; menu(e.currentTarget, [...l.map(([s, label]) => ({ label, keys: s, run: () => put(s) })), ...(find.wild ? ['-', { header: 'Wildcards' }, ...w.map(([s, label]) => ({ label, keys: s, run: () => put(s) }))] : [])]); };
  const keep = f => h('button', { class: 'k-btn', onpointerdown: e => e.preventDefault(), onclick: f }), rep = h('div', { class: 'stack with', hidden: !withReplace }, r, says.put, h('div', { class: 'pair' }, h('button', { class: 'k-btn', onclick: () => replaceOne(r.value) }, 'Replace'), h('button', { class: 'k-btn', onclick: () => replaceAll(r.value) }, 'Replace all'))), more = [keep(formats_), keep(specials)]; more[0].append('Format'); more[1].append('Special');
  setPane('left', 'find', withReplace ? 'Find and replace' : 'Find', h('div', {}, h('div', { class: 'stack' }, h('div', { class: 'pair' }, q, h('button', { class: 'k-cmd', 'data-tip': 'Previous', 'data-keys': 'Shift+Enter', 'aria-label': 'Previous', onclick: () => nextHit(-1) }, icon('up')), h('button', { class: 'k-cmd', 'data-tip': 'Next', 'data-keys': 'Enter', 'aria-label': 'Next', onclick: () => nextHit(1) }, icon('down'))), says.look, h('div', { class: 'pair' }, check('kase', 'Match case'), check('word', 'Whole words')), check('wild', 'Use wildcards'), h('div', { class: 'pair' }, more), rep, h('small', { class: 'count none' })), h('div', { class: 'found' })), () => { CSS.highlights.delete('found'); CSS.highlights.delete('current'); find.hits = []; find.text = ''; find.look = {}; find.put = {}; });
  sayAll(); still_(); q.focus(); q.select(); find.text = q.value; if (q.value) search(true);
}

// ---- Go to ----
const PLACES = {
  page: ['Page'], section: ['Section', () => sections().map(s => D.body[s.from]).map(b => b && firstOf(b)).filter(Boolean)], heading: ['Heading', () => headings().map(x => ({ id: x.e.id, o: 0 }))],
  table: ['Table', () => D.body.filter(b => b.t === 't').map(firstText).filter(Boolean)], graphic: ['Picture, shape or chart', () => spots(i => thing(i) === 'g')], footnote: ['Footnote', () => spots(i => i.k === 'note' && i.v === 'fn')], endnote: ['Endnote', () => spots(i => i.k === 'note' && i.v === 'en')],
  comment: ['Comment', () => [...commentSpots().entries()].filter(([id]) => !D.comments.find(c => c.id === id)?.parent).map(x => x[1].a)], bookmark: ['Bookmark'], equation: ['Equation', () => spots(i => i.math)],
};
const firstOf = b => b.t === 'p' ? { id: b.id, o: 0 } : b.t === 't' ? firstText(b) : null;
function spots(test) { const l = []; for (const e of index().list) if (e.path[0] === 'body') { let o = 0; for (const i of e.p.c) { if (test(i)) l.push({ id: e.id, o }); o += len(i); } } return l; }
let lastPlace = 'page';
async function goDialog() {
  const v = await form({ title: 'Go to', ok: 'Go', intro: 'A number, or +1 and -1 for the next and the previous one. For a bookmark, its name', fields: [{ id: 'k', label: 'What', type: 'select', value: lastPlace, options: Object.entries(PLACES).map(([value, [label]]) => ({ value, label })) }, { id: 'n', label: 'Which', value: lastPlace === 'page' ? pageHere() + 1 : '' }] }); if (!v) return; lastPlace = v.k; const n = v.n.trim();
  if (v.k === 'bookmark') { const b = bookmarks().find(b => b.toLowerCase() === n.toLowerCase()); return b ? goMark(b) : toast('There is no bookmark with this name'); }
  const m = /^([+-]?)(\d*)$/.exec(n); if (!m) return toast('Type a number'); const by = +(m[2] || 1), step_ = m[1] || !n ? m[1] === '-' ? -by : by : 0;
  if (v.k === 'page') return goPage(clamp(step_ ? pageHere() + step_ : (View.pages.findIndex(p => p.n === by) + 1 || by) - 1, 0, View.pages.length - 1));
  const l = PLACES[v.k][1](), here = ends()[0], k = l.filter(p => before(p, here) && !(p.id === here.id && p.o === here.o)).length, on = l[k] && l[k].id === here.id && l[k].o === here.o; if (!l.length) return toast('There is nothing of this kind in the document');
  goTo(l[clamp(step_ ? step_ > 0 ? k + step_ - (on ? 0 : 1) : k + step_ : by - 1, 0, l.length - 1)]);
}
