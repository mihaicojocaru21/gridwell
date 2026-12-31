// Shared controls for the three apps. Plain script: everything is on window.Kit. See README.md.
(() => {
const h = (tag, props = {}, ...kids) => {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(props)) {
    if (v === undefined || v === null || v === false) continue;
    if (k === 'class') e.className = v; else if (k === 'style') Object.assign(e.style, v);
    else if (k.startsWith('on')) e.addEventListener(k.slice(2), v); else if (k in e && typeof v !== 'string') e[k] = v; else e.setAttribute(k, v === true ? '' : v);
  }
  e.append(...kids.flat().filter(x => x !== null && x !== undefined && x !== false));
  return e;
};
const clamp = (v, lo, hi) => Math.max(lo, Math.min(hi, v));

// Names for characters of Segoe Fluent Icons. Shapes the font lacks are drawn on a 16px square.
const GLYPHS = { save: 'e74e', saveAs: 'e792', undo: 'e7a7', redo: 'e7a6', cut: 'e8c6', copy: 'e8c8', paste: 'e77f', painter: 'e771', bold: 'e8dd', italic: 'e8db', underline: 'e8dc', strike: 'ede0', fontColor: 'e8d3', highlight: 'e7e6', font: 'e8d2', grow: 'e8e8', shrink: 'e8e7', alignLeft: 'e8e4', alignCenter: 'e8e3', alignRight: 'e8e2', bullets: 'e8fd', find: 'e721', replace: 'e8ab', print: 'e749', add: 'e710', remove: 'e738', delete: 'e74d', picture: 'e8b9', link: 'e71b', down: 'e70d', up: 'e70e', left: 'e76b', right: 'e76c', settings: 'e713', folder: 'e8b7', open: 'e8e5', page: 'e7c3', filter: 'e71c', sort: 'e8cb', play: 'e768', full: 'e740', comment: 'e90a', color: 'e790', close: 'e711', check: 'e73e', more: 'e712', pin: 'e718', emoji: 'e76e', calculator: 'e8ef', calendar: 'e787', clock: 'e823', clear: 'e894', clearFormat: 'e8e6', edit: 'e70f', help: 'e897', info: 'e946', warning: 'e7ba', slideshow: 'e786', zoomIn: 'e8a3', zoomOut: 'e71f', zoom: 'e71e', home: 'e80f', back: 'e72b', export: 'ede1', view: 'e890', hide: 'ed1a', lock: 'e72e', unlock: 'e785', refresh: 'e72c', pen: 'e76d', camera: 'e722', globe: 'e774', person: 'e77b', star: 'e734', flag: 'e7c1', attach: 'e723', move: 'e7c2', rotate: 'e7ad', library: 'e8f1', document: 'e8a5', symbols: 'ed58', speaker: 'e767', video: 'e714', ruler: 'ed5e', spelling: 'f87b' };
const SHAPES = {
  minus: 'M3 8h10', plus: 'M3 8h10M8 3v10', rowOnly: 'M1.500 5h13v6h-13zM4 8h1M7.500 8h1M11 8h1',
  justify: 'M2 3.500h12M2 6.500h12M2 9.500h12M2 12.500h12', numbers: 'M6.500 4h7.500M6.500 8h7.500M6.500 12h7.500M2.500 2.800l1-.6v3.300M2.200 7.200c.4-.9 2-.7 1.800.3-.1.6-1.800 1.300-1.800 2h2M2.300 11c.5-.6 1.800-.4 1.700.4 0 .6-.6.7-1 .7.500 0 1.100.2 1.100.8 0 .9-1.400 1-1.900.3', indent: 'M2 3h12M7 6.500h7M7 9.500h7M2 13h12M2 6l2.500 2L2 10', outdent: 'M2 3h12M7 6.500h7M7 9.500h7M2 13h12M4.500 6 2 8l2.500 2', spacing: 'M7.500 3.500H14M7.500 8H14M7.500 12.500H14M3.500 3v10M1.800 4.700 3.500 3l1.700 1.700M1.800 11.300 3.500 13l1.700-1.700',
  table: 'M2 3.500a1 1 0 0 1 1-1h10a1 1 0 0 1 1 1v9a1 1 0 0 1-1 1H3a1 1 0 0 1-1-1zM2 6h12M2 9.700h12M6 6v7.500M10 6v7.500', borders: 'M2.500 2.500h11v11h-11zM8 2.500v11M2.500 8h11', merge: 'M2 3h12v10H2zM4 8h3M12 8H9M5.700 6.700 7 8 5.700 9.300M10.300 6.700 9 8l1.300 1.300', wrap: 'M2 3h12M2 7h9.500a2.200 2.200 0 0 1 0 4.500H8M9.500 10 8 11.500 9.500 13M2 11.500h3', freeze: 'M2.500 2.500h11v11h-11zM2.500 6h11M6 2.500v11M2.500 4.200h11', fill: 'm3 8.500 5-5 4.500 4.500-5 5zM8 3.500 6.500 2M13 10.500c.8 1 1 1.500 1 2a1 1 0 0 1-2 0c0-.5.300-1 1-2z',
  chart: 'M2.500 2v11.500H14M5 11V8M8 11V4.500M11 11V6.500', chartLine: 'M2.500 2v11.500H14M4.500 10l3-3.500 2 2L13.500 4', chartPie: 'M8 2a6 6 0 1 0 6 6H8zM10 2.300A6 6 0 0 1 13.700 6H10z', sum: 'M12 4.500V3H4l4 5-4 5h8v-1.500', function: 'M10.500 3c-1.500-.6-2.500 0-2.800 1.700L6.200 12c-.3 1.500-1.200 2-2.500 1.500M5 6.500h5', rows: 'M2 3h12v3H2zM2 10h12v3H2zM8 7v2M7 8h2', columns: 'M3 2h3v12H3zM10 2h3v12h-3z',
  textbox: 'M2.500 2.500h11v11h-11zM5.500 6V5h5v1M8 5v6M7 11h2', shapes: 'M2 6.500h7V13H2zM10 9.800a3.700 3.700 0 1 0-4.800-4.600', header: 'M3.500 1.500h9v13h-9zM3.500 5h9M5.500 3.300h5', footer: 'M3.500 1.500h9v13h-9zM3.500 11h9M5.500 12.700h5', margins: 'M3 1.500h10v13H3zM5.500 1.500v13M10.500 1.500v13M3 4h10M3 12h10', landscape: 'M1.500 4h13v8.500h-13z', portrait: 'M4 1.500h8v13H4z', break: 'M4 1.500V6h8V1.500M4 14.500V10h8v4.500M1.500 8h2M5 8h2M9 8h2M12.500 8h2', layout: 'M2 3h12v10H2zM4 5h8M4 7.500h3.500V11H4zM9 7.500h3M9 9.500h3', bringFront: 'M6 6h8v8H6zM10 3.500V2H2v8h1.500', sendBack: 'M2 2h8v8H2zM12.500 6H14v8H6v-1.500', group: 'M2 2h2v2H2zM12 2h2v2h-2zM2 12h2v2H2zM12 12h2v2h-2zM4 3h8M4 13h8M3 4v8M13 4v8', animation: 'm8 1.500 1.700 4 4.300.4-3.300 2.800 1 4.300L8 10.700 4.300 13l1-4.300L2 5.900l4.300-.4z', transition: 'M2 3.500h7v9H2zM11 3.500v9M13.500 5v6', theme: 'M2 3h12v10H2zM4 10.500h2v-2H4zM7 10.500h2v-2H7zM10 10.500h2v-2h-2zM4 5.500h6', superscript: 'm2.500 5 6 8M8.500 5l-6 8M11 3c.3-1.200 2.700-1 2.500.3C13.400 4.300 11 5 11 6h2.700', subscript: 'm2.500 3 6 8M8.500 3l-6 8M11 11c.3-1.200 2.700-1 2.500.3-.1 1-2.500 1.700-2.500 2.700h2.700', caseText: 'M1.500 12 4.700 4 8 12M2.600 9.500h4.300M14 12V7.500M14 9.800a2 2.300 0 1 1-4 0 2 2.300 0 0 1 4 0z', toc: 'M2 3h7M12 3h2M4 6.500h5M12 6.500h2M4 10h5M12 10h2M2 13.500h7M12 13.500h2', footnote: 'M2 3h12M2 6h8M2 12.500h12M12.500 5.500v3M12 6l.5-.5', hash: 'M6 2.500 4.500 13.500M11.500 2.500 10 13.500M2.500 6h11.500M2 10h11.500', percent: 'M4.500 6.500a2 2 0 1 0 0-4 2 2 0 0 0 0 4zM11.500 13.500a2 2 0 1 0 0-4 2 2 0 0 0 0 4zM12.500 3l-9 10', money: 'M2 4h12v8H2zM8 10a2 2 0 1 0 0-4 2 2 0 0 0 0 4zM4 6v0M12 10v0', stopwatch: 'M8 14a5 5 0 1 0 0-10 5 5 0 0 0 0 10zM8 6.500V9l1.500 1M6.500 1.500h3', notes: 'M2 2.500h12v7H2zM2 12h12M2 14h7', crop: 'M4.500 1.500v10h10M1.500 4.500h10v10',
};
const icon = name => {
  const e = h('span', { class: 'ic', 'aria-hidden': 'true' });
  if (GLYPHS[name]) e.textContent = String.fromCharCode(parseInt(GLYPHS[name], 16));
  else { const s = document.createElementNS('http://www.w3.org/2000/svg', 'svg'), p = document.createElementNS(s.namespaceURI, 'path'); s.setAttribute('viewBox', '1 1 14 14'); p.setAttribute('d', SHAPES[name] || 'M3 3h10v10H3z'); if (!SHAPES[name]) console.warn('No icon named', name); s.append(p); e.append(s); }
  return e;
};
const addIcons = more => Object.assign(SHAPES, more);

const plain = s => String(s).replace(/…$/, '');
// ---- Popups ----
const pops = [];
const closePops = (from = 0) => { const inside = !from && pops.some(p => p.el.contains(document.activeElement)) && pops[0].back; while (pops.length > from) { const p = pops.pop(); p.el.remove(); p.owner?.setAttribute?.('aria-expanded', 'false'); p.onclose?.(); }
  // The keyboard goes back to where it was before the first popup.
  if (inside && inside.isConnected && document.activeElement === document.body) inside.focus({ preventScroll: true }); };
/** A popup opened by a button inside another popup goes on top of it instead of closing it. */
const within = (owner, level) => Math.max(level, owner ? pops.findIndex(p => p.el.contains(owner)) + 1 : 0);
/** Shows an element next to `at`: another element, or {x, y}. Returns a function that closes it. */
function flyout(at, content, { side = 'below', pad = true, level = 0, onclose, focus = false, back = document.activeElement } = {}) {
  const owner = at instanceof Element ? at : null;
  level = within(owner, level);
  if (owner && pops[level]?.owner === owner) { closePops(level); return () => {}; }
  closePops(level);
  const el = h('div', { class: 'k-pop' + (pad ? ' pad' : '') }, content);
  document.body.append(el);
  const b = owner ? owner.getBoundingClientRect() : { left: at.x, right: at.x, top: at.y, bottom: at.y }, w = el.offsetWidth, t = el.offsetHeight;
  let x = side === 'right' ? b.right - 4 : b.left, y = side === 'right' ? b.top - 4 : b.bottom + (owner ? 4 : 0);
  if (side === 'right' && x + w > innerWidth - 8) x = b.left - w + 4;
  if (side !== 'right' && y + t > innerHeight - 8 && b.top - t - 4 > 8) y = b.top - t - 4;
  el.style.left = clamp(x, 8, Math.max(8, innerWidth - w - 8)) + 'px';
  el.style.top = clamp(y, 8, Math.max(8, innerHeight - t - 8)) + 'px';
  owner?.setAttribute('aria-expanded', 'true');
  const me = { el, owner, onclose, back };
  pops.push(me);
  if (focus) el.querySelector('input, button:enabled')?.focus();
  return () => { const i = pops.indexOf(me); if (i >= 0) closePops(i); };
}
addEventListener('pointerdown', e => { if (!e.target.closest?.('.k-pop') && !pops.some(p => p.owner?.contains(e.target))) closePops(); }, true);
addEventListener('blur', () => closePops()); addEventListener('resize', () => closePops());

/** items: {label, icon, keys, checked, disabled, danger, run, items} | '-' | {header} | {custom: element} */
function menu(at, items, opt = {}) {
  const level = within(at instanceof Element ? at : null, opt.level || 0), back = opt.back || document.activeElement;
  const marks = items.some(i => i.icon || i.checked !== undefined);
  const make = i => {
    if (i === '-') return h('hr');
    if (i.header) return h('h6', {}, i.header);
    if (i.custom) return i.custom;
    const b = h('button', { class: 'k-item' + (i.danger ? ' danger' : ''), role: i.checked === undefined ? 'menuitem' : 'menuitemcheckbox', disabled: !!i.disabled, 'aria-checked': i.checked === undefined ? undefined : String(!!i.checked) },
      marks && (i.checked ? icon('check') : i.icon ? icon(i.icon) : h('span', { class: 'ic' })), h('span', {}, i.label), i.items ? Object.assign(icon('right'), { style: 'margin-left:auto;font-size:10px' }) : i.keys && h('span', { class: 'k-keys' }, i.keys));
    if (i.style) Object.assign(b.children[marks ? 1 : 0].style, i.style);
    const sub = () => { if (i.items && pops[level + 1]?.owner !== b) menu(b, typeof i.items === 'function' ? i.items() : i.items, { level: level + 1, side: 'right', back, across: opt.across }); };
    b.addEventListener('pointerenter', () => { if (i.items) sub(); else closePops(level + 1); });
    b.addEventListener('click', () => { if (i.items) return sub(); closePops(); back?.focus?.({ preventScroll: true }); i.run?.(); });
    b.openSub = i.items && sub;
    return b;
  };
  const box = h('div', { role: 'menu' }, items.filter(Boolean).map(make));
  const close = flyout(at, box, { ...opt, pad: false, level });
  if (!box.isConnected) return close;
  box.addEventListener('keydown', e => {
    const all = [...box.querySelectorAll('.k-item:enabled')], n = all.indexOf(document.activeElement);
    const go = d => { e.preventDefault(); all.at((n + d + all.length) % all.length)?.focus(); };
    if (e.key === 'ArrowDown') go(1); else if (e.key === 'ArrowUp') go(n < 0 ? 0 : -1);
    else if (e.key === 'ArrowRight' && all[n]?.openSub) { e.preventDefault(); all[n].openSub(); pops[level + 1]?.el.querySelector('.k-item')?.focus(); }
    else if (e.key === 'ArrowLeft' && level) { e.preventDefault(); const o = pops[level].owner; closePops(level); o?.focus(); }
    else if (opt.across && (e.key === 'ArrowLeft' || e.key === 'ArrowRight') && !e.target.matches('input')) { e.preventDefault(); opt.across(e.key === 'ArrowLeft' ? -1 : 1); }
    else if (e.key === 'Escape' || e.key === 'Tab') { e.preventDefault(); closePops(); back?.focus?.({ preventScroll: true }); }
    else if (e.key.length === 1) { const x = all.find((b, i) => i > n && b.textContent.trim().toLowerCase().startsWith(e.key.toLowerCase())) || all.find(b => b.textContent.trim().toLowerCase().startsWith(e.key.toLowerCase())); x?.focus(); }
    e.stopPropagation();
  });
  box.querySelector('.k-item:enabled')?.focus({ preventScroll: true });
  return close;
}

// ---- Colours ----
const mix = (a, b, t) => '#' + [1, 3, 5].map(i => Math.round(parseInt(a.slice(i, i + 2), 16) * (1 - t) + parseInt(b.slice(i, i + 2), 16) * t).toString(16).padStart(2, '0')).join('');
let theme = ['#ffffff', '#1b1b1b', '#e8e6df', '#334148', '#2f6f8f', '#c4622d', '#6b8f3c', '#c99a1c', '#8a4f7d', '#3b8c84'], recentColors = [];
const STANDARD = ['#b01e1e', '#e03c31', '#f39c12', '#f7d038', '#8cc152', '#2e8b57', '#3fa7d6', '#1f6fb2', '#1b3a6b', '#6c3f99'];
/** opts: value, none (label of the "no colour" choice), pick(colour or null), level (1 when opened from inside another panel). Colours are "#rrggbb". */
function colors(at, { value, none = 'Automatic', pick, level = 0 }) {
  const back = document.activeElement, done = c => { if (c) recentColors = [c, ...recentColors.filter(x => x !== c)].slice(0, 10); closePops(level); back?.focus?.({ preventScroll: true }); pick(c); };
  const sw = c => h('button', { class: value?.toLowerCase() === c ? 'on' : '', 'data-tip': c, 'aria-label': c, style: { background: c }, onclick: () => done(c) });
  const shades = [0, .8, .6, .35, -.25, -.5].flatMap(t => theme.map(c => t === 0 ? c : t > 0 ? mix(c, c === '#ffffff' ? '#000000' : '#ffffff', c === '#ffffff' ? (1 - t) / 2 : t) : mix(c, '#000000', -t)));
  const custom = h('input', { type: 'color', value: value || '#1b1b1b', style: { position: 'absolute', opacity: 0, width: '1px' }, onchange: e => done(e.target.value) });
  flyout(at, h('div', {}, none && h('button', { class: 'k-item', onclick: () => done(null) }, icon('clear'), none), h('h6', {}, 'Theme colours'), h('div', { class: 'k-pal' }, shades.map(sw)), h('h6', {}, 'Standard colours'), h('div', { class: 'k-pal' }, STANDARD.map(sw)),
    recentColors.length ? [h('h6', {}, 'Recent colours'), h('div', { class: 'k-pal' }, recentColors.map(sw))] : null, h('hr'), h('button', { class: 'k-item', onclick: () => custom.click() }, icon('color'), 'More colours…', custom)), { pad: false, level });
}

// ---- Dialogs and messages ----
/** Resolves to the value of the button used, or null when dismissed. `body` is text or an element. */
function dialog({ title, body, buttons = [{ label: 'OK', value: true, primary: true }], wide }) {
  closePops();
  return new Promise(done => {
    const back = document.activeElement, marked = back?.isContentEditable && getSelection(), kept = marked && marked.rangeCount && [marked.anchorNode, marked.anchorOffset, marked.focusNode, marked.focusOffset];
    // Giving the focus back to a text puts the caret at its start, so what was selected is selected again.
    const end = v => { veil.remove(); back?.focus?.({ preventScroll: true }); if (kept && kept[0].isConnected && kept[2].isConnected) getSelection().setBaseAndExtent(...kept); done(v); };
    const box = h('form', { class: 'k-dialog' + (wide ? ' wide' : ''), role: 'dialog', 'aria-modal': 'true', 'aria-label': title, onsubmit: e => { e.preventDefault(); const p = buttons.find(b => b.primary); if (p && (!p.check || p.check())) end(typeof p.value === 'function' ? p.value() : p.value); } },
      h('h2', {}, title), h('div', { class: 'body' }, typeof body === 'string' ? h('p', {}, body) : body),
      buttons.length ? h('footer', {}, buttons.map(b => h('button', { class: 'k-btn' + (b.primary ? ' primary' : ''), type: b.primary ? 'submit' : 'button', onclick: b.primary ? undefined : () => end(typeof b.value === 'function' ? b.value() : b.value ?? null) }, b.label))) : null);
    const veil = h('div', { class: 'k-veil' }, box);
    veil.addEventListener('keydown', e => {
      e.stopPropagation();
      if (e.key === 'Escape') end(null);
      if (e.key === 'Enter' && e.target.tagName === 'SELECT' && !e.target.matches(':open')) { e.preventDefault(); box.requestSubmit(); }
      if (e.key === 'Tab') { const all = [...box.querySelectorAll('button:enabled, input, select, textarea, [tabindex]')].filter(x => x.offsetParent), i = all.indexOf(document.activeElement), n = e.shiftKey ? i - 1 : i + 1; if (n < 0 || n >= all.length) { e.preventDefault(); all.at(e.shiftKey ? -1 : 0)?.focus(); } }
    });
    document.body.append(veil);
    (box.querySelector('.body input, .body select, .body textarea') || box.querySelector('.primary') || box.querySelector('button'))?.focus();
    box.querySelector('.body input')?.select?.();
    box.end = end;
  });
}
/** fields: {id, label, type: text|number|check|select|textarea|url, value, options, min, max, step, placeholder}. Resolves to {id: value} or null. */
function form({ title, fields, ok = 'OK', intro }) {
  const controls = {};
  const rows = fields.map(f => {
    let c;
    if (f.type === 'select') { c = h('select', { class: 'k-field' }, f.options.map(o => h('option', { value: String(o.value ?? o) }, o.label ?? String(o)))); c.value = String(f.value ?? c.value); }
    else if (f.type === 'textarea') { c = h('textarea', { class: 'k-field', rows: 4, placeholder: f.placeholder }); c.value = f.value ?? ''; }
    else if (f.type === 'check') c = h('input', { type: 'checkbox', checked: !!f.value });
    else { c = h('input', { class: 'k-field', type: f.type || 'text', placeholder: f.placeholder, min: f.min?.toString(), max: f.max?.toString(), step: (f.step ?? 'any').toString() }); c.value = f.value ?? ''; }
    controls[f.id] = c;
    return h('label', { class: f.type === 'check' ? 'k-check' : 'k-label' }, f.type === 'check' ? [c, f.label] : [h('span', {}, f.label), c]);
  });
  const read = () => Object.fromEntries(fields.map(f => [f.id, f.type === 'check' ? controls[f.id].checked : f.type === 'number' ? (controls[f.id].value === '' ? null : +controls[f.id].value) : controls[f.id].value]));
  return dialog({ title, body: h('div', { style: { display: 'grid', gap: '12px' } }, intro && h('p', {}, intro), rows), buttons: [{ label: ok, primary: true, value: read, check: () => Object.values(controls).every(c => c.reportValidity()) }, { label: 'Cancel' }] });
}
let toastTimer;
function toast(text, { action, run, error } = {}) {
  document.querySelector('.k-toast')?.remove(); clearTimeout(toastTimer);
  const t = h('div', { class: 'k-toast' + (error ? ' error' : ''), role: error ? 'alert' : 'status' }, h('span', {}, text), action && h('button', { class: 'k-btn', onclick: () => { t.remove(); run(); } }, action), h('button', { class: 'k-cmd', 'aria-label': 'Close', onclick: () => t.remove() }, icon('close')));
  document.body.append(t);
  if (!error) toastTimer = setTimeout(() => t.remove(), action ? 8000 : 4000);
}

// ---- Tooltips: any element with data-tip, plus data-keys and data-more ----
let tipTimer, tipEl;
const noTip = () => { clearTimeout(tipTimer); tipEl?.remove(); tipEl = null; };
addEventListener('pointerover', e => {
  const o = e.target.closest?.('[data-tip]'); noTip();
  if (o) tipTimer = setTimeout(() => {
    if (!o.isConnected) return;
    tipEl = h('div', { class: 'k-tip', role: 'tooltip' }, h('b', {}, o.dataset.tip), o.dataset.keys && ` (${o.dataset.keys})`, o.dataset.more && h('p', {}, o.dataset.more));
    document.body.append(tipEl);
    const b = o.getBoundingClientRect(), y = b.bottom + 8;
    tipEl.style.left = clamp(b.left + b.width / 2 - tipEl.offsetWidth / 2, 8, innerWidth - tipEl.offsetWidth - 8) + 'px';
    tipEl.style.top = (y + tipEl.offsetHeight > innerHeight - 4 ? b.top - tipEl.offsetHeight - 8 : y) + 'px';
  }, 500);
});
for (const n of ['pointerdown', 'keydown', 'wheel']) addEventListener(n, noTip, { capture: true, passive: true });

// ---- Ribbon ----
/** See README.md for the items. `run(id, value, element)` handles every command; `menus[id]()` may return menu items. */
function ribbon(host, { tabs, quick = [], end = [], file, run, menus = null, logo = 'icon.png', rename, action }) {
  // With `menus` the header is a menu bar and one row of buttons; the tabs stay a click away.
  let oneRow = !!menus && localStorage.getItem('layout') !== 'ribbon';
  const parts = {}, state = {}, contexts = new Set();
  let current = tabs.find(t => !t.context).id, folded = false;
  const reg = (id, p) => { (parts[id] ||= []).push(p); p(state[id] || {}); };
  const go = (i, v, el) => { if (i.run) i.run(v, el); else run?.(i.id, v, el); };
  const attrs = i => ({ 'data-id': i.id, 'data-tip': i.tip || i.label, 'data-keys': i.keys, 'data-more': i.more, 'aria-label': i.label, tabindex: '-1' });
  const tiles = i => h('div', {}, h('div', { class: 'k-tiles', style: { '--cols': i.cols || 4 } }, (typeof i.items === 'function' ? i.items() : i.items).map(o => h('button', { class: 'k-tile', tabindex: '-1', 'data-tip': o.label, 'aria-label': o.label, 'aria-pressed': String(o.value === state[i.id]?.value), onclick: () => { closePops(); go(i, o.value); } }, o.tile ? o.tile() : o.label))), i.extra?.().map(x => h('button', { class: 'k-item', disabled: !!x.disabled, onclick: () => { closePops(); x.run(); } }, x.icon && icon(x.icon), x.label)));
  function item(i) {
    if (i.rows) return h('div', { class: 'k-rows' }, i.rows.map(r => h('div', {}, r.map(item))));
    if (i.finder) return finder();
    // The same field stands in the ribbon and in the row, so it moves to the one that is shown.
    if (i.element) { const s = h('span', { class: 'k-slot' }); s.fill = () => s.append(i.element); s.fill(); return s; }
    if (i.type === 'combo') {
      // Options are strings, numbers or {value, label, style, header}. `editable: false` makes it a plain list.
      const input = h('input', { 'aria-label': i.label, readonly: i.editable === false, spellcheck: 'false' }), box = h('div', { class: 'k-combo', style: { width: (i.width || 120) + 'px' }, 'data-tip': i.tip || i.label, 'data-id': i.id }, input);
      const label = v => { const o = list().find(o => (o.value ?? o) === v); return o?.label ?? v ?? ''; }, list = () => typeof i.options === 'function' ? i.options() : i.options;
      const open = () => menu(box, list().map(o => o.header ? o : { label: String(o.label ?? o), style: o.style, checked: (o.value ?? o) === state[i.id]?.value, run: () => go(i, o.value ?? o, box) }));
      const arrow = h('button', { tabindex: '-1', 'aria-label': `${i.label} choices`, onclick: open }, Object.assign(icon('down'), { style: 'font-size:10px' }));
      if (i.editable === false) input.addEventListener('click', open);
      else input.addEventListener('focus', () => input.select());
      input.addEventListener('keydown', e => { e.stopPropagation(); if (e.key === 'Enter') { e.preventDefault(); const v = input.value; api.focusBack?.(); go(i, v, box); } // without preventDefault the same key press goes on into the text
         else if (e.key === 'Escape') { input.value = label(state[i.id]?.value); api.focusBack?.(); } else if (e.key === 'ArrowDown') { e.preventDefault(); open(); } });
      input.addEventListener('blur', () => { input.value = label(state[i.id]?.value); });
      box.append(arrow);
      reg(i.id, s => { if (document.activeElement !== input) input.value = label(s.value); input.disabled = arrow.disabled = !!s.disabled; box.hidden = !!s.hidden; });
      return box;
    }
    if (i.type === 'gallery') {
      // items(): [{value, label, tile: () => element}], show: tiles visible in the ribbon, cols: in the opened list.
      const strip = h('div', { class: 'k-strip' }), tile = o => h('button', { class: 'k-tile', tabindex: '-1', 'data-tip': o.label, 'aria-label': o.label, 'aria-pressed': String(o.value === state[i.id]?.value), onclick: () => { closePops(); go(i, o.value); } }, o.tile ? o.tile() : o.label);
      const all = () => typeof i.items === 'function' ? i.items() : i.items;
      const more = h('button', { tabindex: '-1', 'aria-label': `More: ${i.label}`, onclick: () => flyout(more, tiles(i)) }, icon('down'));
      more.firstChild.style.fontSize = '10px';
      const box = h('div', { class: 'k-gallery', 'data-id': i.id }, strip, more);
      reg(i.id, s => { const l = all(), n = i.show || 4, at = l.findIndex(o => o.value === s.value), from = at >= n ? at - n + 1 : 0; strip.replaceChildren(...l.slice(from, from + n).map(tile)); box.hidden = !!s.hidden; });
      return box;
    }
    const big = i.size === 'large', text = big || i.size === 'small';
    if (i.type === 'color') {
      // In the ribbon the main part applies the last colour and the arrow opens the palette. In the row under the menus both open it, and the bar shows the colour in use.
      // Value: "#rrggbb" or null.
      let last = i.value ?? '#b01e1e';
      const bar = h('i', { style: { background: last || 'transparent' } }), open = () => colors(box, { value: state[i.id]?.value, none: i.none, pick: c => { last = c; if (!oneRow) bar.style.background = c || 'transparent'; go(i, c); } }), mainB = h('button', { class: 'k-cmd', ...attrs(i), onclick: () => oneRow ? open() : go(i, last) }, h('span', { class: 'k-swatch' }, icon(i.icon), bar));
      const arrow = h('button', { class: 'k-cmd', tabindex: '-1', 'aria-label': `${i.label} choices`, onclick: open }, Object.assign(icon('down'), { className: 'ic drop' }));
      const box = h('span', { class: 'k-split' }, mainB, arrow);
      reg(i.id, s => { mainB.disabled = arrow.disabled = !!s.disabled; box.hidden = !!s.hidden; if (oneRow && 'value' in s) bar.style.background = s.value || (i.icon === 'fontColor' ? 'currentColor' : 'transparent'); });
      return box;
    }
    const drop = () => Object.assign(icon('down'), { className: 'ic drop' }), open = el => menu(el, typeof i.menu === 'function' ? i.menu() : i.menu);
    const b = h('button', { class: 'k-cmd' + (big ? ' large' : ''), ...attrs(i), 'aria-haspopup': i.menu && !i.split ? 'menu' : undefined, 'aria-pressed': i.toggle ? 'false' : undefined, onclick: () => i.flyout ? flyout(b, i.flyout()) : i.menu && !i.split ? open(b) : go(i, i.toggle ? !state[i.id]?.on : undefined, b) }, i.face ? h('span', { class: 'face' }, i.face) : i.icon && icon(i.icon), (text || !i.icon && !i.face) && h('span', {}, i.label), (i.menu || i.flyout) && !i.split && drop());
    let box = b, arrow;
    if (i.split) { arrow = h('button', { class: 'k-cmd', tabindex: '-1', 'aria-label': `${i.label} choices`, onclick: () => open(box) }, drop()); box = h('span', { class: 'k-split' + (big ? ' tall' : '') }, b, arrow); }
    reg(i.id, s => { b.disabled = !!s.disabled; if (arrow) arrow.disabled = !!s.disabled; box.hidden = !!s.hidden; if (i.toggle) b.setAttribute('aria-pressed', String(!!s.on)); if (s.icon) b.firstChild.replaceWith(icon(s.icon)); if (s.label && text) b.querySelector(':scope > span:not(.ic)').textContent = s.label; });
    return box;
  }
  const bar = h('div', { class: 'k-tabs', role: 'tablist', 'data-tauri-drag-region': '' }), body = h('div', { class: 'k-ribbon', role: 'toolbar' }), panels = {};
  const tabBtn = t => h('button', { class: 'k-tab' + (t.context ? ' context' : ''), role: 'tab', tabindex: '-1', 'data-tab': t.id, onclick: () => { if (folded && current === t.id) return flip(); if (folded) flip(false); show(t.id); }, ondblclick: () => flip() }, t.label);
  bar.append(...[file && h('button', { class: 'k-tab file', tabindex: '-1', onclick: file }, 'File'), quick.length && h('div', { class: 'k-quick' }, quick.map(item)), ...tabs.map(tabBtn), h('span', { class: 'k-space' }), ...end.map(item)].filter(Boolean));
  for (const t of tabs) panels[t.id] = t.groups.map(g => { const el = h('div', { class: 'k-group', role: 'group', 'aria-label': g.label }, h('div', { class: 'k-items' }, g.items.map(item)), h('small', {}, g.label)); return { el, g }; });
  // A tab with `line` (groups of items) can show them as one row instead of its groups.
  const flat = t => t.groups.flatMap(g => g.items.flatMap(i => i.rows ? i.rows.flat() : [i])), lines = {}, lineItems = t => (t.line || []).flatMap(g => g.items || g).filter(i => typeof i !== 'string');
  const inRow = i => i.type === 'gallery' ? { id: i.id + ':all', label: i.label, icon: 'theme', size: 'small', flyout: () => tiles(i) } : i.size === 'large' ? { ...i, size: 'small' } : i;
  const lineOf = t => lines[t.id] ||= (t.line || t.groups.map(g => g.items.flatMap(i => i.rows ? i.rows.flat() : [i]).map(inRow))).map(g => ({ when: g.when, els: (g.items || g).map(i => item(typeof i === 'string' ? named(i) : i)) }));
  // In a `line`, 'id' is that command as an icon and 'id|Name' shows the name as well.
  const named = x => { const [id, name] = x.split('|'), i = byId.get(id); if (!i) { console.error('No command named', x); return { id, label: x }; } return i.type === 'gallery' ? { ...inRow(i), label: name || i.label } : name ? { ...i, label: name, size: 'small' } : i.icon ? { ...i, size: undefined } : i; };
  const fill = root => { for (const s of root.querySelectorAll('.k-slot')) s.fill(); };
  function fitLine(groups) {
    // What does not fit goes behind a button at the end.
    const rest = h('div', { class: 'k-rest' }), more = h('button', { class: 'k-cmd', tabindex: '-1', 'aria-label': 'More commands', 'data-tip': 'More commands', onclick: () => flyout(more, rest) }, icon('more'));
    for (const g of groups) for (const e of g.els) e.fill?.();
    const shown = groups.filter(g => (!g.when || g.when()) && g.els.some(e => !e.hidden));
    body.replaceChildren(...shown.flatMap((g, n) => [n && h('i', { class: 'k-sep' }), ...g.els]).filter(Boolean), more);
    const over = () => body.scrollWidth > body.clientWidth; more.hidden = true;
    if (over()) { more.hidden = false; while (over() && more.previousSibling) { const x = more.previousSibling; x.remove(); if (!x.classList.contains('k-sep')) rest.prepend(x); } if (more.previousSibling?.classList.contains('k-sep')) more.previousSibling.remove(); }
  }

  /** A box that finds commands by name. */
  function finder() {
    const input = h('input', { 'aria-label': 'Search the menus', placeholder: 'Menus', spellcheck: 'false', autocomplete: 'off', role: 'combobox', 'aria-expanded': 'false' }), box = h('div', { class: 'k-combo k-find', 'data-tip': 'Search the menus', 'data-keys': 'Alt+/' }, icon('find'), input);
    let all = [], hits = [], at = 0, list = null;
    const close = () => { closePops(); list = null; }, pick = c => { if (!c || c.disabled) return; close(); input.value = ''; api.focusBack?.(); c.run(box); };
    const mark = n => { at = n; list?.querySelectorAll('.k-item').forEach((b, i) => { b.setAttribute('aria-selected', String(i === at)); if (i === at) b.scrollIntoView({ block: 'nearest' }); }); };
    const draw = () => {
      const q = input.value.trim().toLowerCase().split(/\s+/).filter(Boolean); if (!q.length) return close();
      const rank = c => { const l = c.label.toLowerCase(); return l.startsWith(q.join(' ')) ? 0 : q.every(x => l.split(/\s+/).some(y => y.startsWith(x))) ? 1 : q.every(x => l.includes(x)) ? 2 : 3; };
      hits = all.filter(c => { const s = `${c.label} ${c.path}`.toLowerCase(); return q.every(x => s.includes(x)); }).map((c, i) => [rank(c), i, c]).sort((a, b) => a[0] - b[0] || a[1] - b[1]).slice(0, 10).map(x => x[2]);
      const rows = hits.length ? hits.map(c => h('button', { class: 'k-item', role: 'option', tabindex: '-1', disabled: !!c.disabled, onpointerdown: e => e.preventDefault(), onclick: () => pick(c) }, c.icon ? icon(c.icon) : h('span', { class: 'ic' }), h('span', {}, c.label, h('small', {}, c.path)), c.keys && h('span', { class: 'k-keys' }, c.keys))) : [h('p', {}, 'No command has that name')];
      if (!list?.isConnected) { closePops(); list = h('div', { class: 'k-found', role: 'listbox' }); flyout(box, list, { pad: false }); } list.replaceChildren(...rows); mark(0);
    };
    input.addEventListener('focus', () => { all = api.commands(); input.select(); draw(); }); input.addEventListener('input', draw);
    input.addEventListener('keydown', e => { e.stopPropagation(); if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); if (hits.length) mark((at + (e.key === 'ArrowDown' ? 1 : -1) + hits.length) % hits.length); } else if (e.key === 'Enter') { e.preventDefault(); if (list?.isConnected) pick(hits[at]); } else if (e.key === 'Escape') { close(); input.value = ''; api.focusBack?.(); } });
    addEventListener('keydown', e => { if (e.altKey && !e.ctrlKey && ['q', '/'].includes(e.key.toLowerCase()) && box.isConnected && box.offsetParent) { e.preventDefault(); input.focus(); } });
    return box;
  }

  // ---- The menu bar ----
  const byId = new Map(); for (const i of [...tabs.flatMap(flat), ...tabs.flatMap(t => lineItems(t)), ...quick, ...end]) if (i.id && !byId.has(i.id)) byId.set(i.id, i);
  /** The entries of a menu; none while the document has nothing they could act on. */
  const made = x => { if (typeof x !== 'function') return x; try { return x(); } catch (e) { console.warn(e); return []; } };
  const tidy = l => l.filter((x, n) => x && (x !== '-' || n && l.slice(0, n).findLast(Boolean) !== '-')).filter((x, n, a) => x !== '-' || n && n < a.length - 1);
  const list = (l, at) => tidy(made(l).map(x => entry(x, at)));
  /** A menu entry: an object as in menu(), or the id of a command. `id>` gives the choices of a split button, `id|Name` another name. */
  function entry(x, at) {
    if (!x || x === '-') return x;
    if (typeof x === 'object') return x.items ? { ...x, items: () => list(x.items, at) } : x;
    const [ref, name] = x.split('|'), sub = ref.endsWith('>'), i = byId.get(sub ? ref.slice(0, -1) : ref);
    if (!i) { console.error('No command named', x); return null; }
    const s = state[i.id] || {}, e = { id: i.id, label: name || s.label || i.label, icon: i.icon, keys: i.keys, disabled: !!s.disabled };
    if (i.type === 'combo') return { ...e, items: () => (typeof i.options === 'function' ? i.options() : i.options).map(o => o.header ? o : { label: String(o.label ?? o), style: o.style, checked: (o.value ?? o) === s.value, run: () => go(i, o.value ?? o, at) }) };
    if (i.type === 'gallery') return { ...e, items: () => [{ custom: h('div', { class: 'k-inmenu' }, tiles(i)) }], open: el => flyout(el, tiles(i)) };
    if (i.type === 'color') { const open = el => colors(el, { value: s.value, none: i.none, pick: c => go(i, c) }); return { ...e, run: () => open(at), open }; }
    if (i.flyout) return { ...e, items: () => [{ custom: h('div', { class: 'k-inmenu' }, i.flyout()) }], open: el => flyout(el, i.flyout()) };
    if (i.menu && (sub || !i.split)) return { ...e, items: () => list(i.menu, at) };
    return { ...e, checked: i.toggle ? !!s.on : undefined, run: () => go(i, i.toggle ? !s.on : undefined, at) };
  }
  let openAt = -1, from = null;
  function openMenu(n) {
    const b = names[n], same = openAt === n; if (openAt < 0) from = document.activeElement; closePops(); if (same) return;
    menu(b, list(menus[n].items, b), { back: from, onclose: () => { openAt = -1; }, across: d => openMenu((n + d + names.length) % names.length) }); openAt = n;
  }
  const names = (menus || []).map((m, n) => h('button', { class: 'k-tab k-name', role: 'menuitem', 'aria-haspopup': 'menu', tabindex: '-1', onclick: () => openMenu(n), onpointerenter: () => { if (openAt >= 0 && openAt !== n) openMenu(n); } }, m.label));
  const home = tabs[0].id, chips = menus ? tabs.slice(1).map(t => h('button', { class: 'k-tab context', tabindex: '-1', 'data-chip': t.id, 'data-tip': 'Show or hide these commands', onclick: () => show(current === t.id ? home : t.id) }, t.label)) : [];
  let known = { name: '', stem: '', ext: '' };
  const title = h('input', { class: 'k-title', 'aria-label': 'File name', 'data-tip': 'Rename', spellcheck: 'false', autocomplete: 'off' }), kept = h('small', { class: 'k-kept' });
  title.addEventListener('focus', () => title.select());
  title.addEventListener('keydown', e => { e.stopPropagation(); if (e.key === 'Escape') title.value = known.stem; if (e.key === 'Enter' || e.key === 'Escape') { e.preventDefault(); title.blur(); api.focusBack?.(); } });
  title.addEventListener('blur', async () => { const v = title.value.trim(); if (v && v !== known.stem) try { await rename?.(v); } catch (e) { toast(String(e?.message || e), { error: true }); } title.value = known.stem; });
  const layoutItem = { id: 'k:layout', label: 'Full ribbon', icon: 'rowOnly', tip: 'Switch between menus and the full ribbon', run: () => api.oneRow(!oneRow) };
  // The app's icon opens the start page with templates and recent files, as people expect from online documents.
  const goHome = () => { closePops(); file?.(); };
  const head = menus && h('div', { class: 'k-head', 'data-tauri-drag-region': '' }, h('button', { class: 'k-logo', 'aria-label': 'Home', 'data-tip': 'Home: templates and recent files', tabindex: '-1', onclick: goHome }, h('img', { src: logo, alt: '', width: '36', height: '36' })), h('div', { class: 'k-headtext', 'data-tauri-drag-region': '' }, h('div', { class: 'k-nameline', 'data-tauri-drag-region': '' }, title, kept), h('div', { class: 'k-menubar', role: 'menubar', 'data-tauri-drag-region': '' }, names, chips)), h('span', { class: 'k-space', 'data-tauri-drag-region': '' }), item(layoutItem), action && h('div', { class: 'k-action' }, item(action)));
  if (menus) bar.append(item(layoutItem));
  function flip(to = !folded) { folded = to; body.hidden = folded; dispatchEvent(new Event('resize')); }
  function fit() {
    // When the window is narrow, groups fold into one button each, starting from the last one.
    const all = panels[current]; if (!all) return;
    body.classList.toggle('one', oneRow); if (oneRow) return fitLine(lineOf(tabs.find(t => t.id === current)));
    for (const p of all) fill(p.el);
    body.replaceChildren(...all.map(p => p.el));
    for (let n = all.length - 1; n >= 0 && body.scrollWidth > body.clientWidth; n--) {
      const { el, g } = all[n], first = g.items.flatMap(i => i.rows ? i.rows.flat() : [i]).find(i => i.icon);
      const b = h('button', { class: 'k-cmd large', tabindex: '-1', 'aria-label': g.label, onclick: () => flyout(b, h('div', { style: { minHeight: '84px', display: 'flex' } }, el)) }, icon(g.icon || first?.icon || 'more'), h('span', {}, g.label), Object.assign(icon('down'), { className: 'ic drop' }));
      el.replaceWith(h('div', { class: 'k-group' }, h('div', { class: 'k-items' }, b)));
    }
  }
  function show(id) { current = id; if (head) { head.hidden = !oneRow; bar.hidden = oneRow; for (const c of chips) { const t = tabs.find(t => t.id === c.dataset.chip); c.hidden = !(t.context && contexts.has(t.id)) && current !== t.id; c.setAttribute('aria-selected', String(current === t.id)); } } for (const b of bar.querySelectorAll('.k-tab[data-tab]')) { const t = tabs.find(t => t.id === b.dataset.tab); b.hidden = !!t.context && !contexts.has(t.id); b.setAttribute('aria-selected', String(b.dataset.tab === id)); } closePops(); fit(); }
  // Commands must not take the focus away from the document, except when typing into a field.
  for (const el of [bar, body, ...(head ? [head] : [])]) el.addEventListener('mousedown', e => { if (!e.target.closest('input, select, textarea')) e.preventDefault(); });
  host.append(...[head, bar, body].filter(Boolean));
  new ResizeObserver(() => { if (!pops.length) fit(); }).observe(host);
  // Alt shows a letter on every tab and command, as in Office.
  let hints = [], typed = '';
  const noHints = () => { hints.forEach(x => x.tag.remove()); hints = []; typed = ''; };
  function hint(where) {
    noHints();
    const els = [...(where === 'tabs' ? (oneRow ? head : bar).querySelectorAll('.k-tab, .k-quick .k-cmd') : body.querySelectorAll('.k-cmd, .k-combo input, .k-tile'))].filter(e => e.offsetParent && !e.disabled);
    const used = new Set(), one = els.length <= 26, name = e => (e.getAttribute('aria-label') || e.textContent).toUpperCase().replace(/[^A-Z]/g, '');
    for (const e of els) {
      const n = name(e); let c = null;
      if (one || where === 'tabs') c = [...n, ...'ABCDEFGHIJKLMNOPQRSTUVWXYZ'].find(x => !used.has(x));
      else outer: for (const a of n + 'QXZ') for (const b of n.slice(1) + 'ABCDEFGHIJKLMNOPQRSTUVWXYZ') if (!used.has(a + b)) { c = a + b; break outer; }
      if (!c) continue; used.add(c);
      const r = e.getBoundingClientRect(), tag = h('span', { class: 'k-hint' }, c); document.body.append(tag);
      tag.style.left = r.left + r.width / 2 - 8 + 'px'; tag.style.top = r.bottom - 12 + 'px'; hints.push({ c, e, tag, where });
    }
  }
  let alone = false;
  addEventListener('keydown', e => {
    if (e.key === 'Alt') { e.preventDefault(); alone = !e.repeat; return; }
    alone = false;
    if (oneRow && e.altKey && !e.ctrlKey && !e.shiftKey && !hints.length && !backEl && !document.querySelector('.k-veil') && head.offsetParent) { const n = menus.findIndex(m => m.key === e.key.toLowerCase()); if (n >= 0) { e.preventDefault(); e.stopImmediatePropagation(); return openMenu(n); } }
    if (!hints.length) return;
    e.preventDefault(); e.stopImmediatePropagation();
    if (e.key === 'Escape') return hints[0].where === 'tabs' ? noHints() : hint('tabs');
    typed += e.key.toUpperCase();
    const hit = hints.find(x => x.c === typed);
    if (hit) { const { e: el, where } = hit; noHints(); if (el.tagName === 'INPUT') el.focus(); else el.click(); if (where === 'tabs' && el.dataset.tab) hint('body'); }
    else if (!hints.some(x => x.c.startsWith(typed))) noHints();
  }, true);
  addEventListener('keyup', e => { if (e.key === 'Alt' && alone) { e.preventDefault(); hints.length ? noHints() : hint('tabs'); } }, true);
  addEventListener('pointerdown', noHints, true); addEventListener('blur', noHints);
  const api = {
    /** set('bold', {on: true}) or set({bold: {on: true}, size: {value: 11}}). Keys: on, value, disabled, hidden, label, icon. */
    set(id, s) { if (typeof id === 'object') { for (const k in id) api.set(k, id[k]); return; } const n = { ...state[id], ...s }, old = state[id]; if (old && Object.keys(n).every(k => n[k] === old[k])) return; state[id] = n; parts[id]?.forEach(p => p(n)); },
    get: id => state[id] || {}, show, fold: flip, focusBack: null,
    /** Shows or hides a tab that has `context: true`. */
    context(id, on, open = false) { const had = contexts.has(id); if (had === !!on) return; on ? contexts.add(id) : contexts.delete(id); show(on && open ? id : current === id && !on ? tabs.find(t => !t.context).id : current); },
    refresh(id) { parts[id]?.forEach(p => p(state[id] || {})); },
    oneRow(on) { oneRow = on; localStorage.setItem('layout', on ? 'menus' : 'ribbon'); if (folded) flip(false); show(home); dispatchEvent(new Event('resize')); },
    get menus() { return oneRow; },
    /** Lays the row out again after something a group's `when` looks at has changed. */
    refit() { if (oneRow) pops.length ? setTimeout(api.refit, 200) : fit(); },
    /** The file name in the header, and whether there are changes that are not saved. */
    title(name, dirty, saved = true) { const m = /^(.*?)(\.\w{2,5})?$/.exec(name); known = { name, stem: m[1], ext: m[2] || '' }; if (document.activeElement !== title) title.value = known.stem; kept.textContent = dirty ? 'Not saved' : saved ? 'Saved on this computer' : ''; },
    editTitle() { title.focus(); },
    /** Commands of the ribbon that no menu holds. The tests look at it. */
    unplaced() { const used = new Set(), walk = l => { for (const m of l) if (m && m !== '-') { if (m.id) used.add(m.id); if (m.items && !m.open) walk(made(m.items)); } }; for (const m of menus) walk(list(m.items, host)); return tabs.filter(t => !t.context).flatMap(flat).filter(i => i.id && !used.has(i.id)).map(i => i.id); },
    /** Every command that can be reached now, the entries of menus included: {label, path, icon, keys, disabled, run(el)}. */
    commands() {
      const out = [], seen = new Set(), used = new Set(), add = c => { const k = c.label + '|' + c.path; if (!seen.has(k)) { seen.add(k); out.push(c); } };
      const entries = (l, path) => { for (const m of l.filter(x => x && x !== '-')) { if (m.id) used.add(m.id); const hint = m.hint, label = m.label && plain(m.label); if (m.open) add({ label, path, icon: m.icon, disabled: m.disabled, run: m.open }); else if (m.items) entries(made(m.items), `${path}, ${label}`); else if (m.run) add({ label, path, icon: m.icon, keys: m.keys, hint, disabled: m.disabled, run: m.run }); } };
      if (oneRow) for (const m of menus) entries(list(m.items, host), m.label);
      for (const t of tabs) if (!t.context || contexts.has(t.id)) for (const i of [...flat(t), ...lineItems(t)]) {
        if (used.has(i.id) || i.element || i.finder || !i.label || i.type === 'combo' || i.type === 'gallery') continue; const s = state[i.id] || {}, label = plain(s.label || i.label); if (s.hidden) continue;
        if (i.menu) try { entries(typeof i.menu === 'function' ? i.menu() : i.menu, `${t.label}, ${label}`); } catch { /* a menu that needs something selected */ }
        if (i.find) entries(i.find(), `${t.label}, ${label}`);
        if (i.menu && !i.split) continue;
        add({ label, path: t.label, icon: i.icon, keys: i.keys, disabled: s.disabled, run: el => i.flyout ? flyout(el, i.flyout()) : i.type === 'color' ? colors(el, { value: s.value, none: i.none, pick: c => go(i, c) }) : go(i, i.toggle ? !s.on : undefined, el) });
      }
      return out;
    },
    /** A list of the keys, from the commands themselves. `more` adds [name, keys] that no button has. */
    shortcuts(more = []) { const rows = new Map([...api.commands().filter(c => c.keys).map(c => [c.hint || c.label, c.keys]), ...more]); return dialog({ title: 'Keyboard shortcuts', width: 480, body: h('dl', { class: 'k-keylist' }, [...rows].sort((a, b) => a[0].localeCompare(b[0])).flatMap(([a, b]) => [h('dt', {}, a), h('dd', {}, h('span', { class: 'k-keys' }, b))])), buttons: [{ label: 'Close', primary: true }] }); },
  };
  show(current);
  return api;
}

// ---- File page ----
/** pages: [{id, label, icon, end, run}] run directly, or with body(main) fill the page; '-' for a line. */
let backEl = null, backKeep = false;
function backstage(pages, first, { required = false } = {}) {
  closeBack(true); closePops();
  const nav = h('nav'), main = h('main'); backKeep = required;
  const open = p => { if (p.run) { if (!p.stay) closeBack(true); return p.run(); } for (const b of nav.querySelectorAll('[data-page]')) b.toggleAttribute('aria-current', false), b.dataset.page === p.id && b.setAttribute('aria-current', 'page'); main.replaceChildren(); main.scrollTop = 0; p.body(main); };
  nav.append(...[!required && h('button', { class: 'k-nav', onclick: () => closeBack(), 'aria-label': 'Back to the document' }, icon('back'), 'Back'), ...pages.map(p => p === '-' ? h('hr') : h('button', { class: 'k-nav' + (p.end ? ' end' : ''), 'data-page': p.id, onclick: () => open(p) }, icon(p.icon), p.label))].filter(Boolean));
  backEl = h('div', { class: 'k-back', role: 'dialog', 'aria-label': 'File' }, h('div', { class: 'k-strip', 'data-tauri-drag-region': '' }), nav, main);
  backEl.back = document.activeElement;
  backEl.addEventListener('keydown', e => { if (e.key === 'Escape' && !document.querySelector('.k-veil')) closeBack(); e.stopPropagation(); });
  document.body.append(backEl);
  open(pages.find(p => p.id === first) || pages.find(p => p.body));
  nav.querySelector('[aria-current=page]')?.focus({ preventScroll: true });
}
function closeBack(force) { if (!backEl || backKeep && !force) return; const b = backEl.back; backEl.remove(); backEl = null; backKeep = false; b?.isConnected && b.focus?.({ preventScroll: true }); }
/** templates: [{label, thumb: () => element, run}] */
const templates = list => h('div', { class: 'k-templates' }, list.map(t => h('button', { class: 'k-template', onclick: () => { closeBack(true); t.run(); } }, h('span', { class: 'thumb' }, t.thumb()), t.label)));
/** files: [{path, name, folder, time}] as given by the shell crate; open(path) */
const recent = (files, open, iconUrl = 'icon.png') => files.length ? h('div', { class: 'k-recent' }, files.map(f => h('button', { 'data-tip': f.path, onclick: () => { closeBack(true); open(f.path); } }, h('img', { src: iconUrl, alt: '' }), h('span', {}, f.name, h('small', {}, f.folder)), h('small', {}, ago(f.time))))) : h('p', { style: { color: 'var(--text-2)' } }, 'Files you open or save will be listed here');
function ago(ms) { const d = (Date.now() - ms) / 864e5, t = new Date(ms); return new Date().toDateString() === t.toDateString() ? 'Today, ' + t.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' }) : d < 7 ? t.toLocaleDateString([], { weekday: 'long' }) : t.toLocaleDateString(); }

/** Status bar zoom: slider, buttons and percentage. set(value) moves it without calling onchange. */
function zoomer(onchange, { min = 25, max = 400 } = {}) {
  let z = 100;
  const range = h('input', { type: 'range', min: '0', max: '200', step: '1', 'aria-label': 'Zoom', tabindex: '-1' }), label = h('button', { class: 'k-cmd', style: { minWidth: '48px' }, 'data-tip': 'Zoom to 100%' });
  const toPos = v => v <= 100 ? (v - min) / (100 - min) * 100 : 100 + (v - 100) / (max - 100) * 100, toZoom = p => p <= 100 ? min + p / 100 * (100 - min) : 100 + (p - 100) / 100 * (max - 100);
  const set = v => { z = clamp(Math.round(v), min, max); range.value = toPos(z); label.textContent = z + '%'; }, use = v => { set(v); onchange(z); };
  range.oninput = () => { const v = toZoom(+range.value); use(Math.abs(v - 100) < 6 ? 100 : v); };
  label.onclick = () => use(100);
  const step = d => use((d > 0 ? Math.floor(z / 10) + 1 : Math.ceil(z / 10) - 1) * 10);
  const el = h('div', { style: { display: 'flex', alignItems: 'center', gap: '4px' } }, h('button', { class: 'k-cmd', 'data-tip': 'Zoom out', 'aria-label': 'Zoom out', onclick: () => step(-1) }, icon('remove')), range, h('button', { class: 'k-cmd', 'data-tip': 'Zoom in', 'aria-label': 'Zoom in', onclick: () => step(1) }, icon('add')), label);
  set(100);
  return { el, set, step, get value() { return z; } };
}
function pane(title, body, onclose) { const el = h('aside', { class: 'k-pane', 'aria-label': title }, h('header', {}, title, h('button', { class: 'k-cmd', 'aria-label': 'Close', onclick: () => { el.remove(); onclose?.(); } }, icon('close'))), h('div', { class: 'body' }, body)); return el; }

addEventListener('contextmenu', e => { if (!e.target.closest('input, textarea')) e.preventDefault(); });
/** Pasted HTML as a document whose formatting is all in `style`. The page policy ignores style attributes in it, so they are applied by hand. */
function parseHtml(html) {
  const doc = new DOMParser().parseFromString(html, 'text/html');
  // Office's own words (mso-…) do not survive that, so the text is kept too.
  for (const e of doc.querySelectorAll('[style]')) { const css = e.dataset.css = e.getAttribute('style'); e.style.cssText = css; }
  // Office puts its formatting in a style sheet. What an element says itself wins.
  for (const s of doc.querySelectorAll('style')) try { const sheet = new CSSStyleSheet(); sheet.replaceSync(s.textContent.replace(/<!--|-->/g, '')); for (const r of sheet.cssRules) if (r.selectorText && !/:/.test(r.selectorText)) for (const e of doc.querySelectorAll(r.selectorText)) for (const k of r.style) if (!e.style.getPropertyValue(k)) e.style.setProperty(k, r.style.getPropertyValue(k)); } catch { /* a rule the browser cannot read */ }
  return doc;
}

/** Saves a PDF. `draw` puts the pages in place and returns what takes them away again. */
async function savePdf(name, draw, path) {
  path ||= await window.__TAURI__.core.invoke('pick_pdf', { name }); if (!path) return false;
  const clear = await draw(); try { await window.__TAURI__.core.invoke('make_pdf', { path }); } finally { clear(); }
  toast(`Saved ${path.split(/[\\/]/).pop()}`); return true;
}

/**
 * The printer settings all three apps share. `draw` puts the pages in place and returns what takes them away again;
 * `landscape` says how the paper lies; `pages: false` leaves out the page range for apps with their own.
 */
function printer({ draw, landscape = () => false, pages = true }) {
  const invoke = window.__TAURI__.core.invoke, field = (label, el) => h('label', { class: 'k-label' }, h('span', {}, label), el), pick = list => h('select', { class: 'k-field' }, list.map(([v, l]) => h('option', { value: v }, l)));
  const which = pick([]), copies = h('input', { class: 'k-field', type: 'number', min: 1, max: 999, value: 1 }), range = h('input', { class: 'k-field', placeholder: 'All, or 1-3, 5', spellcheck: false }), sides = pick([['', 'As the printer is set'], ['one', 'One side'], ['long', 'Both sides, flip on long edge'], ['short', 'Both sides, flip on short edge']]), colour = pick([['', 'Colour'], ['grey', 'Black and white']]);
  const run = async native => {
    const pagesText = pages ? range.value.replace(/\s+/g, '').replace(/;/g, ',').replace(/[–—]/g, '-') : '';
    if (pagesText && !/^\d+(-\d+)?(,\d+(-\d+)?)*$/.test(pagesText)) { toast('Write page numbers such as 1-3, 5', { error: true }); return range.focus(); }
    go.disabled = true; let clear;
    try {
      clear = await draw(); await invoke('print_paper', { on: true });
      if (native) return window.print();
      await invoke('print_page', { job: { printer: which.value, copies: Math.max(1, Math.round(+copies.value) || 1), pages: pagesText, landscape: !!landscape(), grey: !!colour.value, sides: sides.value } });
      localStorage.printer = which.value; closeBack(true); toast(`Sent to ${which.value}`);
    } catch (e) { toast(String(e), { error: true }); } finally { clear?.(); invoke('print_paper', { on: false }).catch(() => {}); go.disabled = !which.value; }
  };
  const go = h('button', { class: 'k-btn primary', disabled: true, onclick: () => run(false) }, icon('print'), 'Print');
  const more = h('button', { class: 'k-btn', onclick: () => run(true) }, 'More printer settings');
  const none = h('p', { class: 'k-note', hidden: true }, 'No printer is set up. Add one in Windows Settings, or save a PDF.');
  invoke('printers').then(({ names, usual }) => { which.append(...names.map(n => h('option', { value: n }, n))); which.value = [localStorage.printer, usual, names[0]].find(n => names.includes(n)) ?? ''; go.disabled = !names.length; none.hidden = !!names.length; }).catch(() => { none.hidden = false; });
  return { go, more, fields: [field('Printer', which), none, field('Copies', copies), ...(pages ? [field('Pages', range)] : []), field('Colour', colour), field('Two-sided', sides)] };
}

/** Goes through the spelling mistakes one by one. `doc.texts()` lists [{key, text}] in reading order, `doc.from()` says where to begin,
 *  `doc.show(key, a, b)` selects a place and `doc.change([{key, a, b}], word)` puts another word there. Windows does the checking, on this computer. */
let spelling = null;
async function speller(doc) {
  spelling?.close(); const invoke = window.__TAURI__.core.invoke; let langs; try { langs = await invoke('spell_languages'); } catch (e) { return toast(String(e), { error: true }); }
  if (!langs.all.length) return toast('Windows has no spelling checker on this computer', { error: true });
  let lang = langs.all.includes(localStorage.getItem('spell-lang')) ? localStorage.getItem('spell-lang') : langs.usual, seen = new Map(), now = null, changed = 0, at = doc.from?.() || { i: 0, a: 0 }, left = null, turn = 0;
  const skipAll = new Set(), skip = new Set(), name = l => { try { return new Intl.DisplayNames(['en'], { type: 'language' }).of(l) || l; } catch { return l; } };
  const word = h('input', { class: 'k-field', 'aria-label': 'Change to', spellcheck: 'false' }), said = h('p', { class: 'context' }), list = h('div', { class: 'words', role: 'group', 'aria-label': 'Suggestions' }), status = h('p', { class: 'k-note' });
  const choose = h('select', { class: 'k-field', 'aria-label': 'Language', onchange: () => { lang = choose.value; localStorage.setItem('spell-lang', lang); seen = new Map(); left = null; next(); } }, langs.all.slice().sort((a, b) => name(a).localeCompare(name(b))).map(l => h('option', { value: l }, name(l)))); choose.value = lang;
  const b = (label, run, main) => h('button', { class: main ? 'k-btn primary' : 'k-btn', onclick: run }, label);
  const ask = h('div', { class: 'ask' }, said, h('label', { class: 'k-label' }, h('span', {}, 'Change to'), word), list, h('div', { class: 'acts' }, b('Change', () => swap(false), true), b('Change all', () => swap(true)), b('Ignore', () => { skip.add(mark(now)); go(now.b); }), b('Ignore all', () => { skipAll.add(now.word); go(now.b); }), b('Add to dictionary', async () => { try { await invoke('spell_learn', { lang, word: now.word }); skipAll.add(now.word); go(now.b); } catch (e) { toast(String(e), { error: true }); } })));
  const el = h('aside', { class: 'k-speller', 'aria-label': 'Spelling' }, h('header', {}, 'Spelling', h('button', { class: 'k-cmd', 'aria-label': 'Close', onclick: () => close() }, icon('close'))), ask, status, h('label', { class: 'k-label' }, h('span', {}, 'Language'), choose));
  const close = () => { el.remove(); spelling = null; turn++; doc.closed?.(); }, mark = x => `${x.key}:${x.a}:${x.word}`, go = a => { at = { i: now.i, a }; next(); };
  el.addEventListener('keydown', e => { e.stopPropagation(); if (e.key === 'Escape') close(); if (e.key === 'Enter' && e.target === word) { e.preventDefault(); swap(false); } });
  /** The mistakes in some texts, asking Windows only about texts it has not seen. */
  async function misses(texts) { const ask = [...new Set(texts.filter(t => !seen.has(t) && /\p{L}/u.test(t)))]; if (ask.length) (await invoke('spell_check', { lang, texts: ask })).forEach((m, i) => seen.set(ask[i], m)); return texts.map(t => seen.get(t) || []); }
  async function next() {
    const me = ++turn, texts = await doc.texts(), n = texts.length; if (me !== turn) return; ask.hidden = true; status.hidden = false; status.textContent = 'Checking';
    if (left === null) left = n + 1; // Once around, back to where it began.
    try {
      for (let i = at.i, from = at.a; left > 0 && n; ) {
        i = i % n; const part = texts.slice(i, i + Math.min(100, left)), found = await misses(part.map(t => t.text)); if (me !== turn) return;
        for (let j = 0; j < part.length; j++) {
          for (const m of found[j]) { const x = { i: i + j, key: part[j].key, a: m.at, b: m.at + m.len, fix: m.fix, text: part[j].text }; x.word = x.text.slice(x.a, x.b); if (m.at < from || skipAll.has(x.word) || skip.has(mark(x))) continue; return await found_(x, me); }
          from = 0; left--;
        }
        i += part.length;
      }
    } catch (e) { if (me === turn) status.textContent = String(e); return; }
    now = null; status.textContent = changed ? `The spelling check is finished. ${changed} ${changed === 1 ? 'word was' : 'words were'} changed.` : 'The spelling check is finished. There is nothing to change.';
  }
  async function found_(x, me) {
    now = x; at = { i: x.i, a: x.a }; doc.show(x.key, x.a, x.b); const twice = x.fix === '', words = x.fix ? [x.fix] : twice ? [] : await window.__TAURI__.core.invoke('spell_suggest', { lang, word: x.word }); if (me !== turn) return;
    const s = Math.max(0, x.text.lastIndexOf(' ', x.a - 40)), t = x.text.indexOf(' ', x.b + 40); said.replaceChildren((s ? '…' : '') + x.text.slice(s, x.a), h('mark', {}, x.word), x.text.slice(x.b, t < 0 ? undefined : t) + (t < 0 ? '' : '…'));
    word.value = twice ? '' : words[0] || x.word; list.replaceChildren(...words.map(w => h('button', { onclick: () => { word.value = w; swap(false); } }, w))); if (!words.length) list.append(h('p', { class: 'k-note' }, twice ? 'This word is there twice. Change it to nothing to remove it.' : 'No suggestions')); status.hidden = true; ask.hidden = false; if (document.activeElement === document.body || el.contains(document.activeElement)) word.select();
  }
  async function swap(all) {
    const x = now, w = word.value; if (!x) return; const one = { key: x.key, a: w || !/\s/.test(x.text[x.a - 1] || '') ? x.a : x.a - 1, b: x.b }; let places = [one];
    if (all && w) places = (await doc.texts()).flatMap(t => (seen.get(t.text) || []).map(m => ({ key: t.key, a: m.at, b: m.at + m.len, word: t.text.slice(m.at, m.at + m.len) })).filter(m => m.word === x.word));
    await doc.change(places, w); changed += places.length; go(one.a + w.length);
  }
  spelling = { close, el }; (doc.host || document.body).append(el); next();
}

/** Looks for a newer version on GitHub, only when asked, and installs it after a yes. */
async function updates() {
  toast('Checking for updates…');
  try {
    const u = await invoke('check_update'); if (!u.newer) return toast(`You have the newest version, ${u.now}`);
    document.querySelector('.k-toast')?.remove();
    const yes = await dialog({ title: `Version ${u.version} is available`, body: h('div', {}, h('p', {}, `You have version ${u.now}. The setup updates all three apps, and this app closes first and asks about unsaved work.`), u.notes && h('p', { style: { whiteSpace: 'pre-wrap', color: 'var(--text-2)', maxHeight: '240px', overflow: 'auto' } }, u.notes)), buttons: [{ label: 'Download and install', value: true, primary: true }, { label: 'Not now' }] });
    if (!yes) return; toast('Downloading the update…'); await invoke('install_update');
  } catch (e) { toast(String(e?.message || e), { error: true }); }
}
const invoke = (name, args) => window.__TAURI__.core.invoke(name, args);
let look = ''; const LOOKS = [['', 'Same as Windows'], ['light', 'Light'], ['dark', 'Dark']];
const setLook = v => invoke('appearance', { to: v }).then(x => { look = x; }).catch(e => toast(String(e), { error: true }));
/** Menu entries that choose between light and dark. */
const looks = () => LOOKS.map(([v, label]) => ({ label, checked: look === v, run: () => setLook(v) }));
/** The window's own bar: buttons in the top right corner over whatever page is open. Empty parts of the header move the window. */
function winbar() {
  const kind = new URLSearchParams(location.search).get('bar'), T = window.__TAURI__; if (kind === null || !T) return;
  const win = T.window.getCurrentWindow(), b = (name, label, glyph, run) => h('button', { class: 'k-win ' + name, tabindex: '-1', 'aria-label': label, onclick: run }, glyph);
  const max = kind !== 'fixed' && b('max', 'Maximise', '\uE922', () => win.toggleMaximize());
  document.documentElement.classList.add('ownbar'); document.body.append(h('div', { class: 'k-winbar' }, b('min', 'Minimise', '\uE921', () => win.minimize()), max, b('close', 'Close', '\uE8BB', () => win.close())));
  const size = async () => { const on = await win.isMaximized(); max.textContent = on ? '\uE923' : '\uE922'; max.setAttribute('aria-label', on ? 'Restore' : 'Maximise'); };
  if (max) { size(); let t; win.onResized(() => { clearTimeout(t); t = setTimeout(size, 60); }); }
  const active = () => document.documentElement.classList.toggle('away', !document.hasFocus()); addEventListener('focus', active); addEventListener('blur', active);
}

/** For the options page: light or dark, and the version, with a button that looks for a newer one. */
const about = () => { const v = h('span', {}); window.__TAURI__.app.getVersion().then(n => { v.textContent = `Version ${n}`; }).catch(() => {}); return h('div', {}, h('h2', {}, 'Appearance'), h('div', { role: 'radiogroup', 'aria-label': 'Appearance' }, LOOKS.map(([v, label]) => h('label', { class: 'k-check' }, h('input', { type: 'radio', name: 'look', checked: look === v, onchange: () => setLook(v) }), label))), h('h2', {}, 'Updates'), h('p', {}, v), h('button', { class: 'k-btn', onclick: updates }, 'Check for updates')); };

if (document.body) winbar(); else addEventListener('DOMContentLoaded', winbar);
if (new URLSearchParams(location.search).get('bar') === '') invoke('appearance').then(v => { look = v; }).catch(() => {});
window.Kit = { updates, about, looks, speller, get spelling() { return spelling; }, h, icon, parseHtml, savePdf, printer, addIcons, clamp, flyout, menu, closePops, colors, setTheme: t => { theme = t; }, get theme() { return theme; }, mix, dialog, form, toast, ribbon, backstage, closeBack, templates, recent, zoomer, pane, get popOpen() { return pops.length > 0; }, get backOpen() { return !!backEl; }, invoke: (...a) => window.__TAURI__.core.invoke(...a) };
})();
