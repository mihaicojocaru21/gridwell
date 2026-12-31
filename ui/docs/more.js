// Smaller everyday commands: repeat, several selections at once, AutoCorrect, Quick parts, Paste special.
'use strict';
// ---- Several places selected at once ----
/** {list: [{id, a, b}], sel}. It holds only as long as the selection is the first of its places. */
let multi = null;
const spotKey = s => s && [s.a.id, s.a.o, s.b.id, s.b.o].join();
const multiOn = () => !!multi && !!sel && multi.key === spotKey(sel);
function setMulti(list) { list = list.filter(x => x.b > x.a); if (!list.length) return false; const x = list[0], s = { a: { id: x.id, o: x.a }, b: { id: x.id, o: x.b } }; multi = { list, key: spotKey(s) }; setSel(s, false); return true; }
function showMulti() { if (!multiOn()) { if (multi) { multi = null; CSS.highlights.delete('multi'); } return; } CSS.highlights.set('multi', new Highlight(...multi.list.map(rangeOf).filter(Boolean))); }
const ranges = () => selected().map(s => ({ id: s.e.id, a: s.a, b: s.b }));
/** Everything that looks like the text at the caret, in the same part of the document. */
function selectSimilar() {
  const l = lookNow(), KEYS_ = ['font', 'size', 'b', 'i', 'u', 'strike', 'color', 'hl', 'va', 'caps', 'smallCaps'], here = at(sel.a.id), st = here.p.pp.style || defaultStyle(), cs = l.f.style, first = runLook(effective(here.p, here).rp, l.f), list = [];
  for (const e of index().list) { if (root(e.path) !== root(here.path) || (e.p.pp.style || defaultStyle()) !== st) continue; const base = effective(e.p, e).rp; let o = 0, last = null; for (const i of e.p.c) { const n = len(i), k = runLook(base, i.f); if (i.s !== undefined && i.f.style === cs && KEYS_.every(q => (k[q] || false) === (first[q] || false))) { if (last && last.b === o) last.b += n; else list.push(last = { id: e.id, a: o, b: o + n }); } o += n; } }
  if (!setMulti(list)) return toast('There is no text here'); toast(list.length === 1 ? 'One place selected' : `${list.length} places selected`);
}
function selectAll() { const r = root(at(sel.b.id).path), l = index().list.filter(x => root(x.path) === r), z = l[l.length - 1]; setSel({ a: { id: l[0].id, o: 0 }, b: { id: z.id, o: size(z.p.c) } }, false); }
const selectMenu = () => [{ label: 'Select all', keys: 'Ctrl+A', run: selectAll }, { label: 'Text with similar formatting', run: selectSimilar }, { label: 'This paragraph', run: () => { const p = para(sel.b.id); setSel({ a: { id: p.id, o: 0 }, b: { id: p.id, o: size(p.c) } }, false); } }, { label: 'This heading and its text', disabled: !headingPart(sel.b.id), run: () => { const [i, j] = headingPart(sel.b.id), l = index().list.filter(e => e.path[0] === 'body' && e.path[1] >= i && e.path[1] < j), z = l[l.length - 1]; setSel({ a: { id: l[0].id, o: 0 }, b: { id: z.id, o: size(z.p.c) } }, false); } }];
/** Where the part under a heading starts and ends in the body: up to the next heading of the same or a higher level. */
function headingPart(id) { const e = at(id); if (e?.path[0] !== 'body') return null; const l = headings(), k = l.findLastIndex(x => x.e.path[1] <= e.path[1]); if (k < 0) return null; const n = l.slice(k + 1).find(x => x.l <= l[k].l); return [l[k].e.path[1], n ? n.e.path[1] : D.body.length]; }

// ---- AutoCorrect ----
const TYPOS = 'teh the,adn and,nad and,taht that,thsi this,hte the,recieve receive,recieved received,seperate separate,seperately separately,definately definitely,occured occurred,occurence occurrence,untill until,wich which,whcih which,becuase because,becasue because,alot a lot,dont don’t,doesnt doesn’t,didnt didn’t,isnt isn’t,wasnt wasn’t,werent weren’t,couldnt couldn’t,wouldnt wouldn’t,shouldnt shouldn’t,havent haven’t,hasnt hasn’t,arent aren’t,youre you’re,theyre they’re,accross across,acheive achieve,beleive believe,wierd weird,tommorow tomorrow,tommorrow tomorrow,goverment government,enviroment environment,neccessary necessary,necesary necessary,occassion occasion,refered referred,succesful successful,successfull successful,begining beginning,adress address,calender calendar,foward forward,freind friend,grammer grammar,knwo know,lenght length,liek like,peice piece,publically publicly,realy really,shoudl should,thier their,thnaks thanks,wnat want,woudl would,yuo you'.split(',').map(s => { const i = s.indexOf(' '); return [s.slice(0, i), s.slice(i + 1)]; });
/** Corrects the word that ends just before the last n characters typed. */
function autoCorrect(n) {
  const t = lineText(), m = /(\S+)$/.exec(t.slice(0, t.length - n)); if (!m) return false; let w = m[1], own = settings.auto || [], hit = own.find(x => x[0] === w) || own.find(x => x[0].toLowerCase() === w.toLowerCase());
  if (!hit && settings.typos !== false && /^en/i.test(lang())) { w = /[\p{L}'’]+$/u.exec(w)?.[0]; hit = w && TYPOS.find(x => x[0] === w.toLowerCase()); } if (!hit) return false;
  const to = w[0] !== w[0].toLowerCase() && hit[0] !== w ? hit[1][0].toUpperCase() + hit[1].slice(1) : hit[1]; replaceBefore(w.length + n, to + t.slice(t.length - n)); return true;
}
function autoRows() {
  const box = h('div', { class: 'autolist' }), a = h('input', { class: 'k-field', placeholder: 'Replace', 'aria-label': 'Replace' }), b = h('input', { class: 'k-field', placeholder: 'With', 'aria-label': 'With' });
  const draw = () => box.replaceChildren(...(settings.auto || []).map((x, i) => h('div', {}, h('span', {}, x[0]), h('span', {}, x[1]), h('button', { class: 'k-cmd', 'data-tip': 'Delete', 'aria-label': 'Delete', onclick: () => { settings.auto = settings.auto.filter((_, n) => n !== i); keepSettings(); draw(); } }, icon('delete')))));
  const add = () => { const f = a.value.trim(), t = b.value; if (!f || !t) return; if (/\s/.test(f)) return toast('What is replaced can be one word only'); settings.auto = [...(settings.auto || []).filter(x => x[0] !== f), [f, t]].sort((x, y) => x[0].localeCompare(y[0])); keepSettings(); a.value = b.value = ''; draw(); a.focus(); };
  for (const i of [a, b]) i.addEventListener('keydown', e => { if (e.key === 'Enter') add(); }); draw(); return h('div', { class: 'stack', style: { maxWidth: '560px' } }, h('div', { class: 'pair' }, a, b, h('button', { class: 'k-btn', onclick: add }, 'Add')), box);
}

// ---- Quick parts ----
const partsMenu = () => [...(settings.parts || []).map(p => ({ label: p.name, run: () => insertPart(p) })), ...(settings.parts?.length ? ['-'] : []), { label: 'Save the selection…', icon: 'add', keys: 'Alt+F3', disabled: collapsed(), run: savePart }, { label: 'Delete', icon: 'delete', disabled: !settings.parts?.length, items: (settings.parts || []).map(p => ({ label: p.name, run: () => { settings.parts = settings.parts.filter(x => x !== p); keepSettings(); toast(`${p.name} was deleted from the quick parts`); } })) }, '-', { label: 'Document property', items: [['TITLE', 'Title', 'title'], ['AUTHOR', 'Author', 'author'], ['SUBJECT', 'Subject', 'subject'], ['KEYWORDS', 'Keywords', 'keywords'], ['FILENAME', 'File name']].map(([f, label, k]) => ({ label, run: () => insertField(f, (k ? D.props[k] : docName) || label) })) }];
async function savePart() {
  if (collapsed()) return toast('Select the text to keep first'); const { text, own } = packed(copied()), v = await form({ title: 'New quick part', ok: 'Save', intro: 'Type its name in a document and press F3 to insert it', fields: [{ id: 'n', label: 'Name', value: text.trim().split(/\s+/).slice(0, 2).join(' ').slice(0, 30) }] }); const name = v?.n.trim(); if (!name) return;
  if (settings.parts?.some(p => p.name.toLowerCase() === name.toLowerCase()) && !await dialog({ title: 'Replace this quick part?', body: `There is already one with the name ${name}.`, buttons: [{ label: 'Replace', primary: true, value: true }, { label: 'Cancel' }] })) return;
  const was = settings.parts; settings.parts = [...(was || []).filter(p => p.name.toLowerCase() !== name.toLowerCase()), { name, own }].sort((a, b) => a.name.localeCompare(b.name));
  try { keepSettings(); toast(`${name} was saved`); } catch { settings.parts = was; toast('This is too large to keep as a quick part. Leave out the pictures', { error: true }); }
}
const insertPart = async p => { focusDoc(); breakTyping(); pasteBlocks(await foreign(JSON.parse(p.own))); };
/** F3: the name before the caret gives way to the quick part. */
function expandPart() { const t = lineText().toLowerCase(), p = collapsed() && (settings.parts || []).filter(p => t.endsWith(p.name.toLowerCase()) && !/[\p{L}\p{N}]/u.test(t[t.length - p.name.length - 1] || '')).sort((a, b) => b.name.length - a.name.length)[0]; if (!p) return toast('There is no quick part with the name before the caret'); const { id, o } = sel.b; sel = { a: { id, o: o - p.name.length }, b: { id, o } }; insertPart(p); }

// ---- Paste ----
/** Pasted text takes the look of the place it lands in, and keeps bold, italic, underlining and links. */
function merged(blocks) {
  const e = at(ends()[0].id), f = looks(formatAt(e.p, ends()[0].o)), pp = pick(e.p.pp, ['style', 'align', 'before', 'after', 'line', 'rule', 'left', 'right', 'first']);
  const one = b => { if (b.t === 't') return { ...b, rows: b.rows.map(r => ({ ...r, cells: r.cells.map(c => ({ ...c, c: c.c.map(x => x.t === 'p' ? { ...one(x), pp: pick(x.pp, ['align']) } : one(x)) })) })) }; if (b.t !== 'p') return b; const look = b.pp.style && styleOf(b.pp.style) ? fullStyle(b.pp.style).rp : {}; return { ...b, raw: undefined, m: undefined, pp: { ...pp, ...pick(b.pp, ['num', 'lvl']) }, c: b.c.map(i => { const q = { ...look, ...i.f }; return { ...i, f: fmt({ ...f, ...(q.b ? { b: true } : {}), ...(q.i ? { i: true } : {}), ...(i.f.u ? { u: i.f.u } : {}), ...pick(i.f, ['link', 'va', 'strike']), ...(i.f.link ? { style: 'Hyperlink' } : {}) }) }; }) }; };
  return blocks.map(one);
}
async function pasteSpecial() {
  const c = await invoke('clipboard'), l = [...(c.text || c.html ? [['keep', 'Keep formatting'], ['merge', 'Merge formatting'], ['text', 'Text only']] : []), ...(c.png ? [['png', 'Picture']] : [])]; if (!l.length) return toast('There is nothing to paste');
  const v = await form({ title: 'Paste special', ok: 'Paste', fields: [{ id: 'k', label: 'Paste as', type: 'select', options: l.map(([value, label]) => ({ value, label })) }] }); if (!v) return; focusDoc(); if (v.k === 'png') return insertPicture('data:image/png;base64,' + c.png); paste(v.k === 'text' ? true : v.k === 'merge' ? 'merge' : false);
}

// ---- Going back to the last edits ----
const edits = []; let editAt = 0;
function noteEdit() { if (!sel) return; const l = edits[edits.length - 1]; editAt = 0; if (l && l.id === sel.b.id && Math.abs(l.o - sel.b.o) < 60) { l.o = sel.b.o; return; } edits.push({ id: sel.b.id, o: sel.b.o }); if (edits.length > 4) edits.shift(); }
function lastEdit() { const l = edits.filter(e => at(e.id)); if (!l.length) return; const here = l.findLast((e, i) => e.id === sel.b.id && Math.abs(e.o - sel.b.o) < 2 && i === l.length - 1 - editAt); if (here) editAt = (editAt + 1) % l.length; const e = l[l.length - 1 - editAt]; goTo({ id: e.id, o: Math.min(e.o, size(para(e.id).c)) }); }
/** Turns fields into plain text. */
function unlinkFields() { let d = D; for (const { e, a, b } of collapsed() ? [{ e: at(sel.b.id), a: Math.max(0, sel.b.o - 1), b: sel.b.o + 1 }] : selected()) d = setIn(d, e.path, { ...e.p, c: tidy([...slice(e.p.c, 0, a), ...slice(e.p.c, a, b).map(i => i.k === 'fld' ? T(View.fieldText(i, pageHere()), i.f) : i), ...slice(e.p.c, b)]) }); commit(d, null); }

// ---- Headings: level and order ----
/** Raises or lowers headings by a level. Lists go by their own levels; other text becomes a heading. */
function promote(by) {
  if (lookNow().pp.num && !/^Heading/.test(lookNow().e.p.pp.style || '')) return listLevel(by); const last = headings().findLast(x => x.e.n <= at(ends()[0].id).n);
  eachPara(p => { const m = /^Heading([1-9])$/.exec(p.pp.style || ''), n = m ? clamp(+m[1] + by, 1, 9) : by < 0 ? (last ? last.l + 1 : 1) : 0; if (!n) return p; const id = 'Heading' + n; styleOf(id) || addBuiltin(id); return { ...p, pp: { ...p.pp, style: id } }; });
}
/** Moves the part under a heading in front of the block with number `to`. */
function movePart(id, to) {
  const r = headingPart(id); if (!r) return; const [i, j] = r; if (to >= i && to <= j) return; const b = D.body.slice(), part = b.splice(i, j - i); b.splice(to > i ? to - (j - i) : to, 0, ...part);
  // The document ends with a paragraph.
  if (b[b.length - 1].t !== 'p') b.push(P()); commit({ ...D, body: b }, { a: { id, o: 0 }, b: { id, o: 0 } });
}
function levelPart(id, by) { const r = headingPart(id); if (!r) return; let d = D; for (const { e, l } of headings()) if (e.path[1] >= r[0] && e.path[1] < r[1]) { const n = l + 1 + by; if (n < 1 || n > 9) return toast(by < 0 ? 'This is the highest level' : 'This is the lowest level'); const s = 'Heading' + n; if (!styleOf(s)) { addBuiltin(s); d = { ...d, styles: D.styles }; } d = setIn(d, e.path, { ...e.p, pp: { ...e.p.pp, style: s } }); } commit(d, sel); }
function navMenu(e, id) {
  e.preventDefault(); const l = headings(), k = l.findIndex(x => x.e.id === id), [i, j] = headingPart(id), me_ = l[k], prev = l.slice(0, k).findLast(x => x.l <= me_.l), next = l.find(x => x.e.path[1] >= j);
  const sel_ = () => { const q = index().list.filter(e => e.path[0] === 'body' && e.path[1] >= i && e.path[1] < j), z = q[q.length - 1]; goTo({ id: q[0].id, o: 0 }, { id: z.id, o: size(z.p.c) }); };
  menu({ x: e.clientX, y: e.clientY }, [{ label: 'Promote', keys: 'Alt+Shift+Left', disabled: !me_.l, run: () => levelPart(id, -1) }, { label: 'Demote', keys: 'Alt+Shift+Right', run: () => levelPart(id, 1) }, '-', { label: 'Move up', icon: 'up', disabled: !prev, run: () => movePart(id, prev.e.path[1]) }, { label: 'Move down', icon: 'down', disabled: !next, run: () => movePart(id, headingPart(next.e.id)[1]) }, '-', { label: 'Select heading and text', run: sel_ }, { label: 'Delete heading and text', icon: 'delete', run: () => { sel_(); remove(false); } }, '-', { header: 'Show levels' }, ...[9, 1, 2, 3].map(n => ({ label: n === 9 ? 'All' : 'Up to ' + n, checked: (openPane.left.depth || 9) === n, run: () => { openPane.left.depth = n; fillNav(); } }))]);
}
/** Dragging a heading in the navigation pane moves its whole part. */
function navDrag(b, box) {
  b.draggable = true; const over = e => { const r = [...box.querySelectorAll('button')], q = r.find(x => e.clientY < x.getBoundingClientRect().bottom) || r[r.length - 1], z = q.getBoundingClientRect(); return { q, low: e.clientY > z.top + z.height / 2 }; }, clear = () => box.querySelectorAll('.above, .below').forEach(x => x.classList.remove('above', 'below'));
  b.addEventListener('dragstart', e => { box.held = b.pid; e.dataTransfer.effectAllowed = 'move'; e.dataTransfer.setData('application/x-heading', '1'); });
  b.addEventListener('dragend', () => { box.held = null; clear(); });
  if (box.ready) return; box.ready = true;
  box.addEventListener('dragover', e => { if (!box.held) return; e.preventDefault(); clear(); const { q, low } = over(e); q.classList.add(low ? 'below' : 'above'); });
  box.addEventListener('drop', e => { if (!box.held) return; e.preventDefault(); const { q, low } = over(e), r = [...box.querySelectorAll('button')], next = low ? r[r.indexOf(q) + 1] : q; clear(); movePart(box.held, next ? at(next.pid).path[1] : D.body.length); });
}

// ---- Styles ----
/** The style at the caret takes the look of the selected text, which then has no formatting of its own. */
function matchStyle() {
  const l = lookNow(), cs = l.f.style && styleOf(l.f.style)?.type === 'c' && l.f.style, id = cs || l.e.p.pp.style || defaultStyle(), rp = omit(looks(l.f), ['style', 'raw', 'lang']), pp = cs ? {} : omit(l.e.p.pp, ['style', 'mi', 'md', 'pageBreak', ...(l.e.p.pp.num ? ['num', 'lvl', 'left', 'first'] : [])]);
  if (!Object.keys(rp).length && !Object.keys(pp).length) return toast('The selected text already looks like its style'); let d = { ...D, styles: D.styles.map(s => s.id === id ? { ...s, rp: { ...s.rp, ...rp }, pp: { ...s.pp, ...pp } } : s) };
  for (const { e } of selected()) if (cs || (e.p.pp.style || defaultStyle()) === id) d = setIn(d, e.path, { ...e.p, pp: cs ? e.p.pp : omit(e.p.pp, Object.keys(pp)), c: tidy(e.p.c.map(i => cs && i.f.style !== cs ? i : { ...i, f: fmt(omit(i.f, Object.keys(rp).filter(k => JSON.stringify(i.f[k]) === JSON.stringify(rp[k])))) })) });
  commit(d, sel); ribbon.refresh('style'); toast(`${titleCase(styleOf(id).name)} was updated`);
}
const ownStyle = () => { const l = lookNow(), s = l && styleOf(l.f?.style || l.e.p.pp.style); return s?.custom && !s.def ? s : null; };
async function deleteStyle() {
  const s = ownStyle(); if (!s) return toast('Only styles that were made in the document can be deleted'); if (!await dialog({ title: `Delete the style ${s.name}?`, body: 'Text with this style takes the style it is based on.', buttons: [{ label: 'Delete', primary: true, value: true }, { label: 'Cancel' }] })) return;
  const to = s.type === 'p' && s.based !== defaultStyle() && styleOf(s.based) ? s.based : undefined, swap_ = b => b.t === 't' ? { ...b, rows: b.rows.map(r => ({ ...r, cells: r.cells.map(c => ({ ...c, c: c.c.map(swap_) })) })) } : b.t !== 'p' || s.type === 'p' && b.pp.style !== s.id ? b : s.type === 'p' ? { ...b, pp: to ? { ...b.pp, style: to } : omit(b.pp, ['style']) } : { ...b, c: tidy(b.c.map(i => i.f.style === s.id ? { ...i, f: fmt({ ...i.f, style: undefined }) } : i)) }, all = o => mapValues(o, l => l.map(swap_));
  commit({ ...D, styles: D.styles.filter(x => x.id !== s.id).map(x => x.based === s.id ? { ...x, based: s.based } : x.next === s.id ? { ...x, next: undefined } : x), body: D.body.map(swap_), hf: all(D.hf), fn: all(D.fn), en: all(D.en), box: all(D.box) }, sel); ribbon.refresh('style');
}

// ---- Tab stops ----
const TAB_KINDS = [['left', 'Left'], ['center', 'Centre'], ['right', 'Right'], ['decimal', 'Decimal'], ['bar', 'Bar']]; let tabKind = 'left';
const tabStops = () => (lookNow().pp.tabs || []).filter(t => t.v !== 'clear').map(t => ({ ...t, v: t.v === 'start' ? 'left' : t.v === 'end' ? 'right' : t.v })).sort((a, b) => a.p - b.p);
/** Sets the tab stops in force. Those of the style that are not wanted are switched off, as Word does. */
function setTabs(list) { eachPara(p => { const st = (fullStyle(p.pp.style || defaultStyle()).pp.tabs || []).filter(t => t.v !== 'clear'), same = (a, b) => Math.abs(a.p - b.p) < .3, own = [...list.filter(t => !st.some(s => same(s, t) && s.v === t.v && (s.l || 'none') === (t.l || 'none'))), ...st.filter(s => !list.some(t => same(s, t))).map(s => ({ p: s.p, v: 'clear', l: 'none' }))].sort((a, b) => a.p - b.p); const pp = { ...p.pp, tabs: own }; if (!own.length) delete pp.tabs; return { ...p, pp }; }); }
async function tabsDialog() {
  let list = tabStops(); const box = h('div', { class: 'autolist tabs' }), opts = (l, v) => l.map(([value, label]) => h('option', { value, selected: value === v }, label)), LEADS = [['none', 'None'], ['dot', 'Dots'], ['hyphen', 'Dashes'], ['underscore', 'Line']];
  const row = t => h('div', {}, h('input', { class: 'k-field', type: 'number', step: 'any', min: '0', max: '55', 'aria-label': 'Position, cm', value: String(cm(t.p)), onchange: e => { t.p = pt(+e.target.value); } }), h('select', { class: 'k-field', 'aria-label': 'Alignment', onchange: e => { t.v = e.target.value; } }, opts(TAB_KINDS, t.v)), h('select', { class: 'k-field', 'aria-label': 'Leader', onchange: e => { t.l = e.target.value; } }, opts(LEADS, t.l || 'none')), h('button', { class: 'k-cmd', 'data-tip': 'Remove', 'aria-label': 'Remove', onclick: () => { list = list.filter(x => x !== t); draw(); } }, icon('delete')));
  const draw = () => box.replaceChildren(...(list.length ? [h('div', { class: 'head' }, h('span', {}, 'Position, cm'), h('span', {}, 'Alignment'), h('span', {}, 'Leader'))] : []), ...list.map(row)), add = h('button', { class: 'k-btn', onclick: () => { list = [...list, { p: Math.min(1500, (list.at(-1)?.p || 0) + 36), v: 'left', l: 'none' }]; draw(); } }, 'Add a tab stop'); draw();
  const every = h('input', { class: 'k-field', type: 'number', step: 'any', min: '0.1', max: '20', value: String(cm(D.settings.tab || 36)) });
  const v = await dialog({ title: 'Tab stops', body: h('div', { class: 'stack' }, box, h('div', { class: 'pair' }, add, h('button', { class: 'k-btn', onclick: () => { list = []; draw(); } }, 'Remove all')), h('label', { class: 'k-label' }, h('span', {}, 'Distance of the default stops, cm'), every)), buttons: [{ label: 'OK', primary: true, value: () => true, check: () => every.reportValidity() }, { label: 'Cancel' }] }); if (!v) return;
  const d = pt(+every.value); setTabs(list.filter(t => t.p > 0)); if (Math.abs(d - (D.settings.tab || 36)) > .2) { D = { ...D, settings: { ...D.settings, tab: d } }; View.update(); changed(); }
}
