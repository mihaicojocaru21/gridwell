// Text and tables between Slidewell and other programs, as HTML.
(() => {
const BLOCK = /^(P|DIV|H[1-6]|LI|UL|OL|BLOCKQUOTE|PRE|SECTION|ARTICLE|MAIN|HEADER|FOOTER|TABLE|TR|TD|TH|TBODY|THEAD|DL|DT|DD|FIGURE|ADDRESS|CENTER)$/;
const probe = document.createElement('canvas').getContext('2d');
/** A CSS colour as #rrggbb, or null when there is none to speak of. */
function hex(s) { if (!s || /transparent|inherit|initial|currentcolor|windowtext|auto/i.test(s)) return null; probe.fillStyle = '#010203'; probe.fillStyle = s; const v = probe.fillStyle; if (v === '#010203') return null; if (v[0] === '#') return v; const m = v.match(/[\d.]+/g); return m && +m[3] > .05 ? '#' + m.slice(0, 3).map(n => (+n).toString(16).padStart(2, '0')).join('') : null; }
const solid = c => ({ t: 'solid', c: { c } });

/** Reads pasted HTML: {paras, table}. `table` is set when a table is all there is. Sizes and fonts follow the slide. */
function fromHtml(html) {
  const doc = Kit.parseHtml(html);
  doc.querySelectorAll('script, style, noscript, iframe, object, template, title, meta, link, svg, button, select, textarea').forEach(e => e.remove());
  const tables = [...doc.body.querySelectorAll('table')], t = tables[0], cells = t ? [...t.rows].reduce((n, r) => n + r.cells.length, 0) : 0;
  const rest = t ? doc.body.textContent.replace(/\s/g, '').length - t.textContent.replace(/\s/g, '').length : 1;
  return { paras: paras(doc.body), table: t && cells > 1 && rest === 0 && !t.querySelector('table') ? table(t) : null };
}
function paras(root) {
  const out = []; let cur = null; const end = () => { cur = null; }, here = pp => { if (!cur) out.push(cur = { p: { ...pp }, runs: [] }); return cur; };
  const look = (e, p) => {
    const n = { ...p }, s = e.style, t = e.tagName;
    if (/^(B|STRONG|TH|H[1-6])$/.test(t)) n.b = true; if (/^(I|EM|CITE)$/.test(t)) n.i = true; if (/^(U|INS)$/.test(t)) n.u = 'sng'; if (/^(S|STRIKE|DEL)$/.test(t)) n.s = 'sngStrike'; if (t === 'SUP') n.base = 30000; if (t === 'SUB') n.base = -25000;
    if (s.fontWeight) { if (/bold/.test(s.fontWeight) || +s.fontWeight >= 600) n.b = true; else delete n.b; } if (s.fontStyle) { if (/italic|oblique/.test(s.fontStyle)) n.i = true; else delete n.i; }
    const d = s.textDecorationLine || s.textDecoration; if (/underline/.test(d) && t !== 'A') n.u = 'sng'; if (/line-through/.test(d)) n.s = 'sngStrike';
    const c = hex(s.color || e.getAttribute('color')); if (c) { const [r, g, b] = [1, 3, 5].map(i => parseInt(c.slice(i, i + 2), 16)); // Greys are left to the slide's own text colour.
      if (Math.max(r, g, b) - Math.min(r, g, b) > 24) n.fill = solid(c); else delete n.fill; }
    if (t === 'A' && /^(https?:|mailto:)/i.test(e.getAttribute('href') || '')) { n.link = { kind: 'url', to: e.getAttribute('href') }; delete n.fill; delete n.u; }
    return n;
  };
  (function walk(node, p, pp, pre) {
    for (const n of node.childNodes) {
      if (n.nodeType === 3) { let s = pre ? n.data.replace(/\r?\n/g, '\v') : n.data.replace(/[ \t\r\n]+/g, ' '); if (!pre && (!cur?.runs.length || /[ \v]$/.test(cur.runs.at(-1).t))) s = s.replace(/^ /, ''); if (s) here(pp).runs.push({ t: s.replace(/\u00a0/g, ' '), p }); continue; }
      if (n.nodeType !== 1 || n.style.display === 'none' || /mso-list:\s*ignore/i.test(n.dataset.css || '')) continue;
      const t = n.tagName, q = look(n, p); if (t === 'BR') { here(pp).runs.push({ t: '\v', p }); continue; } if (t === 'IMG') { if (n.alt) here(pp).runs.push({ t: n.alt, p }); continue; }
      if (!BLOCK.test(t)) { walk(n, q, pp, pre || t === 'PRE'); continue; }
      let r = { ...pp }; const a = n.style.textAlign || n.getAttribute('align'); if (/center/.test(a)) r.al = 'ctr'; else if (/right/.test(a)) r.al = 'r'; else if (/justify/.test(a)) r.al = 'just';
      if (t === 'UL' || t === 'OL') { const lvl = r.bu ? (r.lvl || 0) + 1 : 0; r = { ...r, lvl, ml: 342900 * (lvl + 1), ind: -342900, bu: t === 'UL' ? { t: 'char', ch: '•', font: 'Arial' } : { t: 'auto', num: 'arabicPeriod' } }; }
      const m = /mso-list:\s*l\d+\s+level(\d+)/i.exec(n.dataset.css || ''); if (m) { const sign = n.textContent.trim(); r = { ...r, lvl: m[1] - 1, ml: 342900 * +m[1], ind: -342900, bu: /^[\w(]+[.)]/.test(sign) ? { t: 'auto', num: 'arabicPeriod' } : { t: 'char', ch: '•', font: 'Arial' } }; }
      end(); walk(n, q, r, pre || t === 'PRE'); end(); if (t === 'P' && !n.textContent.trim() && out.length) out.push({ p: {}, runs: [] });
    }
  })(root, {}, {}, false);
  for (const p of out) { const l = p.runs.at(-1); if (l) l.t = l.t.replace(/[ \v]$/, ''); p.runs = p.runs.filter(r => r.t); if (!Object.keys(p.p).length) delete p.p; }
  while (out.length > 1 && !out.at(-1).runs.length) out.pop(); while (out.length > 1 && !out[0].runs.length) out.shift(); return out.some(p => p.runs.length) ? out : [];
}
function table(t) {
  const rows = []; let wide = 0;
  [...t.rows].slice(0, 200).forEach((tr, r) => { const row = rows[r] ||= []; let c = 0;
    for (const td of tr.cells) { while (row[c]) c++; const cs = Math.min(td.colSpan, 40), rs = Math.min(td.rowSpan, t.rows.length - r), bg = hex(td.style.backgroundColor || td.style.background || td.getAttribute('bgcolor') || tr.style.backgroundColor), al = td.style.textAlign || td.getAttribute('align'), ps = paras(td);
      for (const p of ps) if (!p.p?.al && /center|right/.test(al)) p.p = { ...p.p, al: al === 'center' ? 'ctr' : 'r' };
      for (let i = 0; i < rs; i++) for (let j = 0; j < cs; j++) { const q = rows[r + i] ||= []; q[c + j] = i || j ? { text: { paras: [] }, ...(j ? { hm: true } : {}), ...(i ? { vm: true } : {}) } : { text: { paras: ps }, ...(cs > 1 ? { cs } : {}), ...(rs > 1 ? { rs } : {}), ...(bg && bg !== '#ffffff' ? { fill: solid(bg) } : {}) }; } c += cs; }
    wide = Math.max(wide, row.length); });
  for (const r of rows) for (let c = 0; c < wide; c++) r[c] ||= { text: { paras: [] } }; return wide > 40 ? null : rows;
}
/** Adds a pasted table. The look of its cells wins over the table style where it has one. */
function addTable(rows) {
  App.C.table([rows.length, rows[0].length]);
  App.edit(p => { const e = App.find(p, [...App.sel][0]).el, len = rows[0].map((_, c) => Math.min(40, Math.max(4, ...rows.map(r => r[c].cs ? 0 : TextEdit.plain(r[c].text.paras).length)))), sum = len.reduce((a, b) => a + b, 0), W = e.table.cols.reduce((a, b) => a + +b, 0);
    e.table.cols = len.map(n => Math.round(W * n / sum)); e.table.rows.forEach((r, i) => { r.cells = rows[i]; });
    // Long tables get smaller text, so that they fit on the slide.
    const sz = rows.length > 16 ? 900 : rows.length > 9 ? 1200 : 0; if (sz) for (const r of e.table.rows) { r.h = Math.round(App.deck.h * .66 / rows.length); for (const c of r.cells) TextEdit.formatAll(c.text, { sz }); }
    Render.fit(e, App.ctx(p)); });
}

const esc = s => s.replace(/[&<>"]/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]);
function toHtml(data, ctx) {
  const run = r => { const p = r.p || {}, c = p.fill?.t === 'solid' && Render.css(Render.color(p.fill.c, ctx)); let s = esc(r.t || '').replace(/\v/g, '<br>'); const st = [p.sz && `font-size:${p.sz / 100}pt`, p.font && !/^\+/.test(p.font) && `font-family:'${p.font.replace(/['";<>]/g, '')}'`, c && `color:${c}`].filter(Boolean).join(';'); if (st) s = `<span style="${st}">${s}</span>`; if (p.b) s = `<b>${s}</b>`; if (p.i) s = `<i>${s}</i>`; if (p.u && p.u !== 'none') s = `<u>${s}</u>`; if (p.s && p.s !== 'noStrike') s = `<s>${s}</s>`; if (p.link?.kind === 'url') s = `<a href="${esc(p.link.to)}">${s}</a>`; return s; };
  const text = ps => (ps || []).map(p => { const al = { ctr: 'center', r: 'right', just: 'justify' }[p.p?.al], s = (p.runs || []).map(run).join('') || '&nbsp;', a = al ? ` style="text-align:${al}"` : '', b = p.p?.bu?.t; return b === 'char' ? `<ul><li${a}>${s}</li></ul>` : b === 'auto' ? `<ol><li${a}>${s}</li></ol>` : `<p${a}>${s}</p>`; }).join('').replace(/<\/(ul|ol)><\1>/g, '');
  const grid = t => `<table style="border-collapse:collapse">${t.rows.map(r => `<tr>${r.cells.map(c => { if (c.hm || c.vm) return ''; const f = c.fill?.t === 'solid' && Render.css(Render.color(c.fill.c, ctx)); return `<td${c.cs ? ` colspan="${c.cs}"` : ''}${c.rs ? ` rowspan="${c.rs}"` : ''} style="border:1px solid #888888;padding:4px${f ? `;background:${f}` : ''}">${text(c.text?.paras?.length ? c.text.paras : [{ runs: [] }])}</td>`; }).join('')}</tr>`).join('')}</table>`;
  const el = e => e.kind === 'table' ? grid(e.table) : e.kids ? e.kids.map(el).join('') : text(e.text?.paras);
  return data.paras ? text(data.paras) : (data.els || data.slides.flatMap(s => s.els || [])).map(el).join('');
}
window.Paste = { fromHtml, addTable, toHtml };
})();
