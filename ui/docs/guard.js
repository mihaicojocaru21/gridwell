// Limits on editing that a document asks for, how tracked changes are shown, the split view and further windows.
'use strict';
// ---- Protection ----
class Refused extends Error {}
const LIMITS = { readOnly: 'No changes, read only', comments: 'Comments only', trackedChanges: 'Tracked changes only' };
/** What the document allows: '' for everything. Filling in forms has no place here, so it counts as read only. */
const limit = (d = D) => { const e = d?.settings.protect?.edit; return !e || e === 'none' ? '' : LIMITS[e] ? e : 'readOnly'; };
const guarded = () => toast(limit() === 'comments' ? 'This document is protected. Only comments can be added' : limit() === 'trackedChanges' ? 'This document is protected. Changes stay tracked and cannot be accepted or rejected' : 'This document is protected against changes', { action: 'Protection', run: restrict });
let allowedD = null;
const bareBlock = b => b.t === 'p' ? { ...b, c: tidy(b.c.filter(i => !i.cref).map(i => i.f?.cm ? { ...i, f: fmt({ ...i.f, cm: [] }) } : i)) } : b.t === 't' ? { ...b, rows: b.rows.map(r => ({ ...r, cells: r.cells.map(c => ({ ...c, c: c.c.map(bareBlock) })) })) } : b;
function mayChange(d, was = allowedD) {
  const l = limit(was); if (!l || !was || d === was) return true; if (l === 'readOnly') return false; if (d.settings !== was.settings) return false; if (l === 'trackedChanges') return true;
  return Object.keys(d).every(k => k === 'body' || k === 'comments' || d[k] === was[k]) && d.body.length === was.body.length && d.body.every((b, i) => b === was.body[i] || JSON.stringify(bareBlock(b)) === JSON.stringify(bareBlock(was.body[i])));
}
/** Puts back what a refused command had already changed. */
function refuse() { if (D !== savedD && allowedD) D = allowedD; View.update(); if (sel && !(index().at.has(sel.a.id) && index().at.has(sel.b.id))) sel = null; if (sel) setSel(sel); guarded(); }
addEventListener('error', e => { if (e.error instanceof Refused) e.preventDefault(); }); addEventListener('unhandledrejection', e => { if (e.reason instanceof Refused) e.preventDefault(); });
function setProtect(p) { closeHfQuiet(); const settings = { ...D.settings, protect: p }; if (!p) delete settings.protect; D = { ...D, settings }; allowedD = null; undoList.length = redoList.length = 0; lastKind = ''; View.update(); if (sel) setSel(sel); changed(); }
/** Word first shortens a password to four bytes in a way of its own, and hashes those. */
function wordKey(pw) {
  const START = [0xE1F0, 0x1D0F, 0xCC9C, 0x84C0, 0x110C, 0x0E10, 0xF1CE, 0x313E, 0x1872, 0xE139, 0xD40F, 0x84F9, 0x280C, 0xA96A, 0x4EC3], M = 'AEFC4DD99BB227454E8A9D142A09 7B61F6C2FDA5EB6BC6F79DCF2BBF 45638AC605AD0B5A16B42D685AD0 037506EA0DD41BA837506EA0DD40 D849A0B35147A28E553DAA7A44D5 6F45DE8AAD354A4B9496390D721A EB23C6679CEF29FF53FEA7FC5FD9 47D38FA60F6D1EDA3DB47B68F6D0 B86160E3C1C693AD377B6EF6DDEC 45A08B4006A10D421A8435086A10 AA5144838906022D045A08B41168 76B4ED68CAF185C31BA7374E6E9C 37306E60DCC0A9A1436386C61DAD 33316662CCC489A9037306E60DCC 10212042408481081231246248C4'.split(' ').map(r => r.match(/.{4}/g).map(x => parseInt(x, 16)));
  const b = [...pw.slice(0, 15)].map(c => c.charCodeAt(0)).map(c => c & 255 || c >> 8), n = b.length; if (!n) return ''; let high = START[n - 1], low = 0; const turn = v => (v >> 14 & 1) | (v << 1 & 0x7FFF);
  b.forEach((v, i) => { for (let k = 0; k < 7; k++) if (v >> k & 1) high ^= M[15 - n + i][k]; }); for (const v of [...b].reverse()) low = turn(low) ^ v; low = turn(low) ^ n ^ 0xCE4B;
  return [low & 255, low >> 8, high & 255, high >> 8].map(v => v.toString(16).padStart(2, '0')).join('').toUpperCase();
}
const from64 = s => Uint8Array.from(atob(s), c => c.charCodeAt(0)), to64 = b => btoa(String.fromCharCode(...b));
async function wordHash(pw, salt, spin, alg) {
  const key = wordKey(pw), first = new Uint8Array(salt.length + key.length * 2); first.set(salt); [...key].forEach((c, i) => { first[salt.length + i * 2] = c.charCodeAt(0); });
  let hash = new Uint8Array(await crypto.subtle.digest(alg, first)); const next = new Uint8Array(hash.length + 4), n = new DataView(next.buffer);
  for (let i = 0; i < spin; i++) { next.set(hash); n.setUint32(hash.length, i, true); hash = new Uint8Array(await crypto.subtle.digest(alg, next)); } return to64(hash);
}
async function restrict() {
  const p = D.settings.protect;
  if (limit()) {
    const hash = p.hashValue || p.hash; if (!hash) { if (await dialog({ title: 'Stop protection', body: `This document allows: ${LIMITS[limit()].toLowerCase()}. It has no password.`, buttons: [{ label: 'Stop protection', primary: true, value: true }, { label: 'Cancel', value: null }] })) { setProtect(null); toast('The document can be edited again'); } return; }
    const v = await form({ title: 'Stop protection', ok: 'Stop protection', intro: `This document allows: ${LIMITS[limit()].toLowerCase()}.`, fields: [{ id: 'pw', label: 'Password', type: 'password' }] }); if (!v) return;
    const alg = p.algorithmName || { 4: 'SHA-1', 12: 'SHA-256', 13: 'SHA-384', 14: 'SHA-512' }[p.cryptAlgorithmSid]; if (!/^SHA-(1|256|384|512)$/.test(alg || '')) return toast('The password of this document is stored in a way that Pagewell cannot check. Word can remove it');
    toast('Checking the password'); if (await wordHash(v.pw, from64(p.saltValue || p.salt || ''), +(p.spinCount || p.cryptSpinCount || 0), alg) !== hash) return toast('That is not the password', { error: true }); setProtect(null); return toast('The document can be edited again');
  }
  const v = await form({ title: 'Restrict editing', ok: 'Start protection', intro: 'This keeps people from changing the text by mistake. It does not encrypt the file.', fields: [{ id: 'edit', label: 'Allow', type: 'select', value: 'readOnly', options: Object.entries(LIMITS).map(([value, label]) => ({ value, label })) }, { id: 'pw', label: 'Password, if you want one', type: 'password' }, { id: 'again', label: 'The same password again', type: 'password' }] }); if (!v) return; if (v.pw !== v.again) return toast('The two passwords are not the same', { error: true });
  const n = { edit: v.edit, enforcement: '1' }; if (v.pw) { toast('Starting protection'); const salt = crypto.getRandomValues(new Uint8Array(16)); Object.assign(n, { cryptProviderType: 'rsaAES', cryptAlgorithmClass: 'hash', cryptAlgorithmType: 'typeAny', cryptAlgorithmSid: '14', cryptSpinCount: '100000', hash: await wordHash(v.pw, salt, 100000, 'SHA-512'), salt: to64(salt) }); }
  setProtect(n); toast('The document is protected');
}

// ---- Tracked changes: how they are shown ----
const MARKUP = { all: 'All changes', none: 'As if accepted', original: 'Original' }, markupMenu = () => Object.entries(MARKUP).map(([k, label]) => ({ label, checked: View.markup === k, run: () => { const s = sel; View.setMarkup(k); if (s) setSel(s); if (k !== 'all') toast('The changes are still in the document. Only the view is different'); } }));

// ---- Split view: a second look at the document above the one being edited ----
let split = null, splitTimer = null;
function splitSoon() { if (split) { clearTimeout(splitTimer); splitTimer = setTimeout(drawSplit, 400); } }
function drawSplit() { if (!split) return; if (View.mode !== 'print') return splitView(false); const top = split.view.scrollTop, left = split.view.scrollLeft, el = View.printPages(); el.id = ''; el.className = 'splitpages'; el.style.zoom = View.scale; split.view.replaceChildren(el); split.view.scrollTop = top; split.view.scrollLeft = left; }
function splitView(on = !split) {
  if (!on) { split?.el.remove(); split = null; ribbon.set('split', { on: false }); return; } if (split) return; if (View.mode !== 'print') setView('print');
  const view = h('div', { class: 'splitview', role: 'region', 'aria-label': 'Second view of the document', onclick: e => { const pages = [...view.querySelectorAll('.ppage')], i = pages.findIndex(p => p.contains(e.target)); if (i < 0) return; const r = pages[i].getBoundingClientRect(), x = e.clientX - r.left, y = e.clientY - r.top, z = View.scale, d = View.desk, pr = () => View.paper.getBoundingClientRect(); d.scrollTop += pr().top + View.pages[i].top * z + y - d.getBoundingClientRect().top - d.clientHeight / 2; const q = pr(), p = pointAt(q.left + View.pages[i].left * z + x, q.top + View.pages[i].top * z + y); if (p) setSel({ a: p, b: p }); focusDoc(); } });
  const bar_ = h('div', { class: 'splitbar', role: 'separator', 'aria-orientation': 'horizontal', 'data-tip': 'Drag to resize', 'data-more': 'Double-click to close the split', ondblclick: () => splitView(false), onpointerdown: e => { e.preventDefault(); bar_.setPointerCapture(e.pointerId); const y0 = e.clientY, h0 = view.offsetHeight, move = e => { view.style.height = clamp(h0 + e.clientY - y0, 60, $('#stage').clientHeight - 120) + 'px'; }; bar_.addEventListener('pointermove', move); bar_.addEventListener('pointerup', () => bar_.removeEventListener('pointermove', move), { once: true }); } });
  const el = h('div', { class: 'split' }, view, bar_); $('#desk').before(el); view.style.height = Math.round($('#stage').clientHeight * .42) + 'px'; split = { el, view }; drawSplit(); view.scrollTop = View.desk.scrollTop; ribbon.set('split', { on: true }); toast('Click in the upper part to move the caret there');
}

// ---- Further windows ----
async function anotherWindow(beside, blank) { const path = blank ? null : await invoke('pick_file', { label: 'Documents', kinds: ['docx', 'docm', 'dotx', 'dotm', 'txt', 'md', 'html', 'htm'] }); if (blank || path) await invoke('open_window', { path, beside }); }
const windowMenu = () => [{ label: 'Open a document in a new window…', run: () => anotherWindow(false).catch(fail) }, { label: 'Open a document beside this one…', run: () => anotherWindow(true).catch(fail) }, { label: 'New document in a new window', run: () => anotherWindow(false, true).catch(fail) }];
