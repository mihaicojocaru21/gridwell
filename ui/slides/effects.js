// The options of effects and transitions, and the animation painter.
(() => {
const { toast } = Kit, C = App.commands, clone = v => JSON.parse(JSON.stringify(v));
Kit.addIcons({ bars: 'M2 3h12M2 6h12M2 7.500h12M2 11h12M2 13.500h12', dots: 'M3 3h2v2H3zM8 2h2v2H8zM12 5h2v2h-2zM5 7h2v2H5zM10 9h2v2h-2zM3 11h2v2H3zM7 12h2v2H7z', checks: 'M2 2h4v4H2zM10 2h4v4h-4zM6 6h4v4H6zM2 10h4v4H2zM10 10h4v4h-4z', comb: 'M2 3h7v2.500H2zM7 5.500h7V8H7zM2 8h7v2.500H2zM7 10.500h7V13H7z', doors: 'M2 3l4-1v12l-4-1zM14 3l-4-1v12l4-1z', window: 'M2 3h12v10H2zM8 3v10M2 8h12', cube: 'M8 2l5.500 3v6L8 14l-5.500-3V5zM2.500 5L8 8l5.500-3M8 8v6', gallery: 'M5 4h6v8H5zM3 5.500v5M1.500 6.500v3M13 5.500v5M14.500 6.500v3', fall: 'M3 13L6 3l7 2-3 10M2 13.500h12', page: 'M3 2h10v7l-4 5H3zM13 9H9v5', question: 'M5.500 6a2.500 2.500 0 1 1 3.500 2.300c-.7.300-1 .7-1 1.700M8 12.500v.5', half: 'M8 2.500a5.500 5.500 0 1 0 0 11zM8 2.500a5.500 5.500 0 0 1 0 11', bounce: 'M2 4c2 2 3 5 3 9 0-5 4-5 4 0 0-3 3-3 3 0M2 14h12', arc: 'M2 5c3 7 9 7 12 0M14 8.500V5h-3.500', corner: 'M4 2v6c0 3 2 4 4 4h5M11 9.500l2.500 2.500L11 14.500', triangle: 'M8 3l6 10H2z', diamond: 'M8 2l6 6-6 6-6-6z', heart: 'M8 13.500C3 10 2 8 2 6a3 3 0 0 1 6-1 3 3 0 0 1 6 1c0 2-1 4-6 7.500', zigzag: 'M2 11l3-6 3 6 3-6 3 6' });

const SIDES = [['d', 'From bottom'], ['l', 'From left'], ['r', 'From right'], ['u', 'From top']], CORNERS = [['ld', 'From bottom left'], ['rd', 'From bottom right'], ['lu', 'From top left'], ['ru', 'From top right']], FLAT = [[undefined, 'Horizontal'], ['v', 'Vertical']], SPOKES = [[undefined, '1 spoke'], ['2', '2 spokes'], ['3', '3 spokes'], ['4', '4 spokes'], ['8', '8 spokes']];
const SHAPES = [['circle', 'Circle'], ['box', 'Box'], ['diamond', 'Diamond'], ['plus', 'Plus']], SPLITS = [['hin', 'Horizontal in'], ['hout', 'Horizontal out'], ['in', 'Vertical in'], ['out', 'Vertical out']];
const FXDIR = { fly: [...SIDES, ...CORNERS], wipe: SIDES, peek: SIDES, float: [[undefined, 'Float up'], ['d', 'Float down']], blinds: FLAT, randombar: FLAT, checker: [[undefined, 'Across'], ['v', 'Down']], split: SPLITS.map(([v, l]) => [v === 'out' ? undefined : v, l]), wheel: SPOKES, circle: [['in', 'In'], [undefined, 'Out']] }; for (const k of ['box', 'diamond', 'plus']) FXDIR[k] = FXDIR.circle;
const WAYS = { line: [['u', 'Up'], ['d', 'Down'], ['l', 'Left'], ['r', 'Right'], ['rd', 'Diagonal down'], ['ru', 'Diagonal up']], arc: [['d', 'Down'], ['l', 'Left'], ['r', 'Right'], ['u', 'Up']], turn: [['d', 'Down and right'], ['r', 'Right and down'], ['ru', 'Right and up'], ['u', 'Up and right']] };
const AMOUNT = { grow: [[25, 'Tiny'], [50, 'Smaller'], [undefined, 'Larger'], [400, 'Huge']], spin: [[90, 'Quarter turn'], [180, 'Half turn'], [undefined, 'Full turn'], [720, 'Two turns']] }, COLORED = ['fillcolor', 'fontcolor', 'linecolor', 'objcolor', 'colorpulse'];
const put = patch => { C.animSet(Object.fromEntries(Object.entries(patch).map(([k, v]) => [k, v ?? null]))); C.previewAnim(); };
App.fxOptions = a => {
  if (!a) return []; const list = (header, l, at, use) => [{ header }, ...l.map(([v, label]) => ({ label, checked: (at ?? undefined) === v, run: () => use(v) }))], out = a.cls === 'exit';
  if (a.cls === 'path') return WAYS[a.fx] ? list('Direction', WAYS[a.fx], a.dir, v => put({ dir: v, path: App.PATHS[`${a.fx}_${v}`] || App.PATHS[v] })) : [];
  if (a.fx === 'spin') { const n = a.amt ?? 360, one = v => v === 360 ? undefined : v; return [...list('Amount', AMOUNT.spin, one(Math.abs(n)), v => put({ amt: one((v ?? 360) * Math.sign(n)) })), ...list('Direction', [[1, 'Clockwise'], [-1, 'Anticlockwise']], Math.sign(n), v => put({ amt: one(Math.abs(n) * v) }))]; }
  if (AMOUNT[a.fx]) return list('Size', AMOUNT[a.fx], a.amt, v => put({ amt: v }));
  if (COLORED.includes(a.fx)) return [{ label: 'Colour…', icon: 'color', run: () => { const hex = Render.css(Render.color(a.c || { c: a.fx === 'colorpulse' ? 'bg1' : 'accent2' }, Render.context(App.deck, App.page()))); Kit.colors(document.querySelector('[data-id="animOptions"]') || document.querySelector('#ribbon'), { value: hex, none: false, pick: c => c && put({ c: App.col(c) }) }); } }];
  const shape = SHAPES.some(s => s[0] === a.fx), d = FXDIR[a.fx]; return [...(shape ? list('Shape', SHAPES, a.fx, v => put({ fx: v })) : []), ...(d ? list(a.fx === 'wheel' ? 'Spokes' : 'Direction', d.map(([v, l]) => [v, out ? l.replace('From', 'To') : l]), a.dir, v => put({ dir: v })) : [])];
};

const FROM = [['u', 'From bottom'], ['r', 'From left'], ['l', 'From right'], ['d', 'From top']], FROM8 = [...FROM, ['ru', 'From bottom left'], ['lu', 'From bottom right'], ['rd', 'From top left'], ['ld', 'From top right']], SIDE = [['r', 'From left'], ['l', 'From right']], LIE = [['horz', 'Horizontal'], ['vert', 'Vertical']], INOUT = [['in', 'In'], ['out', 'Out']];
const TROPT = { push: FROM, wipe: FROM, prism: FROM, pan: FROM, cover: FROM8, pull: FROM8, reveal: SIDE, flip: SIDE, gallery: SIDE, conveyor: SIDE, ferris: SIDE, blinds: LIE, randomBar: LIE, comb: LIE, checker: [['horz', 'From left'], ['vert', 'From top']], doors: LIE, window: LIE, split: SPLITS, zoom: INOUT, flythrough: INOUT, fade: [[undefined, 'Smoothly'], ['black', 'Through black']], cut: [[undefined, 'Directly'], ['black', 'Through black']], fallOver: [[undefined, 'Left'], ['r', 'Right']], pageCurlDouble: [[undefined, 'From right'], ['r', 'From left']], morph: [[undefined, 'Objects'], ['byWord', 'Words'], ['byChar', 'Characters']] };
/** The way a transition goes when it is first chosen. */
App.TRDIR = { push: 'u', wipe: 'l', cover: 'l', pull: 'l', zoom: 'in', split: 'out', blinds: 'vert', randomBar: 'vert', comb: 'horz', checker: 'horz', reveal: 'r', flip: 'l', prism: 'l', pan: 'u', gallery: 'l', conveyor: 'l', ferris: 'l', doors: 'vert', window: 'vert', flythrough: 'in' };
const KINDS = { circle: [['circle', 'Circle'], ['diamond', 'Diamond'], ['plus', 'Plus']], wheel: [[undefined, 'Clockwise', 'wheel'], ...SPOKES.slice(1).map(([v, l]) => [v, l, 'wheel']), [undefined, 'Wedge', 'wedge']] };
App.transOptions = t => {
  const use = patch => () => { App.run('transSet', patch); App.run('previewTransition'); }; if (!t) return [];
  if (KINDS.circle.some(k => k[0] === t.kind)) return KINDS.circle.map(([kind, label]) => ({ label, checked: t.kind === kind, run: use({ kind }) }));
  if (t.kind === 'wheel' || t.kind === 'wedge') return KINDS.wheel.map(([v, label, kind]) => ({ label, checked: t.kind === kind && t.dir === v, run: use({ kind, dir: v ?? null }) }));
  return (TROPT[t.kind] || []).map(([v, label]) => ({ label, checked: (t.dir ?? undefined) === v, run: use({ dir: v ?? null }) }));
};

// ---- Animation painter: the effects of one object for the next one clicked ----
C.animPainter = () => {
  if (App.animPainter) App.animPainter = null; else { const id = [...App.sel][0], l = App.view === 'master' ? [] : (App.page().anims || []).filter(a => a.el === id); if (!l.length) return toast('Select an object that has an animation'); App.animPainter = { list: clone(l), from: id, page: App.page().id }; }
  document.body.classList.toggle('painting', !!App.animPainter); App.onselect();
};
C.animPaint = id => {
  const f = App.animPainter; App.animPainter = null; document.body.classList.remove('painting'); if (App.view === 'master' || !App.page().els.some(e => e.id === id)) return App.onselect(); App.sel = new Set([id]); if (id === f.from && App.page().id === f.page) return App.onselect();
  App.edit((p, d) => { const n = App.find(p, id).el.text?.paras?.length || 0, seen = new Set(), l = []; for (const a of f.list) { const b = { ...a, el: id }; delete b.raw; if (b.para != null && b.para >= n) { if (n) continue; delete b.para; const k = b.cls + b.fx; if (seen.has(k)) continue; seen.add(k); } l.push(b); } p.anims = [...(p.anims || []).filter(a => a.el !== id), ...l]; });
  C.previewAnim(); App.onselect();
};
})();
