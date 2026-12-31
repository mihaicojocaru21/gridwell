// Draws a slide as HTML and SVG at 96 units to the inch. The editor, thumbnails, show, print and pictures all use this.
(() => {
const { h, clamp } = Kit, EMU = 9525, PT = 4 / 3, NS = 'http://www.w3.org/2000/svg';
const s = (tag, a = {}, ...kids) => { const e = document.createElementNS(NS, tag); for (const k in a) if (k === 'style') e.style.cssText = a[k]; else if (a[k] !== undefined && a[k] !== null) e.setAttribute(k, a[k]); e.append(...kids.flat().filter(Boolean)); return e; };
const px = v => (v || 0) / EMU;
let uid = 0;

// ---- Media: loaded once from the presentation, then shared by every drawing of it ----
const urls = new Map(), waiting = new Map();
const TYPES = { png: 'image/png', jpg: 'image/jpeg', jpeg: 'image/jpeg', gif: 'image/gif', svg: 'image/svg+xml', bmp: 'image/bmp', webp: 'image/webp', mp4: 'video/mp4', m4v: 'video/mp4', webm: 'video/webm', mp3: 'audio/mpeg', wav: 'audio/wav', m4a: 'audio/mp4' };
let loader = part => Kit.invoke('media', { part });
/** A picture with one colour made transparent has its own name: the part and the colour. */
async function cleared(key) {
  const [part, hex] = key.split('#clear='), im = await createImageBitmap(await mediaBlob(part)), c = document.createElement('canvas'); c.width = im.width; c.height = im.height; const g = c.getContext('2d'); g.drawImage(im, 0, 0);
  const d = g.getImageData(0, 0, c.width, c.height), q = d.data, r = parseInt(hex, 16), [x, y, z] = [r >> 16, r >> 8 & 255, r & 255]; for (let i = 0; i < q.length; i += 4) if (q[i] === x && q[i + 1] === y && q[i + 2] === z) q[i + 3] = 0; g.putImageData(d, 0, 0);
  const b = await new Promise(ok => c.toBlob(ok, 'image/png')); urls.set(key, URL.createObjectURL(b)); return b;
}
function mediaBlob(part) {
  if (part.includes('#clear=')) { if (!waiting.has(part)) waiting.set(part, cleared(part)); return waiting.get(part); }
  if (!waiting.has(part)) waiting.set(part, loader(part).then(b => new Blob([b], { type: TYPES[part.split('.').pop().toLowerCase()] || 'application/octet-stream' })).then(b => { urls.set(part, URL.createObjectURL(b)); return b; }));
  return waiting.get(part);
}
function setMedia(node, attr, part) {
  if (!part) return node;
  node.dataset.media = part; node.dataset.attr = attr;
  if (urls.has(part)) node.setAttribute(attr, urls.get(part));
  else mediaBlob(part).then(() => node.setAttribute(attr, urls.get(part))).catch(() => {});
  return node;
}
const forgetMedia = () => { for (const u of urls.values()) URL.revokeObjectURL(u); urls.clear(); waiting.clear(); };

// ---- Colour ----
const rgb = x => [1, 3, 5].map(i => parseInt(x.slice(i, i + 2), 16) || 0), hex = c => '#' + c.map(v => clamp(Math.round(v), 0, 255).toString(16).padStart(2, '0')).join('');
const toHsl = ([r, g, b]) => { r /= 255; g /= 255; b /= 255; const M = Math.max(r, g, b), m = Math.min(r, g, b), l = (M + m) / 2, d = M - m; if (!d) return [0, 0, l]; const S = d / (1 - Math.abs(2 * l - 1)); return [(M === r ? ((g - b) / d + 6) % 6 : M === g ? (b - r) / d + 2 : (r - g) / d + 4) * 60, S, l]; };
const fromHsl = ([H, S, l]) => { const f = n => { const k = (n + H / 30) % 12; return (l - S * Math.min(l, 1 - l) * Math.max(-1, Math.min(k - 3, 9 - k, 1))) * 255; }; return [f(0), f(8), f(4)]; };
const lin = v => (v /= 255) <= .04045 ? v / 12.92 : ((v + .055) / 1.055) ** 2.4, unlin = v => (v <= .0031308 ? v * 12.92 : 1.055 * v ** (1 / 2.4) - .055) * 255;
const ALIAS = { bg1: 'lt1', tx1: 'dk1', bg2: 'lt2', tx2: 'dk2' };
/** Resolves a colour of the model to {hex, a}. */
function color(c, ctx, ph) {
  if (!c) return null;
  let base, was = 1;
  if (c.c.startsWith('#')) base = c.c; else if (c.c === 'phClr') { const p = color(ph, ctx); base = p?.hex || '#808080'; was = p?.a ?? 1; }
  else { const k = ctx.map?.[c.c] || ALIAS[c.c] || c.c; base = ctx.theme?.colors?.[k] || { lt1: '#ffffff', dk1: '#000000' }[k] || '#808080'; }
  let v = rgb(base), a = was;
  for (const [k, n] of c.m || []) {
    const f = n / 1e5;
    if (k === 'alpha') a = f; else if (k === 'alphaMod') a *= f;
    else if (k === 'tint') v = v.map(x => unlin(lin(x) * f + 1 - f)); else if (k === 'shade') v = v.map(x => unlin(lin(x) * f));
    else if (/^(lum|sat|hue)/.test(k)) { const q = toHsl(v), i = { hue: 0, sat: 1, lum: 2 }[k.slice(0, 3)]; q[i] = k.endsWith('Mod') ? q[i] * f : k.endsWith('Off') ? q[i] + (i ? f : n / 6e4) : i ? f : n / 6e4; q[1] = clamp(q[1], 0, 1); q[2] = clamp(q[2], 0, 1); v = fromHsl(q); }
    else if (k === 'inv') v = v.map(x => 255 - x); else if (k === 'gray') { const g = v[0] * .3 + v[1] * .59 + v[2] * .11; v = [g, g, g]; }
  }
  return { hex: hex(v), a: clamp(a, 0, 1) };
}
const css = c => !c ? null : c.a < 1 ? c.hex + Math.round(c.a * 255).toString(16).padStart(2, '0') : c.hex;

// ---- What a slide inherits from ----
function context(deck, page) {
  let master, layout, slide;
  if (page.layouts) master = page; else for (const m of deck.masters) { const l = m.layouts.find(l => l === page || l.id === page.layout); if (l) { master = m; layout = l; break; } }
  if (!page.layouts && layout !== page) slide = page;
  master ||= deck.masters[0]; if (slide) layout ||= master.layouts[0];
  const own = slide?.map && Object.keys(slide.map).length ? slide.map : layout?.map && Object.keys(layout.map).length ? layout.map : master.map;
  return { deck, master, layout, slide, page, theme: master.theme, map: own };
}
const KIND = { ctrTitle: 'title', subTitle: 'body', obj: 'body', pic: 'body', tbl: 'body', chart: 'body', dgm: 'body', media: 'body', clipArt: 'body', half: 'body' };
const kindOf = t => KIND[t] || t, FOOT = ['dt', 'ftr', 'sldNum'];
function match(els, ph, byIdx) {
  if (!els) return null;
  const k = kindOf(ph.t);
  if (k === 'title' || FOOT.includes(ph.t)) return els.find(e => e.ph && kindOf(e.ph.t) === k);
  return byIdx && els.find(e => e.ph && (e.ph.idx || 0) === (ph.idx || 0) && !['title', ...FOOT].includes(kindOf(e.ph.t))) || els.find(e => e.ph && kindOf(e.ph.t) === k) || null;
}
/** The placeholder itself, then the one in the layout, then the one in the master. */
function chain(el, ctx) {
  if (!el.ph) return [el];
  const l = ctx.slide ? match(ctx.layout?.els, el.ph, true) : null, m = ctx.page !== ctx.master ? match(ctx.master.els, l?.ph || el.ph, false) : null;
  return [el, l, m].filter(Boolean);
}
const pick = (ch, k) => { for (const e of ch) if (e[k] !== undefined && e[k] !== null) return e[k]; };
const place = (el, ctx) => pick(chain(el, ctx), 'xf') || { x: 0, y: 0, w: 0, h: 0 };
function bodyOf(ch) { const o = {}; for (const e of [...ch].reverse()) for (const [k, v] of Object.entries(e.text?.body || {})) if (v !== undefined && v !== null) o[k] = v; return o; }
const merge = (a, b) => { if (!b) return a; const o = { ...a }; for (const k in b) if (k !== 'raw' && k !== 'def' && k !== 'lvl' && b[k] !== undefined && b[k] !== null) o[k] = b[k]; if (b.def) o.def = merge(a.def || {}, b.def); return o; };
/** Paragraph and character formatting that a level of this shape starts from. */
function level(el, ctx, n, ch = chain(el, ctx)) {
  const k = el.ph && kindOf(el.ph.t), M = ctx.master;
  let o = merge({ def: { sz: 1800 } }, ctx.deck.dflt?.[n]);
  if (k === 'title') o = merge(o, M.title?.[0]); else if (k === 'body') o = merge(o, M.body?.[n]); else o = merge(o, M.other?.[n]);
  if (!el.ph && el.style?.fontc) o = merge(o, { def: { fill: { t: 'solid', c: el.style.fontc } } });
  for (const e of [...ch].reverse()) o = merge(o, e.text?.lst?.[n]);
  return o;
}
const para = (el, ctx, p, ch) => merge(level(el, ctx, p.p?.lvl || 0, ch), p.p);
function fontName(f, ctx) { return !f || f.startsWith('+mn') ? ctx.theme.minor : f.startsWith('+mj') ? ctx.theme.major : f; }
const OLD = { 'Aptos': 'Aptos, "Segoe UI"', 'Aptos Display': '"Aptos Display", "Segoe UI"', 'Helvetica': 'Arial', 'Helvetica Neue': 'Arial', 'Calibri Light': '"Calibri Light", Calibri' };
const narrow = f => /^Bahnschrift.*Condensed/.test(f) && { fontStretch: /Semi ?Condensed/.test(f) ? '87.5%' : '75%', fontVariationSettings: `"wdth" ${/Semi ?Condensed/.test(f) ? 87.5 : 75}`, fontWeight: /SemiBold/.test(f) ? 600 : 400 };
const family = f => (f.startsWith('Bahnschrift ') ? 'Bahnschrift' : OLD[f] || `"${f.replace(/["\\]/g, '')}"`) + ', "Segoe UI", sans-serif';
const heights = new Map(), pen = document.createElement('canvas').getContext('2d');
const natural = f => { if (!heights.has(f)) { pen.font = `100px ${family(f)}`; const m = pen.measureText('Hg'); heights.set(f, clamp((m.fontBoundingBoxAscent + m.fontBoundingBoxDescent) / 100 || 1.2, 1, 1.6)); } return heights.get(f); };

// ---- Fills and lines ----
const DASH = { dash: [4, 3], sysDash: [3, 1], dot: [1, 3], sysDot: [1, 1], lgDash: [8, 3], dashDot: [4, 3, 1, 3], sysDashDot: [3, 1, 1, 1], lgDashDot: [8, 3, 1, 3], lgDashDotDot: [8, 3, 1, 3, 1, 3], sysDashDotDot: [3, 1, 1, 1, 1, 1] };
const styled = (list, ref, ctx) => ref?.fillc && ref.fill > 0 ? { f: list?.[ref.fill % 1000 - 1] || { t: 'solid', c: { c: 'phClr' } }, ph: ref.fillc } : null;
/** An SVG paint for a fill; gradients, pictures and patterns are added to defs. */
function paint(f, ctx, defs, ph, group) {
  if (!f || f.t === 'none') return 'none';
  if (f.t === 'group') return group || 'none';
  if (f.t === 'solid') return css(color(f.c, ctx, ph)) || 'none';
  const id = 'f' + ++uid, use = `url(#${id})`;
  if (f.t === 'grad') {
    const stops = [...f.stops || []].sort((a, b) => (a.p || 0) - (b.p || 0)).map(g => { const c = color(g.c, ctx, ph); return s('stop', { offset: (g.p || 0) / 1000 + '%', 'stop-color': c.hex, 'stop-opacity': c.a }); });
    const a = (f.ang || 0) / 6e4 * Math.PI / 180, x = Math.cos(a), y = Math.sin(a), k = 1 / Math.max(Math.abs(x), Math.abs(y), .001) / 2;
    defs.append(f.path ? s('radialGradient', { id }, stops) : s('linearGradient', { id, x1: .5 - x * k, y1: .5 - y * k, x2: .5 + x * k, y2: .5 + y * k }, stops));
  } else if (f.t === 'pic') {
    const im = setMedia(s('image', { width: f.tile ? 96 : 1, height: f.tile ? 96 : 1, preserveAspectRatio: f.tile ? 'xMidYMid slice' : 'none', opacity: f.alpha === undefined ? 1 : f.alpha / 1e5 }), 'href', f.media);
    defs.append(s('pattern', f.tile ? { id, width: 96, height: 96, patternUnits: 'userSpaceOnUse' } : { id, width: 1, height: 1, patternContentUnits: 'objectBoundingBox' }, im));
  } else if (f.t === 'patt') {
    const c = css(color(f.c, ctx, ph)) || '#000', n = f.patt || '', dots = /^pct|dot|conf|sph/i.test(n), d = /cross|grid|plaid|trellis|check/i.test(n) ? 'M0 4H8M4 0V8' : /horz/i.test(n) ? 'M0 4H8' : /vert/i.test(n) ? 'M4 0V8' : /dnDiag/i.test(n) ? 'M-2 -2L10 10M-2 6L2 10M6 -2L10 2' : 'M-2 10L10 -2M-2 2L2 -2M6 10L10 6';
    defs.append(s('pattern', { id, width: 8, height: 8, patternUnits: 'userSpaceOnUse' }, s('rect', { width: 8, height: 8, fill: css(color(f.bg, ctx, ph)) || '#fff' }), dots ? [s('circle', { cx: 2, cy: 2, r: 1 + (parseInt(n.slice(3)) || 20) / 45, fill: c }), s('circle', { cx: 6, cy: 6, r: 1 + (parseInt(n.slice(3)) || 20) / 45, fill: c })] : s('path', { d, stroke: c, 'stroke-width': /^(wd|dk)/.test(n) ? 2.5 : 1.2 })));
  } else return 'none';
  return use;
}
function stroke(line, ref, ctx, defs) {
  const themed = ref?.line > 0 ? ctx.theme.lines?.[ref.line - 1] : null, f = line?.fill || (themed && { ...(themed.fill || { t: 'solid' }), c: ref.linec }) || null;
  if (!f || f.t === 'none') return null;
  const w = px(line?.w ?? themed?.w ?? 9525), dash = line?.dash || themed?.dash, a = { stroke: paint(f, ctx, defs, ref?.linec), 'stroke-width': Math.max(w, .25), 'stroke-dasharray': DASH[dash]?.map(n => n * Math.max(w, 1)).join(' '), 'stroke-linejoin': 'round' };
  for (const [k, e] of [['marker-start', line?.head], ['marker-end', line?.tail]]) if (e && e.t && e.t !== 'none') {
    const id = 'm' + ++uid, z = { sm: 2, med: 3, lg: 5 }, W = z[e.l] || 3, Hh = z[e.w] || 3, c = a.stroke.startsWith('url') ? '#000' : a.stroke;
    const d = { triangle: `M0 0L${W} ${Hh / 2}L0 ${Hh}Z`, stealth: `M0 0L${W} ${Hh / 2}L0 ${Hh}L${W * .35} ${Hh / 2}Z`, diamond: `M0 ${Hh / 2}L${W / 2} 0L${W} ${Hh / 2}L${W / 2} ${Hh}Z`, oval: `M0 ${Hh / 2}A${W / 2} ${Hh / 2} 0 1 1 ${W} ${Hh / 2}A${W / 2} ${Hh / 2} 0 1 1 0 ${Hh / 2}Z` }[e.t];
    defs.append(s('marker', { id, orient: 'auto-start-reverse', markerWidth: W + 1, markerHeight: Hh + 1, refX: e.t === 'oval' || e.t === 'diamond' ? W / 2 : W * .85, refY: Hh / 2, overflow: 'visible' }, d ? s('path', { d, fill: c }) : s('path', { d: `M.5 .5L${W - .5} ${Hh / 2}L.5 ${Hh - .5}`, fill: 'none', stroke: c, 'stroke-width': 1, 'stroke-linecap': 'round' })));
    a[k] = `url(#${id})`;
  }
  return a;
}

// ---- Text ----
const ROMAN = [[1000, 'm'], [900, 'cm'], [500, 'd'], [400, 'cd'], [100, 'c'], [90, 'xc'], [50, 'l'], [40, 'xl'], [10, 'x'], [9, 'ix'], [5, 'v'], [4, 'iv'], [1, 'i']];
function number(kind = 'arabicPeriod', n) {
  let t = String(n);
  if (/^alpha/.test(kind)) { t = ''; for (let k = n; k > 0; k = Math.floor((k - 1) / 26)) t = String.fromCharCode(97 + (k - 1) % 26) + t; }
  if (/^roman/.test(kind)) { t = ''; let k = n; for (const [v, r] of ROMAN) while (k >= v) { t += r; k -= v; } }
  if (/Uc/.test(kind)) t = t.toUpperCase();
  return /ParenBoth$/.test(kind) ? `(${t})` : /ParenR$/.test(kind) ? t + ')' : /Plain$/.test(kind) ? t : t + '.';
}
const SYMBOL = { '§': '▪', 'ü': '✓', 'Ø': '➢', 'v': '❖', 'q': '❑', '·': '•', 'l': '●', 'n': '■', 'u': '◆', 'à': '→', 'è': '➔' };
/** Everything about how a run looks, with what it inherits filled in. */
function runProps(def, p) { return merge(def || {}, p); }
function runCss(r, ctx, scale) {
  const f = fontName(r.font, ctx), z = (r.sz || 1800) / 100 * PT * scale, c = r.link ? { c: 'hlink' } : r.fill?.t === 'grad' ? r.fill.stops?.[0]?.c : r.fill?.c;
  const o = { fontFamily: family(f), fontSize: (r.base ? z * .66 : z).toFixed(2) + 'px', fontWeight: r.b ? 700 : 400, color: css(color(r.fill?.t === 'solid' && r.fill.c && !r.link ? r.fill.c : c || { c: 'tx1' }, ctx)) || '#000' };
  Object.assign(o, narrow(f)); if (r.i) o.fontStyle = 'italic';
  const deco = [(r.u && r.u !== 'none' || r.link) && 'underline', r.s && r.s !== 'noStrike' && 'line-through'].filter(Boolean).join(' '); if (deco) o.textDecoration = deco + (r.u === 'dbl' ? ' double' : r.u === 'wavy' ? ' wavy' : r.u === 'dotted' ? ' dotted' : r.u === 'dash' ? ' dashed' : '');
  if (r.base) { o.verticalAlign = r.base / 1000 * .9 + '%'; o.lineHeight = 0; }
  if (r.spc) o.letterSpacing = r.spc / 100 * PT * scale + 'px';
  if (r.cap === 'all') o.textTransform = 'uppercase'; else if (r.cap === 'small') o.fontVariant = 'small-caps';
  if (r.hl) o.backgroundColor = css(color(r.hl, ctx));
  return o;
}
const fieldText = (r, ctx) => r.fld === 'slidenum' ? String(ctx.number ?? (ctx.slide ? ctx.deck.slides.indexOf(ctx.slide) + (ctx.deck.first ?? 1) : '#')) : /^datetime/.test(r.fld) ? new Date().toLocaleDateString() : r.t;
/** Fills `box` with paragraphs. Each paragraph is div[data-p], each run span[data-r]. */
function paragraphs(box, el, ctx, text, { scale = 1, red = 0, ch = chain(el, ctx), base } = {}) {
  const counts = [], paras = text?.paras?.length ? text.paras : [{}];
  box.replaceChildren(...paras.map((p, i) => {
    const q = base ? merge(merge(level(el, ctx, p.p?.lvl || 0, ch), base), p.p) : para(el, ctx, p, ch), n = p.p?.lvl || 0, runs = (p.runs || []).filter(r => r.t || r.fld || r.x);
    const first = runProps(q.def, runs[0]?.p || p.end), z = (first.sz || 1800) / 100 * PT * scale, lh = natural(fontName(first.font, ctx));
    const st = { position: 'relative', textAlign: { ctr: 'center', r: 'right', just: 'justify', dist: 'justify' }[q.al] || (q.rtl ? 'right' : 'left'), paddingLeft: px(q.ml) * scale + 'px' };
    if (q.rtl) st.direction = 'rtl';
    st.lineHeight = q.ls?.pts ? q.ls.pts / 100 * PT * scale + 'px' : (lh * Math.max(.5, (q.ls?.pct ?? 1e5) / 1e5 - red)).toFixed(3);
    const gap = g => g?.pts !== undefined ? g.pts / 100 * PT * scale : g?.pct !== undefined ? g.pct / 1e5 * z * 1.2 : 0;
    if (i) st.marginTop = gap(q.sb) + 'px'; if (i < paras.length - 1) st.marginBottom = gap(q.sa) + 'px'; st.fontSize = z.toFixed(2) + 'px';
    const d = h('div', { 'data-p': String(i), style: st }), bu = q.bu, has = bu && (bu.t === 'char' || bu.t === 'auto' || bu.t === 'pic');
    counts.length = Math.min(counts.length, has && bu.t === 'auto' ? n + 1 : n);
    if (has && (runs.length || paras.length > 1)) {
      let t = bu.t === 'char' ? /wingding|symbol/i.test(bu.font || '') ? SYMBOL[bu.ch] || '▪' : bu.ch : '•';
      if (bu.t === 'auto') { const c = counts[n]; counts[n] = c && c.k === bu.num ? { k: bu.num, v: c.v + 1 } : { k: bu.num, v: bu.start || 1 }; t = number(bu.num, counts[n].v); }
      const f = bu.t === 'char' && bu.font && !/wingding|symbol/i.test(bu.font) ? fontName(bu.font, ctx) : fontName(first.font, ctx);
      d.append(h('span', { class: 'bu', contenteditable: 'false', 'data-bu': t, style: { position: 'absolute', left: px((q.ml || 0) + (q.ind || 0)) * scale + 'px', color: css(color(bu.c || (first.fill?.t === 'solid' && first.fill.c) || { c: 'tx1' }, ctx)), fontFamily: family(f), fontSize: (bu.sz || 1e5) / 1e3 + '%', userSelect: 'none', fontWeight: bu.t === 'auto' && first.b ? 700 : 400 } }, t));
      if ((q.ind || 0) > 0) d.style.textIndent = px(q.ind) * scale + 'px';
    } else if (q.ind) d.style.textIndent = px(q.ind) * scale + 'px';
    for (const [j, r] of (p.runs || []).entries()) {
      if (!r.t && !r.fld && !r.x) continue;
      const m = runProps(q.def, r.p), t = r.fld ? fieldText(r, ctx) : r.t.replace(/\v/g, '\n');
      const sp = h('span', { 'data-r': String(j), style: runCss(m, ctx, scale) }, t);
      if (r.fld || r.x) sp.dataset.fld = r.fld || 'x';
      if (window.Maths?.is(r)) { const q = Maths.read(r.x), alone = p.runs.length === 1; sp.replaceChildren(Maths.draw(r.x, alone)); sp.className = 'eq'; sp.contentEditable = 'false'; if (alone && q.block) d.style.textAlign = { left: 'left', right: 'right' }[q.jc] || 'center'; }
      if (m.link) { sp.dataset.link = ''; sp.link = m.link; }
      d.append(sp);
    }
    if (!runs.length || paras[i].runs.at(-1)?.t?.endsWith('\v')) d.append(h('br'));
    return d;
  }));
  return box;
}
const FLEX = { t: 'flex-start', ctr: 'center', b: 'flex-end' };
/** The text area of a shape: a frame placed inside the outline, and in it the paragraphs. */
function textFrame(el, ctx, w, hh, geom, ch, opts) {
  const b = bodyOf(ch), t = Shapes.textBox(geom, w, hh), x = t[0] * w, y = t[1] * hh, W = (t[2] - t[0]) * w, H = (t[3] - t[1]) * hh;
  const vert = b.vert && b.vert !== 'horz', side = /270/.test(b.vert || ''), scale = (b.scale ?? 1e5) / 1e5, red = (b.red ?? 0) / 1e5;
  const box = h('div', { class: 'tb', style: { whiteSpace: b.wrap === 'none' ? 'pre' : 'pre-wrap', overflowWrap: 'anywhere', width: b.wrap === 'none' ? 'max-content' : '100%', alignSelf: b.ctr || b.wrap === 'none' && el.tb === undefined ? 'center' : undefined, minWidth: '1px' } });
  if (b.cols > 1) Object.assign(box.style, { columnCount: b.cols, height: '100%' });
  const f = h('div', { class: 'tx', style: { position: 'absolute', left: x + 'px', top: y + 'px', width: W + 'px', height: H + 'px', display: 'flex', flexDirection: 'column', justifyContent: FLEX[b.anchor] || 'flex-start', padding: [b.t ?? 45720, b.r ?? 91440, b.b ?? 45720, b.l ?? 91440].map(v => px(v) + 'px').join(' '), boxSizing: 'border-box' } }, box);
  if (vert) { Object.assign(f.style, { width: H + 'px', height: W + 'px', left: x + (W - H) / 2 + 'px', top: y + (H - W) / 2 + 'px', transform: `rotate(${side ? -90 : 90}deg)` }); }
  if (b.wrap === 'none') f.style.alignItems = { ctr: 'center', r: 'flex-end' }[para(el, ctx, el.text?.paras?.[0] || {}, ch).al] || 'flex-start';
  paragraphs(box, el, ctx, el.text, { scale, red, ch });
  return f;
}
const PROMPT = { title: 'Click to add title', ctrTitle: 'Click to add title', subTitle: 'Click to add subtitle', body: 'Click to add text', obj: 'Click to add text', pic: 'Click the icon to add a picture', chart: 'Click the icon to add a chart', tbl: 'Click the icon to add a table' };
const isEmpty = t => !t?.paras?.some(p => p.runs?.some(r => r.t || r.fld || r.x));

// ---- Tables ----
const TS = {
  '{5C22544A-7EE6-4342-B048-85BDC9FD1C3A}': ['medium', 'accent1'], '{21E4AEA4-8DFA-4A89-87EB-49C32662AFE0}': ['medium', 'accent2'], '{F5AB1C69-6EDB-4FF4-983F-18BD219EF322}': ['medium', 'accent3'], '{00A15C55-8517-42AA-B614-E9B94910E393}': ['medium', 'accent4'], '{7DF18680-E054-41AD-8BC1-D1AEF772440D}': ['medium', 'accent5'], '{93296810-A885-4BE3-A3E7-6D5BEEA58F35}': ['medium', 'accent6'], '{073A0DAA-6AF3-43AB-8588-CEC1D06C72B9}': ['medium', 'dk1'],
  '{3B4B98B0-60AC-42C2-AFA5-B58CD77FA1E5}': ['light', 'accent1'], '{69012ECD-51FC-41F1-AA8D-1B2483CD663E}': ['outline', 'accent1'], '{BC89EF96-8CEA-46FF-86C4-4CE0E7609802}': ['grid', 'accent1'], '{B301B821-A1FF-4177-AEE7-76D212191A09}': ['framed', 'accent1'], '{5940675A-B579-460E-94D1-54222C63F5DA}': ['plain', 'tx1'], '{2D5ABB26-0587-4C30-8999-92F81FD0307C}': ['bare', 'tx1'],
};
const S1 = (c, ...m) => ({ t: 'solid', c: { c, m } }), L1 = (c, w = 12700) => ({ w, fill: S1(c) });
function builtin(kind, c) {
  const all = (l, i = l) => ({ left: l, right: l, top: l, bottom: l, insideH: i, insideV: i }), tint = p => S1(c, ['tint', p]);
  if (kind === 'medium') return { wholeTbl: { fill: tint(20000), lines: all(L1('lt1')) }, band1H: { fill: tint(40000) }, band1V: { fill: tint(40000) }, firstRow: { fill: S1(c), c: { c: 'lt1' }, b: true, lines: { bottom: L1('lt1', 38100) } }, lastRow: { fill: S1(c), c: { c: 'lt1' }, b: true, lines: { top: L1('lt1', 38100) } }, firstCol: { fill: S1(c), c: { c: 'lt1' }, b: true }, lastCol: { fill: S1(c), c: { c: 'lt1' }, b: true } };
  if (kind === 'light') return { wholeTbl: { lines: { top: L1(c), bottom: L1(c) } }, band1H: { fill: S1(c, ['alpha', 20000]) }, band1V: { fill: S1(c, ['alpha', 20000]) }, firstRow: { b: true, lines: { bottom: L1(c) } }, lastRow: { b: true, lines: { top: L1(c) } }, firstCol: { b: true }, lastCol: { b: true } };
  if (kind === 'outline') return { wholeTbl: { lines: { ...all(L1(c)), insideH: undefined, insideV: undefined } }, band1H: { lines: { top: L1(c), bottom: L1(c) } }, firstRow: { fill: S1(c), c: { c: 'bg1' }, b: true }, lastRow: { b: true, lines: { top: L1(c, 50800) } }, firstCol: { b: true }, lastCol: { b: true } };
  if (kind === 'grid') return { wholeTbl: { lines: all(L1(c)) }, band1H: { fill: S1(c, ['alpha', 20000]) }, firstRow: { c: { c }, b: true, lines: { bottom: L1(c, 25400) } }, lastRow: { b: true, lines: { top: L1(c, 50800) } }, firstCol: { b: true }, lastCol: { b: true } };
  if (kind === 'framed') return { wholeTbl: { lines: { ...all(L1(c)), insideV: undefined } }, band1H: { fill: tint(20000) }, firstRow: { fill: S1(c), c: { c: 'lt1' }, b: true }, lastRow: { b: true, lines: { top: L1(c, 50800) } }, firstCol: { b: true }, lastCol: { b: true } };
  if (kind === 'plain') return { wholeTbl: { lines: all(L1('tx1')) } };
  return {};
}
const tableStyle = (id, deck) => deck.tstyles?.[id] && Object.keys(deck.tstyles[id]).length ? deck.tstyles[id] : TS[id] ? builtin(...TS[id]) : {};
function table(el, ctx, w, scale = 1) {
  const t = el.table, st = tableStyle(t.style, ctx.deck), R = t.rows.length, C = t.cols.length, total = t.cols.reduce((a, b) => a + b, 0) || 1, k = w / px(total);
  const tb = h('table', { style: { borderCollapse: 'collapse', tableLayout: 'fixed', width: w + 'px', position: 'absolute', left: 0, top: 0 } }, h('colgroup', {}, t.cols.map(c => h('col', { style: { width: px(c) * k + 'px' } }))));
  const band = (on, i) => on && i >= 0 && i % 2 === 0;
  t.rows.forEach((r, i) => {
    const tr = h('tr', { style: { height: px(r.h) * scale + 'px' } });
    r.cells.forEach((c, j) => {
      if (c.hm || c.vm) return;
      const parts = [st.wholeTbl, band(t.bcol, j - (t.fcol ? 1 : 0)) && st.band1V, band(t.band, i - (t.first ? 1 : 0)) && !(t.last && i === R - 1) && st.band1H, t.lcol && j === C - 1 && st.lastCol, t.fcol && j === 0 && st.firstCol, t.last && i === R - 1 && st.lastRow, t.first && i === 0 && st.firstRow].filter(Boolean);
      let f, col, b, lines = {};
      for (const p of parts) { if (p.fill) f = p.fill; if (p.c) col = p.c; if (p.b !== undefined) b = p.b; for (const [q, v] of Object.entries(p.lines || {})) if (v) lines[q] = v; }
      f = c.fill || f;
      const side = (own, edge, outer, inner) => { const l = own || lines[edge ? outer : inner]; if (!l) return 'none'; const lc = l.fill?.t !== 'none' && color(l.fill?.c, ctx); return lc ? `${Math.max(.75, px(l.w ?? 12700))}px ${l.dash && l.dash !== 'solid' ? 'dashed' : 'solid'} ${css(lc)}` : 'none'; };
      const i2 = i + Math.max(1, c.rs || 1) - 1, j2 = j + Math.max(1, c.cs || 1) - 1;
      const firstLines = st.firstRow?.lines, td = h('td', { 'data-cell': `${i},${j}`, colspan: c.cs > 1 ? String(c.cs) : undefined, rowspan: c.rs > 1 ? String(c.rs) : undefined, style: {
        padding: [c.mt ?? 45720, c.mr ?? 91440, c.mb ?? 45720, c.ml ?? 91440].map(v => px(v) + 'px').join(' '), verticalAlign: { ctr: 'middle', b: 'bottom' }[c.anchor] || 'top', overflowWrap: 'anywhere',
        background: f?.t === 'grad' ? css(color(f.stops?.[0]?.c, ctx)) : f && f.t !== 'none' ? css(color(f.c, ctx)) || '' : '',
        borderLeft: side(c.l, j === 0, 'left', 'insideV'), borderRight: side(c.r, j2 === C - 1, 'right', 'insideV'), borderTop: side(c.t, i === 0, 'top', t.first && i === 1 && firstLines?.bottom ? 'none_' : 'insideH'), borderBottom: t.first && i === 0 && firstLines?.bottom && !c.b ? side(firstLines.bottom) : side(c.b, i2 === R - 1, 'bottom', 'insideH') } });
      const base = { def: { ...(col && { fill: { t: 'solid', c: col } }), ...(b && { b: true }) } };
      td.append(paragraphs(h('div', { class: 'tb', style: { whiteSpace: 'pre-wrap', ...(c.vert && c.vert !== 'horz' && { writingMode: c.vert === 'vert270' ? 'sideways-lr' : 'vertical-rl', marginLeft: c.vert === 'vert270' ? 0 : 'auto' }) } }), { text: c.text }, ctx, c.text, { base, ch: [{ text: c.text }] }));
      tr.append(td);
    });
    tb.append(tr);
  });
  return tb;
}

// ---- Objects ----
function sized(w, hh) { const defs = s('defs'), g = s('svg', { width: Math.max(w, 1), height: Math.max(hh, 1), overflow: 'visible', style: 'position:absolute;left:0;top:0;overflow:visible' }, defs); return { g, defs }; }
function shapeSvg(el, ctx, w, hh, ch, group) {
  const { g, defs } = sized(w, hh), geom = pick(ch, 'geom'), own = pick(ch, 'fill'), st = el.style;
  const ref = !own && styled(ctx.theme.fills, st, ctx), cxn = el.kind === 'cxn' || Shapes.isLine(geom?.name || '');
  const f = cxn ? 'none' : own ? paint(own, ctx, defs, st?.fillc, group) : ref ? paint(ref.f, ctx, defs, ref.ph) : 'none', ln = stroke(pick(ch, 'line'), st, ctx, defs);
  for (const p of Shapes.paths(geom, w, hh)) {
    let c = p.fill === false ? 'none' : f;
    if (p.light && c.startsWith('#')) { const q = toHsl(rgb(c)); q[2] = clamp(q[2] + (p.light > 0 ? 1 - q[2] : q[2]) * p.light, 0, 1); c = hex(fromHsl(q)); }
    g.append(s('path', { d: p.d, fill: c, 'fill-rule': 'evenodd', 'pointer-events': 'visiblePainted', transform: p.scale ? `scale(${p.scale})` : undefined, 'vector-effect': p.scale ? 'non-scaling-stroke' : undefined, ...(p.line === false ? {} : ln) }));
  }
  if (cxn) for (const p of Shapes.paths(geom, w, hh)) g.append(s('path', { d: p.d, fill: 'none', stroke: 'transparent', 'stroke-width': 12, 'pointer-events': 'stroke' }));
  return g;
}
const shadowCss = (o, ctx) => { if (!o || o.inner) return ''; const a = (o.dir || 0) / 6e4 * Math.PI / 180, d = px(o.dist); return `drop-shadow(${(d * Math.cos(a)).toFixed(1)}px ${(d * Math.sin(a)).toFixed(1)}px ${(px(o.blur) / 2).toFixed(1)}px ${css(color(o.c, ctx))})`; };
const rgbHex = (c, ctx) => color(c, ctx).hex.slice(1);
/** Shadow, glow and soft edges as one filter on a drawing. */
function looks(el, ctx, g) {
  const out = []; if (el.soft > 0) { const id = 's' + ++uid, r = px(el.soft); (g.querySelector('defs') || g.appendChild(s('defs'))).append(s('filter', { id, 'color-interpolation-filters': 'sRGB', x: 0, y: 0, width: 1, height: 1 }, s('feMorphology', { in: 'SourceAlpha', operator: 'erode', radius: r / 2 }), s('feGaussianBlur', { stdDeviation: r / 4 }), s('feComposite', { in: 'SourceGraphic', operator: 'in' }))); out.push(`url(#${id})`); }
  if (el.glow) { const c = css(color(el.glow.c, ctx)), r = px(el.glow.r); out.push(`drop-shadow(0 0 ${(r / 6).toFixed(1)}px ${c})`, `drop-shadow(0 0 ${(r / 5).toFixed(1)}px ${c})`, `drop-shadow(0 0 ${(r / 3).toFixed(1)}px ${c})`); }
  const sh = shadowCss(el.shadow, ctx); if (sh) out.push(sh); if (out.length) g.style.filter = out.join(' ');
}
const mirror = (d, r) => { if (r) d.style.webkitBoxReflect = `below ${px(r.dist)}px linear-gradient(to top, rgb(0 0 0 / ${(r.a ?? 1e5) / 1e5}), transparent ${(r.end ?? 1e5) / 1e3}%)`; };
function picture(el, ctx, w, hh, ch) {
  const { g, defs } = sized(w, hh), p = el.pic || {}, [l, t, r, b] = (p.crop?.length ? p.crop : [0, 0, 0, 0]).map(v => v / 1e5), W = w / Math.max(.01, 1 - l - r), H = hh / Math.max(.01, 1 - t - b), id = 'c' + ++uid, geom = pick(ch, 'geom') || { name: 'rect' }, d = Shapes.paths(geom, w, hh)[0];
  defs.append(s('clipPath', { id }, s('path', { d: d.d, transform: d.scale ? `scale(${d.scale})` : undefined })));
  const look = p.bright || p.contrast || p.gray || p.duo?.length === 2;
  if (look) {
    const c = (p.contrast || 0) / 1e5, m = c > 0 ? 1 / Math.max(.02, 1 - c) : 1 + c, f = s('filter', { id: id + 'f', 'color-interpolation-filters': 'sRGB', x: 0, y: 0, width: 1, height: 1 });
    if (p.gray) f.append(s('feColorMatrix', { type: 'saturate', values: 0 }));
    if (p.duo?.length === 2) { const [a, b] = p.duo.map(c => rgb(color(c, ctx).hex).map(v => v / 255)), w = '.2126 .7152 .0722 0 0 '; f.append(s('feColorMatrix', { values: w + w + w + '0 0 0 1 0' }), s('feComponentTransfer', {}, ['R', 'G', 'B'].map((k, i) => s('feFunc' + k, { type: 'table', tableValues: `${a[i]} ${b[i]}` })))); }
    f.append(s('feComponentTransfer', {}, ['R', 'G', 'B'].map(k => s('feFunc' + k, { type: 'linear', slope: m, intercept: (p.bright || 0) / 1e5 + (1 - m) / 2 })))); defs.append(f);
  }
  const fill = pick(ch, 'fill'); if (fill) g.append(s('path', { d: d.d, fill: paint(fill, ctx, defs) }));
  if (p.media) g.append(s('g', { 'clip-path': `url(#${id})` }, setMedia(s('image', { x: -l * W, y: -t * H, width: W, height: H, preserveAspectRatio: 'none', opacity: p.alpha === undefined ? 1 : p.alpha / 1e5, filter: look ? `url(#${id}f)` : undefined, 'pointer-events': 'visible' }), 'href', p.clear ? `${p.media}#clear=${rgbHex(p.clear, ctx)}` : p.svg || p.media)));
  else g.append(s('path', { d: d.d, fill: '#8882', stroke: '#888' }));
  const ln = stroke(el.line, el.style, ctx, defs); if (ln) g.append(s('path', { d: d.d, fill: 'none', ...ln }));
  return g;
}
/** Draws one object. `at` replaces its place, for children of a group. opts.edit shows prompts of empty placeholders. */
function draw(el, ctx, opts = {}, at) {
  const ch = chain(el, ctx), xf = at || pick(ch, 'xf') || { x: 0, y: 0, w: 0, h: 0 }, w = px(xf.w), hh = px(xf.h), geom = pick(ch, 'geom');
  const flip = [xf.fh ? -1 : 1, xf.fv ? -1 : 1], d = h('div', { class: 'el', 'data-id': String(el.id), style: { position: 'absolute', left: px(xf.x) + 'px', top: px(xf.y) + 'px', width: w + 'px', height: hh + 'px', transform: xf.rot ? `rotate(${xf.rot / 6e4}deg)` : '' } });
  const turn = g => { if (xf.fh || xf.fv) g.style.transform = `scale(${flip})`, g.style.transformOrigin = `${w / 2}px ${hh / 2}px`; return g; };
  if (el.hidden) { if (!opts.edit) d.style.display = 'none'; else d.style.display = 'none'; }
  const sh = shadowCss(el.shadow, ctx); mirror(d, el.reflect);
  if (el.kind === 'group' || el.kids?.length) {
    const c = el.ch || { x: xf.x, y: xf.y, w: xf.w, h: xf.h }, kx = c.w ? xf.w / c.w : 1, ky = c.h ? xf.h / c.h : 1, defs = s('defs'), g = el.fill && paint(el.fill, ctx, defs);
    const kids = h('div', { style: { position: 'absolute', inset: 0 } }, el.kids?.map(k => { const o = place(k, ctx), turned = Math.abs(Math.sin((o.rot || 0) / 6e4 * Math.PI / 180)) > .7, a = turned ? ky : kx, b = turned ? kx : ky, W = o.w * a, H = o.h * b; return draw(k, { ...ctx, group: g, hint: el.kind === 'smart' && opts.edit }, opts, { ...o, x: (o.x - c.x + o.w / 2) * kx - W / 2, y: (o.y - c.y + o.h / 2) * ky - H / 2, w: W, h: H }); }));
    if (sh) kids.style.filter = sh;
    // The shapes of a diagram are drawn like those of a group, but are not objects of their own.
    if (el.kind === 'smart') [...kids.children].forEach((k, i) => { k.className = 'part'; delete k.dataset.id; k.dataset.part = i; });
    d.append(turn(kids)); return d;
  }
  if (el.kind === 'pic') { const g = turn(picture(el, ctx, w, hh, ch)); looks(el, ctx, g); d.append(g); if (el.media) d.dataset.play = el.media.kind; return d; }
  if (el.kind === 'table') { d.append(table(el, ctx, w)); return d; }
  if (el.kind === 'chart') { d.append(Charts.draw(el.chart, w, hh, ctx)); return d; }
  if (el.kind === 'other') { d.append(h('div', { style: { position: 'absolute', inset: 0, border: '1px dashed #8886', display: 'grid', placeItems: 'center', font: '14px "Segoe UI"', color: '#777' } }, opts.edit ? el.name || 'Object' : '')); return d; }
  const g = turn(shapeSvg(el, ctx, w, hh, ch, ctx.group)); looks(el, ctx, g); d.append(g);
  if (el.kind === 'cxn') return d;
  const empty = el.ph && isEmpty(el.text);
  if (empty && opts.edit) {
    const src = ch.find((e, i) => i && !isEmpty(e.text)), own = ctx.page === ctx.slide ? src?.text?.paras?.[0]?.runs?.map(r => r.t).join('') : '', t = own && !/^(click|edit) .*(master|level)/i.test(own) ? own : PROMPT[el.ph.t] || 'Click to add text';
    const f = textFrame({ ...el, text: { ...el.text, paras: [{ ...el.text?.paras?.[0], runs: [{ t }] }] } }, ctx, w, hh, geom, ch, opts);
    f.classList.add('prompt'); d.append(f, h('div', { class: 'ph' }));
    if (['obj', 'pic', 'chart', 'tbl'].includes(el.ph.t) && w > 100 && hh > 90) d.append(h('div', { class: 'ph-add' }, (el.ph.t === 'obj' ? ['table', 'chart', 'picture'] : [{ pic: 'picture', tbl: 'table', chart: 'chart' }[el.ph.t]]).map(k => h('button', { 'data-add': k, 'aria-label': `Insert ${k}`, 'data-tip': `Insert ${k}` }, Kit.icon(k)))));
  } else if (ctx.hint && el.text && isEmpty(el.text)) d.append(textFrame({ ...el, text: { ...el.text, paras: el.text.paras.map(p => ({ ...p, runs: [{ t: '[Text]', p: p.end }] })) } }, ctx, w, hh, geom, ch, opts));
  else if (el.text && !empty || opts.edit === 'all') d.append(textFrame(el, ctx, w, hh, geom, ch, opts));
  if (el.link) { d.link = el.link; d.dataset.link = ''; }
  return d;
}
function background(f, ctx) {
  let ph; if (f?.t === 'ref') { ph = f.c; const i = f.idx || 0; f = i >= 1001 ? ctx.theme.bgs?.[i - 1001] : ctx.theme.fills?.[i - 1]; f ||= { t: 'solid', c: ph }; }
  return { f, ph };
}
/** The whole page at its full size: background, objects of the master and layout, then its own. */
function page(deck, p, opts = {}) {
  const ctx = context(deck, p), W = px(deck.w), H = px(deck.h), el = h('div', { class: 'slide', lang: 'en', style: { position: 'relative', width: W + 'px', height: H + 'px', overflow: opts.edit ? 'visible' : 'hidden', background: '#fff', color: '#000', fontFamily: 'sans-serif', textAlign: 'left' } });
  if (opts.number) ctx.number = opts.number;
  const { g, defs } = sized(W, H), b = background(p.bg || ctx.layout?.bg || ctx.master.bg || { t: 'solid', c: { c: 'bg1' } }, ctx);
  g.setAttribute('class', 'bg'); g.append(s('rect', { width: W, height: H, fill: paint(b.f, ctx, defs, b.ph) })); el.append(g);
  const behind = [...(p !== ctx.master && !p.nomaster && !(ctx.slide && ctx.layout?.nomaster) ? ctx.master.els.filter(e => !e.ph) : []), ...(ctx.slide && !p.nomaster ? ctx.layout?.els.filter(e => !e.ph) || [] : [])];
  if (behind.length) el.append(h('div', { class: 'behind', style: { position: 'absolute', inset: 0, overflow: 'hidden', pointerEvents: 'none' } }, behind.map(e => draw(e, ctx))));
  el.append(h('div', { class: 'objects', style: { position: 'absolute', inset: 0 } }, p.els.filter(e => opts.edit || opts.layout || !e.ph || e.kind !== 'sp' || !isEmpty(e.text) || e.fill || e.line).map(e => draw(e, ctx, opts.layout ? { edit: true } : opts))));
  el.ctx = ctx;
  return el;
}
/** A page scaled to a width, in a box of that size. */
function thumb(deck, p, width, opts) {
  const k = width / px(deck.w), v = page(deck, p, opts); Object.assign(v.style, { transform: `scale(${k})`, transformOrigin: '0 0', position: 'absolute', left: 0, top: 0 }); v.setAttribute('inert', '');
  return h('div', { class: 'mini', style: { position: 'relative', width: width + 'px', height: px(deck.h) * k + 'px', overflow: 'hidden', pointerEvents: 'none' } }, v);
}

// ---- Fitting text ----
const host = h('div', { style: { position: 'absolute', visibility: 'hidden', left: '-99999px', top: 0, pointerEvents: 'none' }, 'aria-hidden': 'true' });
const textOf = (el, ctx, ch, w) => { const f = textFrame(el, ctx, w, 10, pick(ch, 'geom')?.name === 'custom' ? null : pick(ch, 'geom'), ch); f.style.height = 'auto'; host.replaceChildren(f); if (!host.isConnected) document.body.append(host); return f; };
/** Sets the font scale or the height of a shape so that its text fits, as its settings ask. Changes el. */
function fit(el, ctx) {
  if (el.kind === 'smart') return Smart.fit(el, ctx);
  if (el.kind === 'table') { const xf = place(el, ctx); host.replaceChildren(table(el, ctx, px(xf.w))); if (!host.isConnected) document.body.append(host); [...host.querySelectorAll('tr')].forEach((r, i) => { el.table.rows[i].h = Math.max(el.table.rows[i].h, Math.round(r.offsetHeight * EMU)); }); el.xf.h = el.table.rows.reduce((a, r) => a + r.h, 0); return; }
  if (!el.text) return;
  const ch = chain(el, ctx), b = bodyOf(ch), xf = pick(ch, 'xf'); if (!xf) return;
  const vert = b.vert && b.vert !== 'horz';
  if (b.fit === 'shape' && !vert) {
    const f = textOf(el, ctx, ch, px(xf.w)), t = Shapes.textBox(pick(ch, 'geom'), px(xf.w), px(xf.h)), H = f.offsetHeight / Math.max(.1, t[3] - t[1]) * EMU;
    const own = el.xf || (el.xf = { ...xf }); if (Math.abs(own.h - H) > EMU) { if (b.anchor === 'ctr') own.y += Math.round((own.h - H) / 2); else if (b.anchor === 'b') own.y += Math.round(own.h - H); own.h = Math.round(H); }
    if (b.wrap === 'none') { const tb = f.firstChild, W = Math.round((tb.offsetWidth + px((b.l ?? 91440) + (b.r ?? 91440)) + 1) * EMU); const al = para(el, ctx, el.text.paras?.[0] || {}, ch).al; if (al === 'ctr') own.x += Math.round((own.w - W) / 2); else if (al === 'r') own.x += own.w - W; own.w = W; }
  } else if (b.fit === 'shrink') {
    const room = px(xf.h) + 1, body = el.text.body ||= {}; body.fit = 'shrink';
    for (const [k, r] of [[1e5, 0], [92500, 0], [92500, 1e4], [85000, 2e4], [77500, 2e4], [7e4, 2e4], [62500, 2e4], [55000, 2e4], [47500, 2e4], [4e4, 2e4], [32500, 2e4], [25000, 2e4]]) {
      if (k === 1e5) { delete body.scale; delete body.red; } else { body.scale = k; if (r) body.red = r; else delete body.red; }
      if (textOf(el, ctx, chain(el, ctx), px(xf.w)).offsetHeight <= room) break;
    }
  }
}

// ---- Pictures of slides ----
/** Draws a page into a canvas of the given width. */
async function toCanvas(deck, p, width) {
  const node = page(deck, p, {}), W = px(deck.w), H = px(deck.h);
  await Promise.all([...node.querySelectorAll('[data-media]')].map(async i => { const b = await mediaBlob(i.dataset.media); i.setAttribute(i.dataset.attr, await new Promise(ok => { const r = new FileReader(); r.onload = () => ok(r.result); r.readAsDataURL(b); })); }));
  const fo = s('foreignObject', { width: W, height: H }); fo.append(node);
  const xml = new XMLSerializer().serializeToString(s('svg', { xmlns: NS, width: W, height: H, viewBox: `0 0 ${W} ${H}` }, fo)).replace(/[\u0000-\u0008\u000b\u000c\u000e-\u001f]/g, ''), img = new Image();
  await new Promise((ok, no) => { img.onload = ok; img.onerror = () => no(new Error('The slide could not be drawn as a picture.')); img.src = 'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(xml); });
  await img.decode?.().catch(() => {});
  const c = document.createElement('canvas'); c.width = width; c.height = Math.round(width * H / W); c.getContext('2d').drawImage(img, 0, 0, c.width, c.height); return c;
}
window.Render = { px, EMU, PT, s, color, css, context, chain, pick, place, bodyOf, level, para, merge, fontName, family, paint, stroke, runProps, isEmpty, kindOf, paragraphs, draw, page, thumb, fit, table, tableStyle, TS, toCanvas, mediaBlob, setMedia, forgetMedia, setLoader: f => { loader = f; }, number, natural, toHsl, fromHsl, rgb, hex };
})();
