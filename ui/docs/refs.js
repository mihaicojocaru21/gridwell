// References: captions, cross-references, tables of figures, citations, the bibliography and the index.
'use strict';
// ---- Fields that fill whole paragraphs ----
/** Every field of one kind that runs over paragraphs of the text: {i, j, instr}. */
function fieldRanges(name, d = D) {
  const out = []; let open = null, depth = 0; const re = new RegExp(`<w:instrText[^>]*>\\s*${name}\\b`);
  d.body.forEach((b, n) => { for (const x of b.t === 'p' ? b.c : []) { const m = x.xml || ''; if (/fldCharType="begin"/.test(m)) { depth++; if (depth === 1) open = { i: n, instr: '' }; } else if (depth === 1 && /instrText/.test(m)) { open.is ||= re.test(m); open.instr += m.replace(/<[^>]*>/g, '').replace(/&quot;/g, '"').replace(/&amp;/g, '&'); } else if (/fldCharType="end"/.test(m) && depth && !--depth) { if (open.is) out.push({ i: open.i, j: n, instr: open.instr.trim() }); } } });
  return out;
}
const isMark = (x, k) => new RegExp(`fldCharType="${k}"`).test(x.xml || '');
const fieldOpen = instr => [mk('<w:fldChar w:fldCharType="begin"/>'), mk(`<w:instrText xml:space="preserve"> ${instr.replace(/&/g, '&amp;').replace(/</g, '&lt;')} </w:instrText>`), mk('<w:fldChar w:fldCharType="separate"/>')];
function fieldRows(instr, rows) { const l = rows.slice(), z = l.length - 1; l[0] = { ...l[0], c: [...fieldOpen(instr), ...l[0].c] }; l[z] = { ...l[z], c: [...l[z].c, tocEnd()] }; return l; }
/** Puts new paragraphs in a field and keeps what stands before and after it. */
function refill(d, r, rows) {
  const first = d.body[r.i], last = d.body[r.j], s = first.c.findIndex(x => isMark(x, 'separate')), e = last.c.map(x => isMark(x, 'end')).lastIndexOf(true), lone = r.j > r.i && !textOf(last.c.slice(0, e)).trim(), l = rows.map(p => ({ ...p, w: first.w })), z = l.length - 1;
  if (s < 0) return d; const same = r.j - r.i + 1 - (lone ? 1 : 0) === rows.length && rows.every((p, n) => textOf(p.c) === textOf((n ? d.body[r.i + n].c : first.c.slice(s + 1)).filter(x => x.v !== 0)));
  if (same) return d; const head = first.c.slice(0, s + 1); if (size(head.filter(x => x.v !== 0))) l[0] = { ...l[0], pp: first.pp }; l[0] = { ...l[0], c: [...head, ...l[0].c] };
  if (!lone) l[z] = { ...l[z], c: [...l[z].c, ...last.c.slice(e)], sect: last.sect }; return { ...d, body: [...d.body.slice(0, r.i), ...l, ...d.body.slice(lone ? r.j : r.j + 1)] };
}
/** The selection, or the start of the text when what was selected is gone. */
const heldSel = d => sel && index(d).at.has(sel.a.id) && index(d).at.has(sel.b.id) && sel.a.o <= size(index(d).at.get(sel.a.id).p.c) && sel.b.o <= size(index(d).at.get(sel.b.id).p.c) ? sel : (p => ({ a: p, b: p }))({ id: index(d).list[0].id, o: 0 });

// ---- Captions ----
const seqOf = c => c.find(i => i.k === 'fld' && /^\s*SEQ\s/i.test(i.instr)), seqName = i => /^\s*SEQ\s+("[^"]+"|\S+)/i.exec(i.instr)[1].replace(/"/g, '');
const captions = label => index().list.filter(e => e.path[0] === 'body' || e.path[0] === 'box').map(e => ({ e, s: seqOf(e.p.c) })).filter(x => x.s && (!label || seqName(x.s) === label));
const captionLabels = () => [...new Set(['Figure', 'Table', 'Equation', ...captions().map(x => seqName(x.s))])];
async function captionDialog() {
  const k = picked(), t = tableHere(), labels = captionLabels(), v = await form({ title: 'Insert caption', fields: [{ id: 'l', label: 'Label', type: 'select', value: t && !k ? 'Table' : 'Figure', options: labels }, { id: 'n', label: 'Or a label of your own', placeholder: 'For example, Map' }, { id: 't', label: 'Text' }, { id: 'p', label: 'Position', type: 'select', value: t && !k ? 'above' : 'below', options: [{ value: 'above', label: 'Above' }, { value: 'below', label: 'Below' }] }, { id: 'x', label: 'Leave the label out of the caption', type: 'check' }] });
  if (!v) return; const label = v.n.trim().replace(/[\\"]/g, '') || v.l, name = /\s/.test(label) ? label.replace(/\s+/g, '_') : label; styleOf('Caption') || addBuiltin('Caption');
  const c_ = [T(v.x ? '' : label + ' '), { k: 'fld', instr: `SEQ ${name} \\* ARABIC`, text: '1', f: PLAIN }, T(v.t ? (/^[\p{L}\p{N}]/u.test(v.t) ? ': ' : '') + v.t : '')].filter(i => i.s !== ''), e = at(sel.b.id), target = t && !k ? t.t.id : e.id, path = index().at.get(target).path, up = path.slice(0, -1), i = path[path.length - 1], list = getIn(D, up).slice();
  if (path[0] !== 'body' && path[0] !== 'box') return toast('Captions can be added to the text of the document only');
  const p = P(c_, strip({ style: 'Caption', align: k ? effective(k.p, at(k.p.id)).pp.align : undefined, next: v.p === 'above' || undefined })), b = list[i], n = v.p === 'above' ? i : i + 1; if (n === i + 1 && b.sect) { list[i] = { ...b, sect: undefined }; p.sect = b.sect; } list.splice(n, 0, p); const o = size(c_);
  commit(renumber(setIn(D, up, list)), { a: { id: p.id, o }, b: { id: p.id, o } });
}
/** Caption numbers in reading order, and the references that repeat them. */
function renumber(d) {
  const seq = {}; const each = fn => { for (const e of index(d).list) if (e.p.c.some(i => i.k === 'fld')) { const c_ = e.p.c.map(i => { if (i.k !== 'fld') return i; const t = fn(i, e); if (t === undefined || t === i.text) return i; const { raw, ...r } = i; void raw; return { ...r, text: t }; }); if (c_.some((x, n) => x !== e.p.c[n])) d = setIn(d, e.path, { ...e.p, c: c_ }); } };
  each((i, e) => { if (!/^\s*SEQ\s/i.test(i.instr) || e.path[0] === 'hf') return; const n = seqName(i), r = /\\r\s*(\d+)/.exec(i.instr); if (/\\c\b/.test(i.instr)) return String(seq[n] || 0); return numeral(seq[n] = r ? +r[1] : (seq[n] || 0) + 1, { ROMAN: 'upperRoman', roman: 'lowerRoman', ALPHABETIC: 'upperLetter', alphabetic: 'lowerLetter' }[/\\\*\s*(\w+)/.exec(i.instr)?.[1]] || 'decimal'); });
  const spots = markSpots(d), order = index(d), numbers = d === D ? View.numbers : null;
  const notes = new Map(), n_ = { fn: 0, en: 0 }; for (const e of order.list) if (e.path[0] === 'body') for (const i of e.p.c) if (i.k === 'note') notes.set(i, noteText(i.v, ++n_[i.v]));
  each((i, e) => { const m = /^\s*(REF|NOTEREF)\s+(\S+)/i.exec(i.instr), s = m && spots.get(m[2]); if (!s) return; if (/^N/i.test(m[1]) && !/\\p\b/.test(i.instr)) return notes.get(slice(order.at.get(s.id).p.c, s.o, s.end ?? s.o + 2).find(x => x.k === 'note')); if (/\\p\b/.test(i.instr)) { const n = order.at.get(s.id).n; return n < e.n || n === e.n && s.o < offsetOf(e.p, i) ? 'above' : 'below'; } if (/\\[rnw]\b/.test(i.instr)) return numbers ? (numbers.get(s.id)?.text || '0').replace(/\.$/, '') : undefined; return s.text; });
  return d;
}
const noteText = (kind, n) => kind === 'en' ? numeral(n, 'lowerRoman') : String(n);
const offsetOf = (p, i) => { let n = 0; for (const x of p.c) { if (x === i) break; n += len(x); } return n; };
/** Where every bookmark is and the text in it, as far as it lies within one paragraph. */
function markSpots(d = D) { const m = new Map(); for (const e of index(d).list) { let o = 0; const open = new Map(); for (const i of e.p.c) { if (i.bm) { const id = /w:id="(\d+)"/.exec(i.xml || '')?.[1]; open.set(id, i.bm); m.set(i.bm, { id: e.id, o, text: '' }); } else if (/^<w:bookmarkEnd/.test(i.xml || '')) { const id = /w:id="(\d+)"/.exec(i.xml)?.[1]; const s = m.get(open.get(id)); if (s) { s.end = o; open.delete(id); } } else for (const b of open.values()) m.get(b).text += textOf([i]); o += len(i); } } return m; }

// ---- Tables of figures ----
function figureRows(label) {
  styleOf('TableofFigures') || addBuiltin('TableofFigures'); const w = pageWidth();
  return captions(label).filter(x => x.e.path[0] === 'body').map(x => markHeading(x.e.id) && x.e.id).map(id => { const p = para(id), name = p.c.find(i => /^_(Toc|Ref)/.test(i.bm || '')).bm, f = fmt({ link: { to: '#' + name, tip: '' } }); return P([T(textOf(p.c).trim() + '\t', f), { k: 'fld', instr: `PAGEREF ${name} \\h`, text: String(View.pageOfMark(name) || 1), f }], { style: 'TableofFigures', tabs: [{ p: w, v: 'right', l: 'dot' }] }); });
}
function insertFigures(label) { if (!captions(label).length) return toast(`There are no captions with the label ${label} yet`); const before_ = D, s = sel; const rows = figureRows(label); insertBlocks(fieldRows(`TOC \\h \\z \\c "${label}"`, rows), { whole: true }); if (undoList.length) undoList[undoList.length - 1] = { d: before_, sel: s }; }
const figureTables = d => fieldRanges('TOC', d).filter(r => /\\c\s/.test(r.instr)), figureMenu = () => [...captionLabels().map(l => ({ label: { Figure: 'Table of figures', Table: 'Table of tables', Equation: 'Table of equations' }[l] || `Table of: ${l}`, disabled: !captions(l).length, run: () => insertFigures(l) })), '-', { label: 'Update', disabled: !figureTables().length, run: () => updateFields() }];

// ---- Cross-references ----
/** Names a stretch of a paragraph, or finds the name it already has. */
function markSpan(id, a, b) {
  const p = para(id), bare = (x, y) => slice(p.c, x, y).every(i => i.k === 'x' && !i.v); for (const [n, s] of markSpots()) if (/^_(Ref|Toc)/.test(n) && s.id === id && s.end !== undefined && bare(Math.min(s.o, a), Math.max(s.o, a)) && bare(Math.min(s.end, b), Math.max(s.end, b))) return n;
  const name = '_Ref' + (Date.now() % 1e8) + uid(), [x, y] = markItems(name); D = setBlock(D, { ...p, c: [...slice(p.c, 0, a), x, ...slice(p.c, a, b), y, ...slice(p.c, b)] }); const move = s => s.id === id ? { ...s, o: s.o + (s.o >= a ? 1 : 0) + (s.o >= b && b > a ? 1 : 0) } : s; if (sel) sel = { a: move(sel.a), b: move(sel.b) }; return name;
}
async function crossDialog() {
  if (!sel) return; const kinds = [['head', 'Heading'], ['num', 'Numbered item'], ['mark', 'Bookmark'], ['fn', 'Footnote'], ['en', 'Endnote'], ...captionLabels().map(l => ['c:' + l, l])], notes = k => index().list.filter(e => e.path[0] === 'body').flatMap(e => e.p.c.filter(i => i.k === 'note' && i.v === k).map(i => ({ id: e.id, i })));
  const things = k => k === 'head' ? headings().map(({ e }) => ({ e, t: [View.numbers.get(e.id)?.text, textOf(e.p.c)].filter(Boolean).join(' ') })) : k === 'num' ? index().list.filter(e => View.numbers.get(e.id) && View.numbers.get(e.id).lv.fmt !== 'bullet').map(e => ({ e, t: View.numbers.get(e.id).text + ' ' + textOf(e.p.c) })) : k === 'mark' ? bookmarks().map(b => ({ b, t: b })) : k === 'fn' || k === 'en' ? notes(k).map((n, x) => ({ n, t: `${noteText(k, x + 1)} ${(D[k][n.i.id] || []).map(b => textOf(b.c || [])).join(' ').trim()}` })) : captions(k.slice(2)).map(x => ({ e: x.e, cap: x.s, t: textOf(x.e.p.c) }));
  const shows = k => k[0] === 'c' ? [['whole', 'Entire caption'], ['label', 'Only label and number'], ['text', 'Only caption text'], ['page', 'Page number'], ['rel', 'Above or below']] : k === 'fn' || k === 'en' ? [['note', k === 'fn' ? 'Footnote number' : 'Endnote number'], ['page', 'Page number'], ['rel', 'Above or below']] : [['whole', k === 'head' ? 'Heading text' : k === 'num' ? 'Paragraph text' : 'Bookmark text'], ['page', 'Page number'], ...(k === 'mark' ? [] : [['num', k === 'head' ? 'Heading number' : 'Paragraph number']]), ['rel', 'Above or below']];
  let list = [], at_ = 0; const kind = h('select', { class: 'k-field' }, kinds.map(([v, l]) => h('option', { value: v }, l))), show = h('select', { class: 'k-field' }), link = h('input', { type: 'checkbox', checked: true }), box = h('div', { class: 'picklist', role: 'listbox', tabindex: '0', 'aria-label': 'For which one' }), row = (t, e) => h('label', { class: 'k-label' }, h('span', {}, t), e);
  const pick_ = n => { at_ = clamp(n, 0, list.length - 1); [...box.children].forEach((b, i) => { b.setAttribute('aria-selected', i === at_); if (i === at_) b.scrollIntoView({ block: 'nearest' }); }); };
  const fill = () => { list = things(kind.value); show.replaceChildren(...shows(kind.value).map(([v, l]) => h('option', { value: v }, l))); box.replaceChildren(...(list.length ? list.map((x, i) => h('div', { role: 'option', onclick: () => pick_(i), ondblclick: () => box.closest('form').requestSubmit() }, x.t.slice(0, 120) || 'Empty')) : [h('p', { class: 'none' }, 'There is nothing of this kind in the document')])); if (list.length) pick_(0); };
  kind.onchange = fill; box.onkeydown = e => { const d = { ArrowDown: 1, ArrowUp: -1 }[e.key]; if (d && list.length) { e.preventDefault(); pick_(at_ + d); } }; kind.value = headings().length ? 'head' : captions().length ? 'c:' + seqName(captions()[0].s) : 'mark'; fill();
  const ok = await dialog({ title: 'Cross-reference', body: h('div', { style: { display: 'grid', gap: '12px' } }, h('div', { class: 'two' }, row('Refer to', kind), row('Show', show)), row('For which one', box), h('label', { class: 'k-check' }, link, 'Insert as a link')), buttons: [{ label: 'Insert', primary: true, value: true, check: () => !!list.length }, { label: 'Cancel' }] });
  if (!ok) return; const x = list[at_], how = show.value, was = D, wasSel = sel; let name = x.b;
  if (x.n) name = markSpan(x.n.id, offsetOf(para(x.n.id), x.n.i), offsetOf(para(x.n.id), x.n.i) + 1); else if (x.e) { const c = x.e.p.c, end = x.cap ? offsetOf(x.e.p, x.cap) + 1 : 0, sep = x.cap ? /^[\s:.–—-]*/.exec(slice(c, end).map(i => i.s ?? '').join(''))[0].length : 0; name = how === 'label' ? markSpan(x.e.id, 0, end) : how === 'text' ? markSpan(x.e.id, end + sep, size(c)) : markSpan(x.e.id, 0, size(c)); }
  const h_ = link.checked ? ' \\h' : '', instr = how === 'page' ? `PAGEREF ${name}${h_}` : how === 'note' ? `NOTEREF ${name}${h_}` : `REF ${name}${how === 'rel' ? ' \\p' : how === 'num' ? ' \\r' : ''}${h_}`; View.update(); const text = how === 'page' ? String(View.pageOfMark(name) || 1) : how === 'note' ? x.t.split(' ')[0] : markSpots().get(name)?.text || '';
  insertItems([{ k: 'fld', instr, text, f: formatAt(para(ends()[0].id), ends()[0].o) }]); D = renumber(D); View.update(); if (undoList.length) undoList[undoList.length - 1] = { d: was, sel: wasSel }; focusDoc();
}

// ---- Citations ----
const STYLES = ['APA', 'MLA', 'Chicago'], cites = () => D.cites || { style: 'APA', list: [] }, citeStyle = () => STYLES.includes(cites().style) ? cites().style : 'APA';
const KINDS = { Book: ['Book', 'Title Year City Publisher Edition'], BookSection: ['Book section', 'Title BookTitle Year Pages City Publisher'], JournalArticle: ['Journal article', 'Title JournalName Year Volume Issue Pages'], ArticleInAPeriodical: ['Article in a newspaper or magazine', 'Title PeriodicalTitle Year Month Day Pages'], ConferenceProceedings: ['Conference paper', 'Title ConferenceName Year Pages City Publisher'], Report: ['Report', 'Title Institution Year City Publisher'], InternetSite: ['Web site', 'Title InternetSiteTitle Year Month Day URL YearAccessed MonthAccessed DayAccessed'], DocumentFromInternetSite: ['Document from a web site', 'Title InternetSiteTitle Year Month Day URL YearAccessed MonthAccessed DayAccessed'], Misc: ['Other', 'Title PublicationTitle Year Month Day City Publisher'] };
const FIELDS = { Title: 'Title', Year: 'Year', City: 'City', Publisher: 'Publisher', Edition: 'Edition, such as 2nd', BookTitle: 'Title of the book', Pages: 'Pages', JournalName: 'Journal', Volume: 'Volume', Issue: 'Issue', PeriodicalTitle: 'Newspaper or magazine', Month: 'Month', Day: 'Day', ConferenceName: 'Conference', Institution: 'Institution', InternetSiteTitle: 'Name of the site', URL: 'Address', YearAccessed: 'Year accessed', MonthAccessed: 'Month accessed', DayAccessed: 'Day accessed', PublicationTitle: 'Publication' };
const Cite = (() => {
  const initials_ = (...n) => n.filter(Boolean).join(' ').split(/[\s.]+/).filter(Boolean).map(w => w[0].toUpperCase() + '.').join(' '), full = ([l, f, m]) => [f, m, l].filter(Boolean).join(' '), turned = ([l, f, m]) => l + (f || m ? ', ' + [f, m].filter(Boolean).join(' ') : ''), join = (l, sep, last) => l.length < 2 ? l.join('') : l.slice(0, -1).join(sep) + (Array.isArray(last) ? last[l.length > 2 ? 1 : 0] : last) + l.at(-1);
  const dot = s => !s ? '' : /[.?!]$/.test(s) ? s : s + '.', place = f => [f.City, f.Publisher].filter(Boolean).join(': '), date = (y, m, d, us) => [us ? [m, d].filter(Boolean).join(' ') : [d, m].filter(Boolean).join(' '), y].filter(Boolean).join(us ? ', ' : ' '), web = s => /InternetSite$/.test(s.type), whole = s => s.f.JournalName || s.f.PeriodicalTitle || s.f.ConferenceName || (s.type === 'BookSection' ? s.f.BookTitle : '') || '', edition = (e, word) => !e ? '' : /ed/i.test(e) ? e : e + word;
  const key = s => (s.corp || s.authors.map(turned).join(' ') || s.f.Title || s.tag).toLowerCase();
  function names(s, style) { // as they stand in the text
    if (s.corp) return s.corp; const l = s.authors.map(a => a[0] || a[1]); if (!l.length) return '';
    if (style === 'APA') return l.length > 5 ? l[0] + ' et al.' : join(l, ', ', [' & ', ', & ']); if (l.length > 3) return l[0] + ' et al.'; return join(l, ', ', style === 'MLA' ? ' and ' : [' and ', ', and ']);
  }
  function one(s, o, style) {
    const year = s.f.Year, who = !o.n && names(s, style) || (o.t ? '' : s.f.Title || s.tag), y = o.y || style === 'MLA' ? '' : year || (style === 'Chicago' ? 'n.d.' : ''), many = /[-–,]/.test(o.p || '');
    if (style === 'APA') return [who, y, o.p && `${many ? 'pp.' : 'p.'} ${o.p}`].filter(Boolean).join(', '); if (style === 'MLA') return [who, o.p].filter(Boolean).join(' '); return [[who, y].filter(Boolean).join(' '), o.p].filter(Boolean).join(', ');
  }
  /** {tag, p, n, y, t, f, s} for every source a CITATION field names. */
  function parse(instr) { const w = instr.match(/"[^"]*"|\S+/g)?.slice(1) || [], out = [{ tag: w[0] || '' }], bare = s => s.replace(/^"|"$/g, ''); for (let i = 1; i < w.length; i++) { const k = w[i], c = out[out.length - 1]; if (k === '\\m') out.push({ tag: bare(w[++i] || '') }); else if (/^\\[pfsl]$/.test(k)) c[k[1]] = bare(w[++i] || ''); else if (/^\\[nyt]$/.test(k)) c[k[1]] = true; } return out; }
  const build = l => 'CITATION ' + l.map((c, i) => (i ? '\\m ' : '') + c.tag + (c.p ? ` \\p "${c.p}"` : '') + (c.f ? ` \\f "${c.f}"` : '') + (c.s ? ` \\s "${c.s}"` : '') + ['n', 'y', 't'].filter(k => c[k]).map(k => ' \\' + k).join('') + (c.l ? ` \\l ${c.l}` : '')).join(' ');
  function text(instr, all) { const l = parse(instr); if (!l.some(c => all.list.some(s => s.tag === c.tag))) return null; const style = STYLES.includes(all.style) ? all.style : 'APA', now = dated({ list: all.list, style }); return `(${l.map(c => { const s = now.find(s => s.tag === c.tag); return s ? (c.f || '') + one(s, c, style) + (c.s || '') : c.tag; }).join('; ')})`; }
  /** The sources with 2020a and 2020b where one author has more than one work of a year. Works of one author are told apart by title in MLA. */
  function dated({ list, style }) {
    if (style === 'MLA') return list; const same = new Map(), by = s => (s.corp || s.authors.map(turned).join(';')).toLowerCase(); for (const s of list) if (by(s)) { const k = by(s) + '|' + (s.f.Year || ''); same.set(k, [...(same.get(k) || []), s]); }
    const now = new Map(); for (const l of same.values()) if (l.length > 1) l.slice().sort((a, b) => (a.f.Title || '').localeCompare(b.f.Title || '')).forEach((s, n) => { const x = numeral(n + 1, 'lowerLetter'); now.set(s, { ...s, f: { ...s.f, Year: s.f.Year ? s.f.Year + x : 'n.d.-' + x } }); }); return now.size ? list.map(s => now.get(s) || s) : list;
  }
  /** One line of the bibliography as [text, italic] pieces. */
  function entry(s, style) {
    const f = s.f, out = [], add = (t, i) => t && out.push([t, !!i]), gap = () => out.length && add(' '), part = (t, i) => { if (t) { gap(); add(t, i); } }, eds = s.editors, in_ = whole(s);
    if (style === 'APA') {
      const by = l => join(l.slice(0, 20).map(([l, a, b]) => l + (a || b ? ', ' + initials_(a, b) : '')), ', ', ', & '), who = s.corp || by(s.authors), when = `(${[f.Year || 'n.d.', f.Year && !['Book', 'JournalArticle', 'BookSection', 'ConferenceProceedings', 'Report'].includes(s.type) && [f.Month, f.Day].filter(Boolean).join(' ')].filter(Boolean).join(', ')}).`;
      if (who) { add(dot(who) + ' ' + when); } else { add(f.Title || s.tag, true); add('. ' + when); }
      if (in_) { if (who) part(dot(f.Title)); if (s.type === 'BookSection') { part('In '); if (eds.length) add(join(eds.map(([l, a, b]) => [initials_(a, b), l].filter(Boolean).join(' ')), ', ', ' & ') + ` (${eds.length > 1 ? 'Eds' : 'Ed'}.), `); add(in_, true); if (f.Pages) add(` (pp. ${f.Pages})`); add('.'); } else if (f.JournalName || f.PeriodicalTitle) { part(in_ + (f.Volume ? ', ' + f.Volume : ''), true); add((f.Issue ? `(${f.Issue})` : '') + (f.Pages ? ', ' + f.Pages : '') + '.'); } else { part(in_, true); add((f.Pages ? ` (pp. ${f.Pages})` : '') + '.'); } }
      else if (web(s)) { if (who) { part(f.Title, true); add('.'); } } else if (who) { part(f.Title, true); add(f.Edition ? ` (${edition(f.Edition, ' ed.')}).` : /[.?!]$/.test(f.Title || '') ? '' : '.'); } else if (f.Edition) part(`(${edition(f.Edition, ' ed.')}).`);
      if (web(s)) { if (f.URL) { const seen = date(f.YearAccessed, f.MonthAccessed, f.DayAccessed, true); part(`Retrieved ${seen ? seen + ', ' : ''}from ${f.InternetSiteTitle ? f.InternetSiteTitle + ': ' : ''}${f.URL}`); } } else { if (s.type === 'Report') part(dot(f.Institution)); if (!f.JournalName) part(dot(place(f))); }
    } else {
      const mla = style === 'MLA', l = s.authors, who = s.corp || (mla && l.length > 3 ? turned(l[0]) + ', et al' : join([turned(l[0] || ['']), ...l.slice(1).map(full)], ', ', mla ? ' and ' : ', and ')), q = t => `“${dot(t)}”`;
      if (who) add(dot(who)); if (!mla && who) part(dot(f.Year || 'n.d.'));
      const quoted = in_ || !mla && web(s); if (quoted) part(q(f.Title || s.tag)); else { part(f.Title || s.tag, true); add('.'); } if (!mla && !who) part(dot(f.Year || 'n.d.'));
      if (f.JournalName || f.PeriodicalTitle) { part(in_, true); if (mla) { const v = [f.Volume, f.Issue].filter(Boolean).join('.'), y = date(f.Year || 'n.d.', f.Month, f.Day); add(`${v ? ' ' + v : ''}${f.JournalName ? ` (${y})` : ' ' + y}${f.Pages ? ': ' + f.Pages : ''}.`); } else add(`${f.Volume ? ' ' + f.Volume : ''}${f.Issue ? ` (${f.Issue})` : ''}${f.PeriodicalTitle && f.Month ? ', ' + [f.Month, f.Day].filter(Boolean).join(' ') : ''}${f.Pages ? (f.JournalName ? ': ' : ', ') + f.Pages : ''}.`); }
      else if (web(s)) { if (mla) { part(dot(date(f.Year, f.Month, f.Day) || 'n.d')); part(dot(date(f.YearAccessed, f.MonthAccessed, f.DayAccessed))); if (f.URL) part(`<${f.URL}>.`); } else { if (f.InternetSiteTitle) { part(f.InternetSiteTitle, true); add('.'); } part(dot([f.Month, f.Day].filter(Boolean).join(' '))); if (f.YearAccessed) part(`Accessed ${date(f.YearAccessed, f.MonthAccessed, f.DayAccessed, true)}.`); part(dot(f.URL)); } }
      else {
        if (s.type === 'BookSection') { if (mla) { part(in_, true); add('.'); if (eds.length) part(`Ed. ${join(eds.map(full), ', ', ' and ')}.`); } else { part('In '); add(in_, true); add((eds.length ? `, edited by ${join(eds.map(full), ', ', ', and ')}` : '') + (f.Pages ? ', ' + f.Pages : '') + '.'); } } else if (in_) { part(in_, true); add('.'); }
        if (f.Edition) part(dot(mla ? f.Edition : edition(f.Edition, ' ed'))); if (s.type === 'Report') part(dot(f.Institution)); part(dot([place(f), mla && (f.Year || 'n.d.')].filter(Boolean).join(', '))); if (in_ && (mla || s.type !== 'BookSection')) part(dot(f.Pages));
      }
    }
    return out.reduce((r, [t, i]) => { const p = r.at(-1); if (p && p[1] === i) p[0] += t; else r.push([t, i]); return r; }, []);
  }
  return { parse, build, text, entry, key, dated };
})();
const LCID = { 'en-GB': 2057, 'en-US': 1033, 'ro-RO': 1048, 'ru-RU': 1049, 'uk-UA': 1058, 'fr-FR': 1036, 'de-DE': 1031, 'es-ES': 3082, 'it-IT': 1040, 'pt-PT': 2070 }, lcid = () => LCID[lang()] || 1033;
const control = (d, xml) => { const id = 'n' + uid() + Date.now() % 1e6; return [{ ...d, wraps: { ...d.wraps, [id]: `<w:sdt xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:sdtPr><w:id w:val="${Math.floor(Math.random() * 2e9) + 1}"/>${xml}</w:sdtPr></w:sdt>` } }, id]; };
const bibRows = c => { const style = STYLES.includes(c.style) ? c.style : 'APA', l = Cite.dated({ list: c.list, style }).slice().sort((a, b) => Cite.key(a).localeCompare(Cite.key(b)) || (a.f.Year || '').localeCompare(b.f.Year || '')), pp = { style: 'Bibliography', left: 36, first: -36 }; return l.length ? l.map(s => P(tidy(Cite.entry(s, style).map(([t, i]) => T(t, i ? fmt({ i: true }) : PLAIN))), pp)) : [P('There are no sources in this document.', { style: 'Bibliography' })]; };
/** Citations and bibliographies written again from the sources. */
function recite(d) {
  const c = d.cites || { style: 'APA', list: [] }; for (const e of index(d).list) { if (!e.p.c.some(i => i.k === 'fld' && /^\s*CITATION\s/i.test(i.instr))) continue; const c_ = e.p.c.map(i => { if (i.k !== 'fld' || !/^\s*CITATION\s/i.test(i.instr)) return i; const t = Cite.text(i.instr, c), text = t && (/^\s/.test(i.text) ? ' ' : '') + t; if (!t || text === i.text) return i; const { raw, ...r } = i; void raw; return { ...r, text }; }); if (c_.some((x, n) => x !== e.p.c[n])) d = setIn(d, e.path, { ...e.p, c: c_ }); }
  for (const r of fieldRanges('BIBLIOGRAPHY', d).reverse()) d = refill(d, r, bibRows(c)); return d;
}
const setCites = patch => { const d = recite({ ...D, cites: { ...cites(), ...patch } }); commit(d, heldSel(d)); };
const sourceName = s => [s.corp || s.authors.map(a => a[0]).join(', '), s.f.Title, s.f.Year].filter(Boolean).join(', ') || s.tag;
function insertCitation(tag) {
  if (!sel) return; const [a] = ends(), root_ = at(a.id).path[0]; if (!['body', 'fn', 'en'].includes(root_)) return toast('Citations can be added to the text and its notes'); const here = citeHere(); breakTyping();
  if (here) return changeCite(here, l => [...l, { tag }]); // a second source in the same brackets, as in Word
  const was = D, s = sel, p = para(a.id), instr = Cite.build([{ tag, l: lcid() }]), before_ = slice(p.c, a.o - 1, a.o)[0], [d, id] = control(D, '<w:citation/>'); D = d; const f = formatAt(p, a.o);
  insertItems([...(before_ && before_.k !== 'x' && !/[\s(]$/.test(before_.s || '') ? [T(' ', f)] : []), { k: 'fld', instr, text: Cite.text(instr, cites()), f: fmt({ ...f, w: [id] }) }]); const n = recite(D); if (n !== D) { D = n; View.update(); } undoList[undoList.length - 1] = { d: was, sel: s };
}
/** The citation at the caret or in the selection. */
function citeHere() { if (!sel || sel.a.id !== sel.b.id) return null; const p = para(sel.b.id), [a, b] = ends(); let o = 0; if (!p) return null; for (const i of p.c) { const l = len(i); if (i.k === 'fld' && /^\s*CITATION\s/i.test(i.instr) && o <= b.o && o + l >= a.o) return { p, i, o }; o += l; } return null; }
function changeCite(k, fn) { const l = fn(Cite.parse(k.i.instr)), instr = Cite.build(l), { raw, ...r } = k.i; void raw; commit(setBlock(D, { ...k.p, c: k.p.c.map(i => i === k.i ? { ...r, instr, text: Cite.text(instr, cites()) || i.text } : i) }), sel); }
async function citeDialog() {
  const k = citeHere(); if (!k) return toast('Put the caret at a citation first'); const l = Cite.parse(k.i.instr); let n = 0;
  if (l.length > 1) { const v = await form({ title: 'Edit citation', ok: 'Next', fields: [{ id: 'n', label: 'Source', type: 'select', options: l.map((c, i) => ({ value: i, label: sourceName(cites().list.find(s => s.tag === c.tag) || { tag: c.tag, f: {}, authors: [] }) })) }] }); if (!v) return; n = +v.n; }
  const c = l[n], v = await form({ title: 'Edit citation', fields: [{ id: 'p', label: 'Pages', value: c.p || '' }, { id: 'f', label: 'Words before', value: c.f || '' }, { id: 's', label: 'Words after', value: c.s || '' }, { id: 'n', label: 'Leave out the author', type: 'check', value: c.n }, { id: 'y', label: 'Leave out the year', type: 'check', value: c.y }, { id: 't', label: 'Leave out the title', type: 'check', value: c.t }] }), clean = s => s.replace(/["\\]/g, '');
  if (v) changeCite(citeHere() || k, q => q.map((x, i) => i === n ? { tag: c.tag, l: c.l, p: clean(v.p).trim(), f: clean(v.f), s: clean(v.s), n: v.n, y: v.y, t: v.t } : x));
}
const namesText = l => l.map(([a, b, c]) => a + (b || c ? ', ' + [b, c].filter(Boolean).join(' ') : '')).join('; '), readNames = t => t.split(';').map(s => s.trim()).filter(Boolean).map(s => { if (s.includes(',')) { const [l, r = ''] = s.split(/,(.*)/), g = r.trim().split(/\s+/); return [l.trim(), g[0] || '', g.slice(1).join(' ')]; } const g = s.split(/\s+/); return g.length === 1 ? [s, '', ''] : [g.at(-1), g[0], g.slice(1, -1).join(' ')]; });
/** Asks for the details of a source. Resolves to it, or null. */
async function sourceDialog(old) {
  const s = old || { tag: '', type: 'Book', f: {}, authors: [], editors: [] }, vals = { ...s.f, by: s.corp || namesText(s.authors), eds: namesText(s.editors || []) }, kind = h('select', { class: 'k-field' }, [...Object.entries(KINDS).map(([v, [l]]) => h('option', { value: v }, l)), ...(KINDS[s.type] ? [] : [h('option', { value: s.type }, s.type.replace(/([a-z])([A-Z])/g, '$1 $2'))])]), corp = h('input', { type: 'checkbox', checked: !!s.corp }), box = h('div', { class: 'two' }), row = (t, e, w) => h('label', { class: 'k-label', style: w ? { gridColumn: '1 / -1' } : {} }, h('span', {}, t), e), field_ = (k, l, w, place) => row(l, h('input', { class: 'k-field', value: vals[k] || '', placeholder: place, oninput: e => { vals[k] = e.target.value; } }), w);
  const fields = () => (KINDS[kind.value]?.[1] || [...new Set(['Title', 'Year', ...Object.keys(s.f)])].join(' ')).split(' '); const fill = () => box.replaceChildren(field_('by', 'Author', true, 'Smith, John; Brown, Ann'), h('label', { class: 'k-check', style: { gridColumn: '1 / -1' } }, corp, 'The author is an organisation'), ...fields().map(k => field_(k, FIELDS[k] || k, /Title|Name$|URL|Institution/.test(k))), ...(kind.value === 'BookSection' ? [field_('eds', 'Editors', true, 'Moss, Ned')] : []));
  kind.value = s.type; kind.onchange = fill; fill(); const note = h('small', { role: 'alert' });
  const ok = await dialog({ title: old ? 'Edit source' : 'New source', wide: true, body: h('div', { style: { display: 'grid', gap: '12px', maxHeight: '60vh', overflow: 'auto', padding: '2px' } }, row('Type of source', kind), box, note), buttons: [{ label: old ? 'Save' : 'Add', primary: true, value: true, check: () => { note.textContent = vals.Title?.trim() || vals.by.trim() ? '' : 'Give the source an author or a title'; return !note.textContent; } }, { label: 'Cancel' }] });
  if (!ok) return null; const f = { ...s.f }; for (const k of new Set([...fields(), ...Object.keys(s.f)])) { const v = (vals[k] || '').trim(); if (v) f[k] = v; else delete f[k]; } const { corp: gone_, ...r } = s; void gone_; const n = { ...r, type: kind.value, f, authors: corp.checked ? [] : readNames(vals.by), editors: readNames(vals.eds) }; if (corp.checked && vals.by.trim()) n.corp = vals.by.trim();
  if (!n.tag) { const base = ((n.corp || n.authors[0]?.[0] || f.Title).normalize('NFD').replace(/[^A-Za-z0-9]/g, '').slice(0, 3) || 'Src') + (f.Year || '').slice(-2); let t = base, i = 1; while (cites().list.some(s => s.tag === t)) t = base + i++; n.tag = t; } return n;
}
async function newSource(cite) { const s = await sourceDialog(); if (!s) return; if (!cite) return setCites({ list: [...cites().list, s] }); const was = D, k = sel; D = { ...D, cites: { ...cites(), list: [...cites().list, s] } }; insertCitation(s.tag); if (undoList.at(-1)) undoList[undoList.length - 1] = { d: was, sel: k }; }
const usedSource = tag => index().list.some(e => e.p.c.some(i => i.k === 'fld' && /^\s*CITATION\s/i.test(i.instr) && Cite.parse(i.instr).some(c => c.tag === tag)));
/** All sources with their buttons. Every change is a step of its own, for undo. */
async function manageSources() {
  for (;;) {
    let act = null; const l = cites().list.slice().sort((a, b) => Cite.key(a).localeCompare(Cite.key(b))), close = v => { act = v; box.closest('form').end(null); }, box = h('div', { class: 'picklist tall' }, l.length ? l.map(s => h('div', { class: 'src' }, h('span', {}, h('b', {}, sourceName(s)), h('small', {}, `${KINDS[s.type]?.[0] || s.type}${usedSource(s.tag) ? ', cited' : ''}`)), h('button', { type: 'button', class: 'k-btn', onclick: () => close(['edit', s]) }, 'Edit'), h('button', { type: 'button', class: 'k-btn', onclick: () => close(['delete', s]) }, 'Delete'))) : h('p', { class: 'none' }, 'Add the books, articles and web sites you refer to'));
    const v = await dialog({ title: 'Manage sources', wide: true, body: h('div', { style: { display: 'grid', gap: '12px' } }, h('div', {}, h('button', { type: 'button', class: 'k-btn', onclick: () => close(['new']) }, 'New source')), box), buttons: [{ label: 'Close', primary: true, value: 'end' }] }); if (v || !act) return focusDoc();
    if (act[0] === 'new') await newSource(); else if (act[0] === 'edit') { const n = await sourceDialog(act[1]); if (n) setCites({ list: cites().list.map(s => s.tag === n.tag ? n : s) }); } else if (!usedSource(act[1].tag) || await dialog({ title: 'Delete this source?', body: 'It is cited in the document. The citations stay as they are but are no longer updated.', buttons: [{ label: 'Delete', primary: true, value: true }, { label: 'Cancel' }] })) setCites({ list: cites().list.filter(s => s.tag !== act[1].tag) });
  }
}
const citeMenu = () => [...(citeHere() ? [{ label: 'Edit this citation…', icon: 'edit', run: citeDialog }, '-'] : []), ...cites().list.map(s => ({ label: sourceName(s).slice(0, 70), run: () => insertCitation(s.tag) })), ...(cites().list.length ? ['-'] : []), { label: 'Add new source…', icon: 'add', run: () => newSource(true) }];
function insertBibliography(title) {
  if (at(sel.b.id).path.length !== 2 || at(sel.b.id).path[0] !== 'body') return toast('Put the caret in the text of the document, outside tables'); if (!cites().list.length) return toast('Add a source first. The bibliography is made from the sources of the document'); const was = D, s = sel; styleOf('Bibliography') || addBuiltin('Bibliography'); if (title && !styleOf('Heading1')) addBuiltin('Heading1');
  const [d, id] = control(D, '<w:bibliography/>'); D = d; insertBlocks([...(title ? [P(title, { style: 'Heading1' })] : []), ...fieldRows(`BIBLIOGRAPHY \\l ${lcid()}`, bibRows(cites())).map(p => ({ ...p, w: [id] }))], { whole: true }); undoList[undoList.length - 1] = { d: was, sel: s };
}
const bibMenu = () => [...['Bibliography', 'References', 'Works cited'].map(t => ({ label: `With the title ${t}`, run: () => insertBibliography(t) })), { label: 'Without a title', run: () => insertBibliography() }, '-', { label: 'Update citations and bibliography', disabled: !cites().list.length, run: () => { const d = recite(D); commit(d, heldSel(d)); toast('Citations are up to date'); } }];

// ---- Index ----
const xeText = s => s.replace(/"/g, '\u201d').trim();
async function markEntry() {
  if (!sel || at(sel.b.id).path[0] !== 'body') return toast('Index entries can be marked in the text of the document only'); const word = textOf(slice(para(sel.a.id).c, ...(sel.a.id === sel.b.id ? [Math.min(sel.a.o, sel.b.o), Math.max(sel.a.o, sel.b.o)] : [0, 0]))).trim();
  const all = h('input', { type: 'checkbox', disabled: !word }), f = (v, p) => h('input', { class: 'k-field', value: v, placeholder: p }), main = f(word), sub = f('', 'Optional'), see = f('', 'For example, See Rivers'), bold = h('input', { type: 'checkbox' }), ital = h('input', { type: 'checkbox' }), row = (t, e) => h('label', { class: 'k-label' }, h('span', {}, t), e), chk = (e, t) => h('label', { class: 'k-check' }, e, t);
  const ok = await dialog({ title: 'Mark index entry', body: h('div', { style: { display: 'grid', gap: '12px' } }, row('Main entry', main), row('Entry under it', sub), row('Words instead of a page number', see), chk(bold, 'Bold page number'), chk(ital, 'Italic page number'), chk(all, word ? `Mark ${word.slice(0, 40)} everywhere, once in each paragraph` : 'To mark a word everywhere, select it first')), buttons: [{ label: 'Mark', primary: true, value: true, check: () => { main.setCustomValidity(main.value.trim() ? '' : 'Type the entry'); return main.reportValidity(); } }, { label: 'Cancel' }] });
  if (!ok) return; const q = s => xeText(s).replace(/:/g, '\\:'), instr = `XE "${q(main.value)}${sub.value.trim() ? ':' + q(sub.value) : ''}"${see.value.trim() ? ` \\t "${xeText(see.value)}"` : ''}${bold.checked ? ' \\b' : ''}${ital.checked ? ' \\i' : ''}`, item = { k: 'fld', instr, text: '', f: PLAIN }; let n = 0, d = D;
  const put = (id, o) => { const p = index(d).at.get(id).p; d = setBlock(d, { ...p, c: [...slice(p.c, 0, o), item, ...slice(p.c, o)] }); n++; };
  if (!all.checked) put(ends()[1].id, ends()[1].o); else { const re = new RegExp(`(?<![\\p{L}\\p{N}])${word.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}(?![\\p{L}\\p{N}])`, 'u'); for (const e of index().list) { if (e.path[0] !== 'body') continue; const m = re.exec(flat(e.p)); if (m && !slice(e.p.c, m.index, m.index + m[0].length + 1).some(i => i.k === 'fld' && i.instr === instr)) put(e.id, m.index + m[0].length); } }
  commit(d, heldSel(d)); toast(n === 1 ? 'Entry marked. Show paragraph marks to see it' : `${n} places marked`);
}
/** The entries of the index: [{t, pages: [[page, bold, italic]], see, subs}] in order. */
function indexEntries() {
  const top = new Map(), get = (m, t) => { const k = t.toLowerCase(); if (!m.has(k)) m.set(k, { t, pages: [], see: [], subs: new Map() }); return m.get(k); };
  for (const e of index().list) for (const i of e.p.c) { const m = i.k === 'fld' && /^\s*XE\s+["\u201c]([^"\u201d]*)["\u201d]?(.*)$/i.exec(i.instr); if (!m || i.f.del) continue; let x = null; for (const t of m[1].split(/(?<!\\):/).slice(0, 9)) x = get(x ? x.subs : top, t.replace(/\\:/g, ':').trim()); const see = /\\t\s+["\u201c]([^"\u201d]*)/.exec(m[2]); if (see) { if (!x.see.includes(see[1])) x.see.push(see[1]); } else { const pn = View.pages[View.pageAt(View.els.get(e.id)?.el || View.flow)], n = pn?.n ?? 1; if (!x.pages.some(p => p[0] === n)) x.pages.push([n, /\\b\b/.test(m[2]), /\\i\b/.test(m[2])]); } }
  const sort = m => [...m.values()].sort((a, b) => a.t.localeCompare(b.t)).map(x => ({ ...x, subs: sort(x.subs) })); return sort(top);
}
function indexRows(instr) {
  const right = /\\e\s+["\u201c]\t/.test(instr) || /\\e\s+"\\t"/.test(instr), heads = /\\h\s/.test(instr), cols = +/\\c\s+"?(\d)/.exec(instr)?.[1] || 1, w = cols > 1 ? (pageWidth() - 36 * (cols - 1)) / cols : pageWidth(), out = []; let letter = '';
  const go = (l, n) => { for (const x of l) { if (!n && heads) { const c = x.t[0].normalize('NFD')[0].toUpperCase(), k = /\p{L}/u.test(c) ? c : '#'; if (k !== letter) { letter = k; out.push(P(k, { style: 'IndexHeading' })); } } const c = [T(x.t)]; if (x.pages.length) c.push(T(right ? '\t' : ', '), ...x.pages.sort((a, b) => a[0] - b[0]).flatMap(([p, b, i], k) => [...(k ? [T(', ')] : []), T(String(p), fmt({ b: b || undefined, i: i || undefined }))])); for (const s of x.see) c.push(T((x.pages.length ? '; ' : '. ')), T(s, fmt({ i: true }))); out.push(P(tidy(c), { style: 'Index' + Math.min(n + 1, 3), ...(right ? { tabs: [{ p: w, v: 'right', l: 'dot' }] } : {}) })); go(x.subs, n + 1); } };
  go(indexEntries(), 0); return out;
}
async function insertIndex() {
  const e = at(sel.b.id); if (e.path.length !== 2 || e.path[0] !== 'body') return toast('Put the caret in the text of the document, outside tables'); if (!indexEntries().length) return toast('Mark the words for the index first, with Mark entry');
  const v = await form({ title: 'Insert index', ok: 'Insert', fields: [{ id: 'c', label: 'Columns', type: 'select', value: '2', options: ['1', '2', '3', '4'] }, { id: 'r', label: 'Page numbers at the right, with dots', type: 'check' }, { id: 'h', label: 'A letter above each group', type: 'check' }] }); if (!v) return;
  const was = D, s = sel; for (const n of ['Index1', 'Index2', 'Index3', 'IndexHeading']) styleOf(n) || addBuiltin(n); const instr = `INDEX${v.r ? ' \\e "\t"' : ''}${v.h ? ' \\h "A"' : ''} \\c "${v.c}" \\z "${lcid()}"`, rows = fieldRows(instr, indexRows(instr)), steps = undoList.length; insertBlocks(rows, { whole: true });
  if (+v.c > 1) { const a = rows[0], b = rows[rows.length - 1], i = D.body.findIndex(p => p.id === a.id); if (i >= 0) { if (!i) { const lead = P(); D = { ...D, body: [lead, ...D.body] }; View.update(); } const caret = sel; setSel({ a: { id: a.id, o: 0 }, b: { id: b.id, o: size(para(b.id).c) } }, false); setColumns({ cols: +v.c, gap: 36, cw: undefined }); setSel(caret); } }
  undoList.length = Math.min(undoList.length, steps + 1); undoList[undoList.length - 1] = { d: was, sel: s };
}

/** What Update fields brings up to date besides single fields. */
function updateLong(d) {
  const keep = D; d = recite(d);
  if (figureTables(d).length || fieldRanges('INDEX', d).length) { D = d; View.update(); const n = figureTables().length; for (let k = n - 1; k >= 0; k--) { const r = figureTables()[k], label = /\\c\s+"?([^"\\]+?)"?(?:\s|$)/.exec(r.instr)?.[1], rows = label ? figureRows(label) : []; if (rows.length) D = refill(D, figureTables()[k], rows); } for (const r of fieldRanges('INDEX', D).reverse()) { const rows = indexRows(r.instr); if (rows.length) D = refill(D, r, rows); } d = D; D = keep; }
  return d;
}
