// Table commands that go beyond rows and columns: text and tables, splitting, sizes, formulas.
'use strict';
const SEPARATORS = [['\t', 'Tabs'], [';', 'Semicolons'], [',', 'Commas'], ['¶', 'Paragraph marks']];
async function textToTable() {
  const l = selected().map(s => s.e).filter(e => !e.cell); if (!l.length || collapsed()) return toast('Select the text to turn into a table');
  const lines = l.map(e => textOf(e.p.c)), found = lines.some(s => s.includes('\t')) ? '\t' : lines.every(s => s.includes(';')) ? ';' : lines.every(s => s.includes(',')) ? ',' : '¶', count = s => s === '¶' ? 1 : Math.max(...lines.map(t => t.split(s).length));
  const asked = form({ title: 'Convert text to table', ok: 'Convert', fields: [{ id: 's', label: 'Text is separated at', type: 'select', value: found, options: [...SEPARATORS.map(([value, label]) => ({ value, label })), { value: 'x', label: 'Another character' }] }, { id: 'x', label: 'The other character', value: '-' }, { id: 'n', label: 'Number of columns', type: 'number', min: 1, max: 63, step: 1, value: count(found) }] }), pick = document.querySelector('.k-dialog select'), other = document.querySelector('.k-dialog input'), only = () => { other.disabled = pick.value !== 'x'; }; pick.addEventListener('change', only); only(); pick.focus(); const v = await asked; if (!v) return;
  const sep = v.s === 'x' ? v.x[0] : v.s; if (!sep) return; const cells = [], cols = v.n || 1;
  // The formatting of the pieces comes along.
  const cut_ = c => { const out = [[]]; for (const i of c) { if (i.s === undefined) { out[out.length - 1].push(i); continue; } i.s.split(sep).forEach((s, n) => { if (n) out.push([]); if (s) out[out.length - 1].push({ ...i, s }); }); } return out; };
  if (sep === '¶') l.forEach((e, i) => { if (i % cols === 0) cells.push([]); cells[cells.length - 1].push(e.p.c); }); else for (const e of l) { const r = cut_(e.p.c); for (let i = 0; i < r.length; i += cols) cells.push(r.slice(i, i + cols)); }
  const trim = c => { c = c.slice(); const a = c[0], z = c.length - 1; if (a?.s !== undefined) c[0] = { ...a, s: a.s.trimStart() }; if (c[z]?.s !== undefined) c[z] = { ...c[z], s: c[z].s.trimEnd() }; return tidy(c); };
  styleOf('TableGrid') || addBuiltin('TableGrid'); const t = Table.make(cells.length, cols, pageWidth()); cells.forEach((r, i) => r.forEach((c, j) => { t.rows[i].cells[j].c = [P(trim(c))]; }));
  let d = swap(D, l[0].id, [t]); for (const e of l.slice(1)) d = swap(d, e.id, []); if (d.body[d.body.length - 1].t === 't') d = { ...d, body: [...d.body, P()] }; const s = cellStart(t, 0, 0); commit(d, { a: s, b: s });
}
async function tableToText() {
  const t = tableHere()?.t; if (!t) return; const v = await form({ title: 'Convert table to text', ok: 'Convert', fields: [{ id: 's', label: 'Separate the cells with', type: 'select', options: SEPARATORS.map(([value, label]) => ({ value, label })) }] }); if (!v) return;
  const map = cellMap(t), out = []; t.rows.forEach((_, r) => { const row = map.filter(m => m.r === r && !m.under).map(m => m.x.c); if (v.s === '¶') return out.push(...row.flat()); const c = [], rest = []; row.forEach((bs, i) => { if (i) c.push(T(v.s)); bs.forEach((b, n) => { if (b.t !== 'p') return rest.push(b); if (n && b.c.length) c.push(T('\n')); c.push(...b.c); }); }); out.push(P(tidy(c)), ...rest); });
  const d = swap(D, t.id, out), f = out.find(b => b.t === 'p') || index(d).list[0]; commit(d, { a: { id: f.id, o: 0 }, b: { id: f.id, o: 0 } });
}
/** The row of the caret and those under it become a table of their own. */
function splitTable() {
  const x = tableHere(); if (!x) return; const { t, r0 } = x, gap = P(); if (!r0) return commit(swap(D, t.id, [gap, t]), { a: { id: gap.id, o: 0 }, b: { id: gap.id, o: 0 } });
  const map = cellMap(t), low = { ...t, id: uid(), at: undefined, rows: t.rows.slice(r0).map((row, i) => i ? row : { ...row, cells: row.cells.map((c, ci) => { const m = map.find(m => m.r === r0 && m.c === ci); return m.under ? { ...c, cp: strip({ ...c.cp, vm: map.some(q => q.under === m.under && q.r > r0) ? 'start' : undefined }) } : c; }) }) };
  commit(swap(D, t.id, [{ ...t, rows: t.rows.slice(0, r0) }, gap, low]), { a: { id: gap.id, o: 0 }, b: { id: gap.id, o: 0 } });
}
const tableEl = t => [...View.flow.querySelectorAll('.tbl')].find(e => e.tid === t.id);
/** How tall rows are on screen, in points. */
const rowHeights = t => [...tableEl(t).rows].filter(r => !r.skip).map(r => View.rect(r).height / PX);
function evenRows() { const x = tableHere(); if (!x) return; const all = x.r0 === x.r1, a = all ? 0 : x.r0, b = all ? x.t.rows.length - 1 : x.r1, hs = rowHeights(x.t).slice(a, b + 1), hh = Math.max(12, Math.round(hs.reduce((p, q) => p + q, 0) / hs.length * 10) / 10); putTable({ ...x.t, rows: x.t.rows.map((r, i) => i < a || i > b ? r : { ...r, rp: strip({ ...r.rp, h: hh, hr: undefined }) }) }, sel); }
/** Even widths for the selected columns, or for all when only one is. */
function evenCols() { const x = tableHere(); if (!x) return; const all = x.c0 === x.c1, a = all ? 0 : x.c0, b = all ? x.t.grid.length - 1 : x.c1, w = gridWidth(x.t, a, b - a + 1) / (b - a + 1); putTable(Table.widths({ ...x.t, grid: x.t.grid.map((g, i) => i < a || i > b ? g : w) }), sel); }
function rowHeight(v) { tableDo('row', v ? { h: pt(v), hr: undefined } : { h: undefined, hr: undefined }); }
function colWidth(v) { const x = tableHere(); if (x && v) putTable(Table.widths({ ...x.t, grid: x.t.grid.map((g, i) => i >= x.c0 && i <= x.c1 ? pt(v) : g), tp: { ...x.t.tp, w: { pt: 1 } } }), sel); }
/** Columns as wide as what is in them asks for, and no wider than the page. */
function fitContents() {
  const t = tableHere()?.t; if (!t) return; const map = cellMap(t), n = t.grid.length, most = Array(n).fill(20), least = Array(n).fill(20), box = h('div', { class: 'still', style: { position: 'absolute', visibility: 'hidden', width: 'max-content' } }); $('#off').append(box); const wide = [];
  for (const m of map) { if (m.under) continue; const mar = { left: 5.4, right: 5.4, ...t.tp.mar, ...m.x.cp.mar }, el = tableEl(t).querySelectorAll('td'), td = [...el].find(e => e.cell && e.cell.r === m.r && e.cell.c === m.c); if (!td) continue; const c = h('div', { style: { width: 'max-content', '--x0': '0px', '--x1': '0px' } }); for (const k of td.childNodes) c.append(k.cloneNode(true)); box.replaceChildren(c); const a = View.rect(c).width / PX + mar.left + mar.right + 1.5; c.style.width = 'min-content'; const z = View.rect(c).width / PX + mar.left + mar.right + 1.5; if (m.span === 1) { most[m.col] = Math.max(most[m.col], a); least[m.col] = Math.max(least[m.col], z); } else wide.push([m, a, z]); }
  for (const [m, a] of wide) { const now = most.slice(m.col, m.col + m.span).reduce((p, q) => p + q, 0); if (now < a) for (let i = 0; i < m.span; i++) most[m.col + i] += (a - now) / m.span; } box.remove();
  const room = pageWidth(), sum = l => l.reduce((a, b) => a + b, 0); let grid = most; if (sum(most) > room) { const lo = sum(least), k = lo >= room ? 0 : (room - lo) / (sum(most) - lo); grid = most.map((v, i) => lo >= room ? least[i] * room / lo : least[i] + (v - least[i]) * k); }
  const q = Table.widths({ ...t, grid }); putTable({ ...q, tp: strip({ ...q.tp, w: undefined, fixed: undefined }) }, sel);
}
function fitWindow() { const t = tableHere()?.t; if (!t) return; const k = pageWidth() / t.grid.reduce((a, b) => a + b, 0), q = Table.widths({ ...t, grid: t.grid.map(g => g * k) }); putTable({ ...q, tp: strip({ ...q.tp, w: { pct: 100 }, ind: undefined, fixed: undefined }) }, sel); }
const fitMenu = () => { const t = tableHere()?.t.tp || {}; return [{ label: 'To contents', run: fitContents }, { label: 'To the page', checked: t.w?.pct === 100, run: fitWindow }, { label: 'Fixed column width', checked: !!t.fixed, run: () => tableDo('table', { fixed: true, w: { pt: tableHere().t.grid.reduce((a, b) => a + b, 0) } }) }]; };
const DIRECTIONS = [[undefined, 'Horizontal'], ['tbRl', 'Downwards'], ['btLr', 'Upwards']];
const dirMenu = () => { const x = tableHere(), now = x?.t.rows[x.list[0].r].cells[x.list[0].c].cp.dir; return DIRECTIONS.map(([v, label]) => ({ label, checked: v ? now?.startsWith(v) : !/^(tbRl|btLr)/.test(now || ''), run: () => tableDo('cell', { dir: v }) })); };
const LINES = [['single', 'Solid'], ['dashed', 'Dashed'], ['dotted', 'Dotted'], ['dotDash', 'Dash and dot'], ['double', 'Double']], lineMenu = () => LINES.map(([v, label]) => ({ label, checked: borderPen.v === v, run: () => { borderPen = { ...borderPen, v }; } }));

// ---- Formulas ----
const colName = c => { let s = ''; for (c++; c; c = Math.floor((c - 1) / 26)) s = String.fromCharCode(65 + (c - 1) % 26) + s; return s; };
/** The number a cell shows. Words around it are passed over, as Word does. */
function cellNumber(t, r, c) {
  const x = t.rows[r]?.cells[c]; if (!x) return null; const s = x.c.map(b => textOf(b.c || [])).join(' ').trim(), m = /\(?-?[^\d\s(-]{0,3}\s?\d[\d\s\u00a0.,'’]*\)?%?/.exec(s); if (!m) return null; let n = m[0].replace(/[^\d.,()%-]/g, ''); const minus = /^\(.*\)$/.test(n) || n.includes('-');
  n = n.replace(/[()%-]/g, ''); const p = n.lastIndexOf('.'), q = n.lastIndexOf(','); const dec = p >= 0 && q >= 0 ? (p > q ? '.' : ',') : q >= 0 ? (n.indexOf(',') !== q || /,\d{3}$/.test(n) ? '' : ',') : p >= 0 && n.indexOf('.') !== p ? '' : '.';
  n = [...n].filter(ch => /\d/.test(ch) || ch === dec).join('').replace(dec === ',' ? ',' : '\0', '.'); const v = parseFloat(n); return Number.isNaN(v) ? null : (minus ? -v : v) * (/%/.test(m[0]) ? .01 : 1);
}
const FORMULAS = { SUM: l => l.reduce((a, b) => a + b, 0), AVERAGE: l => l.length ? FORMULAS.SUM(l) / l.length : NaN, COUNT: l => l.length, MAX: l => Math.max(...l), MIN: l => Math.min(...l), PRODUCT: l => l.reduce((a, b) => a * b, 1), ABS: l => Math.abs(l[0]), INT: l => Math.trunc(l[0]), SIGN: l => Math.sign(l[0]), MOD: l => l[0] % l[1], ROUND: l => { const k = 10 ** (l[1] || 0); return Math.round(l[0] * k + Math.sign(l[0]) * 1e-9) / k; }, IF: l => l[0] ? l[1] : l[2], AND: l => +l.every(Boolean), OR: l => +l.some(Boolean), NOT: l => +!l[0], TRUE: () => 1, FALSE: () => 0 };
/** Works out a formula for the cell {t, r, c}. Throws when it cannot. */
function formulaValue(src, cell) {
  const toks = src.match(/\d+(?:\.\d+)?|[A-Za-z]+\d*|<>|<=|>=|[-+*/^%()<>=:;,]/g) || []; let i = 0; const take = v => toks[i] === v && ++i, bad = () => { throw new Error('This formula cannot be worked out'); };
  if (toks.join('') !== src.replace(/\s+/g, '')) bad();
  const ref = s => { const m = /^([A-Za-z]{1,2})(\d+)$/.exec(s || ''); if (!m) return null; let c = 0; for (const x of m[1].toUpperCase()) c = c * 26 + x.charCodeAt(0) - 64; return [+m[2] - 1, c - 1]; };
  const area = (r0, c0, r1, c1) => { const l = []; for (let r = Math.min(r0, r1); r <= Math.max(r0, r1); r++) for (let c = Math.min(c0, c1); c <= Math.max(c0, c1); c++) { const v = cellNumber(cell.t, r, c); if (v !== null) l.push(v); } return l; };
  const side = w => { const { t, r, c } = cell, l = [], d = { ABOVE: [-1, 0], BELOW: [1, 0], LEFT: [0, -1], RIGHT: [0, 1] }[w]; for (let y = r + d[0], x = c + d[1]; t.rows[y]?.cells[x]; y += d[0], x += d[1]) { const v = cellNumber(t, y, x); if (v === null) { if (l.length) break; continue; } l.push(v); } return l; };
  const args = () => { const l = []; if (take(')')) return l; do { const w = toks[i]?.toUpperCase(); if (/^(ABOVE|BELOW|LEFT|RIGHT)$/.test(w || '')) { i++; l.push(...side(w)); } else if (ref(toks[i]) && toks[i + 1] === ':') { const a = ref(toks[i]), b = ref(toks[i + 2]); if (!b) bad(); i += 3; l.push(...area(...a, ...b)); } else if (ref(toks[i]) && /^[,;)]$/.test(toks[i + 1] || '')) { const v = cellNumber(cell.t, ...ref(toks[i++])); if (v !== null) l.push(v); } else l.push(cmp()); } while (take(',') || take(';')); if (!take(')')) bad(); return l; };
  const atom_ = () => { if (take('-')) return -power(); if (take('+')) return power(); if (take('(')) { const v = cmp(); if (!take(')')) bad(); return v; } const s = toks[i++]; if (s === undefined) bad(); if (/^\d/.test(s)) return +s; const f = FORMULAS[s.toUpperCase()]; if (f && take('(')) return f(args()); const q = ref(s); if (q) return cellNumber(cell.t, ...q) ?? 0; return bad(); };
  const pct = () => { let v = atom_(); while (take('%')) v /= 100; return v; }, power = () => { const v = pct(); return take('^') ? v ** power() : v; }, mul = () => { let v = power(); for (;;) if (take('*')) v *= power(); else if (take('/')) { const q = power(); if (!q) throw new Error('This formula divides by zero'); v /= q; } else return v; }, add = () => { let v = mul(); for (;;) if (take('+')) v += mul(); else if (take('-')) v -= mul(); else return v; };
  const cmp = () => { const v = add(); for (const [s, f] of Object.entries({ '<>': (a, b) => a !== b, '<=': (a, b) => a <= b, '>=': (a, b) => a >= b, '<': (a, b) => a < b, '>': (a, b) => a > b, '=': (a, b) => a === b })) if (take(s)) return +f(v, add()); return v; };
  const v = cmp(); if (i < toks.length || !Number.isFinite(v)) bad(); return v;
}
/** A number in the picture of Word's \# switch, such as #,##0.00. */
function pictured(v, pic) {
  if (!pic) return String(Math.round(v * 1e10) / 1e10); const [pos, neg] = pic.split(';'), p = v < 0 && neg ? neg : pos, m = /[#0][#0,]*(?:\.[#0]+)?/.exec(p); if (!m) return p; const dec = (m[0].split('.')[1] || ''), least = (m[0].split('.')[0].match(/0/g) || []).length;
  let [a, b] = Math.abs(v).toFixed(dec.length).split('.'); a = a.padStart(least, '0'); if (!least && +a === 0) a = ''; if (m[0].includes(',')) a = a.replace(/\B(?=(\d{3})+(?!\d))/g, ','); if (b) while (b && dec[b.length - 1] === '#' && b.endsWith('0')) b = b.slice(0, -1);
  return (v < 0 && !neg ? '-' : '') + p.slice(0, m.index) + a + (b ? '.' + b : '') + p.slice(m.index + m[0].length);
}
const isFormula = i => i.k === 'fld' && /^\s*=/.test(i.instr);
function formulaText(instr, cell) { const m = /^\s*=(.*?)(?:\\#\s*(?:"([^"]*)"|(\S+)))?\s*(?:\\\*.*)?$/s.exec(instr); return pictured(formulaValue(m[1].trim(), cell), m[2] ?? m[3]); }
async function formulaDialog() {
  const x = tableHere(); if (!x) return toast('Put the caret in a table cell'); const q = x.list[0], cell = { t: x.t, r: q.r, c: q.c }, p = para(sel.b.id); let o = 0, old = null; for (const i of p.c) { if (isFormula(i)) { old = { i, o }; break; } o += len(i); }
  const has = (r, c) => cellNumber(x.t, r, c) !== null, guess_ = x.r0 && has(q.r - 1, q.c) ? '=SUM(ABOVE)' : q.c && has(q.r, q.c - 1) ? '=SUM(LEFT)' : '=', m = old && /^\s*(=.*?)(?:\\#\s*"?([^"]*)"?)?\s*$/s.exec(old.i.instr);
  const f = h('input', { class: 'k-field', spellcheck: 'false', value: m ? m[1].trim() : guess_ }), pic = h('select', { class: 'k-field' }, [['', 'As it comes'], ['0', '1235'], ['#,##0', '1,235'], ['#,##0.00', '1,234.50'], ['0.00', '1234.50'], ['0%', '12%'], ['0.00%', '12.35%']].map(([value, label]) => h('option', { value }, label))), out = h('p', { class: 'k-note' }); pic.value = m?.[2]?.trim() || ''; if (pic.selectedIndex < 0) pic.value = '';
  const instr = () => `${f.value.trim().replace(/^=?/, '=')}${pic.value ? ` \\# "${pic.value}"` : ''}`, show = () => { try { out.textContent = 'Result: ' + formulaText(instr(), cell); } catch (e) { out.textContent = e.message; } }; f.oninput = pic.onchange = show; show();
  const paste_ = h('select', { class: 'k-field', onchange: () => { if (!paste_.value) return; const e = f.value.length, s = paste_.value + '()'; f.setRangeText(s, f.selectionStart, f.selectionEnd, 'end'); f.selectionStart = f.selectionEnd -= 1; paste_.value = ''; f.focus(); void e; show(); } }, h('option', { value: '' }, 'Choose a function'), Object.keys(FORMULAS).filter(k => !/TRUE|FALSE/.test(k)).map(k => h('option', {}, k)));
  const row = (l, e) => h('label', { class: 'k-label' }, h('span', {}, l), e), ok = await dialog({ title: 'Formula', body: h('div', { class: 'stack' }, h('p', {}, `This is cell ${colName(q.c)}${q.r + 1}. ABOVE, LEFT, RIGHT and BELOW are the numbers next to it, and A1:B3 is a part of the table`), row('Formula', f), row('Number format', pic), row('Insert function', paste_), out), buttons: [{ label: old ? 'Change' : 'Insert', primary: true, value: true }, { label: 'Cancel' }] }); if (!ok) return;
  let text; try { text = formulaText(instr(), cell); } catch (e) { return toast(e.message, { error: true }); } const item = { k: 'fld', instr: ` ${instr()} `, text, f: old ? old.i.f : formatAt(p, sel.b.o) };
  if (old) commit(setBlock(D, { ...p, c: [...slice(p.c, 0, old.o), item, ...slice(p.c, old.o + 1)] }), sel); else insertItems([item]);
}
/** Works out all formulas again. Those that depend on others settle after a few rounds. */
function formulas(d) { for (let n = 0; n < 5; n++) { let hit = false; for (const e of index(d).list) if (e.cell && e.p.c.some(isFormula)) { const now = index(d).at.get(e.id), c = now.p.c.map(i => { if (!isFormula(i)) return i; let text; try { text = formulaText(i.instr, now.cell); } catch { return i; } if (text === i.text) return i; hit = true; const { raw, ...r } = i; return { ...r, text }; }); if (hit) d = setIn(d, now.path, { ...now.p, c }); } if (!hit) break; } return d; }
