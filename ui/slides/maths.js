// Equations: Office math as a tree of rows, drawn as MathML and written back. A row is a list of characters and structures.
(() => {
const NS = 'http://schemas.openxmlformats.org/officeDocument/2006/math', A = 'http://schemas.openxmlformats.org/drawingml/2006/main', A14 = 'http://schemas.microsoft.com/office/drawing/2010/main', MML = 'http://www.w3.org/1998/Math/MathML';
/** The slots of each structure, in the order they are written. */
const SLOTS = { f: ['num', 'den'], sSup: ['e', 'sup'], sSub: ['e', 'sub'], sSubSup: ['e', 'sub', 'sup'], sPre: ['sub', 'sup', 'e'], rad: ['deg', 'e'], nary: ['sub', 'sup', 'e'], func: ['fName', 'e'], limLow: ['e', 'lim'], limUpp: ['e', 'lim'], acc: ['e'], bar: ['e'], groupChr: ['e'], box: ['e'], borderBox: ['e'], phant: ['e'] };
const LOOK = `<a:rPr lang="en-US" i="1"><a:latin typeface="Cambria Math" panose="02040503050406030204" pitchFamily="18" charset="0"/></a:rPr>`, UPRIGHT = '<m:rPr><m:sty m:val="p"/></m:rPr>';
const ex = s => s.replace(/[&<>"]/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]);
const DECL = / xmlns:(m|a|a14|mc|w|r)="[^"]*"/g, ser = e => new XMLSerializer().serializeToString(e).replace(DECL, '');
const kid = (e, n) => [...e.children].find(c => c.localName === n), val = (pr, n) => { const q = pr && kid(pr, n); return q ? q.getAttributeNS(NS, 'val') ?? q.getAttribute('m:val') ?? '' : undefined; }, yes = v => v !== undefined && !/^(0|off|false)$/.test(v);

// ---- Reading ----
const trees = new Map();
/** The rows of an equation as it stands in a paragraph: {row, block, jc}. */
function read(xml) {
  if (trees.has(xml)) return trees.get(xml); const doc = new DOMParser().parseFromString(`<x xmlns:m="${NS}" xmlns:a="${A}" xmlns:a14="${A14}" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" xmlns:w="w" xmlns:r="r">${xml}</x>`, 'text/xml');
  const all = [...doc.getElementsByTagNameNS(NS, 'oMath')], para = doc.getElementsByTagNameNS(NS, 'oMathPara')[0], out = { row: all.flatMap((m, i) => [...(i ? [{ k: 'c', t: ' ' }] : []), ...row(m)]), block: !!para, jc: para && val(kid(para, 'oMathParaPr'), 'jc') };
  if (trees.size > 300) trees.clear(); trees.set(xml, out); return out;
}
const row = e => e ? [...e.children].flatMap(atom) : [];
function atom(e) {
  const k = e.localName; if (e.namespaceURI !== NS || /Pr$/.test(k) && k !== 'sPre') return [];
  if (k === 'r') { const q = kid(e, 'rPr'), m = [...e.children].filter(c => c.localName === 'rPr'), mr = m.find(c => c.namespaceURI === NS), ar = m.find(c => c.namespaceURI !== NS); return [...(kid(e, 't')?.textContent ?? '')].map(t => ({ k: 'c', t, ...(mr && { q: ser(mr) }), ...(ar && { rp: ser(ar) }) })); }
  const pe = kid(e, k + 'Pr'), pr = pe ? ser(pe) : '', S = SLOTS[k], o = { k, pr };
  if (k === 'd') { const b = val(pe, 'begChr'), c = val(pe, 'endChr'); return [{ ...o, beg: b ?? '(', end: c ?? ')', sep: val(pe, 'sepChr') ?? '|', a: [...e.children].filter(c => c.localName === 'e').map(row) }]; }
  if (k === 'eqArr') return [{ ...o, a: [...e.children].filter(c => c.localName === 'e').map(row) }];
  if (k === 'm') { const l = [...e.children].filter(c => c.localName === 'mr').map(r => [...r.children].map(row)), cols = Math.max(1, ...l.map(r => r.length)); return [{ ...o, cols, a: l.flatMap(r => [...r, ...Array.from({ length: cols - r.length }, () => [])]) }]; }
  if (!S) return e.textContent ? [{ k: 'raw', xml: ser(e), t: e.textContent }] : [];
  o.a = S.map(n => row(kid(e, n))); if (k === 'f') o.type = val(pe, 'type'); if (k === 'rad') o.hide = yes(val(pe, 'degHide')) || !kid(e, 'deg')?.children.length;
  if (k === 'nary') Object.assign(o, { chr: val(pe, 'chr') ?? '∫', lim: val(pe, 'limLoc') ?? (/[∫∬∭∮∯∰]/.test(val(pe, 'chr') ?? '∫') ? 'subSup' : 'undOvr'), nosub: yes(val(pe, 'subHide')), nosup: yes(val(pe, 'supHide')) });
  if (k === 'acc') o.chr = val(pe, 'chr') ?? '\u0302'; if (k === 'bar') o.pos = val(pe, 'pos') ?? 'bot'; if (k === 'groupChr') Object.assign(o, { chr: val(pe, 'chr') ?? '⏟', pos: val(pe, 'pos') ?? 'bot' });
  return [o];
}

// ---- Writing ----
const CTRL = `<m:ctrlPr>${LOOK}</m:ctrlPr>`, V = (n, v) => `<m:${n} m:val="${ex(String(v))}"/>`;
/** The settings of a new structure; those read from a file keep their own. */
function settings(n) {
  if (n.pr) return n.pr; const w = s => `<m:${n.k}Pr>${s}${CTRL}</m:${n.k}Pr>`;
  switch (n.k) {
    case 'f': return w(n.type ? V('type', n.type) : ''); case 'rad': return w(n.hide ? V('degHide', 1) : ''); case 'nary': return w(V('chr', n.chr) + V('limLoc', n.lim) + (n.nosub ? V('subHide', 1) : '') + (n.nosup ? V('supHide', 1) : ''));
    case 'd': return w((n.beg !== '(' ? V('begChr', n.beg) : '') + (n.end !== ')' ? V('endChr', n.end) : '')); case 'acc': return w(V('chr', n.chr)); case 'bar': return w(V('pos', n.pos)); case 'groupChr': return w(V('chr', n.chr) + V('pos', n.pos) + V('vertJc', n.pos === 'top' ? 'bot' : 'top'));
    case 'm': return w(`<m:mcs><m:mc><m:mcPr>${V('count', n.cols)}${V('mcJc', 'center')}</m:mcPr></m:mc></m:mcs>`); default: return w('');
  }
}
function put(r) {
  let o = ''; for (let i = 0; i < r.length; i++) { const n = r[i]; if (n.k !== 'c') { o += one(n); continue; } let t = n.t; while (r[i + 1]?.k === 'c' && r[i + 1].q === n.q && r[i + 1].rp === n.rp) t += r[++i].t; o += `<m:r>${n.q || ''}${n.rp || (n.q === UPRIGHT ? LOOK.replace(' i="1"', ' i="0"') : LOOK)}<m:t>${ex(t)}</m:t></m:r>`; } return o;
}
function one(n) {
  if (n.k === 'raw') return n.xml; const pr = settings(n), e = (t, r) => `<m:${t}>${put(r)}</m:${t}>`;
  if (n.k === 'd' || n.k === 'eqArr') return `<m:${n.k}>${pr}${n.a.map(r => e('e', r)).join('')}</m:${n.k}>`; if (n.k === 'm') { let o = ''; for (let i = 0; i < n.a.length; i += n.cols) o += `<m:mr>${n.a.slice(i, i + n.cols).map(r => e('e', r)).join('')}</m:mr>`; return `<m:m>${pr}${o}</m:m>`; }
  return `<m:${n.k}>${pr}${SLOTS[n.k].map((s, i) => e(s, n.a[i])).join('')}</m:${n.k}>`;
}
const write = (r, block, jc) => { const m = `<m:oMath xmlns:m="${NS}">${put(r)}</m:oMath>`; return `<a14:m>${block ? `<m:oMathPara xmlns:m="${NS}"><m:oMathParaPr>${V('jc', jc || 'centerGroup')}</m:oMathParaPr>${m}</m:oMathPara>` : m}</a14:m>`; };
/** The equation on one line, for the fallback, for finding and for the clipboard. */
function line(r) {
  const g = x => { const t = line(x); return x.length > 1 && !x.every(n => n.q === UPRIGHT) ? `(${t})` : t; }, sc = (n, a, b) => (a !== undefined && line(n.a[a]) ? '_' + g(n.a[a]) : '') + (b !== undefined && line(n.a[b]) ? '^' + g(n.a[b]) : '');
  return r.map(n => { switch (n.k) { case 'c': return n.t; case 'raw': return n.t; case 'f': return n.type === 'noBar' ? `${line(n.a[0])}¦${line(n.a[1])}` : `${g(n.a[0])}/${g(n.a[1])}`; case 'sSup': return g(n.a[0]) + sc(n, undefined, 1); case 'sSub': return g(n.a[0]) + sc(n, 1); case 'sSubSup': return g(n.a[0]) + sc(n, 1, 2); case 'sPre': return sc(n, 0, 1) + g(n.a[2]); case 'rad': return n.hide ? `√(${line(n.a[1])})` : `√(${line(n.a[0])}&${line(n.a[1])})`; case 'nary': return n.chr + sc(n, 0, 1) + ' ' + line(n.a[2]); case 'func': return `${line(n.a[0])} ${line(n.a[1])}`; case 'limLow': return `${line(n.a[0])}_(${line(n.a[1])})`; case 'limUpp': return `${line(n.a[0])}^(${line(n.a[1])})`; case 'acc': return g(n.a[0]) + n.chr; case 'd': return n.beg + n.a.map(line).join(n.sep) + n.end; case 'm': return `[${Array.from({ length: n.a.length / n.cols }, (_, i) => n.a.slice(i * n.cols, (i + 1) * n.cols).map(line).join('&')).join('@')}]`; case 'eqArr': return n.a.map(line).join('; '); default: return (n.a || []).map(line).join(''); } }).join('');
}

// ---- Drawing ----
const el = (tag, at, ...kids) => { const e = document.createElementNS(MML, tag); for (const k in at) if (at[k] !== undefined) e.setAttribute(k, at[k]); e.append(...kids.flat().filter(Boolean)); return e; };
/** Draws rows. `note(node, row, index)` hears where every piece went, for the cursor. */
const SMALL = { sSup: [1], sSub: [1], sSubSup: [1, 2], nary: [0, 1], sPre: [0, 1], limLow: [1], limUpp: [1], rad: [0] };
function view(r, note = () => {}, top, tight) {
  const out = []; if (!r.length) { const s = top ? el('mtext', { class: 'slot' }, 'Type equation here') : el('mi', { class: 'slot', mathvariant: 'normal' }, '⬚'); note(s, r, -1); return s; }
  for (let i = 0; i < r.length; i++) {
    const n = r[i]; let e; const w = j => view(n.a[j], note, false, tight || SMALL[n.k]?.includes(j)), fence = (form, t) => el('mo', { fence: 'true', stretchy: 'true', form, lspace: '0em', rspace: '0em' }, t);
    if (n.k === 'c') { const plain = /sty m:val="p"|m:nor/.test(n.q || ''); if (/\d/.test(n.t)) { e = el('mn', {}, n.t); } else if (/\p{L}/u.test(n.t)) e = el('mi', { mathvariant: plain ? 'normal' : undefined }, n.t); else e = /\s/.test(n.t) ? el('mspace', { width: '.28em' }) : el('mo', /[(){}[\]|‖]/.test(n.t) ? { stretchy: 'false', lspace: '0em', rspace: '0em' } : tight ? { lspace: '0em', rspace: '0em' } : {}, n.t); }
    else switch (n.k) {
      case 'f': e = n.type === 'lin' ? el('mrow', {}, w(0), el('mo', {}, '/'), w(1)) : n.type === 'skw' ? el('mrow', {}, el('mpadded', { voffset: '.35em' }, w(0)), el('mo', { stretchy: 'true' }, '⁄'), el('mpadded', { voffset: '-.35em' }, w(1))) : el('mfrac', n.type === 'noBar' ? { linethickness: '0' } : {}, w(0), w(1)); break;
      case 'sSup': e = el('msup', {}, w(0), w(1)); break; case 'sSub': e = el('msub', {}, w(0), w(1)); break; case 'sSubSup': e = el('msubsup', {}, w(0), w(1), w(2)); break; case 'sPre': e = el('mmultiscripts', {}, w(2), el('mprescripts'), w(0), w(1)); break;
      case 'rad': e = n.hide ? el('msqrt', {}, w(1)) : el('mroot', {}, w(1), w(0)); break;
      case 'nary': { const op = el('mo', { largeop: 'true', movablelimits: 'false', stretchy: 'false' }, n.chr), u = n.lim === 'undOvr'; e = el('mrow', {}, n.nosub && n.nosup ? op : n.nosup ? el(u ? 'munder' : 'msub', {}, op, w(0)) : n.nosub ? el(u ? 'mover' : 'msup', {}, op, w(1)) : el(u ? 'munderover' : 'msubsup', {}, op, w(0), w(1)), w(2)); break; }
      case 'd': e = el('mrow', {}, n.beg && fence('prefix', n.beg), n.a.flatMap((_, j) => [j && el('mo', { fence: 'true', stretchy: 'true' }, n.sep), w(j)]), n.end && fence('postfix', n.end)); break;
      case 'func': e = el('mrow', {}, i && el('mspace', { width: '.17em' }), w(0), el('mspace', { width: '.17em' }), w(1)); break; case 'limLow': e = el('munder', {}, w(0), w(1)); break; case 'limUpp': e = el('mover', {}, w(0), w(1)); break;
      case 'acc': e = el('mover', { accent: 'true' }, w(0), el('mo', { stretchy: /[\u20d7\u0305]/.test(n.chr) ? 'true' : 'false' }, MARKS[n.chr] || n.chr)); break; case 'bar': e = el(n.pos === 'top' ? 'mover' : 'munder', {}, w(0), el('mo', { stretchy: 'true' }, '―')); break; case 'groupChr': e = el(n.pos === 'top' ? 'mover' : 'munder', {}, w(0), el('mo', { stretchy: 'true' }, n.chr)); break;
      case 'm': e = el('mtable', {}, Array.from({ length: Math.ceil(n.a.length / n.cols) }, (_, y) => el('mtr', {}, n.a.slice(y * n.cols, (y + 1) * n.cols).map((_, x) => el('mtd', {}, w(y * n.cols + x)))))); break; case 'eqArr': e = el('mtable', {}, n.a.map((_, j) => el('mtr', {}, el('mtd', { style: 'text-align:left' }, w(j))))); break;
      case 'raw': e = el('mi', { mathvariant: 'normal' }, n.t); break; case 'borderBox': e = el('mtable', { style: 'border:1px solid' }, el('mtr', {}, el('mtd', {}, w(0)))); break; default: e = el('mrow', {}, n.a.map((_, j) => w(j)));
    }
    note(e, r, i); out.push(e);
  }
  const m = el('mrow', {}, out); note(m, r, -1); return m;
}
const MARKS = { '\u0302': '^', '\u030c': 'ˇ', '\u0303': '~', '\u0301': '´', '\u0300': '`', '\u0307': '˙', '\u0308': '¨', '\u20db': '⃛', '\u0305': '―', '\u0304': '―', '\u0306': '˘', '\u20d7': '→', '\u20d6': '←' };
/** An equation of a run. `alone` is false when words stand beside it. */
function draw(xml, alone, note, r) { const q = read(xml), m = el('math', { display: alone && q.block ? 'block' : 'inline', style: 'font-family:"Cambria Math",math' + (alone && q.block && q.jc === 'left' ? ';text-align:left' : '') }, view(r || q.row, note, true)); return m; }
window.Maths = { read, write, line, draw, view, SLOTS, UPRIGHT, is: r => !!r.x && r.x.includes('oMath') };
})();
