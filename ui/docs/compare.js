// Compare: two documents become a new one that shows as tracked changes what turns the first into the second.
'use strict';
const Compare = (() => {
  /** The shortest way from list a to list b, as [i, j] pairs in order: both for the same key, one of them -1 for the rest. */
  function align(a, b) {
    const out = [];
    const go = (i0, i1, j0, j1) => {
      while (i0 < i1 && j0 < j1 && a[i0] === b[j0]) out.push([i0++, j0++]);
      const tail = []; while (i0 < i1 && j0 < j1 && a[i1 - 1] === b[j1 - 1]) tail.unshift([--i1, --j1]);
      const n = i1 - i0, m = j1 - j0;
      if (n && m && n * m <= 4e6) {
        const w = m + 1, t = new Uint32Array((n + 1) * w); for (let i = n - 1; i >= 0; i--) for (let j = m - 1; j >= 0; j--) t[i * w + j] = a[i0 + i] === b[j0 + j] ? t[(i + 1) * w + j + 1] + 1 : Math.max(t[(i + 1) * w + j], t[i * w + j + 1]);
        let i = 0, j = 0; while (i < n || j < m) if (i < n && j < m && a[i0 + i] === b[j0 + j]) out.push([i0 + i++, j0 + j++]); else if (i < n && (j === m || t[(i + 1) * w + j] >= t[i * w + j + 1])) out.push([i0 + i++, -1]); else out.push([-1, j0 + j++]);
      } else if (n && m) {
        // Too much for the table: what occurs once on both sides, in the same order, holds the rest in place.
        const count = (l, x, y) => { const c = new Map(); for (let k = x; k < y; k++) c.set(l[k], c.has(l[k]) ? -1 : k); return c; }, ca = count(a, i0, i1), cb = count(b, j0, j1), l = [...ca].filter(([k, i]) => i >= 0 && cb.get(k) >= 0).map(([k, i]) => [i, cb.get(k)]);
        const ends = [], back = l.map(() => -1); l.forEach(([, j], k) => { let x = 0, y = ends.length; while (x < y) { const z = (x + y) >> 1; if (l[ends[z]][1] < j) x = z + 1; else y = z; } if (x) back[k] = ends[x - 1]; ends[x] = k; });
        const keep = []; for (let k = ends.at(-1) ?? -1; k >= 0; k = back[k]) keep.unshift(l[k]);
        if (keep.length) { let i = i0, j = j0; for (const [x, y] of keep) { go(i, x, j, y); out.push([x, y]); i = x + 1; j = y + 1; } go(i, i1, j, j1); }
        else { for (let i = i0; i < i1; i++) out.push([i, -1]); for (let j = j0; j < j1; j++) out.push([-1, j]); }
      } else { for (let i = i0; i < i1; i++) out.push([i, -1]); for (let j = j0; j < j1; j++) out.push([-1, j]); }
      out.push(...tail);
    };
    go(0, a.length, 0, b.length); return out;
  }
  const hidden = i => i.k === 'x' && !i.v;
  const WORD = /[\p{L}\p{N}\p{M}_]+(?:['’\u2011\u00ad][\p{L}\p{N}\p{M}_]+)*|[^\S\n]+|[^]/gu;

  /** a and b are {doc, pics}. Returns the document with the changes marked for `who`. */
  function run(a, b, who) {
    const A = settled(a.doc, true, null), B = settled(b.doc, true, null); let R = { ...B, hf: { ...B.hf }, fn: { ...B.fn }, en: { ...B.en }, box: { ...B.box }, settings: { ...B.settings, track: false } };
    const nums = {}, styles = {};
    const key = (i, side) => i.k === 'img' ? 'img ' + (side.pics[i.src] || i.src) : i.k === 'fld' ? 'fld ' + i.instr : i.k === 'note' ? 'note ' + i.v : i.k === 'shp' ? 'shp ' + i.geo : i.k === 'br' ? 'br ' + i.v : i.k === 'chart' ? 'chart ' + JSON.stringify([i.chart.kind, i.chart.group, i.chart.title, i.chart.cats, i.chart.series.map(s => [s.name, s.vals])]) : i.k + ' ' + (i.text || (i.xml || '').replace(/ (w:rsid\w*|w14:\w+|r:\w+|id)="[^"]*"/g, ''));
    const cache = new WeakMap();
    /** Words, spaces, signs and objects: [{k, c: items}]. Marks nobody sees go with what follows and are not compared. */
    function tokens(p, side) {
      let t = cache.get(p); if (t) return t; t = []; let o = 0, held = []; const seen = p.c.filter(i => !hidden(i)), cuts = []; { let n = 0; for (const i of p.c) if (hidden(i)) cuts.push([n, i]); else n += len(i); }
      const text = seen.map(i => i.s !== undefined ? i.s : '\ufffc').join('');
      const add = (x, y) => { while (cuts.length && cuts[0][0] <= x) held.push(cuts.shift()[1]); const mid = cuts.length && cuts[0][0] < y ? cuts[0][0] : 0; if (mid) { add(x, mid); return add(mid, y); } const c = slice(seen, x, y); t.push({ k: c[0].s === undefined ? '\ufffc' + key(c[0], side) : text.slice(x, y), c, held }); held = []; };
      for (const m of text.matchAll(WORD)) { add(o, o + m[0].length); o += m[0].length; }
      t.rest = held.concat(cuts.map(c => c[1])); cache.set(p, t); return t;
    }
    const blockKey = (x, side) => x.t === 'p' ? 'p' + tokens(x, side).map(t => t.k).join('') : x.t === 't' ? 't' + x.rows.map(r => rowKey(r, side)).join('\u0002') : 'x' + (x.text || x.xml || '');
    const rowKey = (r, side) => r.cells.map(c => c.c.map(q => blockKey(q, side)).join('\u0003')).join('\u0001');
    const bags = new WeakMap(); const bag = (x, side) => { let m = bags.get(x); if (m) return m; m = new Map(); const add = q => { if (q.t === 'p') for (const t of tokens(q, side)) { if (/[\p{L}\p{N}\ufffc]/u.test(t.k)) { const k = t.k.toLowerCase(); m.set(k, (m.get(k) || 0) + 1); } } else if (q.t === 't') q.rows.forEach(add); else if (q.cells) q.cells.forEach(c => c.c.forEach(add)); }; add(x); bags.set(x, m); return m; };
    /** How many words two (or three) pieces share, or 0 when they have too little in common. */
    function alike(xs, ys, least = .4) {
      const sum = (l, side) => { const m = new Map(); for (const x of l) for (const [k, n] of bag(x, side)) m.set(k, (m.get(k) || 0) + n); return m; }, p = sum(xs, a), q = sum(ys, b); let n = 0, all = 0;
      for (const [k, v] of p) { all += v; n += Math.min(v, q.get(k) || 0); } for (const v of q.values()) all += v;
      return all ? 2 * n / all >= least ? n : 0 : .1;
    }

    // What comes over from the first document leaves behind what only that file understood.
    const styleFor = id => { if (!id) return id; if (id in styles) return styles[id]; const s = A.styles.find(s => s.id === id); let to = R.styles.find(q => q.id === id || s && q.type === s.type && q.name.toLowerCase() === s.name.toLowerCase())?.id; if (!to && s) { to = id; styles[id] = id; const { num, lvl, ...pp } = s.pp; void num; void lvl; const { def, ...r } = s; void def; R = { ...R, styles: [...R.styles, { ...r, pp, based: styleFor(s.based), next: undefined, link: undefined, custom: true }] }; } return styles[id] = to; };
    const numFor = n => { if (!n) return n; if (n in nums) return nums[n]; const l = A.nums[n]?.levels; if (!l) return nums[n] = undefined; if (JSON.stringify(R.nums[n]?.levels) === JSON.stringify(l)) return nums[n] = n; const [d, id] = addList(R, l); R = d; return nums[n] = id; };
    const free = kind => String(Math.max(0, ...Object.keys(R[kind]).map(k => +k || 0)) + 1);
    const old = c => c.filter(i => !hidden(i)).map(i => {
      const { raw, cm, w, ...f } = i.f; void raw; void cm; void w; if (f.style) f.style = styleFor(f.style); const q = { ...i, f: fmt(f) }; if (i.s !== undefined) return q;
      if (i.k === 'x') return i.part || /\br:\w+=/.test(i.xml) ? T(i.text || 'Object', q.f) : q;
      delete q.raw; delete q.part;
      if (i.k === 'img') q.src = 'other:' + i.src;
      if (i.k === 'chart') { const { part, ...ch } = i.chart; void part; q.chart = { ...ch, series: ch.series.map(({ o, ...s }) => { void o; return s; }) }; }
      if (i.k === 'note') { q.id = free(i.v); R[i.v][q.id] = (A[i.v][i.id] || [P()]).map(carry); }
      if (i.k === 'shp') { q.box = 'c' + uid(); R.box[q.box] = (A.box[i.box] || [P()]).map(carry); }
      return q;
    });
    const carry = x => x.t === 'p' ? P(old(x.c), oldPara(x)) : x.t === 't' ? { t: 't', id: uid(), tp: { ...x.tp, style: styleFor(x.tp.style) }, grid: x.grid, rows: x.rows.map(r => ({ rp: { ...r.rp }, cells: r.cells.map(c => ({ cp: c.cp, c: c.c.map(carry) })) })) } : P(x.text ? [T(x.text)] : []);
    const oldPara = x => { const pp = { ...x.pp }; if (pp.style) pp.style = styleFor(pp.style); if (pp.num) pp.num = numFor(pp.num); return strip(pp); };
    const mark = (c, k) => c.map(i => ({ ...i, f: fmt({ ...i.f, [k]: who }) }));
    /** A block that is wholly new ('ins') or gone ('del'). */
    const whole = (x, k) => x.t === 'p' ? { ...x, c: mark(x.c, k), pp: { ...x.pp, [k === 'ins' ? 'mi' : 'md']: who } } : x.t === 't' ? { ...x, rows: x.rows.map(r => wholeRow(r, k)) } : x;
    const wholeRow = (r, k) => ({ ...r, rp: { ...r.rp, [k]: who }, cells: r.cells.map(c => ({ ...c, c: c.c.map(x => x.t === 'p' ? { ...x, c: mark(x.c, k) } : whole(x, k)) })) });
    const gone = x => whole(carry(x), 'del'), added = x => whole(x, 'ins');

    /** An object that is in both documents may still hold other words. */
    function inner(x, y) {
      if (x.k === 'note' && A[x.v][x.id] && B[y.v][y.id]) R[y.v][y.id] = blocks(A[x.v][x.id], B[y.v][y.id]);
      if (x.k === 'shp' && A.box[x.box] && B.box[y.box]) R.box[y.box] = blocks(A.box[x.box], B.box[y.box]);
    }
    /** Paragraphs that belong together, word by word. A paragraph that was split or joined has more than one on a side. */
    function words(xs, ys, replace) {
      const stream = (l, side) => l.flatMap((p, n) => [...tokens(p, side), ...(n < l.length - 1 ? [{ k: '\u2029', p }] : [])]), s = stream(xs, a), t = stream(ys, b);
      let ops = replace ? [...s.map((_, i) => [i, -1]), ...t.map((_, j) => [-1, j])] : align(s.map(x => x.k), t.map(x => x.k));
      // A space or a sign left standing between changed words changes with them.
      for (let i = 0; i < ops.length;) { if (ops[i][0] < 0 || ops[i][1] < 0) { i++; continue; } let j = i; while (j < ops.length && ops[j][0] >= 0 && ops[j][1] >= 0) j++; if (i && j < ops.length && ops.slice(i, j).every(([x]) => /^[^\p{L}\p{N}\ufffc\u2029]$/u.test(s[x].k)) && j - i < 3) ops.splice(i, j - i, ...ops.slice(i, j).flatMap(([x, y]) => [[x, -1], [-1, y]])); i = j; }
      const out = []; let c = [], dels = [], inss = [], n = 0;
      const flush = () => { for (const [l, k] of [[dels, 'del'], [inss, 'ins']]) for (const q of l) { if (q.p) { out.push(k === 'del' ? P(c, { ...oldPara(q.p), md: who }) : { ...q.p, c, pp: { ...q.p.pp, mi: who } }); c = []; if (k === 'ins') n++; } else c.push(...(k === 'del' ? mark(old(q.c), k) : [...(q.held || []), ...mark(q.c, k)])); } dels = []; inss = []; };
      for (const [i, j] of ops) { if (j < 0) dels.push(s[i]); else if (i < 0) inss.push(t[j]); else { flush(); if (t[j].p) { out.push({ ...t[j].p, c }); c = []; n++; } else { c.push(...t[j].held, ...t[j].c); if (t[j].c[0].s === undefined) inner(s[i].c[0], t[j].c[0]); } } }
      flush(); const last = ys[ys.length - 1]; void n; out.push({ ...last, c: [...c, ...tokens(last, b).rest] });
      return out.map(p => ({ ...p, c: tidy(p.c) }));
    }
    function table(x, y) {
      const merged = q => q.rows.some(r => r.cells.some(c => c.cp.vm)), shape = q => q.rows.map(r => r.cells.map(c => (c.cp.span || 1) + (c.cp.vm || '')).join()).join(';'), cells = (r, q) => ({ ...q, cells: q.cells.map((c, i) => ({ ...c, c: blocks(r.cells[i].c, c.c) })) });
      if (shape(x) === shape(y) && (merged(y) || x.rows.every((r, i) => rowKey(r, a) === rowKey(y.rows[i], b) || alike([r], [y.rows[i]], .2)))) return [{ ...y, rows: y.rows.map((r, i) => cells(x.rows[i], r)) }];
      if (merged(x) || merged(y) || x.grid.length !== y.grid.length) return [gone(x), added(y)];
      const old_ = carry(x), rows = pairs(x.rows, y.rows, r => rowKey(r, a), r => rowKey(r, b), (r, q) => r[0].cells.length === q[0].cells.length ? alike(r, q, .3) : 0, 1);
      return [{ ...y, rows: rows.map(([p, q]) => !q.length ? wholeRow(old_.rows[p[0]], 'del') : !p.length ? wholeRow(y.rows[q[0]], 'ins') : cells(x.rows[p[0]], y.rows[q[0]])) }];
    }
    /** Which pieces of two lists belong together: [[indexes in xs], [indexes in ys]] in order. */
    function pairs(xs, ys, kx, ky, near, most) {
      const out = []; let p = [], q = [];
      const gap = () => {
        const n = p.length, m = q.length; if (!n || !m || n * m > 40000) out.push(...p.map(i => [[i], []]), ...q.map(j => [[], [j]]));
        else {
          const t = Array.from({ length: n + 1 }, () => new Float64Array(m + 1)), how = Array.from({ length: n + 1 }, () => new Uint8Array(m + 1)), WAYS = [[1, 0], [0, 1], [1, 1], [1, 2], [2, 1]].slice(0, most > 1 ? 5 : 3);
          for (let i = n; i >= 0; i--) for (let j = m; j >= 0; j--) { let best = -1; WAYS.forEach(([x, y], w) => { if (i + x > n || j + y > m || x + y === 0) return; let s = 0; if (w > 1) { s = near(p.slice(i, i + x).map(k => xs[k]), q.slice(j, j + y).map(k => ys[k])); if (!s) return; if (w > 2) s -= .5; } s += t[i + x][j + y]; if (s > best) { best = s; how[i][j] = w; } }); t[i][j] = Math.max(best, 0); }
          let i = 0, j = 0; while (i < n || j < m) { const [x, y] = WAYS[how[i][j]]; out.push([p.slice(i, i + x), q.slice(j, j + y)]); i += x; j += y; }
        }
        p = []; q = [];
      };
      for (const [i, j] of align(xs.map(kx), ys.map(ky))) if (j < 0) p.push(i); else if (i < 0) q.push(j); else { gap(); out.push([[i], [j]]); }
      gap(); return out;
    }
    function blocks(xs, ys) {
      const near = (p, q) => p.every(x => x.t === 'p') && q.every(x => x.t === 'p') ? alike(p, q) : p.length === 1 && q.length === 1 && p[0].t === 't' && q[0].t === 't' ? 1 + (alike(p, q, .2) || (p[0].grid.length === q[0].grid.length ? .1 : -1)) : 0;
      const l = pairs(xs, ys, x => blockKey(x, a), x => blockKey(x, b), near, 2);
      // The last paragraph cannot go or come as a whole, so an old and a new one at the end share it.
      let force = null; { let i = l.length, lone = [[], []]; while (i && !(l[i - 1][0].length && l[i - 1][1].length)) { i--; const s = l[i][0].length ? 0 : 1; lone[s].unshift(l[i][s][0]); } const x = lone[0].at(-1), y = lone[1].at(-1); if (lone[0].length && lone[1].length && xs[x].t === 'p' && ys[y].t === 'p') { l.splice(i, l.length, ...lone[0].slice(0, -1).map(k => [[k], []]), ...lone[1].slice(0, -1).map(k => [[], [k]]), force = [[x], [y]]); } }
      const out = []; let dels = [], inss = []; const flush = () => { out.push(...dels, ...inss); dels = []; inss = []; };
      for (const e of l) { const p = e[0].map(i => xs[i]), q = e[1].map(j => ys[j]); if (!q.length) dels.push(gone(p[0])); else if (!p.length) inss.push(added(q[0])); else { flush(); if (q[0].t === 'p') out.push(...words(p, q, e === force)); else if (q[0].t === 't') out.push(...table(p[0], q[0])); else out.push(q[0]); } }
      flush();
      // A whole paragraph at the end came with the break before it.
      const z = out.length - 1, e = out[z], k = e?.t === 'p' && ['mi', 'md'].find(k => e.pp[k]); if (k && z && out[z - 1].t === 'p') { const { [k]: m, ...pp } = e.pp; out[z] = { ...e, pp }; for (let i = z - 1; i >= 0 && out[i].t === 'p'; i--) if (!out[i].pp.mi && !out[i].pp.md) { out[i] = { ...out[i], pp: { ...out[i].pp, [k]: m } }; break; } else if (out[i].pp[k]) continue; else break; }
      return out;
    }

    const body = blocks(A.body, B.body), sa = sections(A), sb = sections(B), done = new Set();
    for (const kind of ['hdr', 'ftr']) sb.forEach((s, n) => { for (const t of ['default', 'first', 'even']) { const p = sa[Math.min(n, sa.length - 1)][kind][t], q = s[kind][t]; if (!q || done.has(q) || !A.hf[p] || !B.hf[q]) continue; done.add(q); R.hf[q] = blocks(A.hf[p], B.hf[q]); } });
    return { ...R, body };
  }
  return { run, align };
})();

/** How many changes a reader would count: neighbours of one kind are one, over paragraph ends too. */
function changeCount(d = D) {
  const n = { ins: 0, del: 0 }; let last = null; const x = index(d);
  for (const c of changes(d)) { const p = x.at.get(c.id), same = last && last.kind === c.kind && (last.id === c.id ? last.b === c.a : last.mark && c.a === 0 && x.at.get(last.id).n + 1 === p.n); if (!same) n[c.kind]++; last = c; }
  return n;
}
const countWords = n => { const one = (k, w) => `${k} ${w}${k === 1 ? '' : 's'}`; return `${one(n.ins + n.del, 'change')}: ${one(n.ins, 'insertion')} and ${one(n.del, 'deletion')}`; };

/** The two documents by path; null stands for the one that is open. */
async function compareFiles(first, second, author = settings.author) {
  closeHfQuiet(); const get = async path => { const o = await invoke('other_file', { path }); return { ...o, doc: o.doc ? adoptDoc(o.doc) : D }; }, a = await get(first), b = await get(second), r = Compare.run(a, b, { a: author || 'Author', d: me().d }), n = changeCount(r);
  if (!n.ins && !n.del) { await dialog({ title: 'No differences', body: `The words in ${a.name} and ${b.name} are the same. Differences in formatting alone are not compared.` }); return n; }
  const { wraps, ...rest } = r; await invoke('open_made', { doc: { ...rest, wraps, props: { ...r.props, modified: me().d } }, name: `Comparison of ${b.name.replace(/\.\w+$/, '')}.docx`, base: second, other: first });
  toast(`${countWords(n)}. The comparison opens in a new window`); return n;
}
async function compareDialog() {
  const files = [], spot = (label, value) => {
    const s = h('select', { class: 'k-field', 'aria-label': label }), fill = v => { s.replaceChildren(h('option', { value: '' }, `${docName} (open now)`), ...files.map((f, i) => h('option', { value: String(i + 1) }, f.replace(/^.*[\\/]/, ''))), h('option', { value: 'pick' }, 'Choose a file…'), ...(v === 'none' ? [h('option', { value: 'none' }, 'No file chosen')] : [])); s.value = s.was = v; }; s.fill = fill; fill(value);
    s.onchange = async () => { if (s.value !== 'pick') { s.fill(s.value); return; } const v = s.was; s.value = v; const f = await invoke('pick_file', { label: 'Word documents', kinds: ['docx', 'docm', 'dotx', 'dotm'] }).catch(fail); if (!f) return; let i = files.indexOf(f); if (i < 0) i = files.push(f) - 1; both.forEach(x => x.fill(x === s ? String(i + 1) : x.was)); }; return s;
  };
  const first = spot('Original document', ''), second = spot('Revised document', 'none'), both = [first, second], who = h('input', { class: 'k-field', value: settings.author }), row = (t, e) => h('label', { class: 'k-label' }, h('span', {}, t), e), note = h('small', { role: 'alert' });
  const check = () => { note.textContent = both.some(s => s.value === 'none') ? 'Choose both documents' : first.value === second.value ? 'Choose two different documents' : ''; return !note.textContent; };
  const v = await dialog({ title: 'Compare documents', body: h('div', { style: { display: 'grid', gap: '12px' } }, row('Original document', first), row('Revised document', second), h('div', {}, h('button', { type: 'button', class: 'k-btn', onclick: () => { const x = first.was, y = second.was; first.fill(y); second.fill(x); } }, 'Swap')), row('Mark changes as made by', who), h('p', {}, 'The result is a new document. Both documents stay as they are.'), note), buttons: [{ label: 'Compare', primary: true, check, value: () => both.map(s => s.value ? files[s.value - 1] : null) }, { label: 'Cancel' }] });
  if (v) return compareFiles(v[0], v[1], who.value.trim());
}
