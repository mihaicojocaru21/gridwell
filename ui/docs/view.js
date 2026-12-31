// Draws the document and lays it out on pages.
//
// The whole text is one editable flow. White sheets lie behind it, headers, footers and footnotes above it, and where a page ends
// a spacer pushes the next line (or row, or block) to the top of the next sheet. Heights are measured once per block and kept, so
// after an edit only the edited block is measured again and finding the page breaks is arithmetic.
'use strict';
const PX = 4 / 3, GAP = 16, px = v => v * PX + 'px';
const HIGHLIGHT = { yellow: '#ffff00', green: '#00ff00', cyan: '#00ffff', magenta: '#ff00ff', blue: '#0000ff', red: '#ff0000', darkBlue: '#000080', darkCyan: '#008080', darkGreen: '#008000', darkMagenta: '#800080', darkRed: '#800000', darkYellow: '#808000', darkGray: '#808080', lightGray: '#c0c0c0', black: '#000000', white: '#ffffff' };
const UNDER = { double: 'double', dotted: 'dotted', dottedHeavy: 'dotted', dash: 'dashed', dashLong: 'dashed', dotDash: 'dashed', dotDotDash: 'dashed', dashHeavy: 'dashed', wave: 'wavy', wavyHeavy: 'wavy', wavyDouble: 'wavy' };
const pictures = new Map(); // part name -> data address, or a promise of it
/** Settings that change how all the text falls. */
const SHAPING = ['tab', 'hyph'];
const View = (() => {
  const $ = s => document.querySelector(s);
  let desk, paper, flow, sheets, furn, off;
  const recs = new Map();   // top-level block id -> {block, el, h, ...}
  const els = new Map();    // paragraph id -> {el, p, look, ctx}
  const boxes = new Map(); // text box id -> the element its text is in
  let alive = true;        // whether what is drawn now can hold the caret
  const typedIn = new Set(); // text boxes whose text was changed here
  const grown = new Map(); // text box id -> its height in points where its text needs more than the shape has
  let pages = [], secs = [], zoom = 1, mode = 'print', marks = false, hfEdit = null, drawn = null, numbers = new Map(), lastStyles = null, author = new Map();

  // ---- One paragraph ----
  const ratios = new Map();
  /** A font that is not installed gives way to one of the same sort, not to the browser's Times. */
  const face = f => `"${f}", ` + (/mono|consol|courier|code/i.test(f) ? 'Consolas, monospace' : /serif(?<!sans.serif)|roman|times|georgia|garamond|cambria|book|palatino|baskerville|caslon|minion/i.test(f) && !/sans/i.test(f) ? 'Cambria, serif' : /wingdings|webdings|symbol/i.test(f) ? 'sans-serif' : '"Segoe UI", sans-serif');
  /** How tall a line of a font is, relative to its size. */
  function ratio(font) {
    let r = ratios.get(font);
    if (!r) { const e = h('div', { style: { fontFamily: face(font), fontSize: '100px', lineHeight: 'normal', position: 'absolute' } }, 'x'); off.append(e); r = e.getBoundingClientRect().height / 100 || 1.2; e.remove(); ratios.set(font, r); }
    return r;
  }
  /** In pixels: the descent and the height of a line with its gap, and ascent and descent as the browser rounds them at this size. */
  const sizes = new Map(), pen = document.createElement('canvas').getContext('2d');
  function metrics(font, size, family = face(font)) {
    const key = size + family; let m = sizes.get(key); if (m) return m;
    const at = v => { pen.font = `${v}px ${family}`; return pen.measureText('x'); }, q = at(size * PX); m = { a: q.fontBoundingBoxAscent, d: q.fontBoundingBoxDescent, h: ratio(font) * size * PX, deep: at(1000).fontBoundingBoxDescent * size * PX / 1000 }; m.mid = (m.a - m.d) / 2;
    sizes.set(key, m); return m;
  }
  const metricsOf = l => metrics(l.font || 'Times New Roman', l.size || 10);
  /** How far below the baseline a box of this height reaches. The browser halves the room around the text in whole pixels. */
  const below = (m, L) => L - m.a - Math.floor((L - m.a - m.d) / 2);
  const blank = s => /^[ \t\n]*$/.test(s);
  /** Spaces, tabs and the break that ends a line do not make it higher, unless they are all there is on it. */
  const idle = (c, n) => { const { s } = c[n]; if (s === undefined || !blank(s)) return false; if (!s.includes('\n')) return true; if (/\n[ \t]*\n/.test(s)) return false; while (n--) { const t = c[n].s; if (t === undefined) return true; if (/\S|\n|\u00a0/.test(t)) return !/\n[ \t]*$/.test(t); } return false; };
  /**
   * What the lines of a paragraph are built on. As in Word a line is as high as the text on it, whatever the paragraph's style says:
   * `base` is a look no larger than any other in the paragraph, the paragraph element has its font, and other text adds to it.
   * {font, size, m: metrics, L: line height, c: room below the text, edge: the same from its box on screen, only: nothing but pictures}
   */
  function baseOf(p, { pp, rp }) {
    const line = pp.line || 1, X = pp.rule ? line * PX : 0, mark = runLook(rp, p.m || {}), all = []; let pics = false;
    for (const [n, i] of p.c.entries()) { if (i.s !== undefined ? !idle(p.c, n) : i.k === 'fld' || i.k === 'note' || i.k === 'x' && i.v && !i.src && !i.w) { const l = runLook(rp, i.f); if (!l.hide) all.push({ font: l.font, size: l.size, m: metricsOf(l) }); } else if (i.k === 'img' || i.k === 'chart' || i.k === 'shp') pics ||= !i.wrap || i.wrap === 'inline'; }
    const only = !all.length && pics; if (!all.length) all.push({ font: mark.font, size: mark.size, m: metricsOf(mark) }); all.sort((a, b) => a.m.h - b.m.h);
    const b = { ...(pp.rule === 'exact' ? all[all.length - 1] : pp.rule === 'atLeast' ? all.findLast(x => x.m.h <= X) || all[0] : all[0]), rule: pp.rule, line, only, mark };
    b.L = pp.rule === 'atLeast' ? Math.max(X, b.m.h) : X || b.m.h * line; const low = below(b.m, b.L); b.c = low - b.m.deep; b.edge = low - b.m.d; b.pairs = pairs({ ...rp, size: b.size }); b.key = [b.font, b.size, only].join('|'); return b;
  }
  let markup = 'all';
  const authorColor = a => { if (!author.has(a)) author.set(a, ['#b3261e', '#1f5fae', '#6c3f99', '#8a5300', '#0f6b32', '#a3205f'][author.size % 6]); return author.get(a); };
  /** Pairs of letters stand closer only where the file asks for it, which decides where lines end. New files of Word ask for it at every size, together with ligatures. */
  const pairs = l => l.kern && (l.size || 10) >= l.kern ? l.kern <= 1 ? 2 : 1 : 0;
  const kerned = (st, n) => { st.fontKerning = n === null ? '' : n ? 'normal' : 'none'; st.fontVariantLigatures = n === null ? '' : n > 1 ? 'normal' : 'none'; };
  function runStyle(st, f, look, text, quiet) {
    const rp = look.rp, l = runLook(rp, f), lines = [];
    const small = l.va === 'superscript' || l.va === 'subscript'; if (text === undefined) { st.fontFamily = l.font && l.font !== look.base.font ? face(l.font) : ''; st.fontSize = l.size !== look.base.size || small ? px((l.size || 10) * (small ? .65 : 1)) : ''; } else place(st, l, look.base, small, quiet, text.includes('\t'));
    st.fontWeight = !!l.b !== !!rp.b ? l.b ? '700' : '400' : ''; st.fontStyle = !!l.i !== !!rp.i ? l.i ? 'italic' : 'normal' : '';
    st.color = l.color !== rp.color ? l.color === 'auto' ? 'inherit' : l.color : '';
    if (l.u && l.u !== 'none') lines.push('underline'); if (l.strike || l.dstrike) lines.push('line-through');
    st.textDecorationLine = lines.join(' '); if (l.u && UNDER[l.u]) st.textDecorationStyle = UNDER[l.u]; if (l.dstrike) st.textDecorationStyle = 'double'; if (/thick|Heavy/.test(l.u || '')) st.textDecorationThickness = '2px';
    const bg = l.hl && l.hl !== 'none' ? HIGHLIGHT[l.hl] || l.hl : l.shd && l.shd !== 'none' ? l.shd : ''; if (bg) st.backgroundColor = bg;
    if (l.outline) { st.webkitTextStroke = `.6px ${l.color && l.color !== 'auto' ? l.color : '#1b1b1b'}`; st.webkitTextFillColor = 'transparent'; } if (l.shadow) st.textShadow = '1.5px 1.5px 1.5px rgb(0 0 0 / .4)'; if (l.emboss || l.imprint) { st.color = '#dcdcdc'; st.textShadow = l.emboss ? '-1px -1px 0 #fff, 1px 1px 1px #808080' : '1px 1px 0 #fff, -1px -1px 1px #808080'; }
    kerned(st, pairs(l) === look.base.pairs ? null : pairs(l));
    if (l.caps) st.textTransform = 'uppercase'; if (l.smallCaps) st.fontVariantCaps = 'small-caps'; if (l.sp) st.letterSpacing = px(l.sp); if (l.hide) st.display = marks ? '' : 'none';
    if (markup !== 'all') { if (markup === 'none' ? f.del : f.ins) st.display = 'none'; return; }
    if (f.ins) { st.color = authorColor(f.ins.a); st.textDecorationLine = 'underline'; } if (f.del) { st.color = authorColor(f.del.a); st.textDecorationLine = 'line-through'; }
  }
  /** Font, size and height of a run. The text stays on the baseline; its box is moved so that the lower edges of all boxes of a line meet, as in Word. */
  function place(st, l, b, small, quiet, tab) {
    st.verticalAlign = st.top = st.lineHeight = ''; st.removeProperty('--va'); const same = l.font === b.font && l.size === b.size;
    if (same && !small && !l.rise) { st.fontFamily = st.fontSize = ''; return; }
    const big = metricsOf(l); quiet &&= big.h > b.m.h; const own = b.rule === 'atLeast' || !b.rule ? big.h * (b.rule ? 1 : b.line) : b.L;
    if (quiet && tab) { st.fontFamily = st.fontSize = ''; return; }
    st.fontFamily = l.font !== b.font ? face(l.font) : ''; st.fontSize = px((l.size || 10) * (small ? .65 : 1));
    const m = small ? metrics(l.font || 'Times New Roman', (l.size || 10) * .65) : big, flat = small || quiet || b.rule === 'exact', L = flat ? b.L / 2 : own, up = flat ? b.m.mid - m.mid : below(m, own) - m.deep - b.c, rise = l.rise && b.rule !== 'exact' ? l.rise * PX : 0;
    st.lineHeight = L.toFixed(3) + 'px'; if (Math.abs(up + rise) > .01) st.verticalAlign = (up + rise).toFixed(3) + 'px';
    const down = up + (small ? (l.va === 'superscript' ? -.45 : .2) * .65 * (l.size || 10) * PX : 0) + (rise ? 0 : -(l.rise || 0) * PX); if (Math.abs(down) > .01) { st.position = 'relative'; st.top = down.toFixed(3) + 'px'; }
    // Raised text counts with the size it has without being raised.
    if (small && b.rule !== 'exact' && own > b.L + .1) st.setProperty('--va', `${(below(big, own) - big.deep - b.c - up).toFixed(3)}px`), st.setProperty('--vh', own.toFixed(3) + 'px');
  }
  const atom = (cls, ...kids) => { const e = h('span', { class: cls, contenteditable: 'false' }, ...kids); e.atom = true; return e; };
  function picture(img, src) {
    const box = text => img.replaceWith(h("span", { class: "nopic", style: { width: img.style.width, height: img.style.height } }, text)); img.onerror = () => box("This picture is damaged");
    const v = pictures.get(src);
    if (typeof v === 'string') { img.src = v; return; }
    if (v === null) { box("Picture in a format that cannot be shown"); return; }
    (v || (pictures.set(src, invoke('picture', { name: src }).then(d => { pictures.set(src, d); return d; })), pictures.get(src))).then(() => picture(img, src));
  }
  function item(i, look, p, c, n) {
    if (i.s !== undefined) {
      const span = h('span'); runStyle(span.style, i.f, look, i.s, idle(c, n)); if (span.style.getPropertyValue('--va')) span.classList.add('va');
      if (i.f.link) { span.classList.add('link'); span.dataset.tip = i.f.link.tip || i.f.link.to; span.dataset.more = 'Ctrl+click to follow the link'; }
      if (i.f.cm) { span.classList.add('cmt'); span.dataset.cm = i.f.cm.join(' '); }
      if (i.f.ins || i.f.del) { const t = i.f.del || i.f.ins; span.dataset.tip = `${i.f.del ? 'Deleted' : 'Inserted'} by ${t.a || 'someone'}`; if (t.d) span.dataset.more = new Date(t.d).toLocaleString(); }
      for (const [k, t] of i.s.split(/(\t)/).entries()) if (k % 2) span.append(h('span', { class: 'tab' }, '\t')); else if (t) span.append(t);
      return span;
    }
    let e;
    if (i.k === 'br') { e = atom('br ' + i.v); e.dataset.label = i.v === 'column' ? 'Column break' : 'Page break'; if (n < c.length - 1 && i.v === 'page') e.classList.add('mid'); }
    else if (i.k === 'img') {
      e = atom('img ' + (i.wrap || 'inline')); const img = h('img', { alt: i.alt || '', draggable: 'false', style: { width: px(i.w), height: px(i.h) } });
      if (i.rot) img.style.rotate = i.rot + 'deg'; if (i.bc) { img.style.outline = `${px(i.bw || 1)} solid ${i.bc}`; } if (i.fh || i.fv) img.style.scale = `${i.fh ? -1 : 1} ${i.fv ? -1 : 1}`; img.style.filter = pictureFilter(i); if (i.fade) img.style.opacity = 1 - i.fade / 100; if (i.crop) img.style.objectViewBox = `inset(${i.crop.map(v => v + '%').join(' ')})`; else img.style.objectFit = 'fill';
      placeFree(e, i, look, n);
      e.append(img); picture(img, i.src);
    }
    else if (i.k === 'chart') { e = atom('img ' + (i.wrap || 'inline')); e.append(ChartArt.draw(i.chart, i.w * PX, i.h * PX)); placeFree(e, i, look, n); }
    else if (i.k === 'shp') { e = atom('img shp ' + (i.wrap || 'inline')); drawShape(e, i); placeFree(e, i, look, n); }
    else if (i.k === 'fld') { e = atom('fld', fieldText(i, 1)); e.item = i; e.dataset.tip = 'Field: ' + i.instr; if (/^\s*XE\s/i.test(i.instr)) e.dataset.xe = `{ ${i.instr.trim()} }`; runStyle(e.style, i.f, look, 'x'); }
    else if (i.k === 'note') { e = atom('note', noteLabel(i)); e.note = i; runStyle(e.style, i.f, look, 'x'); }
    else if (i.k === 'x' && i.v) {
      e = atom(i.math ? 'math' : i.src || i.w ? 'obj' : 'txt'); runStyle(e.style, i.f, look, i.math || i.src || i.w ? undefined : 'x');
      if (i.math) e.append(mathView(i.xml)); else if (i.hr) { e.className = 'hr'; }
      else if (i.src) { const img = h('img', { alt: i.text || '', style: { width: px(i.w || 100), height: px(i.h || 100) } }); e.append(img); picture(img, i.src); }
      else { e.append(i.text === '\t' ? ' ' : i.text || ''); if (i.font && !/wingdings|symbol|webdings/i.test(i.font)) e.style.fontFamily = face(i.font); else if (i.font) { e.style.fontFamily = face(i.font); } if (i.w) { Object.assign(e.style, { width: px(i.w), minHeight: px(i.h || 0), background: i.fill || '' }); if (i.float) e.classList.add('float'); e.dataset.tip = 'Kept as it is in the file'; } }
    }
    else { e = atom('mark'); if (i.xml === '<w:footnoteRef/>' || i.xml === '<w:endnoteRef/>') { e.className = 'noteref'; runStyle(e.style, i.f, look, 'x'); } if (i.bm) e.dataset.bm = i.bm; }
    if (e.style.getPropertyValue('--va')) e.classList.add('va'); if (e.classList.contains('inline')) sit(e, i, look.base);
    if (i.f.cm) { e.classList.add('cmt'); e.dataset.cm = i.f.cm.join(' '); } if (i.f.del) e.classList.add('gone'); else if (i.f.ins) e.classList.add('fresh');
    return e;
  }
  /** A picture in the line: wider line spacing adds above it what it adds above text. A line of an exact height shows only its lower part. */
  function sit(e, i, b) {
    if (b.rule === 'exact') { const top = Math.max(0, b.L - b.m.deep - b.c), hh = i.h * PX; if (hh > top) { e.style.marginTop = top - hh + 'px'; e.style.clipPath = `inset(${hh - top}px -9px -9px)`; } }
    else e.style.marginTop = (b.rule ? b.only ? Math.max(0, b.L - i.h * PX) : 0 : (b.line - 1) * b.m.h - (b.only ? 0 : b.c)) + 'px';
  }
  /** A picture or shape that was put somewhere by hand. Beside text it keeps its distance from the margin and from the top of its paragraph. */
  function placeFree(e, i, look, n) {
    if (i.z && i.wrap !== 'inline') e.style.zIndex = i.wrap === 'behind' ? Math.min(-1, i.z - 2e9) : Math.min(2e9, 2 + i.z);
    if (i.wrap === 'front' || i.wrap === 'behind') { e.style.left = `calc(var(--ml, 0px) * ${i.hf === 'page' ? -1 : 0} + ${px(i.x || 0)})`; e.style.top = px(i.y || 0); return; }
    if (i.wrap !== 'left' && i.wrap !== 'right' || i.ha || i.x === undefined || i.x === null || n) return;
    const { left = 0, right = 0 } = look.pp, y = Math.max(0, i.y || 0), side = px(9);
    if (i.wrap === 'left') { e.style.marginLeft = px(Math.max(0, i.x - left)); e.style.shapeOutside = `inset(${px(y)} 0 0 0)`; }
    else { e.style.marginRight = `max(0px, calc(100% - ${px(i.x + i.w - left)}))`; e.style.shapeOutside = `inset(${px(y)} 0 0 0)`; }
    e.style.marginTop = px(y); void right; void side;
  }
  function shapeArt(i) {
    const line = Shapes.isLine(i.geo), NS = 'http://www.w3.org/2000/svg', W = Math.max(i.w * PX, .01), H = Math.max(i.h * PX, .01), s = document.createElementNS(NS, 'svg'), bw = (i.bw || 1) * PX;
    s.setAttribute('class', 'art'); s.setAttribute('width', W); s.setAttribute('height', H); s.setAttribute('viewBox', `0 0 ${W} ${H}`);
    const add = (d, fill, line_) => { const p = document.createElementNS(NS, 'path'); p.setAttribute('d', d); p.setAttribute('fill', fill); p.setAttribute('stroke', line_ || 'none'); p.setAttribute('stroke-width', bw); s.append(p); };
    for (const p of Shapes.paths({ name: Shapes.known(i.geo) ? i.geo : 'rect', adj: i.adj }, W, H)) add(p.d, line || p.fill === false ? 'none' : i.fill || 'none', p.line === false ? null : i.bc);
    if (line && i.bc) for (const [on, x, y, a] of [[i.tail, W, H, Math.atan2(H, W)], [i.head, 0, 0, Math.atan2(-H, -W)]]) if (on) { const L = 4 + bw * 3, c = Math.cos(a), t = Math.sin(a), q = (u, w) => `${x - u * c - w * t} ${y - u * t + w * c}`; add(`M${x} ${y}L${q(L, L * .45)}L${q(L, -L * .45)}Z`, i.bc, null); }
    if (i.fh || i.fv) s.style.transform = `scale(${i.fh ? -1 : 1}, ${i.fv ? -1 : 1})`;
    return s;
  }
  function drawShape(e, i) {
    e.style.width = px(i.w); e.style.minHeight = px(i.h); if (i.rot) e.style.rotate = i.rot + 'deg'; e.shape = i;
    e.append(shapeArt(!alive && grown.has(i.box) ? { ...i, h: grown.get(i.box) } : i)); if (Shapes.isLine(i.geo) || !i.box) return;
    const t = Shapes.textBox({ name: i.geo, adj: i.adj }, i.w, i.h), pad = i.pad || [3.6, 7.2, 3.6, 7.2], b = h('div', { class: 'sbox', style: { minHeight: px(i.h), padding: `${px(t[1] * i.h + pad[0])} ${px((1 - t[2]) * i.w + pad[1])} ${px((1 - t[3]) * i.h + pad[2])} ${px(t[0] * i.w + pad[3])}`, justifyContent: { ctr: 'center', b: 'flex-end' }[i.va] || '', color: i.ink || '' } });
    b.append(...drawBlocks(D.box?.[i.box] || [], null, alive)); b.skip = true; e.append(b);
    if (alive) { b.contentEditable = 'true'; b.spellcheck = settings.spell; b.box = i.box; boxes.set(i.box, b); }
  }
  /** The outline of a box follows its text when that needs more room. */
  function fitArt() {
    for (const [id, b] of boxes) {
      const e = b.isConnected && b.closest('.shp'), art = e && e.querySelector('.art'); if (!art) continue;
      const H = b.offsetHeight, i = e.shape; if (H > i.h * PX + 1) grown.set(id, H / PX); else grown.delete(id);
      const want = grown.get(id) || i.h; if (Math.abs(want * PX - art.getAttribute('height')) > 1) art.replaceWith(shapeArt({ ...i, h: want }));
    }
  }
  /** After typing in a text box only its own paragraphs change. A box that grew moves the text around it. */
  function patchBoxes() {
    const was = drawn?.box || {}; let any = false;
    for (const [id, b] of boxes) {
      if (!b.isConnected || !index().boxes.has(id)) { if (!index().boxes.has(id)) boxes.delete(id); continue; }
      const old = was[id], now = D.box[id]; if (old === now || b.shown === now) continue; const tall = b.offsetHeight; b.shown = now; typedIn.add(id);
      if (old && old.length === now.length && now.every((x, k) => x.id === old[k].id && x.t === 'p' && x.pp === old[k].pp && els.get(x.id)?.el.isConnected)) now.forEach((x, k) => { if (x !== old[k]) patchPara(els.get(x.id), x); });
      else { old?.forEach(x => { if (!at(x.id)) forget(x); }); b.replaceChildren(...drawBlocks(now, null, true)); }
      any = true; const e = b.closest('.shp'); if (b.offsetHeight === tall || e.classList.contains('front') || e.classList.contains('behind')) continue;
      const path = index().at.get(index().boxes.get(id)).path, r = path[0] === 'body' && recs.get(D.body[path[1]].id); if (r) { r.h = null; r.old = null; r.lines = null; r.near = true; if (r.gapKey !== '[]') r.gapKey = ''; }
    }
    return any;
  }
  const skip = (tag, cls) => { const e = h(tag, { class: cls }); e.skip = true; return e; };
  function fill(el, p, look) {
    el.replaceChildren(...p.c.map((i, n) => item(i, look, p, p.c, n)));
    const last = p.c[p.c.length - 1], open = !last || last.s === undefined || last.s.endsWith('\n');
    // An empty last line is as high as the paragraph mark.
    if (open) { const m = look.base.mark, b = look.base, end = last?.s !== undefined && (m.font !== b.font || m.size !== b.size), br = skip(end ? 'span' : 'br', end ? 'endbr' : ''); if (end) { place(br.style, m, b); br.append(h('br')); } el.append(br); }
    el.tabs = p.c.some(i => i.s?.includes('\t')); el.floats = p.c.some(i => i.wrap === 'left' || i.wrap === 'right' || i.float);
  }
  const edge = b => !b || b.v === 'none' || b.v === 'nil' ? 'none' : `${Math.max(b.s * PX, .75)}px ${{ double: 'double', dotted: 'dotted', dashed: 'dashed', dashSmallGap: 'dashed', dotDash: 'dashed' }[b.v] || 'solid'} ${b.c || '#000'}`;
  /** The width of a table line on screen, in whole pixels of the display. */
  const drawn1 = b => { if (edge(b) === 'none') return 0; const k = devicePixelRatio || 1; return Math.max(1, Math.floor(Math.max(b.s * PX, .75) * k)) / k; };
  function dress(el, p, look) {
    const { pp, rp } = look, st = el.style, b = look.base = baseOf(p, look), first = pp.first || 0;
    const keep = ['--x0', '--x1', '--ml'].map(k => [k, st.getPropertyValue(k)]); st.cssText = ''; for (const [k, v] of keep) if (v) st.setProperty(k, v);
    st.fontFamily = face(b.font || 'Times New Roman'); st.fontSize = px(b.size || 10); kerned(st, b.pairs); st.fontWeight = rp.b ? '700' : '400'; st.fontStyle = rp.i ? 'italic' : 'normal'; st.color = rp.color && rp.color !== 'auto' ? rp.color : '';
    if (rp.caps) st.textTransform = 'uppercase'; if (rp.smallCaps) st.fontVariantCaps = 'small-caps'; if (rp.sp) st.letterSpacing = px(rp.sp);
    st.lineHeight = b.only && b.rule !== 'exact' ? '0' : b.rule ? b.L + 'px' : String(+(ratio(b.font || 'Times New Roman') * b.line).toFixed(4)); if (b.rule === 'exact' || b.only) st.minHeight = '0';
    st.textAlign = pp.align === 'justify' ? 'justify' : pp.align || 'left'; if (pp.bidi) st.direction = 'rtl';
    st.marginLeft = `calc(var(--x0) + ${px(pp.left || 0)})`; st.marginRight = `calc(var(--x1) + ${px(pp.right || 0)})`; st.textIndent = px(first);
    if (pp.shd && pp.shd !== 'none') st.backgroundColor = pp.shd; const bars = (pp.tabs || []).filter(t => t.v === 'bar'); if (bars.length) st.background = [...bars.map(t => `linear-gradient(currentColor, currentColor) ${px(t.p - (pp.left || 0))} 0 / 1px 100% no-repeat`), ...(pp.shd && pp.shd !== 'none' ? [`linear-gradient(${pp.shd}, ${pp.shd})`] : [])].join(', ');
    if (pp.bdr) for (const [s, S] of [['top', 'Top'], ['bottom', 'Bottom'], ['left', 'Left'], ['right', 'Right']]) if (pp.bdr[s]) { const e = edge(pp.bdr[s]); if (e !== 'none') { st['border' + S] = e; const g = (pp.bdr[s].p || 0) * PX; st['padding' + S] = g + 'px'; if (s === 'left' || s === 'right') st['margin' + S] = `calc(var(--x${s === 'left' ? 0 : 1}) + ${px(pp[s] || 0)} - ${g}px)`; } }
    el.className = 'p' + (pp.mi ? ' newmark' : '') + (pp.md ? ' delmark' : '') + (pp.nohyph ? ' nohyph' : '') + (/^heading/i.test(styleOf(p.pp.style)?.name || '') ? ' head' : ''); el.lang = rp.lang || '';
  }
  function number(el, n, look) {
    if (el.num === (n && n.text) && el.numLv === n?.lv) return false;
    el.num = n && n.text; el.numLv = n?.lv; if (!n) { delete el.dataset.num; return true; }
    const { pp, base: b } = look, r = { ...b.mark, ...n.lv.rp }, hang = -(pp.first || 0);
    el.dataset.num = n.text; const st = el.style;
    st.setProperty('--nw', hang > 0 ? px(hang) : 'auto'); st.setProperty('--nf', n.lv.fmt === 'bullet' && !/^(arial|courier|segoe)/i.test(r.font || '') ? '"Segoe UI Symbol"' : r.font ? `"${r.font}"` : 'inherit'); st.setProperty('--nc', r.color && r.color !== 'auto' ? r.color : 'inherit'); st.setProperty('--nb', r.b ? '700' : '400'); st.setProperty('--ni', r.i ? 'italic' : 'normal'); st.setProperty('--ns', px(r.size || 10));
    // The number makes the first line higher when it stands higher than the text, never deeper.
    const fam = st.getPropertyValue('--nf'), own = metrics(r.font || 'Times New Roman', r.size || 10), drawn_ = metrics(r.font || 'Times New Roman', r.size || 10, fam), top = b.rule === 'exact' ? 0 : own.h - own.deep + (b.rule ? 0 : (b.line - 1) * b.m.h) - b.c, room = Math.max(0, Math.floor(top - drawn_.a)), L = drawn_.a + drawn_.d + 2 * room;
    st.setProperty('--nl', L + 'px'); st.setProperty('--nd', -drawn_.d - room + 'px'); st.setProperty('--np', (top - drawn_.a - room).toFixed(3) + 'px');
    el.dataset.numfit = hang > 0 ? 'hang' : 'free';
    return true;
  }
  /** Makes a paragraph. `live` ones can hold the caret; the rest are copies, as in headers on other pages. */
  function drawPara(p, ctx, live = true) {
    const el = h('div'), look = effective(p, { ctx }), was = alive; alive = live; dress(el, p, look); fill(el, p, look); alive = was;
    if (live) { el.pid = p.id; els.set(p.id, { el, p, look, ctx }); }
    return el;
  }
  /** Changes a paragraph on screen. Plain typing only touches the text that changed, which keeps the spelling marks steady. */
  function patchPara(r, p, restyled) {
    const { el } = r, old = r.p; unsplit(el);
    const same_ = !restyled && old.pp === p.pp && old.m === p.m && baseOf(p, r.look).key === r.look.base.key; if (!same_) { const num = [el.num, el.numLv]; r.look = effective(p, { ctx: r.ctx }); const mt = el.style.marginTop; dress(el, p, r.look); el.num = undefined; if (num[1]) number(el, { text: num[0], lv: num[1] }, r.look); else delete el.dataset.num; el.style.marginTop = mt; }
    const same = same_ && old.c.length === p.c.length && old.c.length && old.c.every((i, n) => i === p.c[n] || i.s !== undefined && p.c[n].s !== undefined && i.f === p.c[n].f && !/[\t\n]/.test(i.s + p.c[n].s) && blank(i.s) === blank(p.c[n].s));
    if (same && !el.querySelector(':scope > br, :scope > .endbr')) old.c.forEach((i, n) => {
      const q = p.c[n]; if (i === q) return;
      const t = el.childNodes[n].firstChild; if (!t) { el.childNodes[n].append(q.s); return; }
      let a = 0, z = 0; const x = i.s, y = q.s; while (a < x.length && x[a] === y[a]) a++; while (z < x.length - a && z < y.length - a && x[x.length - 1 - z] === y[y.length - 1 - z]) z++;
      t.replaceData(a, x.length - a - z, y.slice(a, y.length - z));
    }); else if (old.c !== p.c || !same_) fill(el, p, r.look);
    r.p = p;
  }

  // ---- Tables ----
  function drawTable(t, live = true) {
    const table = h('table', { class: 'tbl' }), map = cellMap(t), sum = t.grid.reduce((a, b) => a + b, 0) || 450, body = h('tbody'); table.tid = live ? t.id : undefined;
    const pct = t.tp.w?.pct, st = table.style, all = cellStyle(t, 0, 0);
    const side = Math.max(drawn1(all.tb.left), drawn1(all.tb.right)); st.setProperty('--tw', pct ? pct + '%' : sum * PX + side + 'px'); if (t.tp.align === 'center') table.classList.add('mid'); else if (t.tp.align === 'right') table.classList.add('end');
    const mar = { left: 5.4, right: 5.4, top: 0, bottom: 0, ...all.mar, ...t.tp.mar }; if (!t.tp.align || t.tp.align === 'left') st.setProperty('--ti', ((t.tp.ind || 0) - (t.tp.ind === undefined ? mar.left : 0)) * PX - side / 2 + 'px');
    table.append(h('colgroup', {}, t.grid.map(g => h('col', { style: { width: g / sum * 100 + '%' } }))), body);
    t.rows.forEach((row, r) => {
      const tr = h('tr'); if (row.rp.h) tr.style.height = px(row.rp.h); if (row.rp.del) tr.className = 'gone'; if (row.rp.ins) tr.className = 'added'; if (row.rp.gb) tr.append(Object.assign(h('td', { colSpan: row.rp.gb, class: 'void' }), { skip: true }));
      for (const m of map) if (m.r === r && !m.under) {
        const s = cellStyle(t, r, m.c), td = h('td', { colSpan: m.span, rowSpan: m.down }), b = m.x.cp.bdr || {}, x = td.style, pad = { ...mar, ...m.x.cp.mar }, fill = m.x.cp.shd ?? s.shd;
        td.cell = { t: t.id, r, c: m.c, m };
        const pickEdge = (own, cond, inner) => own ?? cond ?? inner;
        const T = pickEdge(b.top, s.cb.top, r === 0 ? s.tb.top : s.cb.insideH ?? s.tb.insideH), L = pickEdge(b.left, s.cb.left, m.col === 0 ? s.tb.left : s.cb.insideV ?? s.tb.insideV), R = pickEdge(b.right, s.cb.right, m.col + m.span === t.grid.length ? s.tb.right : s.cb.insideV ?? s.tb.insideV); x.borderTop = edge(T); x.borderBottom = edge(pickEdge(b.bottom, s.cb.bottom, r + m.down === t.rows.length ? s.tb.bottom : s.cb.insideH ?? s.tb.insideH));
        x.borderLeft = edge(L); x.borderRight = edge(R);
        if (['Top', 'Bottom', 'Left', 'Right'].some(s => x['border' + s + 'Style'] === 'none')) td.classList.add('bare');
        // In Word the lines take no room from the text beside them.
        x.padding = `${px(pad.top)} ${Math.max(0, pad.right * PX - drawn1(R) / 2)}px ${px(pad.bottom)} ${Math.max(0, pad.left * PX - drawn1(L) / 2)}px`; x.verticalAlign = { center: 'middle', bottom: 'bottom' }[m.x.cp.va || s.va] || 'top'; if (fill && fill !== 'none') x.backgroundColor = fill;
        if (/tbRl/.test(m.x.cp.dir || '')) x.writingMode = 'vertical-rl'; else if (/btLr/.test(m.x.cp.dir || '')) x.writingMode = 'sideways-lr';
        td.append(...drawBlocks(m.x.c, s, live)); tr.append(td); const thick = drawn1(T) - (drawn1(T) && T.s * PX), end = td.lastChild; if (thick > 0 && end) end.style.marginBottom = parseFloat(end.style.marginBottom || 0) - thick + 'px';
      }
      body.append(tr);
    });
    return table;
  }
  /** Blocks one under the other with their spacing, for cells, headers and notes. */
  function drawBlocks(blocks, ctx, live) { const out = blocks.map(b => b.t === 'p' ? drawPara(b, ctx, live) : b.t === 't' ? drawTable(b, live) : drawKept(b)); space(blocks, out, ctx); return out; }
  function drawKept(b) { const e = h('div', { class: 'kept', contenteditable: 'false', 'data-tip': 'Pagewell keeps this part of the file as it is' }, b.text || 'Content from another program'); e.skip = true; return e; }
  function space(blocks, nodes, ctx) { let after = 0, prev = null; blocks.forEach((b, i) => { const pp = b.t === 'p' ? (els.get(b.id)?.look || effective(b, { ctx })).pp : {}; nodes[i].style.marginTop = px(gapBetween(prev, b, after, pp)); after = pp.after || 0; prev = b; }); if (nodes.length) nodes[nodes.length - 1].style.marginBottom = px(after); }
  function gapBetween(prev, b, after, pp) { const same = prev && prev.t === 'p' && b.t === 'p' && (prev.pp.style || '') === (b.pp.style || ''); return Math.max(same && pp.ctx ? 0 : pp.before || 0, same && after && (els.get(prev.id)?.look.pp.ctx) ? 0 : after); } // The larger gap counts, as in Word.

  // ---- Keeping the screen in step with the model ----
  function patchTable(r, t) {
    const a = r.block, shape = x => x.rows.length === t.rows.length && x.grid === t.grid && x.tp === t.tp && x.rows.every((row, i) => row.rp === t.rows[i].rp && row.cells.length === t.rows[i].cells.length && row.cells.every((c, j) => c.cp === t.rows[i].cells[j].cp && c.c.length === t.rows[i].cells[j].c.length && c.c.every((b, k) => b === t.rows[i].cells[j].c[k] || b.t === 'p' && b.id === t.rows[i].cells[j].c[k].id && b.pp === t.rows[i].cells[j].c[k].pp)));
    if (!shape(a)) return false;
    t.rows.forEach((row, i) => { if (row !== a.rows[i]) row.cells.forEach((c, j) => { if (c !== a.rows[i].cells[j]) c.c.forEach((b, k) => { const e = els.get(b.id); if (e && b !== a.rows[i].cells[j].c[k]) patchPara(e, b); }); }); });
    return true;
  }
  function forget(b) { if (b.t === 'p') els.delete(b.id); else if (b.t === 't') for (const r of b.rows) for (const c of r.cells) c.c.forEach(forget); }
  function draw(b) { const el = b.t === 'p' ? drawPara(b) : b.t === 't' ? drawTable(b) : drawKept(b); el.bid = b.id; return el; }
  function update({ all = false } = {}) {
    if (!flow) return; document.body.classList.toggle('hyph', !!D.settings.hyph); if (!all && drawn && SHAPING.some(k => drawn.settings[k] !== D.settings[k])) return redraw();
    const restyled = all || lastStyles !== D.styles || drawn?.defaults !== D.defaults || drawn?.nums !== D.nums; lastStyles = D.styles;
    if (drawn?.sect !== D.sect || drawn?.fn !== D.fn || drawn?.en !== D.en) noteCache.clear();
    const keep = new Set();
    for (const b of D.body) {
      keep.add(b.id); let r = recs.get(b.id);
      if (!r) { recs.set(b.id, r = { block: b, el: draw(b) }); }
      else if (r.block !== b || restyled) {
        if (b.t === 'p') { const wasFloat = r.el.floats; patchPara(els.get(b.id), b, restyled); r.near = wasFloat || r.el.floats; }
        else if (b.t === 't' && !restyled && patchTable(r, b)) unsplitTable(r.el);
        else { forget(r.block); const el = draw(b); r.el.replaceWith(el); r.el = el; r.gapKey = ''; r.top = null; r.xkey = null; }
        if (b.t === 'p' && r.gapKey !== '[]') r.gapKey = ''; r.block = b; r.old = r.h; r.h = null; r.lines = null;
      }
    }
    for (const [id, r] of recs) if (!keep.has(id)) { r.el.remove(); if (!at(id) || r.block.t !== 'p') forget(r.block); recs.delete(id); }
    for (const b of D.body) if (b.t === 't') for (const e of index().list) if (e.path[0] === 'body' && e.cell && !els.has(e.id)) { const r = recs.get(D.body[e.path[1]].id); if (r && e.path[0] === 'body') { const el = draw(r.block); r.el.replaceWith(el); r.el = el; r.h = null; r.gapKey = ''; r.top = null; r.xkey = null; } }
    patchBoxes();
    secs = sections(); order();
    const now = labels(); for (const [id, e] of els) { const n = now.get(id); if (number(e.el, n, e.look)) { const t = index().at.get(id); if (t && t.path[0] === 'body') { const r = recs.get(D.body[t.path[1]].id); if (r) { r.h = null; r.lines = null; } } } }
    numbers = now; noteNumbers();
    const before = drawn; drawn = D; layout(before); fitArt(); if (boxes.size) tabs([...flow.querySelectorAll('.sbox .p')].filter(p => p.tabs));
  }
  /** Puts the blocks in order, those of a section with columns inside a box of its own. */
  function order() {
    let k = flow.firstChild;
    const put = el => { if (k === el) k = k.nextSibling; else flow.insertBefore(el, k); };
    const taken = new Set();
    for (const s of secs) {
      const l = D.body.slice(s.from, s.to).map(b => recs.get(b.id).el); if (!(s.s.cols > 1 && mode === 'print')) { l.forEach(put); continue; }
      const box = l.map(e => e.closest('.cols')).find(b => b && !taken.has(b)) || h('div', { class: 'cols' }); taken.add(box); put(box); for (const e of l) if (!box.contains(e)) { if (k === e) k = e.nextSibling; box.append(e); }
    }
    while (k) { const n = k.nextSibling; if (k !== flow.lastChild || !k.contains(document.activeElement)) k.remove(); k = n; }
  }

  // ---- Page breaks ----
  const rect = e => { const r = e.getBoundingClientRect(); return { top: r.top / zoom, bottom: r.bottom / zoom, height: r.height / zoom, left: r.left / zoom, right: r.right / zoom, width: r.width / zoom }; };
  function unsplit(el) { joinFrags(el, 0); const g = el.querySelectorAll('.gap'); if (g.length) { g.forEach(x => x.remove()); el.normalize(); } for (const b of el.querySelectorAll('.br.mid')) b.style.height = ''; el.gapped = false; }
  /** Text that goes on in another column stands in a piece of its paragraph. This puts the pieces from number `keep` on back. */
  function joinFrags(el, keep) {
    const l = [...el.querySelectorAll(':scope > .frag')]; if (!l.length) return;
    while (l.length > keep) { const f = l.pop(), to = l[l.length - 1], prev = to ? to.lastChild : f.previousSibling; if (f.half && prev) { prev.append(...f.firstChild.childNodes); f.firstChild.remove(); prev.normalize(); } if (to) { to.append(...f.childNodes); f.remove(); to.style.textAlignLast = ''; } else f.replaceWith(...f.childNodes); }
    if (!keep) { el.classList.remove('cut'); el.style.textAlignLast = ''; }
  }
  function cutPara(r, piece, o, level) {
    let [n, q] = toDom(r.block.id, o, true); while (n !== piece && q === 0) { q = [...n.parentNode.childNodes].indexOf(n); n = n.parentNode; }
    const g = document.createRange(), f = h('span', { class: 'frag' }); g.setStart(n, q); g.setEnd(piece, piece.childNodes.length); f.half = n !== piece; f.append(g.extractContents()); f.look = els.get(r.block.id).look; r.el.append(f);
    piece.style.textAlignLast = level && f.look.pp.align === 'justify' ? 'justify' : ''; r.el.classList.add('cut'); r.el.gapped = true;
  }
  /** The same for the rows of a table: the rest stands in a second table, with the header rows again. */
  function cutRows(el, piece, n, heads) {
    const t = piece.cloneNode(false), body = h('tbody'), rows = [...piece.rows], first = piece === el ? rows.slice(0, heads) : rows.filter(x => x.classList.contains('gaprow')); t.tid = el.tid; t.style.marginTop = '0px';
    for (const x of first) { const c = x.cloneNode(true); c.className = 'gaprow again'; c.contentEditable = 'false'; c.skip = true; body.append(c); } body.append(...rows.slice(n)); t.append(piece.querySelector(':scope > colgroup').cloneNode(true), body); (el.tails ||= []).push(t); return el.tails.length;
  }
  function joinRows(el, keep) { const l = el.tails || []; while (l.length > keep) { const t = l.pop(), to = l[l.length - 1] || el; t.querySelectorAll(':scope > tbody > tr.gaprow').forEach(x => x.remove()); to.tBodies[0].append(...t.tBodies[0].rows); t.remove(); } }
  function unsplitTable(el) { joinRows(el, 0); el.querySelectorAll('.headagain').forEach(x => x.remove()); el.querySelectorAll('tr.gaprow').forEach(x => x.remove()); el.querySelectorAll('.p').forEach(p => { if (p.gapped) unsplit(p); if (p.pushed) { p.style.marginTop = p.pushed; p.pushed = null; } }); }
  // One range for measuring: every range that is still around makes each change to the text slower.
  const probe = document.createRange();
  /** The lines of a paragraph: [{bottom: its lower edge from the top of the paragraph, y}] */
  function linesOf(r) {
    if (r.lines) return r.lines;
    const el = r.el; if (el.gapped) { unsplit(el); r.gapKey = ''; }
    const box = rect(el), range = probe; const rects = !el.querySelector(':scope > .img') ? (range.selectNodeContents(el), [...range.getClientRects()]) : [...el.childNodes].flatMap(n => { if (n.classList?.contains('img')) return n.classList.contains('inline') || n.classList.contains('center') ? [n.getBoundingClientRect()] : []; range.selectNode(n); return [...range.getClientRects()]; }); // What floats has no line of its own.
    const out = []; let cur = null;
    // A range lists the boxes of spans and of their text apart, so they are put in order first.
    for (const q of rects.sort((a, b) => a.top - b.top)) { const t = q.top / zoom - box.top, b = q.bottom / zoom - box.top; if (!cur || t >= cur.b - 3) out.push(cur = { t, b }); else { cur.b = Math.max(cur.b, b); cur.t = Math.min(cur.t, t); } }
    const b = els.get(r.block.id)?.look.base, plain = b && !b.rule && !b.only && !el.querySelector('.img, .math, .obj, .br');
    out.forEach((l, i) => { l.edge = i === out.length - 1 ? box.height : plain ? Math.min(l.b + b.edge, out[i + 1].b) : (l.b + out[i + 1].t) / 2; });
    return r.lines = out.length ? out : [{ t: 0, b: box.height, edge: box.height }];
  }
  // Numbers beside the lines, for sections that ask for them. They wait until typing pauses.
  let lineTimer = null;
  function numberLines(now) {
    clearTimeout(lineTimer); lineTimer = null; const any = mode === 'print' && secs.some(s => s.s.ln); if (!any && !sheets.querySelector('.ln')) return; if (!now) { lineTimer = setTimeout(() => numberLines(true), 200); return; }
    sheets.querySelectorAll('.ln').forEach(e => e.remove()); if (!any) return; const base = rect(paper), range = document.createRange(), f = D.defaults.rp; let n = null, page = -1;
    for (const s of secs) {
      const l = s.s.ln; if (!l) continue; if (n === null || l.re === 'newSection') n = l.start - 1; const cols = s.isCols ? colsOf(s.s) : [{ x: 0 }];
      for (let i = s.from; i < s.to; i++) {
        const b = D.body[i], r = b.t === 'p' && recs.get(b.id); if (!r || ppOf(r).noln) continue; const lines = [];
        const rects = [...r.el.childNodes].flatMap(q => { if (q.classList?.contains('img')) return q.classList.contains('inline') ? [q.getBoundingClientRect()] : []; if (q.classList?.contains('gap')) return []; range.selectNodeContents(q); const l = [...range.getClientRects()]; return l.length ? l : q.getBoundingClientRect ? [q.getBoundingClientRect()] : []; }).filter(q => q.height > 1);
        if (!rects.length) rects.push(r.el.getBoundingClientRect());
        for (const q of rects) { const t = q.top / zoom - base.top, z = q.bottom / zoom - base.top, c = Math.max(0, cols.findLastIndex(c => c.x * PX <= q.left / zoom - base.left - s.x[0] + 2)), k = Math.max(0, pages.findLastIndex(p => p.top <= t + 2)), m = lines.find(x => x.c === c && t < x.b - 3 && z > x.t + 3); if (m) { m.t = Math.min(m.t, t); m.b = Math.max(m.b, z); } else lines.push({ t, b: z, c, k }); }
        for (const q of lines.sort((a, b) => a.k - b.k || a.c - b.c || a.t - b.t)) {
          const k = q.k, p = pages[k]; if (l.re === 'newPage' && k !== page) n = l.start - 1; page = k; n++; if (n % l.by) continue;
          sheets.children[k]?.append(h('div', { class: 'ln', style: { top: q.t - p.top + 'px', height: q.b - q.t + 'px', lineHeight: q.b - q.t + 'px', right: p.W - (s.x[0] - p.left) - cols[q.c].x * PX + (l.dist || (cols.length > 1 ? 9 : 18)) * PX + 'px', fontFamily: face(f.font || 'Times New Roman'), fontSize: px(f.size || 10) } }, String(n)));
        }
      }
    }
  }

  /** Offset of the first character on line k. */
  function lineStart(r, k, lo = 0) {
    const l = r.lines[k]; if (l.at !== undefined) return l.at; const top = rect(r.el).top, n = size(r.block.c); let hi = n;
    while (lo < hi) { const mid = lo + hi >> 1, y = charTop(r.block.id, mid); if (y === null || (y - top) >= l.t - 2 && y - top >= (r.lines[k - 1]?.b ?? 0) - 4) hi = mid; else lo = mid + 1; }
    return l.at = lo;
  }
  function charTop(id, o) { const it = nodeAt(els.get(id).el, o); if (it?.classList.contains('br')) return rect(it).top; const a = toDom(id, o, true), b = toDom(id, o + 1); if (!a || !b) return null; const g = probe; try { g.setStart(a[0], a[1]); g.setEnd(b[0], b[1]); } catch { return null; } const q = [...g.getClientRects()].pop(); return q ? q.top / zoom : null; }

  function geometry(sec, nth, count) {
    const { s } = sec, first = s.title && nth === 0, even = D.settings.evenOdd && count % 2 === 0, kind = first ? 'first' : even ? 'even' : 'default';
    const hdr = sec.hdr[kind], ftr = sec.ftr[kind], W = s.w * PX, H = s.h * PX, ml = (s.ml + (s.gut || 0)) * PX, mr = s.mr * PX, width = Math.max(40, W - ml - mr);
    const hh = hdr ? hfHeight(hdr, width) : 0, fh = ftr ? hfHeight(ftr, width) : 0;
    return { kind, hdr, ftr, W, H, ml, mr, width, mt: s.mt < 0 ? -s.mt * PX : Math.max(s.mt * PX, hh ? s.hd * PX + hh : 0), mb: s.mb < 0 ? -s.mb * PX : Math.max(s.mb * PX, fh ? s.fd * PX + fh : 0) };
  }
  const hfCache = new Map();
  function hfHeight(key, width) {
    const b = D.hf[key]; if (!b) return 0; const c = hfCache.get(key); if (c && c.b === b && c.width === width && c.st === D.styles) return c.h;
    const box = h('div', { class: 'still', style: { width: width + 'px' } }, drawBlocks(b, null, false)); off.append(box); tabs([...box.querySelectorAll('.p')]); const hh = rect(box).height; box.remove(); hfCache.set(key, { b, width, st: D.styles, h: hh }); return hh;
  }
  const noteCache = new Map();
  function noteHeight(kind, id, width) { const k = kind + id + ':' + width; if (!noteCache.has(k)) { const box = h('div', { class: 'still', style: { width: width + 'px' } }, drawBlocks(D[kind][id] || [], null, false)); off.append(box); noteCache.set(k, rect(box).height); box.remove(); } return noteCache.get(k); }

  /** Typing inside a paragraph that stays as tall as it was moves nothing else, so the pages can stay. */
  function quick(before, list, dirty) {
    if (!before || !pages.length || !dirty.length || dirty.length > 3 || hfEdit || before.body.length !== D.body.length || ["sect", "hf", "fn", "en", "styles", "defaults", "nums", "settings", "bg", "theme", "props"].some(k => before[k] !== D[k])) return false;
    if (dirty.some(r => r.old == null || r.block.t !== "p" || r.gapKey !== "[]" || r.el.floats || r.block.c.some(i => i.k === "note" || i.k === "br" || i.k === "fld")) || before.body.some((b, i) => b !== D.body[i] && (b.id !== D.body[i].id || b.pp !== D.body[i].pp || b.sect !== D.body[i].sect || b.c.some(x => x.k === "note" || x.k === "br")))) return false;
    tabs(dirty.filter(r => r.el.tabs).map(r => r.el)); for (const r of dirty) { const now = rect(r.el).height; if (Math.abs(now - r.old) > .02) return false; } for (const r of dirty) { r.h = r.old; r.notes = null; } return true;
  }
  function layout(before, tries = 0) {
    const print = mode === 'print', list = D.body.map(b => recs.get(b.id));
    flow.classList.toggle('web', !print); paper.classList.toggle('web', !print);
    const wide = Math.max(...secs.map(s => s.s.w)) * PX; paper.style.width = print ? wide + 'px' : ''; off.style.width = wide + 'px';
    const bg = D.bg || '#ffffff'; if (paper.style.getPropertyValue('--sheet') !== bg) paper.style.setProperty('--sheet', bg);
    // Side margins, by section
    for (const s of secs) { const x0 = print ? (wide - s.s.w * PX) / 2 + (s.s.ml + (s.s.gut || 0)) * PX : 32, x1 = print ? (wide - s.s.w * PX) / 2 + s.s.mr * PX : 32, key = `${x0} ${x1} ${s.s.cols} ${s.s.gap} ${JSON.stringify(s.s.cw || 0)} ${print}`; const cols = print && s.s.cols > 1;
      for (let i = s.from; i < s.to; i++) { const r = list[i]; if (r.xkey === key) continue; r.xkey = key; r.el.style.setProperty('--x0', cols ? '0px' : x0 + 'px'); r.el.style.setProperty('--x1', cols ? '0px' : x1 + 'px'); r.el.style.setProperty('--ml', s.s.ml * PX + 'px'); r.x = [x0, x1]; r.h = null; r.lines = null; }
      s.x = [x0, x1]; s.isCols = cols; }
    list.forEach((r, i) => { if (r.near) { r.near = false; for (let k = 1; k < 10 && list[i + k]; k++) { list[i + k].h = null; list[i + k].lines = null; } } });
    // Measure what changed. All the writing comes first, so the browser lays out only once.
    const dirty = list.filter(r => r.h == null);
    if (print && quick(before, list, dirty)) { size_(); return; }
    for (const r of dirty) { r.ver = (r.ver || 0) + 1; r.wide = null; if (r.block.t === 't') { unsplitTable(r.el); r.gapKey = ''; } else if (r.el.gapped) { unsplit(r.el); r.gapKey = ''; } }
    tabs(dirty.flatMap(r => r.block.t === 'p' ? r.el.tabs ? [r.el] : [] : r.block.t === 't' ? [...r.el.querySelectorAll('.p')].filter(p => p.tabs) : []));
    for (const r of dirty) { r.h = rect(r.el).height; if (r.block.t === 't') { const top = rect(r.el).top; r.can = null; r.rows = [...r.el.rows].map(tr => { const q = rect(tr); return { tr, top: q.top - top, h: q.height }; }); } r.notes = null; }
    if (!print) { let prev = null, after = 0; list.forEach(r => { const pp = ppOf(r), m = px(gapBetween(prev?.block, r.block, after, pp)); if (r.gapKey) { r.block.t === 't' ? unsplitTable(r.el) : unsplit(r.el); r.gapKey = ''; } if (r.top !== m) r.el.style.marginTop = r.top = m; after = pp.after || 0; prev = r; }); sheets.replaceChildren(); furn.replaceChildren(); pages = [{ n: 1, top: 0 }]; paper.style.height = ''; fields(); size_(); return; }

    const floats = list.some(r => r.el.floats);
    if (!tries) for (const r of list) r.down = 0;
    pages = []; let pg = null, y = 0, limit = 0, fresh = true, bottom = 0, prev = null, after = 0, hard = false, sec, nth = 0, count = 0;
    const newPage = () => {
      const last = pages[pages.length - 1], g = geometry(sec, nth, count + 1), top = last ? last.top + last.H + GAP : 0; count++;
      pages.push(pg = { ...g, sec, top, left: (wide - g.W) / 2, n: count, notes: [], room: 0, i: pages.length }); nth++; y = top + g.mt; limit = top + g.H - g.mb; fresh = true;
    };
    const roomFor = refs => refs.reduce((a, n) => a + noteHeight('fn', n.id, pg.width), pg.notes.length || !refs.length ? 0 : 14);
    const take = refs => { if (!refs.length) return; limit -= roomFor(refs); pg.notes.push(...refs); };
    // The browser keeps lengths in steps of 1/64 px. Counting in the same steps stops the pages from drifting apart.
    const step64 = v => Math.floor(v * 64) / 64;
    const put = (r, top, gaps, end) => { const q = step64(top - bottom + .001), m = q + "px"; r.y = bottom + q; if (r.top !== m) r.el.style.marginTop = r.top = m; const key = JSON.stringify(gaps); if (r.gapKey !== key) { r.gapKey = key; applyGaps(r, gaps); r.real = gaps.length && (gaps.some(g => g.br) || floats) ? rect(r.el).height : null; } if (r.real != null) end = top + r.real; bottom += q + (end - top) - (r.real != null ? [] : gaps).reduce((a, g) => a + (g.h ? g.h - step64(g.h) : 0), 0); y = end; fresh = false; prev = r; };
    secs.forEach((s, si) => {
      const old = sec; sec = s;
      const flows = old && s.s.type === 'continuous' && old.s.w === s.s.w && old.s.h === s.s.h && !hard;
      if (!flows) { nth = 0; if (s.s.pstart !== undefined) count = s.s.pstart - 1; newPage(); if (s.s.type === 'oddPage' && pg.n % 2 === 0 || s.s.type === 'evenPage' && pg.n % 2) newPage(); hard = false; after = 0; prev = null; }
      if (s.isCols) return columns(s);
      for (let i = s.from; i < s.to; i++) {
        const r = list[i], b = r.block, pp = ppOf(r); let top = y + gapBetween(prev?.block, b, after, pp) * PX + r.down;
        after = pp.after || 0;
        if (hard || pp.pageBreak && !fresh) { newPage(); hard = false; top = y + (pp.before || 0) * PX; }
        else if (fresh && pages.length > 1 && prev && !pp.pageBreak) top = y;
        const refs = r.notes ||= notesIn(b);
        if (b.t === 't') { table(r, top, newPage, refs); continue; }
        // Keep a heading with what follows it.
        if (pp.keepNext && !fresh) { let need = r.h, k = i + 1, a = pp.after || 0; while (k < s.to && list[k].block.t === 'p' && ppOf(list[k]).keepNext && need < 500) { const q = ppOf(list[k]); need += Math.max(a, q.before || 0) * PX + list[k].h; a = q.after || 0; k++; } if (k < s.to) { const n = list[k], q = ppOf(n); need += Math.max(a, q.before || 0) * PX + (n.block.t === 't' ? n.rows[0]?.h || 0 : Math.min(n.h, 2 * els.get(n.block.id).look.base.L)); } if (top + need > limit && need < limit - pg.top - pg.mt) { newPage(); top = y; } }
        const breaks = b.c.some((x, n) => x.k === 'br' && x.v === 'page' && n < b.c.length - 1);
        if (!breaks && top + r.h - hang(r) <= limit - roomFor(refs) + .5) { take(refs); put(r, top, [], top + r.h); }
        else if (!breaks && !fresh && (pp.keepLines && r.h < limit - pg.top - pg.mt || top + 12 > limit)) { newPage(); top = y; if (top + r.h - hang(r) <= limit - roomFor(refs) + .5) { take(refs); put(r, top, [], top + r.h); } else split(r, top, pp, refs); }
        else split(r, top, pp, refs);
        if (b.c.length && b.c[b.c.length - 1].k === 'br' && b.c[b.c.length - 1].v === 'page') hard = true;
      }
      function split(r, top, pp, refs) {
        if (r.el.gapped) { unsplit(r.el); r.gapKey = '-'; r.lines = null; }
        const lines = linesOf(r), n = lines.length, gaps = [], widow = pp.widow !== false && n > 1; let from = 0, base = top, shift = 0, noteAt = refs.map(x => { let k = 0; while (k < n - 1 && lineStart(r, k + 1) <= x.o) k++; return k; });
        const mids = []; let o = 0; for (const x of r.block.c) { if (x.k === 'br' && x.v === 'page' && o + 1 < size(r.block.c)) { let k = 0; while (k < n - 1 && lineStart(r, k + 1) <= o) k++; mids.push({ k, o }); } o += len(x); }
        let guard = 0;
        while (guard++ < 300) {
          const stop = mids.find(m => m.k >= from), end = stop ? stop.k : n; let k = from;
          const upTo = q => refs.filter((_, i) => noteAt[i] >= from && noteAt[i] < q);
          while (k < end && base + shift + lines[k].edge - hang(r, lines, k) <= limit - roomFor(upTo(k + 1)) + .5) k++;
          if (k === end) {
            take(upTo(end)); if (!stop) break;
            const ls = stop.k ? lines[stop.k - 1].edge : 0, lh = lines[stop.k].edge - ls, yy = base + shift + ls; newPage(); gaps.push({ at: stop.o, h: y - yy, br: true }); shift += y - yy - lh; from = stop.k + 1; mids.shift(); if (from >= n) break; continue;
          }
          if (widow && !stop) { if (n - k === 1 && k - from > 1) k--; if (k - from === 1 && from === 0 && n > 2) k = 0; else if (k - from < 2 && from === 0 && n <= 3) k = 0; }
          if (k <= from) { if (fresh || from > 0 && gaps.length && guard > 1 && k === from && !(from === 0)) k = from + 1; else if (from === 0) { newPage(); base = y; continue; } if (k >= n) { take(upTo(n)); break; } }
          take(upTo(k)); const yy = base + shift + (k ? lines[k - 1].edge : 0); newPage(); gaps.push({ at: lineStart(r, k), h: y - yy }); shift += y - yy; from = k;
        }
        put(r, base, gaps, base + shift + r.h);
      }
      function table(r, top, newPage, refs) {
        const rows = r.rows, t = r.block, heads = []; for (const x of t.rows) { if (x.rp.head) heads.push(heads.length); else break; } if (heads.length >= rows.length) heads.length = 0;
        const hh = heads.reduce((a, i) => a + rows[i].h, 0), refRow = x => refs.filter(n => n.row === x), key = JSON.stringify([top - pg.top, limit - pg.top, fresh]);
        // A table with rows that go on over pages stays as it is while it starts at the same height and the pages are alike.
        if (r.tall && r.gapKey === 'tall' && !refs.length && r.tall.key === key) {
          const was = { n: pages.length, pg, y, limit, fresh, nth, count }; let base = top, same = true; for (const p of r.tall.pages) { newPage(); if (p.first) base = y; if (y - pg.top !== p.y || limit - pg.top !== p.limit) { same = false; break; } }
          if (same) { const m = base - bottom + 'px'; if (r.top !== m) r.el.style.marginTop = r.top = m; bottom = y = base + r.tall.h; fresh = false; prev = r; return; }
          pages.length = was.n; ({ pg, y, limit, fresh, nth, count } = was);
        }
        const gaps = [], turned = [], again = []; let shift = 0, base = top, tall = false, inCells = 0;
        const turn = first => { newPage(); turned.push({ y: y - pg.top, limit: limit - pg.top, first }); };
        for (let i = 0; i < rows.length; i++) {
          const w = rows[i], need = roomFor(refRow(i)), end = base + shift + w.top + w.h, more = i >= heads.length && !(t.rows[i].rp.cant && w.h > limit - pg.top - pg.mt - hh) ? heads.length : 0;
          if (end > limit - need + .3) {
            const room = limit - need - (base + shift + w.top), full = limit - pg.top - pg.mt - (more ? hh : 0), over = w.h > full;
            // Header rows do not stay behind alone.
            if (more && i === heads.length && !fresh && !gaps.length && !tall && !(!t.rows[i].rp.cant && splits(r, i, room))) { turn(true); base = y; i = -1; continue; }
            if (!t.rows[i].rp.cant && splits(r, i, room) || over && (i === 0 && fresh || room > full - 1)) { cutRow(i, more); continue; }
            if (!(i === 0 && fresh)) brk(i, more);
            if (over) { cutRow(i, more); continue; }
          }
          take(refRow(i));
        }
        function brk(i, more) { const yy = base + shift + rows[i].top; turn(i === 0); if (i === 0) { base = y; return; } const g = y - yy; gaps.push({ row: i, h: g, heads: more }); shift += g + (more ? hh : 0); }
        function cutRow(i, more) {
          if (!tall && r.gapKey !== '') { unsplitTable(r.el); r.gapKey = ''; } tall = true; take(refRow(i));
          const grown = splitRow(r, i, base + shift - inCells, () => { const low = limit, end = pg.top + pg.H; turn(); again.push({ y, i, low, end, start: pg.top, heads: more }); return y + (more ? hh : 0); }, () => limit); shift += grown; inCells += grown;
        }
        if (!tall) { r.tall = null; put(r, base, gaps, base + shift + r.h); return; }
        const m = base - bottom + 'px'; if (r.top !== m) r.el.style.marginTop = r.top = m;
        applyRows(r, gaps, true); const box = rect(r.el), h0 = box.height; bottom = y = base + h0; r.gapKey = 'tall'; r.tall = { key, pages: turned, h: h0 }; fresh = false; prev = r;
        // Where a row goes on: its lines stop at the end of the page, and the header rows stand again on the next one.
        for (const q of again) { const td = rows[q.i].tr.cells[0], spot = skip('div', 'headagain'), line = getComputedStyle(td).borderLeft, copy = r.el.cloneNode(false), body = h('tbody'); spot.contentEditable = 'false'; for (let k = 0; k < heads.length; k++) { const c = rows[k].tr.cloneNode(true); c.className = 'again'; body.append(c); } copy.append(r.el.querySelector(':scope > colgroup').cloneNode(true), body); td.append(spot); const s = rect(spot), at_ = v => v - base + box.top - s.top; for (const [a, z, c] of [[q.low, q.end, 'top'], [q.end, q.start, 'gap'], [q.start, q.y, 'bottom']]) spot.append(h('i', { class: c, style: { left: box.left - s.left - 1 + 'px', width: box.width + 2 + 'px', top: at_(a) + 'px', height: z - a + 'px', borderTop: c === 'top' ? line : '', borderBottom: c === "bottom" && !q.heads ? line : '' } })); if (!q.heads) continue; Object.assign(copy.style, { left: box.left - s.left + 'px', top: at_(q.y) + 'px', margin: '0', width: box.width + 'px' }); spot.append(copy); }
      }
      /** Columns: the blocks of each column stand in a box of their own. A paragraph or table that does not fit goes on in the next one. */
      function columns(s) {
        const items = list.slice(s.from, s.to), N = items.length, pos = colsOf(s.s).map(c => ({ x: c.x * PX, w: c.w * PX })), box = items[0].el.closest('.cols'), next_ = secs[si + 1], last = !next_ || next_.s.type !== 'continuous';
        const lead = i => ppOf(items[i]), start = i => (lead(i).before || 0) * PX, runs = box.runs || [], now = [], used = new Set(); let st = { i: 0, f: 0, at: 0 }, forced = true;
        let top = y + (fresh ? 0 : after * PX); if (!fresh && limit - top < 40) { newPage(); top = y; }
        Object.assign(box.style, { marginLeft: s.x[0] + 'px', width: pg.width + 'px', marginTop: top - bottom + 'px', height: Math.max(20, limit - top) + 'px' });
        // A picture that floats above pushes the columns down.
        if (floats) { const low = rect(box).top - rect(paper).top; if (low > top + 1) { top = low; if (limit - top < 60) { newPage(); top = Math.max(low, y); } box.style.marginTop = top - bottom + 'px'; } }
        const zero = top;
        const back = r => { if (r.block.t === 't') { if (r.el.tails?.length) { joinRows(r.el, 0); r.ver++; } if (r.el.querySelector('tr.gaprow')) unsplitTable(r.el); } else if (r.el.gapped) { unsplit(r.el); r.ver++; } };
        const seen = (r, a, z) => (r.notes ||= notesIn(r.block)).filter(n => (n.row ?? n.o) >= a && (n.row ?? n.o) < z);
        /** Fills one column from `st` on. Returns where the next one starts and how far down this one reaches. */
        const fillCol = (c, p, st, lim, begins) => {
          const T = () => rect(c).top, room = lim - top, kids = [], refs = []; let i = st.i, low = 0, blank = true;
          const done = (next, how) => { while (c.children.length > kids.length) c.lastChild.remove(); return { next, how, low: top + low, kids, refs }; };
          /** How many lines go here, and where the text goes on: null when all of it fits. */
          const share = (r, el, lines, t, at) => {
            const n = lines.length, b = r.block, q = { el, block: b, lines }, pp = ppOf(r); let k = 0, o = 0, stop = null; while (k < n && t + lines[k].edge - hang(r, lines, k) <= room + .5) k++;
            for (const x of b.c) { if (o >= at && x.k === 'br' && (x.v === 'page' || x.v === 'column')) { stop = { o, how: x.v }; break; } o += len(x); }
            if (stop) { let m = 0; while (m < n - 1 && lineStart(q, m + 1, at) <= stop.o) m++; if (k > m) return stop.o + 1 >= size(b.c) ? { k: n, how: stop.how } : { k: m + 1, at: stop.o + 1, how: stop.how }; }
            if (k === n) return { k };
            const fit = k; if (pp.keepLines && !at) k = 0; if (pp.widow !== false) { if (n - k === 1 && k > 1) k--; if (k === 1 && !at) k = 0; }
            if (!k && blank) k = Math.max(1, fit); return k && k < n ? { k, at: lineStart(q, k, at) } : { k };
          };
          if (st.f) {
            const r = items[i];
            if (r.block.t === 'p') {
              if (r.el.querySelectorAll(':scope > .frag').length > st.f) { joinFrags(r.el, st.f); r.ver++; }
              const f = [...r.el.querySelectorAll(':scope > .frag')].pop(), home = r.el.closest('.col'), a = rect(r.el), h0 = rect(home); f.style.left = f.style.top = '0px'; f.style.width = p.w - (a.left - h0.left) - (h0.right - a.right) + 'px';
              const q = rect(f); f.style.left = rect(c).left + a.left - h0.left - q.left + 'px'; f.style.top = T() - q.top + 'px'; if (r.el.tabs && r.wide !== p.w) tabs([f]);
              const lines = linesOf({ el: f, block: r.block }), cut = share(r, f, lines, 0, st.at); refs.push(...seen(r, st.at, cut.at ?? Infinity)); low = lines[Math.min(cut.k, lines.length) - 1].edge;
              const gap = Object.assign(h('div', { class: 'colgap', contenteditable: 'false', style: { height: low + 'px' } }), { skip: true }); c.replaceChildren(gap); kids.push(gap); blank = false;
              if (cut.at !== undefined) { cutPara(r, f, cut.at, !cut.how); return done({ i, f: st.f + 1, at: cut.at }, cut.how); } i++; if (cut.how) return done({ i, f: 0, at: 0 }, cut.how);
            } else { if (r.el.tails.length > st.f) { joinRows(r.el, st.f); r.ver++; } }
          }
          while (i < N) {
            const to = Math.min(N, i + 8), els_ = []; let widths = [], redo = false;
            for (let j = i; j < to; j++) {
              const r = items[j], tail = st.f && j === st.i && r.block.t === 't'; let el = r.el; if (tail) el = r.el.tails[st.f - 1]; else { if (!(r.el.gapped && r.spot && r.lines && r.wide === p.w)) back(r); const n = kids.length + els_.length, m = !n ? begins ? px(lead(j).before || 0) : '0px' : px(gapBetween(items[j - 1]?.block, r.block, j ? lead(j - 1).after || 0 : 0, lead(j))); r.top = null; if (el.style.marginTop !== m) el.style.marginTop = m; if (r.wide !== p.w) { r.wide = p.w; r.lines = null; r.ver++; widths.push(el, ...el.querySelectorAll('.p')); } }
              const n = kids.length + els_.length; if (c.children[n] !== el) c.insertBefore(el, c.children[n] || null); els_.push(el);
            }
            if (widths.length) tabs(widths.filter(e => e.tabs));
            const spots = els_.map(rect), T0 = T();
            for (let j = i; j < to; j++) {
              const r = items[j], el = els_[j - i], b = r.block, t = spots[j - i].top - T0, z = spots[j - i].bottom - T0, tail = st.f && j === st.i, from = tail ? st.at : 0;
              /** Leaves this block for the next column, with the headings that belong to it. */
              const pass = how => { let k = j, n = kids.length; if (!how) while (n && k > st.i && lead(k - 1).keepNext && kids[n - 1] === items[k - 1].el) { k--; n--; } if (!n) { k = j; n = kids.length; } while (kids.length > n) { const gone = kids.pop(); for (const x of refs.slice()) if (x.of === gone) refs.splice(refs.indexOf(x), 1); } low = n ? rect(kids[n - 1]).bottom - T() : 0; return done({ i: k, f: 0, at: 0 }, how); };
              const add = (a, e) => { for (const n of seen(r, a, e)) refs.push({ ...n, of: el }); };
              if (lead(j).pageBreak && !(blank && begins)) return pass('page');
              // A split that comes out the same stays as it is, so the pages after it can stay too.
              if (b.t === 'p' && el.gapped) {
                const cut = share(r, el, r.lines, t, 0), o = r.spot; if (cut.k !== o.k || cut.at !== o.at || o.c !== c || Math.abs(o.t - t) > .1) { back(r); r.lines = null; i = j; redo = true; break; }
                kids.push(el); add(0, cut.at); low = t + r.lines[cut.k - 1].edge; return done({ i: j, f: 1, at: cut.at }, cut.how);
              }
              if (b.t === 'p') {
                const cut = z - hang(r) <= room + .5 && !b.c.some(x => x.k === 'br') ? { k: 1 } : share(r, el, linesOf(r), t, 0); if (!cut.k) return pass();
                kids.push(el); blank = false; r.h = z - t; add(0, cut.at ?? Infinity);
                if (cut.at !== undefined) { low = t + r.lines[cut.k - 1].edge; r.gapKey = 'cut'; r.spot = { c, t, k: cut.k, at: cut.at }; cutPara(r, el, cut.at, !cut.how); return done({ i: j, f: 1, at: cut.at }, cut.how); }
                r.gapKey = '[]'; low = z; if (cut.how) return done({ i: j + 1, f: 0, at: 0 }, cut.how); continue;
              }
              if (z > room + .5 && b.t === 't') {
                const rows = [...el.rows], heads = tail ? rows.filter(x => x.classList.contains('gaprow')).length : (() => { let n = 0; while (b.rows[n]?.rp.head) n++; return n < b.rows.length ? n : 0; })(); let ok = 0, reach = 0;
                rows.forEach((x, n) => { if (n && reach <= n && n > heads && rect(x).top - T() <= room + .5) ok = n; for (const d of x.cells) reach = Math.max(reach, n + d.rowSpan); });
                if (!ok && !blank) return pass(); if (!ok) { reach = 0; for (let n = 0; n < rows.length && !ok; n++) { if (n > heads && reach <= n) ok = n; for (const d of rows[n].cells) reach = Math.max(reach, n + d.rowSpan); } }
                if (ok) { const at = from + ok - (tail ? heads : 0); kids.push(el); add(from, at); low = rect(rows[ok]).top - T(); const f = cutRows(r.el, el, ok, tail ? 0 : heads); return done({ i: j, f, at }); }
              } else if (z > room + .5 && !blank) return pass();
              kids.push(el); blank = false; low = z; add(from, Infinity);
            }
            if (!redo) i = to;
          }
          return done({ i, f: 0, at: 0 });
        };
        for (let guard = 0; st.i < N && guard < 5000; guard++) {
          const was = runs[now.length], room = limit - top, key = [top - zero, room, forced, last, D.fn, JSON.stringify(pos), s.s.sep, st.i, st.f, st.at];
          const same = was && was.key.every((k, n) => k === key[n]) && was.seen.every(([r, v], n) => items[st.i + n] === r && r.ver === v) && was.end === st.i + was.seen.length >= N; let run = was;
          if (!same) {
            const divs = pos.map((p, k) => { const c = was?.divs[k] || h('div', { class: 'col' }); c.k = k; Object.assign(c.style, { left: p.x + 'px', top: top - zero + 'px', width: p.w + 'px' }); if (c.parentNode !== box) box.append(c); return c; });
            const fill = lim => { let cur = st, low = top, how = null; const refs = [], cols = []; for (const [k, p] of pos.entries()) { if (cur.i >= N || how === 'page') { divs[k].replaceChildren(); cols.push([]); continue; } const q = fillCol(divs[k], p, cur, lim, k ? how : forced); cur = q.next; how = q.how; low = Math.max(low, q.low); refs.push(...q.refs); cols.push(q.kids); } return { next: cur, how, low, refs, cols }; };
            let kept = 0; for (let n = 0; n < 4; n++) { run = fill(limit - kept); const need = run.refs.length ? roomFor(run.refs) : 0; if (need <= kept + .5) break; kept = need; }
            // Before a section that goes on, on the same page, the columns end level.
            if (run.next.i >= N && !last && pos.length > 1) { let a = 0, z = run.low - top; for (let n = 0; n < 10 && z - a > 2; n++) { const mid = (a + z) / 2, q = fill(top + mid); if (q.next.i >= N && q.low <= top + mid + .5) z = Math.max(a, q.low - top); else a = mid; } run = fill(top + z); }
            const rules = s.s.sep ? pos.slice(1).map((p, k) => h('div', { class: 'colrule', style: { left: (pos[k].x + pos[k].w + p.x) / 2 + 'px', top: top - zero + 'px', height: run.low - top + 'px' } })) : [];
            Object.assign(run, { key, divs, rules }); run.seen = items.slice(st.i, run.next.i + 2).map(r => [r, r.ver]); run.end = st.i + run.seen.length >= N; run.gaps = run.cols.map(l => l.map(e => e.style.marginTop));
          }
          run.cols.forEach((l, k) => { const c = run.divs[k]; if (c.children.length !== l.length || l.some((e, n) => c.children[n] !== e)) c.replaceChildren(...l); l.forEach((e, n) => { if (e.style.marginTop !== run.gaps[k][n]) e.style.marginTop = run.gaps[k][n]; }); });
          for (const e of [...run.divs, ...run.rules]) { used.add(e); if (e.parentNode !== box) box.append(e); } now.push(run); take(run.refs); y = run.low; fresh = false;
          const stuck = run.next.i === st.i && run.next.f === st.f && run.next.at === st.at; st = stuck ? { i: st.i + 1, f: 0, at: 0 } : run.next; forced = !!run.how; if (st.i < N) { newPage(); top = y; }
        }
        for (const e of [...box.children]) if (!used.has(e)) e.remove(); let at_ = null; for (const e of now.flatMap(r => r.divs)) { if (at_ ? at_.nextSibling !== e : box.firstChild !== e) at_ ? at_.after(e) : box.prepend(e); at_ = e; }
        box.runs = now; box.style.height = y - zero + 'px'; bottom = y; prev = null; after = lead(N - 1).after || 0;
      }
    });
    if (hard) newPage();
    const end = pages[pages.length - 1]; paper.style.height = end.top + end.H + 'px';
    // Text beside a floating picture is narrower only while they share a page, so heights can change once pages are set.
    if (floats && tries < 8) { let moved = false; const zero = rect(paper).top; for (const r of list) if (r.block.t === "p" && r.gapKey === "[]") { const now = rect(r.el).height; if (Math.abs(now - r.h) > .5) { r.h = now; r.lines = null; moved = true; } } 
      // A table or a long word that does not fit beside the picture goes below it.
      if (!moved) for (const r of list) { if (r.y === undefined || els.get(r.block.id)?.el?.closest(".cols") || r.el.closest(".cols")) continue; const low = rect(r.el).top - zero - r.y; if (low > 1) { r.down += low; moved = true; break; } }
      if (moved) return layout(before, tries + 1); }
    drawPages(before); fields(); size_();
  }
  /** Wide line spacing under the last line may hang over the lower edge of the page, as in Word. */
  const hang = (r, l, k) => { const b = els.get(r.block.id)?.look.base; return !b || b.rule || b.line <= 1 ? 0 : (l ? l[k].edge - (k ? l[k - 1].edge : 0) : b.L) * (1 - 1 / b.line); };
  const ppOf = r => r.block.t === 'p' ? els.get(r.block.id).look.pp : {};
  function notesIn(b) { const out = []; if (b.t === 'p') { let o = 0; for (const i of b.c) { if (i.k === 'note' && i.v === 'fn' && !i.f.del) out.push({ id: i.id, o }); o += len(i); } } else if (b.t === 't') b.rows.forEach((r, row) => r.cells.forEach(c => c.c.forEach(p => notesIn(p).forEach(n => out.push({ ...n, row }))))); return out; }
  function gapEl(hh, r) { const g = skip('span', 'gap'); g.contentEditable = 'false'; g.style.height = hh + 'px'; return g; }
  function applyGaps(r, gaps) {
    if (r.block.t === 't') return applyRows(r, gaps);
    unsplit(r.el); if (!gaps.length) return; r.el.gapped = true;
    // From the end, so that earlier offsets stay true.
    for (const g of gaps.slice().reverse()) {
      if (g.br) { const e = nodeAt(r.el, g.at); if (e) e.style.height = g.h + 'px'; continue; }
      const p = toDom(r.block.id, g.at, true); if (!p) continue; let [n, o] = p; const el = gapEl(g.h, r);
      if (n.nodeType === 3) { if (o === 0) n.before(el); else if (o === n.length) n.after(el); else n.splitText(o).before(el); } else n.insertBefore(el, n.childNodes[o] || null);
    }
  }
  function nodeAt(el, o) { let n = 0, hit = null; walk(el, (x, l) => { if (n === o && x.atom) hit = x; n += l; return hit; }); return hit; }
  function applyRows(r, gaps, keep) {
    if (!keep) unsplitTable(r.el); const cols = r.block.grid.length;
    for (const g of gaps) {
      const at = r.rows[g.row]?.tr; if (!at) continue;
      const tr = h('tr', { class: 'gaprow', contenteditable: 'false' }, h('td', { colSpan: cols, style: { height: g.h + 'px' } })); tr.skip = true; at.before(tr);
      for (let k = 0; k < g.heads; k++) { const c = r.rows[k].tr.cloneNode(true); c.className = 'gaprow again'; c.contentEditable = 'false'; c.skip = true; at.before(c); }
    }
  }
  /** The paragraphs of a cell, without those of a table inside it. */
  const inCell_ = td => [...td.querySelectorAll('.p')].filter(p => els.has(p.pid) && p.closest('td') === td).map(p => ({ el: p, block: els.get(p.pid).p, lines: null }));
  /** How many lines of a paragraph stay on a page, from line `from` on, when `n` of them fit. */
  function staying(rr, fit, from, n) { const { pp } = els.get(rr.block.id).look; let k = fit; if (pp.keepLines && !from && k < n) k = 0; if (pp.widow !== false && k < n) { if (n - k === 1 && k - from > 1) k--; if (k - from === 1 && !from) k = 0; } return Math.max(from, k); }
  /** Whether something of every cell can stay in this much room, so that the row may go on over the page. */
  function splits(r, i, room) {
    const { tr, top } = r.rows[i]; if (room < 8 || [...tr.cells].some(td => td.rowSpan > 1) || [...tr.cells].reduce((a, td) => a + td.colSpan, 0) < r.block.grid.length) return false;
    const key = i + ":" + room.toFixed(1); r.can ||= new Map(); if (r.can.has(key)) return r.can.get(key);
    if (r.gapKey) { unsplitTable(r.el); r.gapKey = ""; } const zero = rect(tr).top, full = !([...tr.cells].some(td => inCell_(td).some(p => rect(p.el).bottom - zero > room + .3))), ok = !full && [...tr.cells].every(td => { const l = inCell_(td); if (!l.length) return false; const p = l[0], a = rect(p.el); if (a.bottom - zero <= room) return true; const lines = linesOf(p); let k = 0; while (k < lines.length && a.top - zero + lines[k].edge <= room + .3) k++; return staying(p, k, 0, lines.length) > 0; }); r.can.set(key, ok); return ok;
  }
  /** A row taller than the space left: the lines in each of its cells go on at the top of the next page. */
  function splitRow(r, i, tableTop, next, getLimit) {
    const { tr, h: was } = r.rows[i], tops = [], limits = [getLimit()];
    const page = k => { while (tops.length <= k) { tops.push(next()); limits.push(getLimit()); } return tops[k]; };
    for (const td of tr.cells) {
      let k = 0;
      for (const rr of inCell_(td)) {
        const p = rr.el; let top = tableTop + rect(p).top - rect(r.el).top; if (top + rect(p).height <= limits[k] + .3) continue;
        const lines = linesOf(rr), n = lines.length, gaps = []; let from = 0, shift = 0, open = k > 0 && top <= tops[k - 1] + 1;
        for (let guard = 0; from < n && guard < 200; guard++) {
          let fit = from; while (fit < n && top + shift + lines[fit].edge <= limits[k] + .3) fit++; if (fit === n) break;
          let s = staying(rr, fit, from, n); if (s === from && open) s = Math.max(fit, from + 1); if (s >= n) break; const to = page(k++); open = true;
          if (!s) { p.pushed = p.style.marginTop || '0px'; p.style.marginTop = `calc(${p.pushed} + ${to - top}px)`; top = to; continue; }
          const yy = top + shift + lines[s - 1].edge; gaps.push({ at: lineStart(rr, s), h: to - yy }); shift += to - yy; from = s;
        }
        applyGaps(rr, gaps);
      }
    }
    return rect(tr).height - was;
  }
  /** Widens tabs to the next tab stop, once everything before them is in place. */
  function tabs(list) {
    for (const el of list) {
      const all = [...el.querySelectorAll('.tab')]; if (!all.length) continue;
      const e = els.get(el.pid), look = e?.look || el.look || { pp: {} }, stops = (look.pp.tabs || []).filter(t => t.v !== 'clear' && t.v !== 'bar').slice().sort((a, b) => a.p - b.p), every = (D.settings.tab || 36) * PX, left = (look.pp.left || 0) * PX;
      all.forEach(t => { t.style.width = '0px'; t.className = 'tab'; });
      for (const [n, t] of all.entries()) {
        const box = rect(el), x = rect(t).left - box.left + left; let stop = stops.find(s => s.p * PX > x + 1), pos, after = 0;
        if (!stop && (look.pp.first || 0) < 0 && x < left - 1) stop = { p: left / PX, v: 'left' };
        if (stop) {
          pos = stop.p * PX;
          if (stop.v !== 'left' && stop.v !== 'num') { const g = document.createRange(); g.setStartAfter(t); const nx = all[n + 1]; if (nx) g.setEndBefore(nx); else g.setEnd(el, el.childNodes.length); let w = 0, y; for (const q of g.getClientRects()) { if (y === undefined) y = q.top; if (Math.abs(q.top - y) < q.height) w = Math.max(w, q.right / zoom - rect(t).right); } after = stop.v === "center" ? w / 2 : w; if (stop.v === 'decimal') { const m = /^[^\d]*[\d\s.,'’\u00a0]*?\d(?=[.,]\d*(?!.*[.,]\d)|[^\d.,]|$)/.exec(g.toString()); if (m) { const u = document.createTreeWalker(el, 4); let n = m[0].length, x; while ((x = u.nextNode())) { if (!g.intersectsNode(x) || x.parentNode === t || t.contains(x)) continue; if (n <= x.length) { g.setEnd(x, n); break; } n -= x.length; } const q = g.getClientRects(), z = q[q.length - 1]; if (z) after = Math.max(0, z.right / zoom - rect(t).right); } } pos -= after; }
          if (stop.l && stop.l !== 'none') t.classList.add(stop.l === 'dot' || stop.l === 'middleDot' ? 'dots' : 'line');
        } else pos = (Math.floor((x + 1) / every) + 1) * every;
        t.style.width = Math.max(2, Math.min(pos - x, box.width + left - x - after - .5)) + 'px';
      }
    }
  }

  // ---- What surrounds the text ----
  const pageKeys = [];
  function drawPages() {
    numberLines();
    while (sheets.children.length > pages.length) { sheets.lastChild.remove(); furn.lastChild.remove(); pageKeys.pop(); }
    pages.forEach((p, i) => {
      const key = [p.top, p.left, p.W, p.H, p.ml, p.mr, p.mb, p.hdr, p.ftr, p.notes.map(n => n.id), JSON.stringify(p.sec.s.bdr || 0), p.sec.s.hd, p.sec.s.fd, hfEdit && hfEdit.page === i ? hfEdit.kind + hfEdit.key : hfEdit ? 1 : 0].join('|');
      const old = pageKeys[i]; if (old && old.key === key && old.hf === D.hf && old.fn === D.fn && old.st === D.styles) return;
      pageKeys[i] = { key, hf: D.hf, fn: D.fn, st: D.styles };
      const place_ = { left: p.left + 'px', top: p.top + 'px', width: p.W + 'px', height: p.H + 'px' };
      const sheet = h('div', { class: 'sheet', style: place_ }), box = h('div', { class: 'furn', style: place_ });
      if (p.sec.s.bdr) { const b = h('div', { class: 'pborder' }); for (const [s, S] of [['top', 'Top'], ['bottom', 'Bottom'], ['left', 'Left'], ['right', 'Right']]) b.style['border' + S] = edge(p.sec.s.bdr[s]); sheet.append(b); }
      for (const kind of ['hdr', 'ftr']) {
        const live = hfEdit && hfEdit.page === i && hfEdit.kind === kind, blocks = D.hf[p[kind]], el = h('div', { class: kind + (live ? ' live' : ''), style: { left: p.ml + 'px', right: p.mr + 'px', [kind === 'hdr' ? 'top' : 'bottom']: (kind === 'hdr' ? p.sec.s.hd : p.sec.s.fd) * PX + 'px' } });
        el.page = i; el.kind = kind;
        if (blocks) { el.append(...drawBlocks(blocks, null, live)); el.querySelectorAll('.p').forEach((q, n) => { if (!live) q.look = effective(blocks.filter(b => b.t === 'p')[n] || blocks[0], {}); }); const wm = blocks.flatMap(b => b.c || []).find(x => x.k === 'wm'); if (wm) sheet.append(h('div', { class: 'wm' + (wm.slant ? ' slant' : ''), style: { color: wm.color === 'silver' ? '#c0c0c0' : wm.color.split(' ')[0], fontSize: Math.min(p.W / Math.max(wm.text.length, 3) * 1.35, 190) + 'px' } }, wm.text)); }
        if (live) { el.contentEditable = 'true'; el.spellcheck = settings.spell; el.dataset.label = `${kind === 'hdr' ? 'Header' : 'Footer'}${{ first: ' on the first page', even: ' on even pages' }[p.kind] || ''}`; }
        box.append(el);
      }
      if (p.notes.length) { const n = h('div', { class: 'notes', style: { left: p.ml + 'px', right: p.mr + 'px', bottom: p.mb + 'px' } }, p.notes.map(x => { const e = h('div', { class: 'fnote', contenteditable: 'true', spellcheck: String(settings.spell) }, drawBlocks(D.fn[x.id] || [], null, true)); e.dataset.n = noteNo.get('fn' + x.id); e.noteId = x.id; return e; })); box.append(n); }
      if (sheets.children[i]) { sheets.children[i].replaceWith(sheet); furn.children[i].replaceWith(box); } else { sheets.append(sheet); furn.append(box); }
      tabs([...box.querySelectorAll('.p')].filter(q => q.tabs));
    });
    drawEndnotes();
  }
  let endEl = null, endKey = null;
  function drawEndnotes() {
    const ids = [...noteNo.keys()].filter(k => k.startsWith('en')).map(k => k.slice(2)), key = [D.en, ids.join(), D.styles]; if (!ids.length) { endEl?.remove(); endEl = null; endKey = null; return; }
    const p = pages[pages.length - 1];
    if (!endEl || key.some((k, i) => endKey[i] !== k)) { endKey = key; endEl?.remove(); endEl = h('div', { class: 'notes end' }, ids.map(id => { const e = h('div', { class: 'fnote', contenteditable: 'true', spellcheck: String(settings.spell) }, drawBlocks(D.en[id] || [], null, true)); e.dataset.n = noteNo.get('en' + id); e.noteId = id; return e; })); }
    // Endnotes follow the text on its last page.
    const last = recs.get(D.body[D.body.length - 1].id).el, y = rect([...last.querySelectorAll(':scope > .frag')].pop() || last.tails?.[last.tails.length - 1] || last).bottom - rect(paper).top + 16; furn.lastChild.append(endEl); Object.assign(endEl.style, { left: p.ml + 'px', right: p.mr + 'px', top: y - p.top + 'px', bottom: 'auto' });
  }
  let noteNo = new Map();
  /** Notes are numbered in the order they appear. */
  function noteNumbers() {
    const n = { fn: 0, en: 0 }, now = new Map(); for (const e of index().list) if (e.path[0] === 'body') for (const i of e.p.c) if (i.k === 'note') now.set(i.v + i.id, i.v === 'en' ? numeral(++n.en, 'lowerRoman') : String(++n.fn));
    noteNo = now; for (const e of flow.querySelectorAll('.note')) { if (!e.note) continue; // A header row repeated on the next page
      const t = noteLabel(e.note); if (e.textContent !== t) e.textContent = t; }
    for (const e of furn.querySelectorAll('.fnote')) e.dataset.n = now.get((e.parentNode.classList.contains('end') ? 'en' : 'fn') + e.noteId) || '';
  }
  const noteLabel = i => noteNo.get(i.v + i.id) || '1';
  function fieldText(i, pageIndex) {
    const [name, arg] = i.instr.trim().split(/\s+/), p = pages[pageIndex] || pages[0];
    switch (name.toUpperCase()) {
      case 'PAGE': return p ? numeral(p.n, { lowerRoman: 'lowerRoman', upperRoman: 'upperRoman', lowerLetter: 'lowerLetter', upperLetter: 'upperLetter' }[p.sec?.s.pfmt] || 'decimal') : i.text;
      case 'NUMPAGES': return String(pages.length || 1); case 'SECTIONPAGES': return String(pages.filter(q => q.sec === p?.sec).length);
      case 'PAGEREF': { const n = pageOfMark(arg); return n ? String(n) : i.text; }
      case 'TITLE': return D.props.title || i.text; case 'AUTHOR': return D.props.author || i.text;
      case 'SUBJECT': return D.props.subject || i.text; case 'KEYWORDS': return D.props.keywords || i.text; case 'FILENAME': return docName;
      case 'MERGEFIELD': return Merge.text(i);
      default: return i.text;
    }
  }
  function pageOfMark(name) { const e = [...flow.querySelectorAll('[data-bm]')].find(e => e.dataset.bm === name); return e ? pages[pageAt(e)]?.n : null; }
  function fields() {
    furn.querySelectorAll('.fld').forEach(e => { const i = e.closest('.hdr, .ftr')?.page; if (i !== undefined) set(e, fieldText(e.item, i)); });
    flow.querySelectorAll('.fld').forEach(e => { if (e.item && /^\s*(PAGE|NUMPAGES|SECTIONPAGES|PAGEREF|TITLE|AUTHOR|SUBJECT|KEYWORDS|FILENAME)\b/i.test(e.item.instr)) set(e, fieldText(e.item, pageAt(e))); });
    tabs([...furn.querySelectorAll('.p')].filter(q => q.tabs && q.querySelector('.fld')));
    function set(e, t) { if (e.textContent !== t) e.textContent = t; }
  }
  function pageAt(e) { const r = rect(e), y = (r.top + r.bottom) / 2 - rect(paper).top; let i = pages.findIndex(p => y < p.top + (p.H || 0) + GAP); return i < 0 ? pages.length - 1 : i; }

  // ---- Between the screen and the model ----
  /** Visits the pieces of a paragraph that have a length: text, and objects that count as one. */
  function walk(el, fn) { for (let n = el.firstChild; n; n = n.nextSibling) { if (n.skip) continue; if (n.atom) { if (fn(n, 1)) return true; } else if (n.nodeType === 3) { if (fn(n, n.length)) return true; } else if (n.nodeType === 1 && walk(n, fn)) return true; } return false; }
  /** [node, offset] for a place. `late` picks the start of the next piece rather than the end of the one before. */
  function toDom(id, o, late = false) {
    const el = els.get(id)?.el; if (!el) return null; let n = 0, hit = null, lastText = null;
    walk(el, (x, l) => {
      if (x.nodeType === 3) { if (o < n + l || o === n + l && !late) { if (o >= n && !(o === n && lastText && !late && false)) { hit = [x, o - n]; if (o === n + l && nextIsGap(x)) hit = null; else return true; } } }
      else if (o === n) { hit = [x.parentNode, [...x.parentNode.childNodes].indexOf(x)]; return true; }
      n += l; lastText = x; return false;
    });
    if (hit) return hit;
    if (lastText?.nodeType === 3) return [lastText, lastText.length];
    if (lastText) return [lastText.parentNode, [...lastText.parentNode.childNodes].indexOf(lastText) + 1];
    return [el, 0];
  }
  const nextIsGap = x => { let n = x; while (n && !n.nextSibling && !n.parentNode.classList.contains('p')) n = n.parentNode; const c = n?.nextSibling?.classList; return c?.contains('gap') || c?.contains('frag'); };
  function toModel(node, off) {
    let el = node; while (el && el.pid === undefined) el = el.parentNode;
    if (!el) { // Between blocks: take the nearest paragraph
      const kids = node.childNodes; for (const [k, end] of [[off, false], [off - 1, true]]) { const c = kids?.[k]; if (!c || c.nodeType !== 1) continue; const all = c.pid !== undefined ? [c] : [...c.querySelectorAll('.p')].filter(p => p.pid !== undefined); const p = end ? all.pop() : all[0]; if (p) return { id: p.pid, o: end ? size(els.get(p.pid).p.c) : 0 }; }
      return null;
    }
    let n = 0, done = false; const inner = node.nodeType === 3 || node.childNodes.length === 0 ? null : node.childNodes[off] || null, r = document.createRange();
    walk(el, (x, l) => {
      if (x === node) { n += x.nodeType === 3 ? Math.min(off, l) : off ? 1 : 0; done = true; return true; }
      if (x.atom && x.contains(node)) { done = true; return true; }
      if (node.nodeType === 1 && node.contains(x)) { r.setStartBefore(x); r.collapse(true); if (r.comparePoint(node, off) <= 0) { done = true; return true; } }
      else if (node.compareDocumentPosition(x) & 4) { done = true; return true; }
      n += l; return false;
    });
    void done; void inner; return { id: el.pid, o: Math.min(n, size(els.get(el.pid).p.c)) };
  }
  /** The rectangle of cells selected in one table, or null. */
  function cells() {
    if (!sel || sel.a.id === sel.b.id) return null; const a = at(sel.a.id), b = at(sel.b.id); if (!a?.cell || !b?.cell) return null;
    for (let x = a.cell; x; x = x.up) for (let y = b.cell; y; y = y.up) if (x.t.id === y.t.id) { if (x.r === y.r && x.c === y.c) return null; return box(x.t, x, y); }
    return null;
  }
  function box(t, x, y) {
    const map = cellMap(t), f = q => map.find(m => m.r === q.r && m.c === q.c), a = f(x), b = f(y); let r0 = Math.min(a.r, b.r), r1 = Math.max(a.r + a.down, b.r + b.down) - 1, c0 = Math.min(a.col, b.col), c1 = Math.max(a.col + a.span, b.col + b.span) - 1;
    return { t, r0, r1, c0, c1, list: map.filter(m => !m.under && m.r <= r1 && m.r + m.down - 1 >= r0 && m.col <= c1 && m.col + m.span - 1 >= c0).map(m => ({ t: t.id, r: m.r, c: m.c })) };
  }
  function showCells() { const c = cells(), want = new Set(); if (c) for (const td of flow.querySelectorAll('td')) if (td.cell && td.cell.t === c.t.id && c.list.some(x => x.r === td.cell.r && x.c === td.cell.c)) want.add(td); for (const e of flow.querySelectorAll('td.on')) if (!want.has(e)) e.classList.remove('on'); want.forEach(e => e.classList.add('on')); flow.classList.toggle('cellsel', !!c); }

  // ---- Size on screen ----
  function size_() { const w = paper.offsetWidth, hh = paper.offsetHeight, box = $('#scale'); box.style.width = mode === 'print' ? w * zoom + 'px' : ''; box.style.height = mode === 'print' ? hh * zoom + 'px' : ''; }
  function setZoom(z) { const mid = (desk.scrollTop + desk.clientHeight / 2) / zoom; zoom = z; paper.style.transform = mode === 'print' && z !== 1 ? `scale(${z})` : ''; if (mode !== 'print') { zoom = 1; paper.style.zoom = z; } else paper.style.zoom = ''; size_(); desk.scrollTop = mid * z - desk.clientHeight / 2; }
  function redraw() { for (const r of recs.values()) { r.h = null; r.lines = null; r.xkey = null; } pageKeys.length = 0; hfCache.clear(); noteCache.clear(); update({ all: true }); }
  function reset() { recs.clear(); els.clear(); boxes.clear(); grown.clear(); flow.replaceChildren(); sheets.replaceChildren(); furn.replaceChildren(); pageKeys.length = 0; hfCache.clear(); noteCache.clear(); pages = []; drawn = null; hfEdit = null; endEl = null; author.clear(); document.body.classList.remove('hfmode'); flow.contentEditable = 'true'; }

  /** The first page of a document that is not open, at its natural size. */
  function still(d) { const s = { ...PAGE, ...(sections(d)[0].own) }, page = h("div", { class: "still", style: { width: px(s.w), height: px(s.h), background: "#fff", color: "#1b1b1b", textRendering: "geometricPrecision" } }), body = h("div", { style: { padding: `${px(s.mt)} ${px(s.mr)} 0 ${px(s.ml)}`, height: px(s.h - s.mb), overflow: "hidden", boxSizing: "border-box" } }), kept = els.size; void kept; const stop = d.body.findIndex(b => b.c?.some(i => i.k === "br")); body.append(...drawBlocks(stop < 0 ? d.body : d.body.slice(0, stop + 1), null, false)); const num = labels(), list = index(d).list; body.querySelectorAll(".p").forEach((e, n) => { const x = list[n], look = effective(x.p, x); look.base = baseOf(x.p, look); if (num.has(x.id)) number(e, num.get(x.id), look); e.look = look; }); page.append(body); off.append(page); tabs([...page.querySelectorAll(".p")].filter(e => e.tabs)); page.remove(); return page; }

  /** Pages as they print: each holds copies of the blocks that touch it. */
  function printPages() {
    if (lineTimer) numberLines(true); const out = h('div', { id: 'print' }), base = rect(paper).top, blocks = [...flow.children].map(el => { const r = rect(el); return { el, top: r.top - base, bottom: r.bottom - base }; });
    pages.forEach((p, i) => {
      const page = h('div', { class: 'ppage', style: { width: p.W + 'px', height: p.H + 'px', background: D.bg || '#fff' } }), inner = h('div', { style: { position: 'absolute', left: -p.left + 'px', top: -p.top + 'px', width: paper.style.width, height: paper.style.height } });
      const s = sheets.children[i].cloneNode(true), f = furn.children[i].cloneNode(true); s.style.background = 'none'; inner.append(s);
      for (const b of blocks) if (b.bottom > p.top && b.top < p.top + p.H) { const cols = b.el.classList.contains('cols'), c = b.el.cloneNode(!cols), here = e => { const r = rect(e); return r.bottom - base > p.top && r.top - base < p.top + p.H; }; if (cols) for (const k of b.el.children) if (here(k) || [...k.querySelectorAll(':scope > .cut > .frag')].some(here)) c.append(k.cloneNode(true)); Object.assign(c.style, { position: 'absolute', top: b.top + 'px', marginTop: '0', left: '0', right: '0' }); if (b.el.tagName === 'TABLE' || cols) { c.style.right = 'auto'; c.style.width = rect(b.el).width + 'px'; } inner.append(c); }
      inner.append(f); page.append(inner); out.append(page);
    });
    out.querySelectorAll('[contenteditable]').forEach(e => e.removeAttribute('contenteditable'));
    return out;
  }
  return {
    start() { desk = $('#desk'); paper = $('#paper'); flow = $('#flow'); sheets = $('#sheets'); furn = $('#furn'); off = $('#off'); flow.isFlow = true; },
    update, reset, redraw, still, toDom, toModel, cells, box, showCells, setZoom, printPages, pageAt, pageOfMark, rect, walk, fieldText, boxes, grown, typedIn, shapeArt,
    get flow() { return flow; }, get desk() { return desk; }, get paper() { return paper; }, get furn() { return furn; }, get pages() { return pages; }, get zoom() { return paper.style.zoom ? +paper.style.zoom : zoom; }, get scale() { return zoom; }, get secs() { return secs; }, get numbers() { return numbers; }, recs, els,
    get mode() { return mode; }, setMode(m) { const z = paper.style.zoom ? +paper.style.zoom : zoom; mode = m; paper.style.transform = ''; paper.style.zoom = ''; zoom = 1; paper.style.height = ''; redraw(); setZoom(z); },
    get markup() { return markup; }, setMarkup(v) { markup = v; paper.dataset.markup = v; redraw(); },
    get marks() { return marks; }, setMarks(v) { marks = v; paper.classList.toggle('marks', v); redraw(); },
    get hfEdit() { return hfEdit; }, setHf(e) { hfEdit = e; document.body.classList.toggle('hfmode', !!e); flow.contentEditable = e ? 'false' : 'true'; for (const [id] of els) if (!at(id) || at(id).path[0] === 'hf') els.delete(id); drawPages(); fields(); },
  };
})();
