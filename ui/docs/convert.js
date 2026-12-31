// Web pages, Markdown and plain text, to and from blocks. Also equations on screen.
'use strict';
const Convert = (() => {
  const esc = s => s.replace(/[&<>"]/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]);
  const kindOfPara = b => { const n = (styleOf(b.pp.style)?.name || '').toLowerCase(), m = /^heading (\d)$/.exec(n); return m ? 'h' + m[1] : n === 'title' ? 'title' : /quote/.test(n) ? 'quote' : n === 'code' ? 'code' : 'p'; };
  function listOf(b) { const e = effective(b, {}); return e.pp.num ? { num: e.pp.num, lvl: e.pp.lvl || 0, bullet: e.lv?.fmt === 'bullet' } : null; }

  // ---- To text ----
  const plain = c => c.filter(i => !i.f.del).map(i => i.s !== undefined ? i.s : i.k === 'fld' || i.k === 'x' && i.v ? i.text || '' : i.k === 'note' ? '' : '').join('');
  /** The text boxes that stand in a paragraph. */
  const boxed = b => b.c.filter(i => i.k === 'shp' && D?.box?.[i.box]?.some(x => x.t !== 'p' || x.c.length)).map(i => D.box[i.box]);
  function toText(blocks) { const n = blocks === D?.body ? labels() : new Map(); return blocks.map(b => b.t === 'p' ? (n.has(b.id) ? '  '.repeat(b.pp.lvl || 0) + n.get(b.id).text + ' ' : '') + plain(b.c) + boxed(b).map(x => '\n' + toText(x)).join('') : b.t === 't' ? b.rows.map(r => r.cells.map(c => toText(c.c).replace(/\n/g, ' ')).join('\t')).join('\n') : b.text || '').join('\n'); }

  // ---- To HTML ----
  function css(l, base = {}) { const o = []; const add = (k, v) => o.push(`${k}:${v}`); if (l.font && l.font !== base.font) add('font-family', `'${l.font.replace(/['"\\;<>]/g, '')}'`); if (l.size && l.size !== base.size) add('font-size', l.size + 'pt'); if (l.color && l.color !== base.color && l.color !== 'auto') add('color', l.color); if (l.hl && l.hl !== 'none') add('background-color', HIGHLIGHT[l.hl] || '#ffff00'); else if (l.shd && l.shd !== 'none' && l.shd !== base.shd) add('background-color', l.shd); if (l.smallCaps) add('font-variant', 'small-caps'); if (l.caps) add('text-transform', 'uppercase'); return o.join(';'); }
  const pcss = pp => [pp.align && pp.align !== 'left' && `text-align:${pp.align}`, pp.left && !pp.num && `margin-left:${pp.left}pt`, pp.first && !pp.num && `text-indent:${pp.first}pt`, `margin-top:${pp.before || 0}pt`, `margin-bottom:${pp.after || 0}pt`, pp.line && !pp.rule && `line-height:${+(pp.line * 1.2).toFixed(2)}`, pp.shd && pp.shd !== 'none' && `background-color:${pp.shd}`].filter(Boolean).join(';');
  function inline(c, rp, notes) {
    return c.map(i => {
      if (i.f.del) return ''; const l = runLook(rp, i.f); let s;
      if (i.s !== undefined) s = esc(i.s).replace(/\n/g, '<br>').replace(/\t/g, '&emsp;').replace(/ {2}/g, ' &nbsp;');
      else if (i.k === 'img') { const src = pictures.get(i.src); return typeof src === 'string' ? `<img src="${src}" alt="${esc(i.alt || '')}" width="${Math.round(i.w * PX)}" height="${Math.round(i.h * PX)}"${i.wrap === 'left' || i.wrap === 'right' ? ` style="float:${i.wrap};margin:0 12px 8px"` : ''}>` : esc(i.alt || ''); }
      else if (i.k === 'chart') { const g = ChartArt.draw(i.chart, i.w * PX, i.h * PX); g.setAttribute('xmlns', 'http://www.w3.org/2000/svg'); return `<img src="data:image/svg+xml;base64,${btoa(String.fromCharCode(...new TextEncoder().encode(g.outerHTML)))}" alt="${esc(i.alt || i.chart.title || 'Chart')}" width="${Math.round(i.w * PX)}" height="${Math.round(i.h * PX)}">`; }
      else if (i.k === 'note') { notes?.push(i); return `<sup>${notes ? notes.length : ''}</sup>`; } else if (i.k === 'fld' || i.k === 'x' && i.v) s = esc(i.text || ''); else return '';
      const st = css(l, rp); if (st) s = `<span style="${st}">${s}</span>`; if (l.b && !rp.b) s = `<b>${s}</b>`; if (l.i && !rp.i) s = `<i>${s}</i>`; if (l.u && l.u !== 'none' && !i.f.link) s = `<u>${s}</u>`; if (l.strike) s = `<s>${s}</s>`; if (l.va === 'superscript') s = `<sup>${s}</sup>`; if (l.va === 'subscript') s = `<sub>${s}</sub>`;
      if (i.f.link && /^(https?:|mailto:|#)/i.test(i.f.link.to)) s = `<a href="${esc(i.f.link.to)}">${s}</a>`; return s;
    }).join('');
  }
  function toHtml(blocks, notes) {
    let out = ''; const open = []; const close = n => { while (open.length > n) out += `</li></${open.pop()}>`; };
    for (const b of blocks) {
      if (b.t === 'p') {
        const e = effective(b, {}), l = listOf(b), kind = kindOfPara(b), text = inline(b.c, e.rp, notes);
        if (l) { const tag = l.bullet ? 'ul' : 'ol'; if (open.length > l.lvl + 1) close(l.lvl + 1); if (open.length === l.lvl + 1 && open[l.lvl] !== tag) close(l.lvl); if (open.length === l.lvl + 1) out += '</li>'; while (open.length < l.lvl + 1) { open.push(tag); out += `<${tag}>`; if (open.length < l.lvl + 1) out += '<li>'; } out += `<li>${text}`; continue; }
        close(0); const st = [pcss(e.pp), css(e.rp), e.rp.b && !/^h/.test(kind) && 'font-weight:bold', e.rp.i && 'font-style:italic'].filter(Boolean).join(';'), tag = kind[0] === 'h' ? kind : kind === 'title' ? 'h1' : kind === 'quote' ? 'blockquote' : kind === 'code' ? 'pre' : 'p';
        out += `<${tag}${kind === 'title' ? ' class="title"' : ''} style="${st}">${text || '<br>'}</${tag}>\n` + boxed(b).map(x => `<div style="border:1px solid #999;padding:4px 10px;margin:8px 0">${toHtml(x, notes)}</div>\n`).join('');
      } else if (b.t === 't') { close(0); const map = cellMap(b); out += `<table style="border-collapse:collapse"><tbody>${b.rows.map((r, ri) => `<tr>${map.filter(m => m.r === ri && !m.under).map(m => { const s = cellStyle(b, ri, m.c), f = m.x.cp.shd ?? s.shd; return `<td${m.span > 1 ? ` colspan="${m.span}"` : ''}${m.down > 1 ? ` rowspan="${m.down}"` : ''} style="border:1px solid ${s.tb.insideH?.c || s.tb.top?.c || '#999'};padding:4px 8px;vertical-align:top${f && f !== 'none' ? ';background-color:' + f : ''}">${toHtml(m.x.c.map(p => p.t === 'p' && (s.rp.b || s.rp.color) ? { ...p, c: p.c.map(i => ({ ...i, f: { ...pick(s.rp, ['b', 'color']), ...i.f } })) } : p), notes)}</td>`; }).join('')}</tr>`).join('')}</tbody></table>\n`; }
    }
    close(0); return out;
  }
  function page() {
    const notes = [], body = toHtml(D.body, notes), rp = effective(P(), {}).rp;
    const foot = notes.map((n, i) => `<p><sup>${i + 1}</sup> ${esc(plain((D[n.v][n.id] || []).flatMap(p => p.c || [])).trim())}</p>`).join('\n');
    return `<!doctype html>\n<html lang="${esc(rp.lang || 'en')}">\n<head>\n<meta charset="utf-8">\n<meta name="viewport" content="width=device-width">\n<title>${esc(D.props.title || docName.replace(/\.\w+$/, ''))}</title>\n<style>body{max-width:42rem;margin:3rem auto;padding:0 1rem;font-family:'${rp.font}',sans-serif;font-size:${rp.size}pt}img{max-width:100%;height:auto}table{margin:1em 0}td p{margin:0!important}blockquote{margin-inline:2em}pre{white-space:pre-wrap;padding:.5em 1em}</style>\n</head>\n<body>\n${body}${foot && '<hr>\n' + foot}\n</body>\n</html>\n`;
  }

  // ---- From HTML ----
  const named = document.createElement('canvas').getContext('2d');
  function color(v) { if (!v || /transparent|inherit|initial|var\(|windowtext/i.test(v)) return undefined; named.fillStyle = '#010203'; named.fillStyle = v; const c = named.fillStyle; if (c === '#010203') return undefined; if (c[0] === '#') return c; const m = /rgba?\((\d+), (\d+), (\d+)(?:, ([\d.]+))?/.exec(c); return m && +(m[4] ?? 1) > .1 ? '#' + [m[1], m[2], m[3]].map(x => (+x).toString(16).padStart(2, '0')).join('') : undefined; }
  function points(v, em = 11) { const m = /^(-?[\d.]+)(pt|px|em|rem|in|cm|mm|%)?$/.exec((v || '').trim()); if (!m) return undefined; const n = +m[1]; return Math.round(n * ({ pt: 1, px: .75, em, rem: 12, in: 72, cm: 28.35, mm: 2.835, '%': em / 100 }[m[2]] ?? .75) * 100) / 100; }
  const BLOCKS = 'ADDRESS ARTICLE ASIDE BLOCKQUOTE CENTER DD DETAILS DIV DL DT FIGCAPTION FIGURE FOOTER FORM H1 H2 H3 H4 H5 H6 HEADER HR LI MAIN NAV OL P PRE SECTION TABLE UL TR TD TH TBODY THEAD'.split(' ');
  /** Clean blocks from any web content. Scripts, frames and remote pictures are left out. */
  async function fromHtml(html, { keepFonts = true } = {}) {
    const doc = Kit.parseHtml(html), body = doc.body, list = []; let cur = null; let nums = D.nums; const made = {}, pics = [];
    doc.querySelectorAll('script, style, noscript, iframe, object, embed, template, title, meta, link, svg, button, select, textarea').forEach(e => e.remove());
    const newList = kind => { const [d, id] = addList({ ...D, nums }, kind === 'ul' ? bulletLevels() : numberLevels()); nums = d.nums; return id; };
    const begin = (pp, out) => { cur = { t: 'p', pp, c: [] }; out.push(cur); return cur; }, end = () => { cur = null; };
    function look(e, f) {
      const n = { ...f }, s = e.style, t = e.tagName;
      if (/^(B|STRONG|TH)$/.test(t)) n.b = true; if (/^(I|EM|CITE|VAR|DFN)$/.test(t)) n.i = true; if (/^(U|INS)$/.test(t)) n.u = 'single'; if (/^(S|STRIKE|DEL)$/.test(t)) n.strike = true; if (t === 'SUP') n.va = 'superscript'; if (t === 'SUB') n.va = 'subscript'; if (/^(CODE|KBD|SAMP|TT)$/.test(t)) n.font = 'Consolas'; if (t === 'MARK') n.hl = 'yellow';
      const w = s.fontWeight; if (w) { const on = w === 'bold' || w === 'bolder' || +w >= 600; if (on) n.b = true; else delete n.b; } if (s.fontStyle) { if (/italic|oblique/.test(s.fontStyle)) n.i = true; else delete n.i; }
      const d = s.textDecorationLine || s.textDecoration; if (/underline/.test(d) && t !== 'A') n.u = 'single'; if (/line-through/.test(d)) n.strike = true; if (/super|sub/.test(s.verticalAlign)) n.va = s.verticalAlign === 'super' ? 'superscript' : 'subscript';
      if (keepFonts) { const c = color(s.color || e.getAttribute('color')); if (c) { if (c === '#000000' || c === '#1b1b1b') delete n.color; else n.color = c; } const z = points(s.fontSize, f.size); if (z && z >= 4) n.size = Math.round(z * 2) / 2; const ff = (s.fontFamily || e.getAttribute('face') || '').split(',')[0].replace(/["']/g, '').trim(); if (ff && !/^(inherit|initial|-apple|system-ui|sans-serif|serif|monospace|var)/i.test(ff)) n.font = ff; const bg = color(s.backgroundColor); if (bg && bg !== '#ffffff' && !BLOCKS.includes(t)) n.shd = bg; }
      if (t === 'A') { const to = e.getAttribute('href') || ''; if (/^(https?:|mailto:)/i.test(to)) { n.link = { to, tip: '' }; if (styleOf('Hyperlink')) n.style = 'Hyperlink'; delete n.color; delete n.u; } }
      return n;
    }
    function run(e, f, pp, out, pre) {
      for (const n of e.childNodes) {
        if (n.nodeType === 3) { let s = pre ? n.data.replace(/\r/g, '') : n.data.replace(/[ \t\r\n]+/g, ' '); if (!pre && (!cur || !cur.c.length || /[ \n]$/.test(cur.c[cur.c.length - 1].s || ''))) s = s.replace(/^ /, ''); if (!s) continue; (cur || begin(pp, out)).c.push({ s: s.replace(/\u00a0/g, ' '), f }); continue; }
        if (n.nodeType !== 1 || n.style.display === 'none' || /mso-list:\s*ignore/i.test(n.dataset.css || '')) continue; const t = n.tagName, s = n.style;
        if (t === 'BR') { if (!/page/.test(s.pageBreakBefore + s.breakBefore)) (cur || begin(pp, out)).c.push({ s: '\n', f }); continue; }
        if (t === 'IMG') { const src = n.getAttribute('src') || ''; if (/^data:image\//i.test(src)) { const i = { k: 'img', src, w: points(n.getAttribute('width') || s.width) || 0, h: points(n.getAttribute('height') || s.height) || 0, alt: n.alt || '', wrap: 'inline', f: {} }; pics.push(i); (cur || begin(pp, out)).c.push(i); } else if (n.alt) (cur || begin(pp, out)).c.push({ s: n.alt, f }); continue; }
        if (t === 'HR') { end(); out.push({ t: 'p', pp: { bdr: { bottom: { v: 'single', s: .75, c: '#7f8a8c', p: 1 } } }, c: [] }); continue; }
        if (t === 'INPUT') { if (n.type === 'checkbox') (cur || begin(pp, out)).c.push({ s: n.hasAttribute('checked') ? '☑ ' : '☐ ', f }); continue; }
        const g = look(n, f);
        if (!BLOCKS.includes(t)) { run(n, g, pp, out, pre || t === 'PRE'); continue; }
        end(); let q = { ...pp };
        const a = s.textAlign || n.getAttribute('align') || (t === 'CENTER' ? 'center' : ''); if (/center|right|justify/.test(a)) q.align = a; else if (/left|start/.test(a)) delete q.align;
        const m = /^H([1-6])$/.exec(t); if (m) { q.style = 'Heading' + m[1]; for (const k of ['b', 'size', 'font', 'color']) delete g[k]; } if (n.classList.contains('title') || n.classList.contains('MsoTitle')) q.style = 'Title'; if (t === 'BLOCKQUOTE') q.style = 'Quote'; if (t === 'PRE') { q.style = 'Code'; delete g.font; delete g.size; }
        if (t === 'TABLE') { const tbl = await_(n, g); if (tbl) out.push(tbl); continue; }
        if (t === 'UL' || t === 'OL') { const deep = q.num ? (q.lvl || 0) + 1 : 0, kind = t.toLowerCase(); q = { ...q, num: q.num && q.kind === kind ? q.num : newList(kind), kind, lvl: Math.min(8, deep), style: 'ListParagraph' }; run(n, g, q, out, pre); end(); continue; }
        const w = /mso-list:\s*l(\d+)\s+level(\d+)/i.exec(n.dataset.css || ''); if (w) { const sign = n.textContent.trim(); q = { ...q, num: made[w[1]] ||= newList(/^[\w(]+[.)]/.test(sign) ? 'ol' : 'ul'), lvl: w[2] - 1, style: 'ListParagraph' }; }
        if (!q.num) { const l = points(s.marginLeft); if (l > 0 && l < 400) q.left = l; } const bg = color(s.backgroundColor); if (bg && bg !== '#ffffff' && t === 'P') q.shd = bg;
        if (t === 'LI' && !n.textContent.trim() && !n.querySelector('img')) continue;
        if (t === 'P' && !n.textContent.trim() && !n.querySelector('img')) { begin(q, out); end(); continue; }
        run(n, g, q, out, pre || t === 'PRE'); end();
      }
    }
    function await_(n, f) {
      const rows = [], hold = {}; let cols = 0; const all = [...n.rows].slice(0, 2000);
      all.forEach((tr, r) => { const cells = []; let col = 0; const fillHeld = () => { while (hold[col]?.left > 0) { cells.push({ cp: { vm: 'more', span: hold[col].span > 1 ? hold[col].span : undefined }, c: [{ t: 'p', pp: {}, c: [] }] }); hold[col].left--; col += hold[col].span; } };
        for (const td of tr.cells) { fillHeld(); const out = [], span = clamp(td.colSpan, 1, 60), down = clamp(td.rowSpan, 1, all.length - r); cur = null; const g = look(td, f); const pp = {}; const a = td.style.textAlign || td.getAttribute('align') || (td.tagName === 'TH' ? '' : ''); if (/center|right/.test(a)) pp.align = a; run(td, g, pp, out, false); cur = null; if (!out.length || out[out.length - 1].t !== 'p') out.push({ t: 'p', pp, c: [] }); cells.push({ cp: strip({ span: span > 1 ? span : undefined, vm: down > 1 ? 'start' : undefined, shd: color(td.style.backgroundColor || td.getAttribute('bgcolor') || tr.style.backgroundColor) }), c: out }); if (down > 1) hold[col] = { left: down - 1, span }; col += span; }
        fillHeld(); cols = Math.max(cols, col); if (cells.length) rows.push({ rp: {}, cells }); });
      if (!rows.length || !cols) return null; const w = pageWidth() / cols; return { t: 't', tp: { style: 'TableGrid', w: { pt: w * cols }, look: { fr: !!n.tHead, nv: true } }, grid: Array(cols).fill(w), rows };
    }
    run(body, {}, {}, list, false);
    for (const i of pics) { try { const img = new Image(); await new Promise((ok, no) => { img.onload = ok; img.onerror = no; img.src = i.src; }); const name = await invoke('add_picture', { data: i.src }); pictures.set(name, i.src); i.src = name; const nw = img.naturalWidth * .75, nh = img.naturalHeight * .75, r = nh / nw; i.w ||= i.h ? i.h / r : nw; i.h ||= i.w * r; const k = Math.min(1, pageWidth() / i.w); i.w *= k; i.h *= k; } catch { i.src = ''; } }
    if (nums !== D.nums) D = { ...D, nums };
    const clean = b => { if (b.t === 't') { b.rows.forEach(r => r.cells.forEach(c => c.c.forEach(clean))); return; } delete b.pp.kind; b.c = b.c.filter(i => i.k !== 'img' || i.src); const l = b.c[b.c.length - 1]; if (l?.s && b.pp.style !== 'Code') l.s = l.s.replace(/[ \n]$/, ''); if (b.pp.style && !styleOf(b.pp.style) && !addBuiltin(b.pp.style, true)) delete b.pp.style; }; list.forEach(clean);
    while (list.length > 1 && list[0].t === 'p' && !list[0].c.length && !list[0].pp.bdr) list.shift(); return adopt(list);
  }

  // ---- Markdown ----
  function mdInline(s) {
    const out = []; const re = /(\\[\\`*_{}[\]()#+.!|~-])|(`+)(.+?)\2|!\[([^\]]*)\]\(([^)\s]+)[^)]*\)|\[([^\]]+)\]\(([^)\s]+)[^)]*\)|(\*\*\*|___)(?=\S)(.+?)\8|(\*\*|__)(?=\S)(.+?)\10|(\*|_)(?=\S)(.+?)\12(?![\w])|~~(.+?)~~|<((?:https?:|mailto:)[^>]+)>/g; let n = 0, m;
    const add = (list, f) => list.forEach(i => out.push({ ...i, f: { ...i.f, ...f } }));
    while ((m = re.exec(s))) { if (m.index > n) out.push({ s: s.slice(n, m.index), f: {} }); n = re.lastIndex; if (m[1]) out.push({ s: m[1][1], f: {} }); else if (m[2]) out.push({ s: m[3], f: { font: 'Consolas' } }); else if (m[5]) out.push({ s: m[4] || m[5], f: {} }); else if (m[7]) add(mdInline(m[6]), /^(https?:|mailto:|#)/i.test(m[7]) ? { link: { to: m[7], tip: '' }, style: 'Hyperlink' } : {}); else if (m[8]) add(mdInline(m[9]), { b: true, i: true }); else if (m[10]) add(mdInline(m[11]), { b: true }); else if (m[12]) add(mdInline(m[13]), { i: true }); else if (m[14]) add(mdInline(m[14]), { strike: true }); else if (m[15]) out.push({ s: m[15], f: { link: { to: m[15], tip: '' }, style: 'Hyperlink' } }); }
    if (n < s.length) out.push({ s: s.slice(n), f: {} }); return out;
  }
  function fromMarkdown(text) {
    const lines = text.replace(/\r\n?/g, '\n').split('\n'), out = []; let para_ = null, lists = [], nums = D.nums; const flush = () => { para_ = null; };
    const list = (kind, depth) => { lists.length = Math.min(lists.length, depth + 1); if (lists[depth]?.kind !== kind) { const [d, id] = addList({ ...D, nums }, kind === 'ul' ? bulletLevels() : numberLevels()); nums = d.nums; lists[depth] = { kind, id }; } return lists[depth].id; };
    const push = (s, pp = {}) => { const b = { t: 'p', pp, c: mdInline(s) }; out.push(b); return b; };
    for (let i = 0; i < lines.length; i++) {
      const l = lines[i]; let m;
      if ((m = /^\s*(```|~~~)/.exec(l))) { flush(); for (i++; i < lines.length && !lines[i].trim().startsWith(m[1]); i++) out.push({ t: 'p', pp: { style: 'Code' }, c: lines[i] ? [{ s: lines[i], f: {} }] : [] }); lists = []; continue; }
      if (!l.trim()) { flush(); continue; }
      if ((m = /^(#{1,6})\s+(.*?)\s*#*$/.exec(l))) { flush(); lists = []; push(m[2], { style: 'Heading' + m[1].length }); continue; }
      if (/^\s*([-*_])(\s*\1){2,}\s*$/.test(l)) { flush(); lists = []; out.push({ t: 'p', pp: { bdr: { bottom: { v: 'single', s: .75, c: '#7f8a8c', p: 1 } } }, c: [] }); continue; }
      if (/^\s*\|?.*\|/.test(l) && /^\s*\|?\s*:?-+:?\s*(\|\s*:?-+:?\s*)*\|?\s*$/.test(lines[i + 1] || '')) {
        flush(); lists = []; const cells = s => s.trim().replace(/^\||\|$/g, '').split(/(?<!\\)\|/).map(x => x.trim().replace(/\\\|/g, '|')), head = cells(l), al = cells(lines[i + 1]).map(a => /^:.*:$/.test(a) ? 'center' : /:$/.test(a) ? 'right' : undefined), rows = [head]; for (i += 2; i < lines.length && /\|/.test(lines[i]) && lines[i].trim(); i++) rows.push(cells(lines[i])); i--; const w = pageWidth() / head.length;
        out.push({ t: 't', tp: { style: 'TableGrid', w: { pt: w * head.length }, look: { fr: true, nv: true } }, grid: head.map(() => w), rows: rows.map((r, ri) => ({ rp: ri ? {} : { head: true }, cells: head.map((_, c) => ({ cp: {}, c: [{ t: 'p', pp: strip({ align: al[c] }), c: mdInline(r[c] || '').map(x => ri ? x : { ...x, f: { ...x.f, b: true } }) }] })) })) }); continue; }
      if ((m = /^(\s*)([-*+]|\d+[.)])\s+(.*)$/.exec(l))) { flush(); const depth = Math.min(8, Math.floor(m[1].replace(/\t/g, '    ').length / 2)), d = Math.min(depth, lists.length), box = /^\[([ xX])\]\s+/.exec(m[3]); para_ = push((box ? box[1] === ' ' ? '☐ ' : '☑ ' : '') + m[3].slice(box?.[0].length || 0), { style: 'ListParagraph', num: list(/\d/.test(m[2]) ? 'ol' : 'ul', d), lvl: d }); continue; }
      if ((m = /^\s*>\s?(.*)$/.exec(l))) { lists = []; if (para_?.quote) para_.c.push({ s: ' ', f: {} }, ...mdInline(m[1])); else { para_ = push(m[1], { style: 'Quote' }); Object.defineProperty(para_, 'quote', { value: true }); } continue; }
      if (para_) { if (/^={2,}\s*$/.test(l)) { para_.pp = { style: 'Heading1' }; flush(); continue; } if (/^-{2,}\s*$/.test(l)) { para_.pp = { style: 'Heading2' }; flush(); continue; } para_.c.push({ s: / {2}$/.test(lines[i - 1]) ? '\n' : ' ', f: {} }, ...mdInline(l.trim())); } else { if (!/^\s/.test(l)) lists = []; para_ = push(l.trim()); }
    }
    D = { ...D, nums }; out.forEach(b => { if (b.pp?.style && !styleOf(b.pp.style)) addBuiltin(b.pp.style, true); }); return adopt(out);
  }
  const mdEsc = s => s.replace(/([\\`*_[\]<>])/g, '\\$1');
  function mdRuns(c, rp) { return c.filter(i => !i.f.del).map(i => { if (i.k === 'img') return `![${i.alt || ''}](${i.src.split('/').pop()})`; if (i.s === undefined) return i.text && i.v !== 0 ? mdEsc(i.text) : ''; const l = runLook(rp, i.f), m = /^(\s*)([\s\S]*?)(\s*)$/.exec(i.s); let s = l.font === 'Consolas' ? '`' + m[2] + '`' : mdEsc(m[2]).replace(/\n/g, '  \n'); if (!m[2]) return i.s; if (l.strike) s = `~~${s}~~`; if (l.i && !rp.i) s = `*${s}*`; if (l.b && !rp.b) s = `**${s}**`; if (i.f.link) s = `[${s}](${i.f.link.to})`; return m[1] + s + m[3]; }).join(''); }
  function toMarkdown(blocks) {
    let out = '', was = ''; const n = labels();
    for (const b of blocks) {
      if (b.t === 't') { const row = r => '| ' + cellMap(b).filter(m => m.r === r).map(m => (m.under ? '' : m.x.c.map(p => p.c ? mdRuns(p.c, {}) : '').join('<br>').replace(/\|/g, '\\|').replace(/\n/g, ' ')) + ' |'.repeat(m.span - 1)).join(' | ') + ' |'; out += '\n' + b.rows.map((_, r) => row(r) + (r ? '' : '\n|' + ' --- |'.repeat(b.grid.length))).join('\n') + '\n'; was = 't'; continue; }
      if (b.t !== 'p') continue; const k = kindOfPara(b), l = listOf(b), e = effective(b, {}), s = mdRuns(b.c, e.rp).replace(/\s+$/, '');
      if (k === 'code') { out += (was === 'code' ? '' : '\n```\n') + plain(b.c) + '\n'; was = 'code'; continue; } if (was === 'code') out += '```\n';
      if (l) { out += (was === 'list' ? '' : '\n') + '   '.repeat(l.lvl) + (l.bullet ? '- ' : (/\d+/.exec(n.get(b.id)?.text || '1')?.[0] || '1') + '. ') + s + '\n'; was = 'list'; continue; }
      was = 'p'; if (!s) { if (e.pp.bdr?.bottom) out += '\n---\n'; continue; } out += '\n' + (k === 'title' ? '# ' : k[0] === 'h' ? '#'.repeat(+k[1]) + ' ' : k === 'quote' ? '> ' : '') + (k === 'p' ? s.replace(/^(\s*)([#>+-]|\d+\.)(\s)/, '$1\\$2$3') : s) + '\n';
    }
    return (out + (was === 'code' ? '```\n' : '')).trimStart();
  }
  const fromText = t => { const l = t.replace(/\r\n?/g, '\n').replace(/\n$/, '').split('\n'); return adopt(l.map(s => ({ t: 'p', pp: { style: 'NoSpacing' }, c: s ? [{ s, f: {} }] : [] }))); };
  return { toText, toHtml, fromHtml, page, fromMarkdown, toMarkdown, fromText, plain };
})();

// ---- Equations ----
const MML = 'http://www.w3.org/1998/Math/MathML';
const mel = (tag, ...kids) => { const e = document.createElementNS(MML, tag); e.append(...kids.flat()); return e; };
/** Draws Office math with the browser's own equation layout. */
function mathView(xml) {
  const doc = new DOMParser().parseFromString(xml.replace(/^<[^>]*>/, m => m.replace(/ xmlns:\w+="[^"]*"/g, "")).replace(/^<([\w:]+)/, `<$1 xmlns:m="m" xmlns:w="w" xmlns:r="r" xmlns:mc="mc"`), 'text/xml'), kids = e => [...e?.children || []].filter(c => !/Pr$/.test(c.localName)), get = (e, n) => [...e.children].find(c => c.localName === n), prop = (e, pr, n) => { const p = get(e, pr), q = p && get(p, n); return q?.getAttribute('m:val') ?? undefined; };
  const row = e => { const l = kids(e).flatMap(one); return l.length === 1 ? l[0] : mel('mrow', l); };
  function one(e) {
    switch (e.localName) {
      case 'r': return [...(e.textContent.match(/\d+(?:[.,]\d+)*|[\p{L}]|\s+|./gu) || [])].map(t => /^\s+$/.test(t) ? mel('mspace') : mel(/^\d/.test(t) ? 'mn' : /\p{L}/u.test(t) ? 'mi' : 'mo', t));
      case 'f': return mel('mfrac', row(get(e, 'num')), row(get(e, 'den'))); case 'sSup': return mel('msup', row(get(e, 'e')), row(get(e, 'sup'))); case 'sSub': return mel('msub', row(get(e, 'e')), row(get(e, 'sub'))); case 'sSubSup': return mel('msubsup', row(get(e, 'e')), row(get(e, 'sub')), row(get(e, 'sup')));
      case 'rad': return get(e, 'deg')?.children.length ? mel('mroot', row(get(e, 'e')), row(get(e, 'deg'))) : mel('msqrt', row(get(e, 'e')));
      case 'nary': { const op = mel('mo', prop(e, 'naryPr', 'chr') || '∫'); return [mel('munderover', op, row(get(e, 'sub')), row(get(e, 'sup'))), row(get(e, 'e'))]; }
      case 'd': { const parts = kids(e).map(row), sep = prop(e, 'dPr', 'sepChr') || '|'; return [mel('mo', prop(e, 'dPr', 'begChr') ?? '('), ...parts.flatMap((p, i) => i ? [mel('mo', sep), p] : [p]), mel('mo', prop(e, 'dPr', 'endChr') ?? ')')]; }
      case 'func': return [row(get(e, 'fName')), row(get(e, 'e'))]; case 'm': return mel('mtable', kids(e).map(r => mel('mtr', kids(r).map(c => mel('mtd', row(c)))))); case 'eqArr': return mel('mtable', kids(e).map(r => mel('mtr', mel('mtd', row(r))))); case 'limLow': return mel('munder', row(get(e, 'e')), row(get(e, 'lim'))); case 'limUpp': return mel('mover', row(get(e, 'e')), row(get(e, 'lim'))); case 'acc': return mel('mover', row(get(e, 'e')), mel('mo', prop(e, 'accPr', 'chr') || '^')); case 'bar': return mel('mover', row(get(e, 'e')), mel('mo', '‾'));
      case 'oMath': case 'oMathPara': case 'e': case 'box': case 'borderBox': return kids(e).flatMap(one); default: return kids(e).length ? kids(e).flatMap(one) : e.textContent ? mel('mi', e.textContent) : [];
    }
  }
  const root_ = doc.documentElement, m = mel('math', row(root_)); if (root_.localName === 'oMathPara') m.setAttribute('display', 'block'); return m;
}
const SYMBOLS = { alpha: 'α', beta: 'β', gamma: 'γ', delta: 'δ', epsilon: 'ε', theta: 'θ', lambda: 'λ', mu: 'μ', pi: 'π', rho: 'ρ', sigma: 'σ', phi: 'φ', omega: 'ω', Delta: 'Δ', Sigma: 'Σ', Omega: 'Ω', Pi: 'Π', times: '×', cdot: '⋅', pm: '±', le: '≤', ge: '≥', ne: '≠', approx: '≈', infty: '∞', to: '→', partial: '∂', in: '∈', degree: '°' };
/** Reads a line such as "x = (-b ± sqrt(b^2 - 4ac)) / (2a)" as Office math. */
function mathFrom(text) {
  const ex = s => s.replace(/[&<>]/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;' })[c]), t = text.replace(/\\?\b([A-Za-z]+)\b/g, (m, w) => SYMBOLS[w] && (m[0] === '\\' || w.length > 3) ? SYMBOLS[w] : m[0] === '\\' && SYMBOLS[w] || m).replace(/<=/g, '≤').replace(/>=/g, '≥').replace(/!=/g, '≠').replace(/\+-/g, '±').replace(/\*/g, '⋅'); let n = 0;
  const run = s => `<m:r><m:t xml:space="preserve">${ex(s)}</m:t></m:r>`, ws = () => { while (t[n] === ' ') n++; };
  // An atom is {x: xml, in: xml without its brackets}
  function atom() {
    ws(); const c = t[n]; if (c === undefined || c === ')' || c === '}' || c === ']') return null; const close = { '(': ')', '{': '}', '[': ']' }[c];
    if (close) { n++; const inner = list(close); if (t[n] === close) n++; return { in: inner, x: c === '{' ? inner : `<m:d><m:dPr><m:begChr m:val="${c}"/><m:endChr m:val="${close}"/></m:dPr><m:e>${inner}</m:e></m:d>` }; }
    const w = /^(sqrt|sum|int|prod)/.exec(t.slice(n));
    if (w) { n += w[0].length; if (w[0] === 'sqrt') { const a = atom(); return { x: `<m:rad><m:radPr><m:degHide m:val="1"/></m:radPr><m:deg/><m:e>${a ? a.in ?? a.x : ''}</m:e></m:rad>` }; } let sub = '', sup = ''; for (let k = 0; k < 2; k++) { ws(); if (t[n] === '_') { n++; const a = atom(); sub = a?.in ?? a?.x ?? ''; } else if (t[n] === '^') { n++; const a = atom(); sup = a?.in ?? a?.x ?? ''; } } const a = term(); return { x: `<m:nary><m:naryPr><m:chr m:val="${{ sum: '∑', int: '∫', prod: '∏' }[w[0]]}"/></m:naryPr><m:sub>${sub}</m:sub><m:sup>${sup}</m:sup><m:e>${a?.x || ''}</m:e></m:nary>` }; }
    const m = /^(\d+(?:[.,]\d+)?|\p{L}|.)/u.exec(t.slice(n)); n += m[0].length; return { x: run(m[0]) };
  }
  function script() { const a = atom(); if (!a) return null; let sub, sup; for (;;) { ws(); if (t[n] === '^' && sup === undefined) { n++; const b = atom(); sup = b?.in ?? b?.x ?? ''; } else if (t[n] === '_' && sub === undefined) { n++; const b = atom(); sub = b?.in ?? b?.x ?? ''; } else break; } if (sub === undefined && sup === undefined) return a; const T_ = sub !== undefined && sup !== undefined ? 'sSubSup' : sup !== undefined ? 'sSup' : 'sSub'; return { x: `<m:${T_}><m:e>${a.x}</m:e>${sub !== undefined ? `<m:sub>${sub}</m:sub>` : ''}${sup !== undefined ? `<m:sup>${sup}</m:sup>` : ''}</m:${T_}>` }; }
  function term() { let a = script(); if (!a) return null; for (;;) { ws(); if (t[n] !== '/') return a; n++; const b = script(); a = { x: `<m:f><m:num>${a.in ?? a.x}</m:num><m:den>${b ? b.in ?? b.x : ''}</m:den></m:f>` }; } }
  function list(close) { let out = ''; for (;;) { ws(); if (n >= t.length || t[n] === close) return out; const a = term(); if (a) out += a.x; else { out += run(t[n]); n++; } } }
  return `<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math">${list()}</m:oMath>`;
}
