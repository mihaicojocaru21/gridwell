// Writing equations in place: a cursor inside the drawn equation, typing that builds up (x^2, a/b, \frac, \alpha) and the Equation tab.
(() => {
const { h } = Kit, M = Maths, C = App.commands, { clone } = App;
const c = (t, q) => [...t].map(t => ({ k: 'c', t, ...(q && { q }) })), up = t => c(t, M.UPRIGHT), N = (k, a, x) => ({ k, a, ...x });
const frac = (a = [], b = [], type) => N('f', [a, b], type && { type }), root = (e = [], d) => N('rad', [d || [], e], { hide: !d }), nary = (chr, sub, sup, e = [], lim) => N('nary', [sub || [], sup || [], e], { chr, lim: lim || (/[∫∬∭∮∯∰]/.test(chr) ? 'subSup' : 'undOvr'), nosub: !sub, nosup: !sup }), fence = (beg, end, ...a) => N('d', a.length ? a : [[]], { beg, end, sep: '|' }), grid = (rows, cols, a) => N('m', a || Array.from({ length: rows * cols }, () => []), { cols }), acc = (chr, e = []) => N('acc', [e], { chr }), func = (f, e = []) => N('func', [typeof f === 'string' ? up(f) : f, e]), over = (chr, pos, e = []) => N('groupChr', [e], { chr, pos }), bar = (pos, e = []) => N('bar', [e], { pos }), lim = (f, l = []) => func([N('limLow', [up(f), l])]);
const SYM = Object.fromEntries('alpha α beta β gamma γ delta δ epsilon ϵ varepsilon ε zeta ζ eta η theta θ vartheta ϑ iota ι kappa κ lambda λ mu μ nu ν xi ξ pi π varpi ϖ rho ρ varrho ϱ sigma σ varsigma ς tau τ upsilon υ phi ϕ varphi φ chi χ psi ψ omega ω Gamma Γ Delta Δ Theta Θ Lambda Λ Xi Ξ Pi Π Sigma Σ Upsilon Υ Phi Φ Psi Ψ Omega Ω times × div ÷ cdot ⋅ pm ± mp ∓ ast ∗ star ⋆ circ ∘ bullet ∙ oplus ⊕ otimes ⊗ le ≤ leq ≤ ge ≥ geq ≥ ne ≠ neq ≠ approx ≈ equiv ≡ cong ≅ sim ∼ propto ∝ ll ≪ gg ≫ infty ∞ partial ∂ nabla ∇ hbar ℏ ell ℓ Re ℜ Im ℑ aleph ℵ degree ° prime ′ angle ∠ perp ⊥ parallel ∥ in ∈ notin ∉ ni ∋ subset ⊂ subseteq ⊆ supset ⊃ supseteq ⊇ cup ∪ cap ∩ emptyset ∅ setminus ∖ forall ∀ exists ∃ neg ¬ wedge ∧ vee ∨ to → rightarrow → leftarrow ← leftrightarrow ↔ uparrow ↑ downarrow ↓ Rightarrow ⇒ Leftarrow ⇐ Leftrightarrow ⇔ mapsto ↦ therefore ∴ because ∵ ldots … cdots ⋯ vdots ⋮ ddots ⋱ mid ∣ sum ∑ prod ∏ coprod ∐ int ∫ iint ∬ iiint ∭ oint ∮ bigcup ⋃ bigcap ⋂'.split(' ').reduce((o, v, i, l) => (i % 2 && o.push([l[i - 1], v]), o), []));
const BIG = '∑∏∐∫∬∭∮∯∰⋃⋂⋁⋀', FUNCS = ['sin', 'cos', 'tan', 'cot', 'sec', 'csc', 'arcsin', 'arccos', 'arctan', 'sinh', 'cosh', 'tanh', 'log', 'ln', 'exp', 'det', 'dim', 'gcd'], LIMS = ['lim', 'max', 'min', 'sup', 'inf'], MARK = { hat: '\u0302', check: '\u030c', tilde: '\u0303', acute: '\u0301', grave: '\u0300', dot: '\u0307', ddot: '\u0308', breve: '\u0306', vec: '\u20d7' };
const BUILT = { frac: () => frac(), sqrt: () => root(), cbrt: () => root([], c('3')), root: () => root([], []), binom: () => fence('(', ')', [frac([], [], 'noBar')]), overline: () => bar('top'), bar: () => bar('top'), underline: () => bar('bot'), overbrace: () => over('⏞', 'top'), underbrace: () => over('⏟', 'bot'), matrix: () => grid(2, 2), pmatrix: () => fence('(', ')', [grid(2, 2)]), bmatrix: () => fence('[', ']', [grid(2, 2)]), vmatrix: () => fence('|', '|', [grid(2, 2)]), cases: () => fence('{', '', [N('eqArr', [[], []])]) };
for (const k in MARK) BUILT[k] = () => acc(MARK[k]); for (const k of FUNCS) BUILT[k] = () => func(k); for (const k of LIMS) BUILT[k] = () => lim(k);

// ---- The cursor: {root, row, i, sel, lin, ops, skip}. A row is an array; `lin` holds places opened by typing, whose outer brackets go when they are done, and `ops` those that a plus or an equals sign ends ----
const cursor = (root, end = true) => ({ root, row: root, i: end ? root.length : 0, sel: null, lin: new Set(), ops: new Set(), skip: false });
const shown = n => n.k === 'nary' ? [!n.nosub && 0, !n.nosup && 1, 2].filter(v => v !== false) : n.k === 'rad' && n.hide ? [1] : n.a ? n.a.map((_, i) => i) : [];
/** Where a row sits: {node, slot, row, i}, or null for the outermost one. */
function above(root, r) { for (let i = 0; i < root.length; i++) { const n = root[i]; if (n.a) for (let s = 0; s < n.a.length; s++) { if (n.a[s] === r) return { node: n, slot: s, row: root, i }; const f = above(n.a[s], r); if (f) return f; } } return null; }
const put = (s, row, i) => { s.row = row; s.i = i; s.sel = null; }, OPEN = '([{', CLOSE = ')]}', chr = (r, i) => r[i]?.k === 'c' ? r[i].t : '';
const opener = (r, i) => { let n = 0; for (let j = i - 1; j >= 0; j--) { const t = chr(r, j); if (t && CLOSE.includes(t)) n++; else if (t && OPEN.includes(t) && !n--) return j; } return -1; };
function strip(s, r) { if (s.lin.has(r) && r.length > 1 && OPEN.includes(chr(r, 0) || ' ') && CLOSE.includes(chr(r, r.length - 1) || ' ') && opener(r, r.length - 1) === 0) { r.pop(); r.shift(); } }
/** Leaves the place the cursor is in: on to the next empty place of the structure, or behind it. */
function leave(s) { const p = above(s.root, s.row); if (!p) return false; strip(s, s.row); const next = shown(p.node).find(j => j > p.slot && !p.node.a[j].length); if (next !== undefined && p.node.k !== 'sSubSup') { put(s, p.node.a[next], 0); return true; } put(s, p.row, p.i + 1); const q = above(s.root, p.row); if (q?.node.k === 'func' && q.slot === 0 && s.i === p.row.length) put(s, q.node.a[1], 0); else if (p.node.type === 'noBar' && q?.node.k === 'd' && p.row.length === 1) put(s, q.row, q.i + 1); return true; }
function erase(s) { if (s.sel === null) return []; const [a, b] = [Math.min(s.sel, s.i), Math.max(s.sel, s.i)], out = s.row.splice(a, b - a); s.i = a; s.sel = null; return out; }
function add(s, n, typed) { const was = erase(s); s.row.splice(s.i++, 0, n); if (!n.a) return; const free = shown(n).filter(j => !n.a[j].length); if (was.length && free.length) n.a[free.shift()].push(...was); if (typed) for (const j of free) s.lin.add(n.a[j]); if (typed && n.k === 'func') s.ops.add(n.a[1]); const deep = n.a.flatMap((r, j) => free.includes(j) ? [r] : r.flatMap(x => x.a ? shown(x).map(y => x.a[y]).filter(z => !z.length) : [])); if (typed) for (const r of deep) s.lin.add(r); if (deep[0]) put(s, deep[0], 0); }
/** Turns the name before the cursor into what it stands for. */
function name(s, by) {
  let j = s.i; while (/^[a-zA-Z]$/.test(chr(s.row, j - 1))) j--; const w = s.row.slice(j, s.i).map(n => n.t).join(''), slash = chr(s.row, j - 1) === '\\'; if (!w) return false;
  const plain = !slash && (w === 'sqrt' && by === '(' || ['sum', 'int', 'prod'].includes(w) && /[_^]/.test(by) || (FUNCS.includes(w) || LIMS.includes(w)) && /[ (_^]/.test(by)); if (!slash && !plain) return false;
  const from = slash ? j - 1 : j; if (SYM[w]) { s.row.splice(from, s.i - from, ...c(SYM[w])); s.i = from + 1; return true; } if (!BUILT[w]) return false;
  s.row.splice(from, s.i - from); s.i = from;
  if (MARK[w] && by === ' ' && from && !/[\s+−=<>(,]/.test(chr(s.row, from - 1) || (s.row[from - 1].a ? 'x' : ' '))) { const e = s.row.splice(from - 1, 1); s.i--; add(s, acc(MARK[w], e)); return true; }
  if (/[_^]/.test(by) && FUNCS.includes(w)) { const n = func([]); s.row.splice(s.i, 0, n); n.a[0].push(N(by === '_' ? 'sSub' : 'sSup', [up(w), []])); s.lin.add(n.a[1]); s.ops.add(n.a[1]); s.lin.add(n.a[0][0].a[1]); put(s, n.a[0][0].a[1], 0); return 'done'; }
  add(s, BUILT[w](), true); return /[_]/.test(by) && LIMS.includes(w) ? 'done' : true;
}
const OPS = /[+−=<>≤≥≠±×⋅∗≈→,;|]/, PAIR = { '<=': '≤', '>=': '≥', '!=': '≠', '+−': '±', '−+': '∓', '−>': '→', '=>': '⇒', '<<': '≪', '>>': '≫', '~=': '≅' };
function script(s, t) {
  const sub = t === '_', p = above(s.root, s.row), first = chr(s.row, 0), i = s.i, prev = s.row[i - 1];
  // x_1^2 gives one base both; the limits of a sum follow each other in the same way.
  if (p && s.row.length && s.ops.has(s.row) && !(first && OPEN.includes(first)) && (p.node.k === (sub ? 'sSup' : 'sSub') && p.slot === 1 || p.node.k === 'nary' && p.slot < 2)) { leave(s); if (p.node.k !== 'nary') put(s, p.row, p.i + 1); return script(s, t); }
  if (p?.node.k === 'nary' && p.slot === 2 && !s.row.length && (sub ? p.node.nosub : p.node.nosup)) { p.node.pr = ''; p.node[sub ? 'nosub' : 'nosup'] = false; const r = p.node.a[sub ? 0 : 1]; s.lin.add(r); s.ops.add(r); return put(s, r, r.length); }
  if (prev?.k === (sub ? 'sSup' : 'sSub')) { const r = [], n = N('sSubSup', [prev.a[0], sub ? r : prev.a[1], sub ? prev.a[1] : r]); s.row[i - 1] = n; s.lin.add(r); s.ops.add(r); return put(s, r, 0); }
  if (prev?.k === 'c' && BIG.includes(prev.t)) { const n = nary(prev.t, sub && [], !sub && []); s.row[i - 1] = n; const r = n.a[sub ? 0 : 1]; s.lin.add(r); s.ops.add(r); return put(s, r, 0); }
  let j = i - (prev && !/^[\s+−=<>(,]$/.test(chr(s.row, i - 1)) ? 1 : 0); if (/\d/.test(chr(s.row, j))) while (/[\d.]/.test(chr(s.row, j - 1))) j--;
  const r = [], n = N(sub ? 'sSub' : 'sSup', [s.row.splice(j, i - j), r]); s.row.splice(j, 0, n); s.lin.add(r); s.ops.add(r); put(s, r, 0);
}
/** One typed character. */
function type(s, t) {
  if (t === ' ' && s.skip) { s.skip = false; return; } s.skip = false; if (t === '-') t = '−'; if (t === '*') t = '∗'; if (t === "'") t = '′';
  if (s.sel === null && !/[a-zA-Z]/.test(t)) { const n = name(s, t); if (n && t === ' ' || n === 'done') return; }
  if (t === ' ') { const p = above(s.root, s.row); if (p && s.row.length && !['d', 'm', 'eqArr', 'nary', 'box', 'borderBox'].includes(p.node.k) || p?.node.k === 'nary' && p.slot < 2) return void leave(s); if (!s.row.length) return; }
  if (OPS.test(t)) while (s.ops.has(s.row) && s.row.length && opener(s.row, s.i) < 0) if (!leave(s)) break;
  if (s.sel === null && (t === '^' || t === '_')) return script(s, t);
  if (t === '/' && s.sel === null) {
    while (s.ops.has(s.row) && s.row.length && opener(s.row, s.i) < 0 && above(s.root, s.row)?.node.k !== 'func') if (!leave(s)) break;
    let j = s.i; while (j > 0 && (s.row[j - 1].k !== 'c' ? s.row[j - 1].k !== 'nary' : !/[\s+−=<>≤≥≠±×⋅∗≈→,;(\[{|]/.test(s.row[j - 1].t))) j--; let num = s.row.splice(j, s.i - j); if (num.length === 1 && num[0].k === 'd' && num[0].beg === '(' && num[0].end === ')' && num[0].a.length === 1) num = num[0].a[0]; const n = frac(num); s.row.splice(j, 0, n); if (!num.length) return put(s, n.a[0], 0); s.lin.add(n.a[1]); s.ops.add(n.a[1]); return put(s, n.a[1], 0);
  }
  if (CLOSE.includes(t) && s.sel === null) {
    while (opener(s.row, s.i) < 0 && s.ops.has(s.row)) if (!leave(s)) break;
    const j = opener(s.row, s.i); if (j >= 0) { const p = above(s.root, s.row); if (j === 0 && s.lin.has(s.row) && !['func', 'nary'].includes(p?.node.k) && s.i === s.row.length) { s.row.push(...c(t)); leave(s); s.skip = true; return; } if (p?.node.k === 'nary' && p.slot < 2 && j === 0) { s.row.push(...c(t)); leave(s); s.skip = true; return; } const beg = chr(s.row, j), inner = s.row.slice(j + 1, s.i); s.row.splice(j, s.i - j, fence(beg, t, inner)); s.i = j + 1; if (j === 0 && p?.node.k === 'func' && s.ops.has(s.row)) { leave(s); s.skip = true; } return; }
  }
  const two = PAIR[chr(s.row, s.i - 1) + t]; if (two && s.sel === null) { s.row.splice(s.i - 1, 1, ...c(two)); return; } erase(s); s.row.splice(s.i++, 0, ...c(t));
}
/** Reads a line such as "x = (-b ± \sqrt(b^2-4ac))/(2a)". */
const from = t => { const s = cursor([]); for (const x of t.replace(/\s+/g, ' ')) type(s, x); name(s, ' '); for (let r = s.row; r !== s.root; r = above(s.root, r).row) strip(s, r); return s.root; };
function step(s, d) {
  const n = s.row[s.i + (d < 0 ? -1 : 0)]; if (n?.a) { const l = shown(n), r = n.a[d < 0 ? l.at(-1) : l[0]]; put(s, r, d < 0 ? r.length : 0); return true; } if (n) { s.i += d; s.sel = null; return true; }
  const p = above(s.root, s.row); if (!p) return false; const l = shown(p.node), j = l[l.indexOf(p.slot) + d]; if (j !== undefined) put(s, p.node.a[j], d < 0 ? p.node.a[j].length : 0); else put(s, p.row, p.i + (d < 0 ? 0 : 1)); return true;
}
/** The place above or below. */
function climb(s, d) { for (let r = s.row, p; (p = above(s.root, r)); r = p.row) { const n = p.node, k = n.k; let j; if (k === 'm') j = p.slot + d * n.cols; else if (k === 'eqArr') j = p.slot + d; else if (k === 'f' || k === 'limLow') j = p.slot + d; else if (k === 'limUpp') j = p.slot - d; else if (k === 'sSup') j = p.slot === 0 && d < 0 ? 1 : p.slot === 1 && d > 0 ? 0 : -1; else if (k === 'sSub') j = p.slot === 0 && d > 0 ? 1 : p.slot === 1 && d < 0 ? 0 : -1; else if (k === 'sSubSup') j = d < 0 ? { 0: 2, 1: 0 }[p.slot] : { 0: 1, 2: 0 }[p.slot]; else if (k === 'nary') j = d < 0 ? { 0: 2, 2: 1 }[p.slot] : { 1: 2, 2: 0 }[p.slot]; if (j >= 0 && j < n.a.length && shown(n).includes(j)) { put(s, n.a[j], Math.min(s.i, n.a[j].length)); return true; } } return false; }
function remove(s, d) {
  if (s.sel !== null && s.sel !== s.i) { erase(s); return; } s.sel = null; const k = s.i + (d < 0 ? -1 : 0), n = s.row[k];
  if (!n) { const p = above(s.root, s.row); if (!p) return; const l = shown(p.node); if (l.every(j => !p.node.a[j].length)) { p.row.splice(p.i, 1); return put(s, p.row, p.i); } put(s, p.row, p.i + (d < 0 ? 1 : 0)); s.sel = p.i + (d < 0 ? 0 : 1); return; }
  if (n.a && shown(n).some(j => n.a[j].length)) { s.sel = s.i; s.i += d; return; } s.row.splice(k, 1); if (d < 0) s.i--; // a structure is selected first and goes with the second press
}

// ---- In the slide ----
let Q = null, spots = [], held = null; // {pos, s}
const near = () => { const ps = TextEdit.paras(); if (!ps) return null; let o = Q.pos; for (let i = 0; i < ps.length; i++) { for (const [j, r] of (ps[i].runs || []).entries()) { if (o === 0 && M.is(r)) return { i, j, r, p: ps[i] }; o -= r.fld || r.x ? 1 : r.t.length; if (o < 0) return null; } o--; if (o < 0) return null; } return null; };
const span = () => { const f = near(); return f && TextEdit.on.box.children[f.i]?.querySelector(`[data-r="${f.j}"]`); };
/** Every equation in the text being edited: its place. */
const all = ps => { const out = []; let o = 0; for (const p of ps || []) { for (const r of p.runs || []) { if (M.is(r)) out.push(o); o += r.fld || r.x ? 1 : r.t.length; } o++; } return out; };
function open(pos, where = 'end') { Q = { pos, s: null }; const f = near(); if (!f) { Q = null; return false; } Q.s = cursor(clone(M.read(f.r.x).row), where !== 'start'); TextEdit.selectText(pos, pos + 1); Stage.marks(); if (where.clientX !== undefined) aim(where); Stage.marks(); App.onselect?.(); return true; }
function close(side, quiet) { if (!Q) return; const { pos, s } = Q; Q = null; spots = []; if (!s.root.length && !quiet && TextEdit.on) TextEdit.change(ps => { TextEdit.spliceText(ps, pos, pos + 1, [{ runs: [] }]); }, null, pos); else if (side !== undefined && TextEdit.on) TextEdit.selectText(pos + side); Stage.marks(); App.onselect?.(); }
function save(key = 'maths') { const { pos, s } = Q; TextEdit.change(ps => { const f = near(); if (!f) return false; const old = M.read(f.r.x), only = f.p.runs.length === 1; const r = ps[f.i].runs[f.j]; r.x = M.write(s.root, only && (old.block || !old.row.length), old.jc); r.t = M.line(s.root); }, key, pos, pos + 1); Stage.marks(); App.onselect?.(); }
/** Draws the equation being written, with its empty places and the cursor. */
App.mathMarks = () => {
  if (!Q?.s || !TextEdit.on) return []; const sp = span(), f = near(); if (!sp) { Q = null; return []; } spots = []; sp.replaceChildren(M.draw(f.r.x, f.p.runs.length === 1, (node, row, i) => spots.push({ node, row, i }), Q.s.root)); sp.classList.add('live');
  const o = document.querySelector('#marks').getBoundingClientRect(), { row, i, sel } = Q.s, box = j => { const t = spots.find(p => p.row === row && p.i === j); return t && t.node.getBoundingClientRect(); }, at = (l, t, w, hh, cls) => h('div', { class: cls, style: { left: l - o.left + 'px', top: t - o.top + 'px', width: w + 'px', height: hh + 'px' } });
  const out = [at(...(b => [b.left - 3, b.top - 2, b.width + 6, b.height + 4])(sp.getBoundingClientRect()), 'eq-frame')]; if (sel !== null && sel !== i) for (let j = Math.min(i, sel); j < Math.max(i, sel); j++) { const b = box(j); if (b) out.push(at(b.left, b.top, b.width, b.height, 'eq-sel')); }
  const b = row.length ? box(i ? i - 1 : 0) : box(-1); if (b) { const z = Math.max(b.height, 14); out.push(at(row.length ? i ? b.right : b.left : b.left, b.top - (z - b.height) / 2, 0, z, 'eq-caret')); out.at(-1).style.color = getComputedStyle(sp).color; } return out;
};
/** Puts the cursor where the pointer is. */
function aim(e) { let best = null, d = Infinity; for (const p of spots) { if (p.i < 0 && p.row.length) continue; const b = p.node.getBoundingClientRect(), dx = Math.max(b.left - e.clientX, 0, e.clientX - b.right), dy = Math.max(b.top - e.clientY, 0, e.clientY - b.bottom), v = Math.hypot(dx, dy) + (b.width * b.height) / 1e6; if (v < d) { d = v; best = p; } } if (!best) return; const b = best.node.getBoundingClientRect(); put(Q.s, best.row, best.i < 0 ? 0 : best.i + (e.clientX > (b.left + b.right) / 2 ? 1 : 0)); }
const moved = () => { Q.s.skip = false; Stage.marks(); App.breakUndo(); };
function key(e) {
  const ctrl = e.ctrlKey || e.metaKey, a = TextEdit.on && TextEdit.range();
  if (!Q) { if (!a || a[0] !== a[1] || ctrl || e.shiftKey || e.altKey || !/^Arrow(Left|Right)$/.test(e.key)) return false; const right = e.key === 'ArrowRight', l = all(TextEdit.paras()), pos = a[0] - (right ? 0 : 1); if (!l.includes(pos)) return false; e.preventDefault(); return open(pos, right ? 'start' : 'end'); }
  const s = Q.s, k = e.key, stop = () => { e.preventDefault(); e.stopPropagation(); return true; };
  if (k === 'Escape') { close(); return false; } if (k === 'Enter') { stop(); close(1); return true; }
  if (k === 'Tab') { stop(); const p = above(s.root, s.row), d = e.shiftKey ? -1 : 1; if (!p) { if (d > 0) close(1); return true; } const l = shown(p.node), j = l[l.indexOf(p.slot) + d]; if (j === undefined) put(s, p.row, p.i + (d > 0 ? 1 : 0)); else put(s, p.node.a[j], p.node.a[j].length); moved(); return true; }
  if (ctrl && k.toLowerCase() === 'a') { stop(); s.row = s.root; s.sel = 0; s.i = s.root.length; moved(); return true; }
  if (/^Arrow(Left|Right)$/.test(k)) { stop(); const d = k === 'ArrowRight' ? 1 : -1; if (e.shiftKey) { s.sel ??= s.i; if (s.row[s.i + (d < 0 ? -1 : 0)]) s.i += d; else { const p = above(s.root, s.row); if (p) { s.row = p.row; s.sel = p.i + (d > 0 ? 0 : 1); s.i = p.i + (d > 0 ? 1 : 0); } } } else if (s.sel !== null && s.sel !== s.i) put(s, s.row, d < 0 ? Math.min(s.sel, s.i) : Math.max(s.sel, s.i)); else if (!step(s, d)) { close(d > 0 ? 1 : 0); return true; } moved(); return true; }
  if (/^Arrow(Up|Down)$/.test(k)) { stop(); climb(s, k === 'ArrowDown' ? 1 : -1); moved(); return true; }
  if (k === 'Home' || k === 'End') { stop(); const v = k === 'Home' ? 0 : s.row.length; if (e.shiftKey) { s.sel ??= s.i; s.i = v; } else if (s.i === v || ctrl) put(s, s.root, k === 'Home' ? 0 : s.root.length); else put(s, s.row, v); moved(); return true; }
  return true;
}
function input(e) { const k = e.inputType, s = Q.s; if (k === 'insertText' || k === 'insertReplacementText') { for (const t of e.data || '') type(s, t); save(); } else if (/^delete/.test(k)) { if (!s.root.length) return close(); remove(s, /Forward/.test(k) ? 1 : -1); save(); } else if (k === 'historyUndo') App.undo(); else if (k === 'historyRedo') App.redo(); }
App.maths = { get on() { return !!Q; }, open, close, key, input, text: t => { for (const x of t) type(Q.s, x); save(null); }, all, fix, hit(e) { const sp = e.target.closest?.('.eq'); if (!sp || !TextEdit.on?.box.contains(sp)) return false; if (Q && sp === span()) { aim(e); moved(); return true; } const l = [...TextEdit.on.box.querySelectorAll('.eq')].indexOf(sp); return open(all(TextEdit.paras())[l], e); } };
document.addEventListener('selectionchange', () => { if (!Q || !TextEdit.on || TextEdit.on.busy) return; const s = getSelection(); if (!TextEdit.on.box.contains(s.anchorNode)) return; const [a, b] = TextEdit.range(); if (a !== Q.pos || b !== Q.pos + 1) close(undefined, true); });
for (const n of ['copy', 'cut', 'paste']) document.addEventListener(n, e => {
  if (!Q || !TextEdit.on?.box.contains(e.target)) return; e.preventDefault(); e.stopPropagation(); const s = Q.s;
  if (n === 'paste') { const t = e.clipboardData.getData('text/plain'); if (!t) return; if (held?.t === t) { erase(s); const l = clone(held.l); s.row.splice(s.i, 0, ...l); s.i += l.length; } else for (const x of t.replace(/\s+/g, ' ')) type(s, x); return save(null); }
  if (s.sel === null) return; const l = s.row.slice(Math.min(s.sel, s.i), Math.max(s.sel, s.i)), t = M.line(l); held = { l: clone(l), t }; e.clipboardData.setData('text/plain', t); if (n === 'cut') { erase(s); save(null); }
}, true);

// ---- Commands ----
const E = Render.EMU, has = e => e?.text?.paras?.some(p => p.runs?.some(M.is));
/** Opens the equation of the selected shape, when there is one. */
function ready() { if (Q) return true; const l = TextEdit.on && all(TextEdit.paras()); if (l?.length) return open(l.findLast(p => p <= TextEdit.range()[0]) ?? l[0]); const e = !TextEdit.on && App.leaves().find(has); if (!e) return false; TextEdit.begin(e.id, null, 'end'); return Q || open(all(TextEdit.paras()).at(-1)); }
C.equation = v => {
  const rows = typeof v === 'string' ? from(v) : []; if (Q) { for (const n of rows) add(Q.s, n); return save(null); }
  const run = p => ({ t: M.line(rows), x: M.write(rows, true), ...(p && { p }) });
  if (!TextEdit.on) { const e = App.leaves()[0], into = e?.kind === 'sp' && !Stage.isLine(e) && (e.ph || e.tb) && Render.isEmpty(e.text); if (into) TextEdit.begin(e.id, null, 'end'); else { const d = App.deck, w = 3600000, hh = 461665; App.add({ kind: 'sp', tb: true, name: 'Equation', xf: { x: Math.round((d.w - w) / 2), y: Math.round((d.h - hh) / 2), w, h: hh }, geom: { name: 'rect' }, fill: { t: 'none' }, text: { body: { wrap: 'square', fit: 'shape' }, paras: [{ runs: [run({ sz: 2400 })] }] } }); TextEdit.begin([...App.sel][0], null, 'end'); open(0); App.showTab('equation'); return; } }
  const [a, b] = TextEdit.range(), p = TextEdit.propsAt(TextEdit.paras(), a); delete p.link; TextEdit.change(ps => { TextEdit.spliceText(ps, a, b, [{ runs: [run(p)] }]); }, null, a + 1); open(a); App.showTab('equation');
};
/** Equations beside words are set in the line, those alone on a line of their own. */
function fix(ps) { for (const p of ps) if (p.runs?.length > 1) for (const r of p.runs) if (M.is(r)) { const q = M.read(r.x); if (q.block) r.x = M.write(q.row, false); } }
C.eqAdd = n => { if (!ready()) { C.equation(); if (!Q) return; } add(Q.s, clone(n)); save(null); };
C.eqSymbol = t => { if (!ready()) { C.equation(); if (!Q) return; } type(Q.s, t); save(null); };
C.eqPlace = jc => { if (!ready()) return; const f = near(), only = f.p.runs.length === 1; if (jc === 'inline' || only) TextEdit.change(ps => { const r = ps[f.i].runs[f.j]; r.x = M.write(Q.s.root, jc !== 'inline', jc); }, null, Q.pos, Q.pos + 1); else Kit.toast('An equation beside text stays in the line'); Stage.marks(); };
C.eqUpright = on => { if (!ready()) return; const s = Q.s, [a, b] = s.sel === null ? [0, s.row.length] : [Math.min(s.sel, s.i), Math.max(s.sel, s.i)]; (function go(l) { for (const n of l) { if (n.k === 'c') { delete n.rp; if (on) n.q = M.UPRIGHT; else delete n.q; } n.a?.forEach(go); } })(s.row.slice(a, b)); save(null); };

const x = c('x'), READY = [['Area of circle', 'A=πr^2'], ['Quadratic formula', 'x=(-b±\\sqrt(b^2-4ac))/(2a)'], ['Pythagorean theorem', 'a^2+b^2=c^2'], ['Binomial theorem', '(x+a)^n=\\sum_(k=0)^n \\binom{n}{k}x^k a^(n-k)'], ['Expansion of a sum', '(1+x)^n=1+(nx)/(1!)+(n(n-1)x^2)/(2!)+⋯'], ['Fourier series', 'f(x)=a_0+\\sum_(n=1)^∞ (a_n cos((nπx)/L)+b_n sin((nπx)/L))'], ['Taylor expansion', 'e^x=1+x/(1!)+x^2/(2!)+x^3/(3!)+⋯'], ['Trigonometric identity', 'sin α±sin β=2sin(1/2 (α±β))cos(1/2 (α∓β))']];
const pic = n => M.draw(M.write([n], true), true);
const group = l => () => h('div', { class: 'eq-fly' }, l.flatMap(([t, items]) => [h('h6', {}, t), h('div', { class: 'k-tiles', style: { '--cols': 4 } }, items.map(([label, n]) => h('button', { class: 'k-tile', 'data-tip': label, 'aria-label': label, onmousedown: e => e.preventDefault(), onclick: () => { Kit.closePops(); App.run('eqAdd', n); } }, pic(n))))]));
const big3 = (chrs, name) => chrs.flatMap(k => [[name(k), nary(k)], [name(k) + ' with limits', nary(k, [], [], [], 'undOvr')], [name(k) + ' with limits beside it', nary(k, [], [], [], 'subSup')], [name(k) + ' with a lower limit', nary(k, [], null, [], 'undOvr')]]), NAMED = { '∑': 'Sum', '∏': 'Product', '∐': 'Coproduct', '⋃': 'Union', '⋂': 'Intersection', '∫': 'Integral', '∬': 'Double integral', '∭': 'Triple integral', '∮': 'Contour integral' };
const PARTS = [
  ['eqFrac', 'Fraction', [['Fractions', [['Stacked fraction', frac()], ['Skewed fraction', frac([], [], 'skw')], ['Linear fraction', frac([], [], 'lin')], ['Small binomial', fence('(', ')', [frac([], [], 'noBar')])]]], ['Common fractions', [['Derivative', frac(c('dy'), c('dx'))], ['Partial derivative', frac(c('∂y'), c('∂x'))], ['Delta quotient', frac(c('Δy'), c('Δx'))], ['Pi over 2', frac(c('π'), c('2'))]]]]],
  ['eqScript', 'Script', [['Subscripts and superscripts', [['Superscript', N('sSup', [[], []])], ['Subscript', N('sSub', [[], []])], ['Subscript and superscript', N('sSubSup', [[], [], []])], ['Scripts on the left', N('sPre', [[], [], []])]]], ['Common scripts', [['x squared', N('sSup', [x, c('2')])], ['x with index i', N('sSub', [x, c('i')])], ['e to a power', N('sSup', [c('e'), c('−iωt')])], ['x sub i squared', N('sSubSup', [x, c('i'), c('2')])]]]]],
  ['eqRoot', 'Radical', [['Radicals', [['Square root', root()], ['Root with degree', root([], [])], ['Square root with 2', root([], c('2'))], ['Cubic root', root([], c('3'))]]]]],
  ['eqInt', 'Integral', [['Integrals', big3(['∫', '∬', '∭', '∮'], k => NAMED[k])]]],
  ['eqLarge', 'Large operator', [['Sums, products and sets', big3(['∑', '∏', '∐', '⋃', '⋂'], k => NAMED[k])]]],
  ['eqFence', 'Bracket', [['Brackets', [['Round brackets', fence('(', ')')], ['Square brackets', fence('[', ']')], ['Curly brackets', fence('{', '}')], ['Angle brackets', fence('⟨', '⟩')], ['Absolute value', fence('|', '|')], ['Norm', fence('‖', '‖')], ['Floor', fence('⌊', '⌋')], ['Ceiling', fence('⌈', '⌉')], ['Two parts', fence('(', ')', [], [])], ['Cases', fence('{', '', [N('eqArr', [[], []])])], ['Cases, three', fence('{', '', [N('eqArr', [[], [], []])])], ['Binomial', fence('(', ')', [frac([], [], 'noBar')])]]]]],
  ['eqFunc', 'Function', [['Trigonometry', ['sin', 'cos', 'tan', 'cot', 'sec', 'csc', 'sinh', 'cosh', 'tanh'].map(f => [f, func(f)])], ['Inverse', ['sin', 'cos', 'tan'].map(f => ['Inverse ' + f, func([N('sSup', [up(f), up('−1')])])])], ['Limits and logarithms', [['Limit', lim('lim')], ['Maximum', lim('max')], ['Minimum', lim('min')], ['Logarithm', func('log')], ['Logarithm with base', func([N('sSub', [up('log'), []])])], ['Natural logarithm', func('ln')]]]]],
  ['eqAccent', 'Accent', [['Accents', [['Dot', acc(MARK.dot)], ['Two dots', acc(MARK.ddot)], ['Hat', acc(MARK.hat)], ['Check', acc(MARK.check)], ['Acute', acc(MARK.acute)], ['Grave', acc(MARK.grave)], ['Breve', acc(MARK.breve)], ['Tilde', acc(MARK.tilde)], ['Vector', acc(MARK.vec)], ['Overbar', bar('top')], ['Underbar', bar('bot')], ['Brace above', over('⏞', 'top')], ['Brace below', over('⏟', 'bot')], ['Boxed formula', N('borderBox', [[]])]]]]],
  ['eqMatrix', 'Matrix', [['Empty matrices', [[1, 2], [2, 1], [1, 3], [3, 1], [2, 2], [2, 3], [3, 2], [3, 3]].map(([r, k]) => [`${r} × ${k} matrix`, grid(r, k)])], ['With brackets', [['Round brackets', fence('(', ')', [grid(2, 2)])], ['Square brackets', fence('[', ']', [grid(2, 2)])], ['Determinant', fence('|', '|', [grid(2, 2)])], ['Norm', fence('‖', '‖', [grid(2, 2)])]]], ['Identity', [['2 × 2 identity', grid(2, 2, [...'1001'].map(t => c(t)))], ['3 × 3 identity', grid(3, 3, [...'100010001'].map(t => c(t)))]]]]],
];
const SIGNS = [['Basic', '±∞=≠∼×÷!∝<≪>≫≤≥∓≅≈≡∀∁∂√∪∩∅%°∆∇∃∄∈∋←↑→↓↔∴+−¬αβγδεθϑμπρστφω∗∙⋮⋯⋰⋱ℵ'], ['Greek', 'αβγδϵεζηθϑικλμνξπϖρϱσςτυϕφχψωΓΔΘΛΞΠΣΥΦΨΩ'], ['Relations and sets', '⊂⊃⊆⊇⊄∉∖⊥∥∠≺≻⊢⊨∧∨⊕⊗∘⋅⋆'], ['Arrows', '←→↑↓↔↕⇐⇒⇑⇓⇔↦⟵⟶⟷↪⇀⇌'], ['Letters', 'ℏℓℜℑℂℕℙℚℝℤ𝔽𝔼']];
const signs = () => h('div', { class: 'eq-signs' }, SIGNS.flatMap(([t, s]) => [h('h6', {}, t), h('div', { class: 'symbols' }, [...s].map(t => h('button', { class: 'k-cmd', 'aria-label': t, onmousedown: e => e.preventDefault(), onclick: () => App.run('eqSymbol', t) }, t)))]));
const ready_ = () => h('div', { class: 'eq-ready' }, READY.map(([label, t]) => h('button', { class: 'k-tile', onmousedown: e => e.preventDefault(), onclick: () => { Kit.closePops(); App.run('equation', t); } }, h('small', {}, label), M.draw(M.write(from(t), true), true))));
Object.assign(M, { from, PARTS, READY, ready: ready_, has, tab: ({ big, small, toggle, run }) => ({ id: 'equation', label: 'Equation', context: true, groups: [
  { label: 'Tools', items: [big('equation', 'Equation', 'maths', { flyout: ready_ }), { rows: [[toggle('eqUpright', 'Normal text', null, v => App.run('eqUpright', v))], [small('eqPlaceMenu', 'Placing', 'alignCenter', { menu: () => [['centerGroup', 'Centred'], ['left', 'Left'], ['right', 'Right']].map(([v, label]) => ({ label, run: run('eqPlace', v) })).concat('-', { label: 'In the line of text', run: run('eqPlace', 'inline') }) })]] }] },
  { label: 'Symbols', items: [big('eqSigns', 'Symbols', 'symbol', { flyout: signs }), { rows: [[...'±∞≠×'].map(t => sign(t, run)), [...'≤≥≈π'].map(t => sign(t, run))] }] },
  { label: 'Structures', items: PARTS.map(([id, label, l]) => big(id, label, id, { flyout: group(l) })) }] }), state: () => { const s = Q?.s, l = s ? s.sel === null ? [s.row[s.i - 1] || s.row[0]] : s.row.slice(Math.min(s.sel, s.i), Math.max(s.sel, s.i)) : []; return { eqUpright: { on: l[0]?.q === M.UPRIGHT, disabled: !Q } }; } });
const sign = (t, run) => ({ id: 'eq' + t, label: t, size: 'small', run: run('eqSymbol', t) });
Kit.addIcons({ maths: 'M12.500 4.200V2.800H3.500L8 8l-4.500 5.200h9v-1.400', eqFrac: 'M3 8h10M6.500 2.500h3v3h-3zM6.500 10.500h3v3h-3z', eqScript: 'M3 6.500h6v6H3zM11 2.500h3v3h-3z', eqRoot: 'M2 8.500l1.500-.7L6 13l2.500-10H14M10 7h3v4h-3z', eqInt: 'M10.500 3c-1.500-1.200-2.700-.3-2.900 1.500L6.900 11.500c-.2 1.800-1.400 2.700-2.900 1.500', eqLarge: 'M12.500 4.200V2.800H3.500L8 8l-4.500 5.200h9v-1.400', eqFence: 'M4.500 2C2 5.500 2 10.500 4.500 14M11.500 2c2.500 3.500 2.500 8.500 0 12M6.500 6.500h3v3h-3z', eqFunc: 'M2 8c2-7 4-7 6 0s4 7 6 0', eqAccent: 'M4.500 7h7v6h-7zM5 4.500l3-2.500 3 2.500', eqMatrix: 'M4 2H2v12h2M12 2h2v12h-2M5 4h2v2H5zM9 4h2v2H9zM5 10h2v2H5zM9 10h2v2H9z' });
document.addEventListener('keydown', e => { if (e.altKey && !e.ctrlKey && e.key === '=' && App.page() && !document.querySelector('.k-veil')) { e.preventDefault(); e.stopPropagation(); C.equation(); } }, true);
})();
